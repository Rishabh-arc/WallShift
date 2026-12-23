# <img src="src-tauri/icons/128x128.png" alt="WallShift icon" width="64" height="64" /> WallShift

WallShift is a wallpaper rotator for Windows 11. It changes your desktop wallpaper from your own folders on a timer. It works offline and stays in the system tray.

## Features

- Rotates wallpapers from a folder and all its subfolders.
- Supports JPG, PNG, BMP, WebP and SVG. Your files are never changed.
- Sequential or random order (global or by folder).
- Collection view: browse, search, filter, and set any image as wallpaper.
- History, display styles, custom interval (1 minute to 24 hours).
- Pause, pause on fullscreen apps, pause on battery, sleep aware.
- Work and Personal profiles with a schedule.
- Start with Windows, system tray, dark and light themes.
- No network calls, no accounts, no telemetry.

## Download and build

See [docs/BUILD.md](docs/BUILD.md) for build steps and tests. The installer is built at:

```
src-tauri/target/release/bundle/nsis/WallShift_0.1.0_x64-setup.exe
```

## Where data is stored

| Data | Location |
|---|---|
| Settings | `%APPDATA%\com.wallshift.app\settings.json` |
| Database, logs, thumbnails and caches | `%LOCALAPPDATA%\WallShift` |

## Credits

WallShift is based on ShufflePaper 0.4.0. See [ATTRIBUTION.md](ATTRIBUTION.md), [LICENSE](LICENSE) and [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
