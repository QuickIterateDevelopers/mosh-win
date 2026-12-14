// SPDX-License-Identifier: GPL-3.0-or-later
// mosh-win: Copyright 2026 the mosh-win authors.

//! Encodes Windows console mouse records as xterm mouse reports.
//!
//! Some pseudo consoles (the ConPTY bundled with VS Code 1.150, for example)
//! turn the terminal's VT mouse reports into MOUSE_EVENT records even though
//! the client only asked for VT input. They are turned back into the report
//! format the remote application asked for, so that mouse selection, clicks
//! and the wheel keep working.

/// One console mouse record, with the position relative to the visible window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MouseInput {
    pub x: i32,
    pub y: i32,
    /// dwButtonState (the high word carries the wheel delta)
    pub buttons: u32,
    /// dwControlKeyState
    pub keys: u32,
    /// dwEventFlags
    pub flags: u32,
}

const LEFT: u32 = 0x0001; // FROM_LEFT_1ST_BUTTON_PRESSED
const RIGHT: u32 = 0x0002; // RIGHTMOST_BUTTON_PRESSED
const MIDDLE: u32 = 0x0004; // FROM_LEFT_2ND_BUTTON_PRESSED
const MOUSE_MOVED: u32 = 0x0001;
const MOUSE_WHEELED: u32 = 0x0004;
const MOUSE_HWHEELED: u32 = 0x0008;
const SHIFT: u32 = 0x0010;
const ALT: u32 = 0x0001 | 0x0002;
const CTRL: u32 = 0x0004 | 0x0008;

/// (Windows button bit, xterm button number)
const BUTTONS: [(u32, u32); 3] = [(LEFT, 0), (MIDDLE, 1), (RIGHT, 2)];

/// Remembers the button state between records to tell presses from releases.
#[derive(Default)]
pub struct MouseEncoder {
    held: u32,
    last_pos: Option<(i32, i32)>,
}

impl MouseEncoder {
    /// Returns the bytes to send for `ev` under the given DEC mouse modes
    /// (reporting 9/1000/1002/1003, encoding 0/1005/1006/1015).
    pub fn encode(&mut self, ev: &MouseInput, reporting: i32, encoding: i32) -> Vec<u8> {
        let mut out = Vec::new();
        let pos = (ev.x.max(0), ev.y.max(0));
        let mods = if reporting == 9 { 0 } else { modifiers(ev.keys) };

        if ev.flags & (MOUSE_WHEELED | MOUSE_HWHEELED) != 0 {
            if reporting != 9 && reporting != 0 {
                let up = (ev.buttons >> 16) as u16 as i16 > 0;
                let b = match (ev.flags & MOUSE_HWHEELED != 0, up) {
                    (false, true) => 64,
                    (false, false) => 65,
                    (true, true) => 67, // right
                    (true, false) => 66, // left
                };
                report(&mut out, b + mods, pos, false, encoding);
            }
            return out;
        }

        let now = ev.buttons & (LEFT | RIGHT | MIDDLE);
        let pressed = now & !self.held;
        let released = self.held & !now;
        self.held = now;
        let moved = self.last_pos != Some(pos);
        self.last_pos = Some(pos);
        if reporting == 0 {
            return out;
        }

        for &(bit, b) in &BUTTONS {
            if released & bit != 0 && reporting != 9 {
                report(&mut out, b + mods, pos, true, encoding);
            }
        }
        for &(bit, b) in &BUTTONS {
            if pressed & bit != 0 {
                report(&mut out, b + mods, pos, false, encoding);
            }
        }
        if pressed == 0 && released == 0 && ev.flags & MOUSE_MOVED != 0 && moved {
            let held = BUTTONS.iter().find(|(bit, _)| now & bit != 0).map(|&(_, b)| b);
            match (held, reporting) {
                (Some(b), 1002 | 1003) => report(&mut out, b + 32 + mods, pos, false, encoding),
                (None, 1003) => report(&mut out, 3 + 32 + mods, pos, false, encoding),
                _ => {}
            }
        }
        out
    }
}

fn modifiers(keys: u32) -> u32 {
    let mut m = 0;
    if keys & SHIFT != 0 {
        m |= 4;
    }
    if keys & ALT != 0 {
        m |= 8;
    }
    if keys & CTRL != 0 {
        m |= 16;
    }
    m
}

