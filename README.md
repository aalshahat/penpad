# Penpad

[![Build](https://github.com/aalshahat/penpad/actions/workflows/build.yml/badge.svg)](https://github.com/aalshahat/penpad/actions/workflows/build.yml) [![Latest release](https://img.shields.io/github/v/release/aalshahat/penpad?sort=semver)](https://github.com/aalshahat/penpad/releases/latest) [![License](https://img.shields.io/github/license/aalshahat/penpad)](https://github.com/aalshahat/penpad/blob/main/LICENSE) [![Platform](https://img.shields.io/badge/platform-Windows-0078D6)](https://github.com/aalshahat/penpad/releases/latest)

Use a phone or tablet as a pen for Windows. A stylus on the phone sends position, pressure and tilt
to the PC, where they arrive in the drawing application as real pen input through Windows Ink.

Two things to know before you start:

- **The Windows build does not mirror your screen.** The tablet page is a blank drawing area; you
  look at the PC screen and draw on the tablet. Screen mirroring is in the code but not built for
  Windows yet, see [Screen mirroring](#screen-mirroring).
- **Pressure and tilt need a stylus.** A finger on a phone browser is a touch pointer: it moves the
  cursor and draws, but with a constant width and no tilt. Variable pressure and tilt come from a
  real stylus, such as an S Pen, an Apple Pencil, or a pressure sensitive stylus on the phone
  screen.

## What it does

- Turns the phone or tablet into a drawing surface: the browser sends pointer position, pressure,
  tilt and buttons to the computer.
- On Windows the pen is injected as a real pen pointer through Windows Ink, not as a mouse, so
  Illustrator, Photoshop, Krita, OneNote and anything else that reads Windows Ink get pressure,
  tilt and the eraser.
- Keyboard input from a physical keyboard, and multi-touch and stylus support on Linux, are
  inherited from Weylus.

## Requirements

- Windows 10 version 1809 or newer, or Windows 11. The pen injection API arrived in 1809.
- A modern browser on the tablet: Safari on iPadOS 13+, Chrome or Firefox 80+ on Android.
- Both devices on the same network.

## Running on Windows

1. Download `penpad-windows-x64.zip` from the
   [releases page](https://github.com/aalshahat/penpad/releases) and extract it.
2. Run `penpad.exe`. Windows Firewall asks for network access; allow it on private networks.
3. The window shows the address of the web server (port 1701) and a QR code. Scan the QR code with
   the tablet, or open `http://<your-pc-ip>:1701` in the tablet browser.
4. The page shows a blank drawing area. Keep **Enable Stylus** checked, and raise **Min pressure to
   generate** if very light strokes are lost.
5. Draw on that area with the stylus. The strokes appear on the PC screen, with pressure and tilt.

The binary is not code signed, so SmartScreen may warn. Choose "More info" then "Run anyway", or
build it yourself.

## Pressure and tilt on Windows

Upstream Weylus sends mouse events on Windows, so drawing applications only see a mouse: no
pressure, no tilt, no eraser. Penpad sends pointer events that the browser reports as `pen` through
the Windows pointer injection API
([`InjectSyntheticPointerInput`](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-injectsyntheticpointerinput),
pen pointer type) with `PEN_MASK_PRESSURE`, `PEN_MASK_TILT_X` and `PEN_MASK_TILT_Y` set, so the
application receives a real stylus through Windows Ink.

- Pressure: the browser pressure (0 to 1) is mapped to the 0 to 1024 range of the pen API.
- Tilt: browser `tiltX` and `tiltY` in degrees, clamped to -90 to 90.
- Eraser: a pointer whose button is the eraser sets `PEN_FLAG_ERASER`.
- Touch and mouse pointers keep using the original mouse code path, which is why a finger draws at a
  constant width.
- If the synthetic pen device cannot be created (Windows older than 1809, or the API is missing),
  Penpad logs a warning and falls back to the mouse path.

The code lives in `src/input/windows_pen.rs` and is isolated from the rest of the input handling.
It compiles and links on Windows, but **it has not been tested on a real tablet yet**. If it
misbehaves, the mouse path is still there.

### Illustrator, Photoshop and other drawing apps

Illustrator only uses pen input when **Use Windows Ink** is enabled in its preferences. Photoshop
and Krita read Windows Ink directly. If pressure does nothing, check that preference first.

## Screen mirroring

The Windows build contains the input side only: pen, touch, mouse and keyboard. Sending the screen
to the tablet needs ffmpeg and x264, and the build scripts for those are the Linux and macOS ones;
they are not wired up for Windows here. The video code is still in the tree, behind the `video`
cargo feature:

```bash
cargo build --release --features video   # Linux and macOS
```

## Building on Windows

Prerequisites: Rust stable with the MSVC toolchain, Visual Studio Build Tools with the Windows SDK,
Node.js with TypeScript 5 and git.

```bash
npm install -g typescript@5
tsc                       # compile the web client to www/static/lib.js
cargo build --release     # input only, no ffmpeg needed
```

The binary is `target/release/penpad.exe`. Building with `--features video` (Linux and macOS) pulls
in ffmpeg and x264, which `build.rs` compiles from source into `deps/dist` on the first run.

GitHub Actions does the same on `windows-latest` for every push, uploads a zip artifact, and
publishes a GitHub Release when a `v*` tag is pushed.

## Changes compared to Weylus 0.11.4

- Renamed to Penpad: binary, window title, config file, page titles, docs.
- Windows pen input with pressure, tilt and eraser through `InjectSyntheticPointerInput`.
- The video path is a cargo feature (`video`) and is off by default, so the Windows build does not
  need ffmpeg. Linux and macOS builds pass `--features video` for screen mirroring.
- Windows build workflow: builds the executable, uploads a zip artifact, publishes a release for
  tags.

## Licence and attribution

Penpad is based on [Weylus](https://github.com/H-M-H/Weylus) by H-M-H and stays under the same
licence, **AGPL-3.0-or-later**. The original copyright notice and the licence text are kept in
[LICENSE](LICENSE) and [CONTRIBUTORS](CONTRIBUTORS), see also [NOTICE](NOTICE).

If you redistribute Penpad, or run a modified version as a network service, the AGPL applies to
you as well.
