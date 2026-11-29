// SPDX-License-Identifier: GPL-3.0-or-later
// mosh-win: Copyright 2026 the mosh-win authors.

//! Local Windows clipboard writes for OSC 52.
//!
//! The OSC 52 sequence is also forwarded to the console, but not every host
//! (ConPTY in VS Code, older conhost) passes it on to the clipboard. Since the
//! client runs on the same machine, it sets the clipboard directly as well.

use base64::Engine;
use base64::alphabet;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use windows_sys::Win32::Foundation::GlobalFree;
use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows_sys::Win32::System::Ole::CF_UNICODETEXT;

const LENIENT: GeneralPurpose =
    GeneralPurpose::new(&alphabet::STANDARD, GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent));

/// Decodes an OSC 52 payload (base64 text) into clipboard text.
/// Returns None for queries ("?"), empty payloads and malformed data.
pub fn decode_osc52(payload: &[char]) -> Option<String> {
    let b64: String = payload.iter().filter(|c| !c.is_whitespace()).collect();
    if b64.is_empty() {
        return None;
    }
    let bytes = LENIENT.decode(b64.as_bytes()).ok()?;
    let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n").replace('\n', "\r\n");
    Some(text)
}

/// Replaces the Windows clipboard contents with `text`.
pub fn set_text(text: &str) -> bool {
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    wide.push(0);
    unsafe {
        // another process may hold the clipboard briefly
        let mut opened = false;
        for _ in 0..10 {
            if OpenClipboard(std::ptr::null_mut()) != 0 {
                opened = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        if !opened {
            return false;
        }
        let mut ok = false;
        if EmptyClipboard() != 0 {
            let size = wide.len() * std::mem::size_of::<u16>();
            let hmem = GlobalAlloc(GMEM_MOVEABLE, size);
            if !hmem.is_null() {
                let p = GlobalLock(hmem) as *mut u16;
                if !p.is_null() {
                    std::ptr::copy_nonoverlapping(wide.as_ptr(), p, wide.len());
                    GlobalUnlock(hmem);
                    ok = !SetClipboardData(CF_UNICODETEXT as u32, hmem).is_null();
                }
                if !ok {
                    GlobalFree(hmem);
                }
            }
        }
        CloseClipboard();
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(s: &str) -> Vec<char> {
        s.chars().collect()
    }

    #[test]
    fn decodes_padded_and_unpadded() {
        assert_eq!(decode_osc52(&chars("aGVsbG8=")).as_deref(), Some("hello"));
        assert_eq!(decode_osc52(&chars("aGVsbG8")).as_deref(), Some("hello"));
    }

    #[test]
    fn decodes_utf8_and_normalizes_newlines() {
        // "あ\nb\r\nc"
        assert_eq!(decode_osc52(&chars("44GCCmINCmM=")).as_deref(), Some("あ\r\nb\r\nc"));
    }

    #[test]
    fn ignores_queries_and_garbage() {
        assert_eq!(decode_osc52(&chars("?")), None);
        assert_eq!(decode_osc52(&chars("")), None);
    }
}
