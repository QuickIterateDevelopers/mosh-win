# mosh-win

A native Windows client for [mosh](https://mosh.org) (the mobile shell), written in Rust.
No Cygwin, WSL or MSYS: it runs directly in Windows Terminal, PowerShell or cmd.

It is a port of the mosh 1.4 client and talks the same protocol, so it works with the
stock `mosh-server` on Linux/macOS/BSD:

- SSP state synchronization over UDP, AES-128-OCB encryption, roaming / port hopping
- the server-compatible terminal emulator and screen diffing
- adaptive predictive local echo (`--predict`)
- notification bar ("Last contact N seconds ago"), `Ctrl-^ .` to quit

> **Status: experimental.** Tested against mosh-server 1.4.0 on Linux (interactive
> shells, vim, top, Japanese text, resizing). Roaming across network changes and IME
> input have not been field-tested yet. Bug reports are welcome.
>
> This is an unofficial client and is not affiliated with the mosh project.

## Download

[mosh-win-0.1.1-x86_64-windows.zip](docs/mosh-win-0.1.1-x86_64-windows.zip) (Windows 10/11, x64;
a single `mosh-win.exe`, no installer). SHA-256 checksums are in
[docs/SHA256SUMS.txt](docs/SHA256SUMS.txt):

```
42fa7e1b0c4d307f148cb8b0271bcb88399abbbc81560d3ff31565c3ff3ff341  mosh-win-0.1.1-x86_64-windows.zip
2fbfb6eac1f093eeae36088e86c29e20e1aea16b89b813b3b1e2613d4ac16a62  mosh-win.exe
```

Verify with `Get-FileHash .\mosh-win-0.1.1-x86_64-windows.zip`.

## Usage

```
mosh-win [options] [user@]host [--] [command...]
```

The server is started over ssh (Windows OpenSSH by default), exactly like the `mosh` wrapper.
To use a particular ssh config or options:

```
mosh-win --ssh="ssh -F G:\path\to\config" myhost
# or once per shell / in your profile:
$env:MOSH_WIN_SSH = "ssh -F G:\path\to\config"
```

Run `mosh-win --help` for all options. The server needs UDP ports 60000-61000 reachable
(or pick one with `-p`).

## Build

Requires a recent stable Rust (edition 2024). Developed with the GNU toolchain
(`x86_64-pc-windows-gnu`); the MSVC toolchain should work too.

```
cargo build --release
# or install into ~/.cargo/bin:
cargo install --path . --locked
```

`cargo test` runs the unit tests (crypto test vectors, fragmenting, diff round-trips,
prediction). `examples/conpty_harness.rs` drives the real client inside a Windows
pseudo console for end-to-end tests.

## License

mosh-win is a port of [mosh](https://github.com/mobile-shell/mosh), Copyright 2012
Keith Winstein and the mosh authors (Anders Kaseorg, Quentin Smith, Richard Tibbetts,
Keegan McAllister, John Hood and many contributors).

Like mosh, it is free software under the GNU General Public License, version 3 or
(at your option) any later version. See [LICENSE](LICENSE).
mosh-win does not use OpenSSL, so mosh's OpenSSL linking exception is not needed here.
