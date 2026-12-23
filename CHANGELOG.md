# Changelog

All notable changes to WallShift are documented here. The format follows Keep a Changelog.

## [Unreleased]

### Added

- Set any image as wallpaper directly from the Collection view (card action and detail panel).

### Fixed

- Previews now load for files whose extension does not match their content (for example a JPEG named `.png`) and for PNG files with transparency.
- Dashboard and detail previews use a cached 1280 px preview instead of decoding the full 4K original.
- Much lower idle CPU: removed the endless status animation, the progress bar transition and the shimmer animation; the scheduler no longer redraws the tray every second.
- Much lower memory use: the webview is destroyed when the window is closed to the tray and recreated on open, starts only on demand for autostart, WebView2 runs without a GPU process, thumbnail decoding is limited to two images at a time, and unused working-set pages are released every 30 seconds.
- README simplified and its icon reduced in size.

## [0.1.0] - 2026-12-21

### Added

- Recursive folder scan (any depth, 64-level cap) for JPG, JPEG, PNG, BMP, WebP and SVG, with case-insensitive extensions, stable FNV-1a image IDs, no symlink following, and readable scan issues for missing or unreadable folders.
- Library index with folder tree, image and folder counts, and persistent library cache in SQLite.
- Sequential rotation in path order, Global random, and Hierarchical random (AnyFolder, LeafOnly, TopLevelFirst strategies, optional maximum folder depth).
- Persistent shuffle bags per random mode (continue after restart), cycle reset, and a redo stack plus history fallback for Previous.
- Persistent history in SQLite with list, pagination, reapply, clear, and missing-file detection.
- Collection view with thumbnails, debounced search, folder filter with include-subfolders toggle, Name/Recent sort, show-excluded filter, detail panel, open in viewer, reveal in Explorer, copy path, and image/folder exclusions (recursive optional).
- Dashboard with current wallpaper preview, next-change countdown, rotation state, and quick actions.
- History, Profiles and Settings views in a new dark-by-default UI with a light theme option.
- Display styles Fill, Fit, Stretch, Center, Tile and Span, written to the desktop registry values before each change.
- WebP-to-PNG conversion cache and SVG rasterization at apply time; original files are never modified.
- Interval range 1 to 1440 minutes with presets and a custom value; settings validation.
- Pause while on battery; sleep/wake detection (restart timer, at most one change after wake); backwards clock protection.
- Startup recovery of current wallpaper, remaining interval and shuffle bags.
- Custom `wshift://` protocol for thumbnails and original images with a content security policy.
- New tray menu (Open, Next, Previous, Change Now, Pause/Resume with live label, Settings, Exit).
- New commands: change now, pause, reset cycle, rescan, library summary, list images, folders, exclusions, history, open/reveal/copy, profile override.
- Original WallShift icon and logo; `LICENSE`, `ATTRIBUTION.md`, `THIRD_PARTY_LICENSES.md`, and documentation set.
- Legacy settings import from ShufflePaper.

### Changed

- Rebranded to WallShift: product name, identifier `com.wallshift.app`, executable `WallShift.exe`, data folder `%LOCALAPPDATA%\WallShift`.
- Window is a native 1120x720 resizable window instead of a 480x800 frameless window; the custom drag/resize/hide commands were removed.
- Settings file moved to the Tauri config dir with new default values (`theme` dark, `auto_rotate` on, `random_mode` global, style Fill, interval 15 minutes).
- Frontend state is pushed by `state-changed` events instead of polling `get_status` every 2 seconds.
- State snapshot carries structured rotation state, current wallpaper info, library summary and last error.

### Fixed

- App, tray, and installer icon now match the in-app WallShift logo.
- Corrupt or missing image files never crash the app; failed candidates are skipped and recorded in history/state safely.
- Invalid settings are rejected with a clear error instead of causing a once-per-second rotation loop.
- Unreadable folders no longer abort a scan.
- JSON settings that are unreadable or invalid now write a log warning before falling back to defaults.

### Origin

WallShift 0.1.0 is derived from ShufflePaper 0.4.0 (commit `3bbd1f6f207a9dc8685dc0dda90eb67532a6cf8e`). See [ATTRIBUTION.md](ATTRIBUTION.md) for details.
