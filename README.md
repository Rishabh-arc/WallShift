# WallShift

WallShift is a desktop wallpaper manager for Windows 11. It rotates wallpapers from your own folders, never repeats an image until every image has been shown, and keeps a full history of what it applied. It runs offline and in the system tray.

![WallShift](src-tauri/icons/icon.png)

## Features

- **Recursive folder scan**: pick a root folder and WallShift finds images in every subfolder, at any depth.
- **Supported formats**: JPG, JPEG, PNG, BMP, WebP and SVG (case-insensitive). WebP and SVG are converted or rasterized to a cached PNG before they are applied. Your original files are never changed, moved, or deleted.
- **Two rotation orders**: Sequential (path order) and Random.
- **Two random modes**:
  - **Global**: every image has the same chance.
  - **Hierarchical**: a folder is chosen first, then an image inside it, so a folder with 1000 images has the same weight as a folder with 1. Folder strategies: Any folder, Leaf folders only, Top-level category first. Optional maximum folder depth.
  - Both modes use separate shuffle bags that survive restarts. Reset the cycle at any time.
- **Persistent history**: every applied wallpaper is stored with its time and mode. Reapply, open, reveal in Explorer, or copy the path.
- **Collection view**: browse thumbnails, search by name or folder, filter by folder (with or without subfolders), sort by name or recent use, inspect dimensions, size and format, and exclude single images or whole folders (optionally recursive).
- **Display styles**: Fill, Fit, Stretch, Center, Tile, Span.
- **Interval**: 1 minute to 24 hours (1–1440 minutes), with presets and a custom value.
- **Pausing**: manual pause/resume, pause on fullscreen apps, pause while on battery.
- **Sleep and wake aware**: after sleep the timer restarts from wake time and never fires a burst of changes. Clock changes are handled safely.
- **Restart recovery**: the current wallpaper, the remaining time, and the shuffle bags are restored after a restart.
- **Work / Personal profiles**: separate folders with a weekday and hour schedule, plus a forced override.
- **Start with Windows**: optional autostart (launches hidden in the tray).
- **Tray**: Open, Next, Previous, Change Now, Pause/Resume (label follows state), Settings, Exit. Closing the window hides it to the tray.
- **Dashboard**: preview of the current wallpaper, next-change countdown, rotation state, and quick actions.
- **Dark and light themes** (plus follow system).
- **Offline and private**: no network calls, no accounts, no telemetry, no analytics, no ads.

## Where data is stored

| Data | Location |
|---|---|
| Settings | `%APPDATA%\com.wallshift.app\settings.json` |
| Database (history, shuffle bags, library cache, current state) | `%LOCALAPPDATA%\WallShift\wallshift.db` |
| Log file | `%LOCALAPPDATA%\WallShift\logs\wallshift.log` |
| Thumbnails | `%LOCALAPPDATA%\WallShift\thumbs` |
| WebP conversion cache | `%LOCALAPPDATA%\WallShift\convert-cache` |
| SVG cache | `%LOCALAPPDATA%\WallShift\svg-cache` |

On first start WallShift imports settings from a previous ShufflePaper installation (`%APPDATA%\com.shuffle-paper.dev\settings.json`) when no WallShift settings file exists yet.

## Limitations

- Windows applies one image with one style across all monitors. Per-monitor different wallpapers are not supported.
- Animated SVG files are not animated on the desktop. Only the static first frame is shown.
- The interval range is 1 to 1440 minutes.
- History stores paths and IDs only. If a file is moved or deleted, the history marks it as missing.

## Download and build

See [docs/BUILD.md](docs/BUILD.md) for prerequisites, commands, tests, and the installer location. The output installer is `src-tauri/target/release/bundle/nsis/WallShift_0.1.0_x64-setup.exe`.

## Usage

- **Dashboard**: see the current wallpaper and countdown. Use Previous, Next, Change Now, Pause/Resume and Rescan. Choose a folder when none is set.
- **Collection**: search, filter, sort, open, reveal, copy path, and exclude images or folders.
- **History**: review applied wallpapers, reapply one, or clear the list.
- **Profiles**: enable profiles, choose work and personal folders, set work days and hours, and force a profile.
- **Settings**: folder, rotation rules, appearance, Windows autostart, pausing, shuffle cycle reset, and the log file.

## Credits

WallShift 0.1.0 is derived from ShufflePaper 0.4.0. See [ATTRIBUTION.md](ATTRIBUTION.md) for the reuse record and [LICENSE](LICENSE) for the MIT license text with the upstream copyright notice. Third-party components are listed in [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
