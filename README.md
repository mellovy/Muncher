# Muncher

A lightweight native game launcher for Windows — Rust (Tauri 2) backend with a
custom webview UI. Organize, launch, and track your games, with instant replay
clipping.

## Features

- Scan games from a local folder (`.exe`, `.lnk`, `.url`, Steam shortcuts) or import from Steam (with playtime history)
- Three library layouts: Grid, List, and a Steam-style Shelf (portrait covers)
- Custom artwork, favorites, PIN-lockable folders, hide/restore games, drag-to-reorder, multi-select bulk actions
- Playtime tracking with session history and library stats
- Global show/hide shortcut (`Ctrl+Shift+M`)
- Instant replay: rolling buffer, save the last 15–300 s with `Ctrl+Alt+C` (configurable), optional system audio
- Clip gallery with thumbnail previews
- In-app + overlay toasts
- Backup / restore as JSON

## Build

Requires Rust (stable, MSVC toolchain) and `ffmpeg.exe` on PATH for clip saving.

```sh
cargo build --manifest-path src-tauri/Cargo.toml          # dev
cargo build --release --manifest-path src-tauri/Cargo.toml
```

To produce the installer (NSIS), install the Tauri CLI (`cargo install tauri-cli`)
and run `cargo tauri build` from the repo root.

## Data

Library: `%APPDATA%\muncher\library.json` · Clips: default `%APPDATA%\muncher\clips\` (configurable in Settings) · Thumbnail cache: `%APPDATA%\muncher\clip-thumbs\`
