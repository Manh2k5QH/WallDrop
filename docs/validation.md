# Validation notes

The first preview was exercised on a Windows x64 development machine with WebView2 already installed.

## Checked

- Seven offline Rust tests cover Workshop links, allowed provider hosts, unsafe archive paths, confirmation before downloads, independent destination settings, packed Scene projects, output ZIP structure and refusal to overwrite an existing project.
- An opt-in Rust network test downloaded a public Video project (26,657,225 bytes), then checked the project folder and exported ZIP.
- Discovery found a real portable Wallpaper Engine installation without embedding that machine's path in the app.
- Native WebView2 checks exercised EN/VI, storage modes, separate first-use confirmation, invalid links, a real download, completion filters, reduced transparency, error, cancellation, dismissal and a narrow layout.
- The optimized NSIS installer installed and uninstalled successfully. The installed EXE retained settings and history across a restart.
- Final installed-binary screenshots were inspected at 1200×860 and 720×720 CSS pixels on Windows at 125% scaling.

## Still pending

- Automated interaction with native Windows folder/save dialogs.
- A clean Windows machine without WebView2.
- Verification of downloaded wallpapers running inside Wallpaper Engine across a broader set of projects and dependencies.
- Code signing and a Windows version compatibility matrix.

These checks describe the exercised cases; they are not a guarantee of universal provider coverage or runtime compatibility.

## Optional live tests

From `desktop/`:

```powershell
cargo test --locked --manifest-path src-tauri/Cargo.toml live_rust_video -- --ignored --nocapture
$env:WALLDROP_EXPECTED_ENGINE = 'D:\\ExampleLibrary\\projects\\myprojects'
cargo test --locked --manifest-path src-tauri/Cargo.toml detects_local_engine -- --ignored --nocapture
```

The detection test only reads that installation. The live download test creates and cleans a temporary test directory. Network-dependent checks are intentionally excluded from default CI.
