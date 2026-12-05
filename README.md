<p align="center"><img src="docs/assets/mark.svg" width="72" alt="WallDrop"></p>

<h1 align="center">WallDrop</h1>
<p align="center"><strong>From Workshop link to wallpaper library.</strong><br>A lightweight Windows companion for preparing Wallpaper Engine projects.</p>
<p align="center"><a href="https://github.com/Manh2k5QH/WallDrop/releases"><strong>Download for Windows</strong></a> · <a href="README.vi.md">Tiếng Việt</a> · <a href="#build-from-source">Build from source</a> · <a href="https://github.com/Manh2k5QH/WallDrop/issues">Report an issue</a></p>
<p align="center"><img alt="Platform: Windows x64" src="https://img.shields.io/badge/platform-Windows_x64-355565"> <img alt="Built with Rust and Tauri 2" src="https://img.shields.io/badge/built_with-Rust_%2B_Tauri_2-355565"> <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-355565"></a></p>

![WallDrop desktop interface](docs/assets/desktop.png)
<p align="center"><sub>English interface preview with example paths and illustrative queue data.</sub></p>

WallDrop turns a Steam Workshop link into a validated local wallpaper project. Choose your destination before downloading, follow progress in one window, and open the finished folder or export a ZIP. The desktop app pairs a Rust backend with a restrained Liquid Glass interface, without bundling a Node.js runtime.

**Early preview · v0.1.0.** The current source pipeline races public Steam Direct links and GGNetwork, including parallel CDN candidates. Some items are unavailable or outdated. WallDrop does not guarantee access to every Workshop item or verify every wallpaper's runtime dependencies.

## Two ways to save

| Mode | What you receive |
| --- | --- |
| **Install in app** | A project folder saved directly into your chosen Wallpaper Engine project library. Refresh Wallpaper Engine's list afterward. |
| **Download only** | A project folder in a separate destination, plus an option to save a portable ZIP. |

Each mode remembers its own destination. Automatic discovery suggests Steam libraries and common portable installations; you confirm the folder before the first download. Existing project folders are never silently overwritten.

## Made for everyday use

- **Rust + Tauri 2.** A small Windows executable backed by the system WebView2 runtime.
- **English and Vietnamese.** Switch language inside the app; your choice survives a restart.
- **Useful glass.** Clear progress, keyboard focus, reduced motion support and a reduced transparency toggle.
- **Visible destinations.** Browse with native Windows dialogs or confirm a detected project folder.
- **Validated packages.** Scene, Video and Web projects are checked before being published to their destination.
- **Controlled downloads.** Queue, cancel, retry, open folders and export ZIPs from the same window.

## Get started

1. Open [Releases](https://github.com/Manh2k5QH/WallDrop/releases) and download **WallDrop-Setup.exe**. Prefer no installation? Use **WallDrop.exe**.
2. Choose **Install in app** or **Download only**.
3. Confirm the suggested folder, or click **Choose folder**.
4. Paste a wallpaper's Steam Workshop URL or numeric ID and click **Download wallpaper**.
5. Open the completed folder, save its ZIP, or refresh your Wallpaper Engine library.

The first build's installer is approximately **1.83 MiB**, with a **4.74 MiB** executable. These sizes exclude the system WebView2 runtime. Windows x64 is the current release target; a clean-machine compatibility matrix is still pending. The installer can fetch WebView2 if it is missing. Releases are currently unsigned, so Windows may show a publisher warning.

## What is supported?

| Project type | Support |
| --- | --- |
| Scene | Supported, including projects backed by a packed scene.pkg |
| Video | Supported when the referenced video file is present |
| Web | Supported when the entry file is present; external resources may still be needed |
| Collection | Not supported; paste individual wallpaper links |
| Application | Not supported |

ZIP validation checks path traversal, duplicate paths, symlinks, Windows reserved names and size limits (3 GiB download, 10 GiB extracted, 30,000 entries). Main project files must be present. This is a structural check, **not a malware scan** or a guarantee that a wallpaper will render correctly. Web wallpapers can contain JavaScript.

## Privacy and storage

WallDrop sends the requested Workshop link or ID to Steam and GGNetwork to retrieve metadata and public files. Your chosen local folder is not sent to the provider. No Steam credentials are requested or embedded.

Preferences, history and ZIP cache are stored under `%LOCALAPPDATA%/app.walldrop.desktop/state`. Projects are saved to the destination you choose. Files are staged on that destination's filesystem and the validated project is moved into place at the end. Closing the app interrupts active downloads; reopen it and retry interrupted items.

## Build from source

Install [Node.js](https://nodejs.org/) (24 LTS used for development), [Rust with the MSVC toolchain](https://www.rust-lang.org/tools/install), [Microsoft C++ Build Tools and WebView2](https://v2.tauri.app/start/prerequisites/#windows).

```powershell
git clone https://github.com/Manh2k5QH/WallDrop.git
cd WallDrop/desktop
npm ci
npm run dev
```

Build the executable and NSIS installer:

```powershell
npm run build
```

Artifacts appear under `desktop/src-tauri/target/release/`; the installer is in `bundle/nsis/`. This repository publishes the current Rust desktop app. Local experiments, downloaded wallpapers, caches and machine-specific review documents are excluded.

## Verify a change

From `desktop/`:

```powershell
npm run prepare-ui
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo test --locked --manifest-path src-tauri/Cargo.toml
node --check frontend/app.js
```

Network-dependent tests are opt-in. See [validation notes](docs/validation.md) for what has been exercised and the remaining gaps.

## Contributing

Bug reports, reproducible examples and focused pull requests are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) before starting. For security issues, follow [SECURITY.md](SECURITY.md).

Near-term priorities are a clean Windows compatibility matrix, end-to-end native dialog coverage, provider failure handling and signed releases. New providers should use documented public access and must not embed credentials.

## Acknowledgements and license

Built with [Tauri](https://tauri.app/) and the Rust ecosystem. Public download availability is provided by [GGNetwork](https://ggntw.com/). WallDrop is an independent project and is not affiliated with Valve, Steam, Wallpaper Engine or GGNetwork. Wallpaper rights remain with their respective creators; download and use content only where you have permission.

[MIT](LICENSE) © 2026 Manh2k5QH. The license covers WallDrop's code and original assets, not third-party wallpapers, services or dependencies.

## One desktop entry point

At the repository root, `start.bat` and `npm start` both open `dist/WallDrop.exe`. They do not start a web server. `npm run setup` installs desktop build dependencies; `npm run dev` opens Tauri development mode; `npm run build` builds and stages the current EXE and installer in `dist/`. The maintained UI lives only in `desktop/frontend/`; `desktop/ui/` is generated. The old web prototype is archived locally outside the public source.

See [provider investigation and current coverage](docs/providers.md). Additional websites are not presented as working providers until a real project download has been verified.
