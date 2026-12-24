# DeskSnap

**Your Windows desktop, back in place with one click.**

DeskSnap saves which apps are open and where their windows sit, across all your monitors. Load a profile later and it starts whatever is missing and puts every window back where it was. The installer is about 1.3 MB, and nothing ever leaves your PC.

<!-- Add the image as docs/screenshot.png, then replace the line below with:
![DeskSnap showing a saved profile](docs/screenshot.png)
-->
_Screenshot coming soon._

## Features

- **Desktop profiles:** save all visible windows with their position, size and state (normal, maximized, minimized).
- **One-click restore:** missing apps are started, running ones are moved into place. Optionally, all other windows are minimized.
- **Multi-monitor and DPI aware:** handles monitors with different resolutions and scaling.
- **Monitor mini-map:** see the saved layout at a glance and find any window in it.
- **Global shortcuts:** give each profile its own key combination.
- **System tray and autostart:** load profiles from the tray menu and, if you like, start with Windows.
- **Liquid glass UI:** translucent dark panels, with native Mica on Windows 11 when transparency effects are on.

The interface is currently in German.

## Install

1. Download `DeskSnap_x.y.z_x64-setup.exe` from the [latest release](../../releases/latest).
2. Run it. DeskSnap installs for your user only, so no admin rights are needed.

The installer is not code-signed, so Windows SmartScreen may warn you. Choose **More info**, then **Run anyway**, if you trust the download.

Built for 64-bit Windows 11 and tested there. DeskSnap uses the Microsoft Edge WebView2 Runtime, which Windows 11 includes. If it is missing, the installer downloads it from Microsoft.

## 100% local, zero bloat

- No cloud, no account, no telemetry, no update checks.
- No database. Profiles are plain JSON in `%APPDATA%\DeskSnap\profiles.json`, next to a small log file, `desksnap.log`.
- No bundled browser. The UI runs in the WebView2 runtime that Windows already has.
- Few dependencies: Tauri with three official plugins, Serde, Microsoft's `windows` crate, React and Lucide icons.

Profiles contain window titles and program paths, so check the file before you share it. Uninstalling DeskSnap keeps this folder. Delete it yourself to remove everything.

## Known limits

- Windows of apps running as administrator can't be moved.
- If an app is running with fewer windows than the profile contains, DeskSnap tells you but doesn't open new ones.
- Browser tabs and open documents are not restored, only the windows.

## Build from source

You need [Node.js](https://nodejs.org) 22.12 or newer, [Rust](https://rustup.rs) and the [Tauri prerequisites for Windows](https://v2.tauri.app/start/prerequisites/#windows).

```powershell
npm ci
npm run tauri dev    # run in development mode
npm run release      # build the app and the installer
```

The installer ends up in `src-tauri\target\publish\release\bundle\nsis`. `npm run release` runs `tauri build` and also strips local paths, such as your user name, from the executable.

Run the tests with:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml
```

## Built with

[Tauri 2](https://v2.tauri.app), Rust, React, TypeScript and Tailwind CSS.

## License

[MIT](LICENSE) © 2026 zay