fn report(out: &mut Vec<u8>, b: u32, (x, y): (i32, i32), release: bool, encoding: i32) {
    let (cx, cy) = (x as u32 + 1, y as u32 + 1);
    match encoding {
        1006 => out.extend_from_slice(format!("\x1b[<{};{};{}{}", b, cx, cy, if release { 'm' } else { 'M' }).as_bytes()),
        1015 => {
            let b = if release { 3 | (b & !3) } else { b };
            out.extend_from_slice(format!("\x1b[{};{};{}M", b + 32, cx, cy).as_bytes())
        }
        _ => {
            let b = if release { 3 | (b & !3 & !64) } else { b };
            let vals = [b + 32, cx + 32, cy + 32];
            let mut s = String::from("\x1b[M");
            for v in vals {
                if encoding == 1005 {
                    match char::from_u32(v) {
                        Some(c) if v < 2048 => s.push(c),
                        _ => return,
                    }
                } else if v > 255 {
                    return;
                } else {
                    s.push(char::from(v as u8));
                }
            }
            if encoding == 1005 {
                out.extend_from_slice(s.as_bytes());
            } else {
                // raw bytes, not UTF-8
                out.extend(s.chars().map(|c| c as u32 as u8));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(x: i32, y: i32, buttons: u32, flags: u32) -> MouseInput {
        MouseInput { x, y, buttons, keys: 0, flags }
    }

    #[test]
    fn sgr_drag_select() {
        let mut m = MouseEncoder::default();
        assert_eq!(m.encode(&ev(9, 4, LEFT, 0), 1002, 1006), b"\x1b[<0;10;5M");
        assert_eq!(m.encode(&ev(14, 4, LEFT, MOUSE_MOVED), 1002, 1006), b"\x1b[<32;15;5M");
        assert_eq!(m.encode(&ev(14, 4, LEFT, MOUSE_MOVED), 1002, 1006), b"");
        assert_eq!(m.encode(&ev(19, 4, 0, 0), 1002, 1006), b"\x1b[<0;20;5m");
    }

    #[test]
    fn motion_needs_mode() {
        let mut m = MouseEncoder::default();
        assert_eq!(m.encode(&ev(1, 1, 0, MOUSE_MOVED), 1002, 1006), b"");
        assert_eq!(m.encode(&ev(2, 1, 0, MOUSE_MOVED), 1003, 1006), b"\x1b[<35;3;2M");
        assert_eq!(m.encode(&ev(2, 1, LEFT, 0), 1000, 1006), b"\x1b[<0;3;2M");
        assert_eq!(m.encode(&ev(3, 1, LEFT, MOUSE_MOVED), 1000, 1006), b"");
        assert_eq!(m.encode(&ev(1, 1, LEFT, 0), 0, 1006), b"");
    }

    #[test]
    fn wheel_and_modifiers() {
        let mut m = MouseEncoder::default();
        assert_eq!(m.encode(&ev(0, 0, 120 << 16, MOUSE_WHEELED), 1000, 1006), b"\x1b[<64;1;1M");
        assert_eq!(m.encode(&ev(0, 0, (-120i16 as u16 as u32) << 16, MOUSE_WHEELED), 1000, 1006), b"\x1b[<65;1;1M");
        let e = MouseInput { x: 0, y: 0, buttons: RIGHT, keys: SHIFT | 0x0008, flags: 0 };
        assert_eq!(m.encode(&e, 1000, 1006), b"\x1b[<22;1;1M");
    }

    #[test]
    fn legacy_encodings() {
        let mut m = MouseEncoder::default();
        assert_eq!(m.encode(&ev(0, 0, LEFT, 0), 1000, 0), b"\x1b[M !!");
        assert_eq!(m.encode(&ev(0, 0, 0, 0), 1000, 0), b"\x1b[M#!!");
        assert_eq!(m.encode(&ev(0, 0, LEFT, 0), 1000, 1015), b"\x1b[32;1;1M");
        assert_eq!(m.encode(&ev(0, 0, 0, 0), 1000, 1015), b"\x1b[35;1;1M");
        // beyond the X10 coordinate range: dropped
        assert_eq!(m.encode(&ev(300, 0, LEFT, 0), 1000, 0), b"");
        assert_eq!(m.encode(&ev(300, 0, 0, 0), 1000, 1005), "\x1b[M#\u{14d}!".as_bytes());
    }
}
