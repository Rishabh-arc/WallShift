# Architecture

WallShift is a Tauri 2 desktop app: a Rust backend (`src-tauri`) and a Vue 3 + TypeScript + Tailwind frontend (`src`).

## Modules (Rust)

| Module | Responsibility |
|---|---|
| `paths.rs` | App data folders under `%LOCALAPPDATA%\WallShift`: `logs`, `thumbs`, `convert-cache`, `svg-cache`, `wallshift.db`. |
| `settings.rs` | `AppSettings` v2 (enums `RotationMode`, `RandomMode`, `FolderStrategy`, `WallpaperStyle`, `FolderExclusion`), defaults, `validate`, load/save, legacy ShufflePaper import. Stored in the Tauri config dir (`%APPDATA%\com.wallshift.app\settings.json`). |
| `db.rs` | SQLite store (bundled): `meta`, `shuffle_bags`, `library_images`, `library_folders`, `library_meta`, `history`. |
| `scanner.rs` | Recursive `walkdir` scan (depth cap 64, no symlink following), supported extensions, stable FNV-1a `image_id(path)` over the lowercased path, scan issues. |
| `library.rs` | In-memory library: find, exclusions (image IDs and folder rules), included IDs/images, summary, `folder_nodes` for hierarchical rotation, stored conversion. |
| `random.rs` | Pure helpers: `refill_bag`, `sync_bag`, `sync_bag_against`, `pick_global`, `eligible_folders`, `pick_hierarchical`. |
| `selector.rs` | Stateful selection: sequential order, global/hierarchical bags from and to the DB, redo stack (`meta.redo_stack`), history fallback for Previous, `reset_cycle`. |
| `scheduler.rs` | Single owner of rotation: 1-second tick thread, `RotationState`, pure time helpers (`next_change_at`, `remaining_secs`), wake handling, retry up to 3 candidates, commit of state/meta/history, tray tooltip, `state-changed` events. |
| `power.rs` | Battery check (`GetSystemPowerStatus`) and wake-gap detection (tick gap > 60 s). |
| `wallpaper.rs` | `resolve_display_path` (SVG raster, WebP to PNG), `save_style` (registry `WallpaperStyle`/`TileWallpaper`), `set_wallpaper` (SPI without blocking broadcast, then non-blocking notify). |
| `thumbs.rs` | Cached JPEG thumbnails (max edge 480) and previews (max edge 1280), quality 80, keyed by image ID and modification time; content-based decode (ignores wrong extensions), at most 2 parallel decodes, header-only dimension probe. |
| `protocol.rs` | `wshift://` protocol serving `/thumb/{id}`, `/preview/{id}` and `/image/{id}` with 404 on unknown routes. |
| `memory.rs` | Windows working-set trim for `WallShift.exe` and its WebView2 child processes; called every 30 s and when the window closes to the tray. |
| `history.rs` | History entry conversion and DB operations: record (skip consecutive duplicates), list, find, clear, last applied time, recent-used map. |
| `fullscreen.rs` | Upstream fullscreen check (`SHQueryUserNotificationState`). |
| `context.rs` | Upstream Work/Personal profile resolution and schedule. |
| `svg.rs` | Upstream SVG rasterizer with disk cache under the WallShift data folder. |
| `logging.rs` | Rotating log file and panic hook. |
| `tray.rs` | Tray icon and menu: Open, Next, Previous, Change Now, Pause/Resume (label follows state), Settings, Exit. Actions run on worker threads. |
| `commands.rs` | Thin IPC commands and `StatusSnapshot` / `emit_state`. |
| `lib.rs` | Builder: plugins (dialog, opener, autostart), `wshift://` protocol, command list, setup (state restore, tray, scheduler, background startup scan). The main window is created on demand (not on `--autostart`) and destroyed on close to tray; tray Open recreates it. |

## Data flow

