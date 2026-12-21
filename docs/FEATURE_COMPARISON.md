# Feature Comparison

Comparison of ShufflePaper 0.4.0 (upstream baseline) and WallShift 0.1.0.

| Feature | ShufflePaper 0.4.0 | WallShift 0.1.0 |
|---|---|---|
| Wallpaper folder selection | Yes (native dialog, read-only path) | Yes |
| Recursive scanning | No (top level only) | Yes, any depth up to 64 levels, no symlink following |
| Supported formats | jpg/jpeg/png/bmp/svg working; webp listed but usually not displayed | jpg/jpeg/png/bmp/webp/svg; WebP converted to PNG, SVG rasterized; case-insensitive |
| Sequential rotation | Yes (filesystem order) | Yes (sorted path order, wraps) |
| Shuffle rotation | Yes | Yes |
| No immediate repeat | Shuffle bag in memory only | Persistent per-mode bags; no repeat until the pool is exhausted; reset cycle |
| Random modes | One flat shuffle | Global (equal per image) and Hierarchical (folder strategies Any folder / Leaf folders only / Top-level category first, max depth) |
| Manual Next | Yes (replays redo stack) | Yes |
| Manual Previous | Yes (memory only, up to 50) | Yes (redo stack + persistent history fallback) |
| Pause / Resume | Tray only, not in window, not persisted | Dashboard and tray, tray label follows state |
| Interval range | UI presets 1 min–24 h; backend accepts any value | 1–1440 minutes validated; presets plus custom value |
| Auto rotation toggle | No | Yes |
| Start with Windows | Yes | Yes |
| System tray | Yes | Yes, new menu (Open, Next, Previous, Change Now, Pause/Resume, Settings, Exit) |
| Close to tray | Yes | Yes |
| Fullscreen pause | Yes | Yes |
| Battery pause | No | Yes |
| Sleep / wake handling | No (fires once after wake) | Yes (timer restarts from wake, at most one change) |
| Restart schedule recovery | No | Yes (current wallpaper, remaining time, bags) |
| Work / Personal profiles | Yes | Yes (schedule, folders, forced override) |
| Overnight work hours | Yes | Yes |
| Wallpaper display styles | No (Windows default Fill) | Fill, Fit, Stretch, Center, Tile, Span |
| History | No (memory only) | Persistent SQLite history with reapply, open, reveal, copy, clear, missing-file badge |
| Collection browser | No | Thumbnails, search, folder filter (recursive toggle), sort, show excluded, details |
| Exclusions | No | Exclude single images; exclude folders recursively or single level |
| Thumbnails | No | Cached JPEG thumbnails via `wshift://` protocol |
| Dashboard | No | Preview, countdown, state pill, quick actions, empty states |
| Settings validation | No | Yes (interval 1–1440, work hours 0–23, depth 1–64) |
| Settings persistence | JSON, corrupt file silently fell back to defaults | JSON with log warning on invalid file; legacy ShufflePaper import |
| Logging | Rotating log, panic hook | Same, under `%LOCALAPPDATA%\WallShift\logs\wallshift.log` |
| SVG support | Static SVG rasterized to PNG | Same, animated SVG not supported |
| UI update model | `get_status` polled every 2 s | `state-changed` events, no polling |
| Window | 480x800 frameless | 1120x720 native resizable window |
| Offline / privacy | No network, no telemetry | No network, no telemetry |
| Branding | ShufflePaper | WallShift (`com.wallshift.app`, `WallShift.exe`, own icon and UI) |
