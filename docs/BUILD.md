# Build and Run

## Prerequisites

- Windows 10/11 (x64) with the WebView2 runtime (preinstalled on Windows 11).
- Node.js 16 or newer with npm (built with Node 24 / npm 11).
- Rust stable (MSVC toolchain) installed with `rustup`:
  ```bash
  rustup toolchain install stable-x86_64-pc-windows-msvc
  rustup default stable-x86_64-pc-windows-msvc
  ```
- Visual Studio Build Tools 2022 with the "Desktop development with C++" workload (provides the MSVC linker).
- Cargo is not on `PATH` in every shell; if needed run `export PATH="$HOME/.cargo/bin:$PATH"` first.

## Install dependencies

```bash
npm install
```

The first Rust build downloads the crates in `src-tauri/Cargo.lock` (including bundled SQLite).

## Development

```bash
npm run tauri dev
```

This starts Vite on port 1420 and opens the WallShift window with hot reload.

## Type check and frontend build

```bash
npm run check     # vue-tsc --noEmit
npm run build     # vue-tsc --noEmit && vite build
```

## Automated tests

```bash
cd src-tauri
"$HOME/.cargo/bin/cargo" test
"$HOME/.cargo/bin/cargo" clippy --all-targets -- -D warnings
```

## Release build and installer

```bash
npm run tauri build
```

Outputs:

- Binary: `src-tauri/target/release/WallShift.exe`
- NSIS installer: `src-tauri/target/release/bundle/nsis/WallShift_0.1.0_x64-setup.exe`

To build only the NSIS installer:

```bash
npm run tauri build -- --bundles nsis
```

Notes:

- Building the MSI (WiX) bundle needs `candle.exe` from the WiX toolset that Tauri downloads on first use; if it fails on your machine, use the NSIS installer above.
- Tauri downloads NSIS/WiX tools once into `%LOCALAPPDATA%\tauri`; this needs network access during the build only. The built app itself makes no network calls.