1. **Scan**: `scanner::scan(root)` walks the active root folder.
2. **Library**: `Library::from_outcome` builds the index; it is cached with `db.replace_library` and stored in `AppState.library`.
3. **Selection**: the scheduler calls `selector::select_next` (or `select_previous`, or `take_redo` for manual Next).
   - Sequential: first included image in path order after the current one, wrapping around.
   - Random Global: `pick_global` on the `bag:Global` bag.
   - Random Hierarchical: `pick_hierarchical` on `bag:Hierarchical` using `library.folder_nodes`.
   - Bags are pruned and extended against the saved pool (`meta.pool:bag:<mode>`), so drawn IDs stay out until the bag empties.
4. **Apply**: `wallpaper::set_wallpaper(path, style)` resolves SVG/WebP, writes the style, calls `SystemParametersInfoW`, and notifies other windows without blocking.
5. **Commit**: `CurrentWallpaper` is stored in memory, its fields are written to `meta` (`current_*`, `last_applied_at`), and `history::record` adds a row. A `state-changed` event carries the new `StatusSnapshot` to the UI.

## Database schema

```sql
meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
shuffle_bags(key TEXT PRIMARY KEY, ids TEXT NOT NULL);          -- JSON array of IDs
library_images(image_id INTEGER PRIMARY KEY, path TEXT, folder TEXT, size INTEGER, modified INTEGER, format TEXT);
library_folders(folder TEXT PRIMARY KEY);
library_meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);       -- root, scanned_at
history(id INTEGER PRIMARY KEY AUTOINCREMENT, image_id INTEGER, path TEXT, folder TEXT,
        mode TEXT, strategy TEXT, applied_at INTEGER);
CREATE INDEX history_applied_at ON history(applied_at DESC);
```

Meta keys: `current_image_id`, `current_path`, `current_applied_at`, `current_mode`, `current_strategy`, `last_applied_at`, `redo_stack`, `pool:bag:Global`, `pool:bag:Hierarchical`.

## Change detection rules

- Settings changes: `save_settings` validates first. When a root path or profile setting changes, bags, redo stack, and failed images are cleared and the active folder is rescanned. When exclusions change, bags and redo stack are cleared.
- Library rescan: `rescan_library` scans the active pool, replaces the cached library, prunes bags to the included IDs, and emits state.
- Profile switch: when the active pool folder differs from the library root, the scheduler rescans before selecting. Bags are synced against the new pool, so the other profile starts its own cycle.

## Startup and shutdown recovery

- On start: settings load (with legacy import), the database opens, and the cached library is reused when its root matches `settings.folder_path`.
- The current wallpaper is restored from `meta.current_*`.
- The timer starts from `meta.last_applied_at` (falling back to the newest history row). A timestamp in the future (clock moved back) starts a fresh interval.
- A background thread rescans the folder after startup so a large tree does not delay the window.
- Closing the window hides it to the tray (`CloseRequested` prevented). Exit from the tray ends the process; state is already persisted on every commit.

## Threads

- **Main thread**: Tauri event loop, IPC dispatch, tray callbacks (wallpaper work is handed to worker threads).
- **Scheduler thread** (`wallshift-scheduler`-style unnamed thread): 1-second tick, panic tolerant.
- **Startup scan thread** (`wallshift-startup-scan`): one background scan.
- **Tray worker threads** (`wallshift-next`, `wallshift-previous`): wallpaper actions from the menu.
- **Tauri async command threads**: all slow commands are `#[tauri::command(async)]`.

## Removed upstream commands

`resize_window`, `start_drag`, and `hide_window` were removed. The window now uses native Windows decorations and resizing, and the native close button hides to tray through the `CloseRequested` handler.

## Multi-display limitation

Windows applies the selected style to the whole desktop with one image. Per-monitor different images are not supported. SVG rasterization uses the primary screen size.

## Rebranded identifiers

- Product name: `WallShift`; identifier: `com.wallshift.app`; binary: `WallShift.exe`; crate: `wallshift`.
- Data folder: `%LOCALAPPDATA%\WallShift`; log: `wallshift.log`; protocol scheme: `wshift://`.
