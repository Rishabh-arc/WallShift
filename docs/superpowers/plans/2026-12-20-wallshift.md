# WallShift Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Turn the open-source ShufflePaper 0.4.0 codebase into WallShift, an independent, offline Windows wallpaper manager with recursive folder scanning, two no-repeat random modes, a persistent history, a collection browser, and a new dark UI.

**Architecture:** Keep the Tauri 2 + Rust + Vue 3 + TypeScript + Tailwind stack. Split the Rust backend into focused modules: recursive scanner and in-memory library index, pure randomization functions, a SQLite store (history, shuffle bags, library cache, current state), a scheduler thread that owns all rotation decisions, and thin Tauri commands. The Vue frontend is a five-view shell that reads state from one typed API module and updates on a `state-changed` event from Rust. Thumbnails are served by a custom `wshift://` URI protocol. Upstream module boundaries are kept where they still fit.

**Tech Stack:** Rust 1.80+ (edition 2021), Tauri 2, `windows` 0.58, `walkdir`, `rusqlite` (bundled SQLite), `image`, `winreg`, `arboard`, `tauri-plugin-opener`, `resvg`, `rand`, `chrono`, `serde`; Vue 3.4, TypeScript 5, Vite 5, Tailwind CSS 3.4, `lucide-vue-next`.

**Spec:** User brief in the project chat (2026-12-20) plus the upstream audit in Appendix A of this file. Upstream reference: `https://github.com/jcsm/ShufflePaper` at commit `3bbd1f6f207a9dc8685dc0dda90eb67532a6cf8e` (v0.4.0).

## Global Constraints

- Stack is fixed: Rust backend, Tauri 2, Vue 3, TypeScript, Tailwind CSS, npm. Do not switch to React or Electron.
- The app is fully offline: no network calls, accounts, telemetry, analytics, or ads. No new HTTP client dependency.
- No administrator rights for normal operation. No external scripts to set wallpapers. Use the Windows API.
- Never modify, move, rename, or delete user wallpapers. Write app files only under `%LOCALAPPDATA%\WallShift\` and the Tauri app config dir.
- Supported scan formats: `jpg`, `jpeg`, `png`, `bmp`, `webp`, and `svg` (upstream feature, kept). Extension match is case-insensitive. All other files are ignored.
- Interval range: 1 minute to 24 hours (1..=1440 minutes). Presets: 1, 5, 10, 15, 30, 45, 60, 120, 180, 360, 720, 1440, plus custom.
- Branding: "WallShift" in window title, tray tooltip, menus, installer, executable, package name, identifier `com.wallshift.app`. No ShufflePaper names, icons, or screenshots in the UI or README. Keep attribution in `ATTRIBUTION.md`, `LICENSE`, `THIRD_PARTY_LICENSES.md`, and the internal reuse record.
- Keep upstream features: autostart, tray, close-to-tray, fullscreen pause, Work/Personal profiles with schedule and override, SVG support, logging, Previous/Next with undo/redo stack.
- Errors go to the log file and to `StatusSnapshot.last_error`; never discard an error silently. One bad image must never crash the app.
- Frontend and backend exchange `snake_case` field names (serde default). Keep this convention.
- CSS class names and UI text are original WallShift copy.
- Run Rust commands as `cd src-tauri && "$HOME/.cargo/bin/cargo" test` because `cargo` is not on `PATH` in this shell.

### Environment prerequisites (user action before Task 1 verification)

Current machine state: Node v24.22.3 and npm 11.19.1 are installed. WebView2 runtime 159 is installed. `rustup` exists at `~/.cargo/bin` but **no Rust toolchain is installed**, and **no Visual Studio C++ Build Tools were found** by `vswhere`. Before the first Rust build the user must install:

1. MSVC Rust toolchain: `"$HOME/.cargo/bin/rustup.exe" toolchain install stable-x86_64-pc-windows-msvc` then `"$HOME/.cargo/bin/rustup.exe" default stable-msvc` (running `rustup` once may also need the MSVC linker).
2. Visual Studio Build Tools 2022 with the "Desktop development with C++" workload (provides the MSVC linker).

## Review Focus

These inputs are implied by the spec but no feature bullet names them. Each one has a test in the owning task.

1. **Collection with one eligible image:** the shuffle bag empties on every refill because "exclude current" removes the only item. Expected: that image is still returned. Test in Task 5 (`pick_global_single_image_returns_it_again`, `pick_hierarchical_single_image_returns_it_again`).
2. **Root folder deleted or external drive unplugged while running:** expected: no crash, no once-per-second log spam, rotation state shows the problem, existing desktop wallpaper stays. Tests in Task 4 (`scan_missing_root_reports_issue`) and Task 7 (`rotation_state_reports_no_images`).
3. **Sleep, hibernation, or a backwards clock jump:** expected: at most one wallpaper change after wake, timer restarts from wake time, never a burst of missed changes. Tests in Task 7 (`wake_gap_is_detected`, `remaining_secs_resets_on_clock_backwards`).
4. **Unicode and very long paths** (for example `Anime/進撃の巨人/壁紙 ①.jpg`, paths over 260 characters): expected: scan, stable image IDs, thumbnails, history, and apply all work. Test in Task 4 (`scan_handles_unicode_and_long_paths`).
5. **File with an allowed extension but corrupt content:** expected: thumbnail fails to a placeholder, apply path returns an error for SVG/WebP and the scheduler tries the next candidate. Tests in Task 8 (`resolve_display_path_rejects_corrupt_webp`) and Task 9 (`thumb_returns_error_for_corrupt_image`).

## File Structure

```
WallShift/
├── ATTRIBUTION.md                 # Upstream origin, commit, reused files, modifications
├── CHANGELOG.md
├── LICENSE                        # MIT with upstream copyright notice
├── THIRD_PARTY_LICENSES.md
├── README.md
├── docs/
│   ├── ARCHITECTURE.md
│   ├── BUILD.md
│   ├── FEATURE_COMPARISON.md
│   ├── TESTING.md
│   └── superpowers/plans/2026-12-20-wallshift.md
├── package.json                   # name wallshift, version 0.1.0
├── src-tauri/
│   ├── Cargo.toml                 # package wallshift
│   ├── tauri.conf.json            # WallShift, com.wallshift.app, CSP, 1120x720 window
│   └── src/
│       ├── main.rs                # calls wallshift::run()
│       ├── lib.rs                 # builder, plugins, commands, protocol, setup
│       ├── paths.rs               # app data directories
│       ├── logging.rs             # rotating log file (from upstream)
│       ├── settings.rs            # AppSettings v2, load/save/validate, legacy import
│       ├── state.rs               # AppState, lock(), rotation flags
│       ├── scanner.rs             # recursive walkdir scan, stable IDs
│       ├── library.rs             # Library index, folders, exclusions, queries
│       ├── random.rs              # pure bag + folder selection functions
│       ├── selector.rs            # stateful next-image selection (mode dispatch)
│       ├── db.rs                  # SQLite open/schema/meta/bags/library cache
│       ├── history.rs             # history table operations
│       ├── power.rs               # battery + wake-gap helpers
│       ├── scheduler.rs           # tick loop, advance, previous, commit, events
│       ├── wallpaper.rs           # SPI wallpaper + style registry + display path
│       ├── thumbs.rs              # thumbnail cache, dimension probe
│       ├── protocol.rs            # wshift:// thumb and image serving
│       ├── fullscreen.rs          # (from upstream)
│       ├── context.rs             # profiles (from upstream)
│       ├── svg.rs                 # SVG rasterizer (from upstream, new cache dir)
│       ├── tray.rs                # tray menu (rebranded, new items)
│       └── commands.rs            # Tauri IPC commands
└── src/
    ├── main.ts
    ├── App.vue                    # shell: sidebar + active view + status strip
    ├── styles.css
    ├── assets/logo.svg            # original WallShift mark
    ├── lib/
    │   ├── types.ts               # interfaces mirroring Rust structs
    │   ├── api.ts                 # typed invoke wrappers
    │   ├── store.ts               # reactive settings/status/library + event listener
    │   └── format.ts              # countdown, bytes, dates, thumb URLs
    ├── components/
    │   ├── Sidebar.vue
    │   ├── ConfirmDialog.vue
    │   └── Thumb.vue              # lazy <img> with placeholder on error
    └── views/
        ├── DashboardView.vue
        ├── CollectionView.vue
        ├── HistoryView.vue
        ├── ProfilesView.vue
        └── SettingsView.vue
```

Removed from upstream: `src/App.vue` monolith (replaced by shell + views), commands `resize_window`, `start_drag`, `hide_window` (the window now uses native Windows decorations and the native close button hides to tray through `CloseRequested`).

---

## Task 1: Import upstream baseline and rebrand the skeleton

**Files:**
- Create (by copying from `upstream-shufflepaper/`, excluding `.git`, `screenshot*.png`, `website/`, `initproposal.md`): everything else at repo root
- Create: `ATTRIBUTION.md`, `LICENSE`, `.gitignore` (from upstream, add `upstream-shufflepaper/`)
- Modify: `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `index.html`, `src-tauri/src/main.rs`, `src-tauri/src/lib.rs`, `src-tauri/src/tray.rs`, `src-tauri/src/logging.rs`, `src-tauri/src/svg.rs`
- Delete after copy: `upstream-shufflepaper/`

**Interfaces:**
- Consumes: upstream files at commit `3bbd1f6`.
- Produces: crate `wallshift` with `wallshift::run()`; `productName` = "WallShift"; identifier `com.wallshift.app`; executable `WallShift.exe`; log at `%LOCALAPPDATA%\WallShift\logs\wallshift.log`; SVG cache at `%LOCALAPPDATA%\WallShift\svg-cache`.

- [ ] **Step 1: Copy the upstream tree and initialize git**

```bash
cp -r upstream-shufflepaper/. .
rm -rf .git upstream-shufflepaper screenshot.png screenshot_context_rules.png website initproposal.md .github
git init -b main
git add -A && git commit -m "Import upstream ShufflePaper 0.4.0 baseline (commit 3bbd1f6)"
git switch -c wallshift
```

- [ ] **Step 2: Write `ATTRIBUTION.md` and `LICENSE`**

`ATTRIBUTION.md` must state: WallShift began from ShufflePaper v0.4.0 (`https://github.com/jcsm/ShufflePaper`, commit `3bbd1f6f207a9dc8685dc0dda90eb67532a6cf8e`, MIT per its README; the upstream tree had no `LICENSE` file). It lists the reused upstream files (`logging.rs`, `svg.rs`, `fullscreen.rs`, `context.rs`, `wallpaper.rs` base, parts of `scheduler.rs`, `settings.rs`, `tray.rs`, `commands.rs`, `scanner.rs`, `App.vue` behaviors) and records that WallShift modified them. `LICENSE` contains the MIT text with `Copyright (c) 2026 jcsm (ShufflePaper)` and `Copyright (c) 2026 WallShift contributors`.

- [ ] **Step 3: Rebrand identifiers so the project builds**

- `package.json`: `"name": "wallshift"`, `"version": "0.1.0"`.
- `src-tauri/Cargo.toml`: `name = "wallshift"`, `version = "0.1.0"`, `description = "WallShift wallpaper manager"`, `authors = ["WallShift contributors"]`.
- `src-tauri/tauri.conf.json`: `"productName": "WallShift"`, `"version": "0.1.0"`, `"identifier": "com.wallshift.app"`, `"mainBinaryName": "WallShift"`, window `"title": "WallShift"`. Keep 480x800 frameless window for now; Task 11 changes it.
- `index.html`: `<title>WallShift</title>`.
- `src-tauri/src/lib.rs`: log line starts with `WallShift`; crate call stays `wallshift::run()`.
- `src-tauri/src/tray.rs`: tooltip `"WallShift"`, thread names `wallshift-{name}`.
- `src-tauri/src/logging.rs`: dir `WallShift`, file `wallshift.log`; test asserts `ends_with("wallshift.log")`.
- `src-tauri/src/svg.rs`: cache dir `WallShift/svg-cache`; test temp dir prefix `wallshift-svg-test-`.
- `src/App.vue`: header text `WallShift` (this file is replaced fully in Tasks 11–13).

- [ ] **Step 4: Verify baseline build and tests**

Run: `npm install && npm run build` — expected: exit 0.
Run: `cd src-tauri && "$HOME/.cargo/bin/cargo" test` — expected: 9 tests pass (2 context, 2 logging, 5 svg).
Run: `npm run tauri build` — expected: `src-tauri/target/release/bundle/nsis/WallShift_0.1.0_x64-setup.exe` exists.
Manual baseline check: run the app, select a test folder, apply one wallpaper, check tray items and close-to-tray. Record any baseline bug found in `docs/TESTING.md` (create with a "Baseline observations" section).

- [ ] **Step 5: Commit**

```bash
git add -A && git commit -m "Rebrand baseline to WallShift and add attribution files"
```

---

## Task 2: App data paths and settings model v2

**Files:**
- Create: `src-tauri/src/paths.rs`
- Modify: `src-tauri/src/settings.rs`, `src-tauri/src/lib.rs` (`mod paths;`), `src-tauri/src/state.rs`, `src-tauri/src/commands.rs`, `src-tauri/src/scanner.rs` (compile fix only), `src-tauri/src/scheduler.rs` (compile fix only), `src/App.vue` (temporary defaults so the old UI compiles)

**Interfaces:**
- Consumes: nothing new.
- Produces (in `settings.rs`):
  ```rust
  pub enum RotationMode { Random, Sequential }                 // serde: "Random" | "Sequential"
  pub enum RandomMode { Global, Hierarchical }                 // serde: "Global" | "Hierarchical"
  pub enum FolderStrategy { AnyFolder, LeafOnly, TopLevelFirst } // serde: "AnyFolder" | "LeafOnly" | "TopLevelFirst"
  pub enum WallpaperStyle { Fill, Fit, Stretch, Center, Tile, Span }
  pub struct FolderExclusion { pub folder: String, pub recursive: bool } // folder relative to root, forward slashes
  pub struct AppSettings {
      pub folder_path: String,
      pub interval_minutes: u32,
      pub auto_rotate: bool,
      pub mode: RotationMode,
      pub random_mode: RandomMode,
      pub folder_strategy: FolderStrategy,
      pub max_folder_depth: Option<u32>,
      pub wallpaper_style: WallpaperStyle,
      pub autostart: bool,
      pub theme: String,
      pub pause_on_fullscreen: bool,
      pub pause_on_battery: bool,
      pub context_rules_enabled: bool,
      pub work_folder: Option<PathBuf>,
      pub personal_folder: Option<PathBuf>,
      pub work_days: [bool; 7],
      pub work_start_hour: u8,
      pub work_end_hour: u8,
      pub force_mode: Option<Profile>,
      pub excluded_images: Vec<u64>,
      pub excluded_folders: Vec<FolderExclusion>,
  }
  impl AppSettings {
      pub fn validate(&self) -> Result<(), String>; // interval 1..=1440; hours 0..=23
  }
  pub fn parse_settings(content: &str) -> Option<AppSettings>;
  pub fn load_settings(app: &AppHandle) -> AppSettings;
  pub fn save_settings(app: &AppHandle, settings: &AppSettings) -> Result<(), String>;
  ```
- Produces (in `paths.rs`):
  ```rust
  pub fn data_dir() -> PathBuf;       // %LOCALAPPDATA%\WallShift
  pub fn logs_dir() -> PathBuf;       // data_dir()/logs
  pub fn thumbs_dir() -> PathBuf;     // data_dir()/thumbs
  pub fn convert_cache_dir() -> PathBuf; // data_dir()/convert-cache
  pub fn svg_cache_dir() -> PathBuf;  // data_dir()/svg-cache
  pub fn db_path() -> PathBuf;        // data_dir()/wallshift.db
  ```

- [ ] **Step 1: Write failing tests in `settings.rs`**

```rust
#[test] fn defaults_are_dark_global_and_auto() { /* theme=="dark", random_mode==Global, auto_rotate, style==Fill, pause_on_battery==false, interval 15 */ }
#[test] fn parses_upstream_v040_settings_json() { /* JSON with folder_path, interval_minutes, mode:"Random", autostart, theme:"system", pause_on_fullscreen, context_rules_enabled, work_folder, personal_folder, work_days, work_start_hour, work_end_hour, force_mode → new fields get defaults, mode==Random, theme=="system" */ }
#[test] fn validate_rejects_interval_out_of_range() { /* 0 and 1441 → Err; 1 and 1440 → Ok */ }
#[test] fn legacy_shufflepaper_settings_are_imported_when_new_file_missing() { /* migrate_from_legacy(Some(old_json)) -> Some(settings with old folder_path); migrate_from_legacy(None) -> None */ }
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cd src-tauri && "$HOME/.cargo/bin/cargo" test settings` — expected: compile error (types missing).

- [ ] **Step 3: Implement**

- Add `#[serde(default)]` per field with default functions; `PathBuf` serializes as string like upstream. `impl Default for AppSettings` gives the defaults in the test. Add `pub fn migrate_from_legacy(legacy: Option<String>) -> Option<AppSettings>` using `parse_settings`. `load_settings` tries the new config file first, then `%APPDATA%\com.shuffle-paper.dev\settings.json` via `migrate_from_legacy`, and saves the result to the new path. If the file is unreadable or invalid JSON, log a warning and return defaults (never panic).
- `paths.rs` uses `LOCALAPPDATA` with `std::env::temp_dir()` fallback. Update `logging.rs` and `svg.rs` to call `paths::logs_dir()` and `paths::svg_cache_dir()` instead of building their own paths.
- `save_settings` validates first and returns `Err`. Keep `commands::save_settings` signature; it must call `.validate()?`.
- Fix compile errors in `scanner.rs`/`scheduler.rs`/`commands.rs` by comparing `settings.mode == RotationMode::Random` and `settings.mode == RotationMode::Sequential` (or `matches!`). Existing `context.rs` tests must still pass.

- [ ] **Step 4: Run tests**

Run: `cd src-tauri && "$HOME/.cargo/bin/cargo" test` — expected: all pass, including the 4 new tests.

- [ ] **Step 5: Commit**

```bash
git add -A && git commit -m "Add WallShift paths module and settings model v2 with legacy import"
```

---

## Task 3: SQLite store

**Files:**
- Create: `src-tauri/src/db.rs`
- Modify: `src-tauri/Cargo.toml` (add `rusqlite = { version = "0.32", features = ["bundled"] }`), `src-tauri/src/lib.rs` (`mod db;`)

**Interfaces:**
- Consumes: `paths::db_path()`, `settings::{RandomMode}`, `scanner::ImageEntry` / `library` types are added in Task 4 — to avoid a forward dependency, `db.rs` stores library rows as its own plain struct:
  ```rust
  pub struct StoredImage { pub image_id: u64, pub path: String, pub folder: String, pub size: u64, pub modified: u64, pub format: String }
  pub struct StoredLibrary { pub root: String, pub scanned_at: i64, pub images: Vec<StoredImage>, pub folders: Vec<String> }
  ```
- Produces:
  ```rust
  pub struct Db { /* Mutex<Connection> */ }
  impl Db {
      pub fn open(path: &Path) -> Result<Db, String>;          // creates schema, PRAGMA user_version = 1
      pub fn get_meta(&self, key: &str) -> Option<String>;
      pub fn set_meta(&self, key: &str, value: &str) -> Result<(), String>;
      pub fn load_bag(&self, key: &str) -> Vec<u64>;           // keys: "bag:Global", "bag:Hierarchical"
      pub fn save_bag(&self, key: &str, ids: &[u64]) -> Result<(), String>; // JSON array text
      pub fn clear_bags(&self) -> Result<(), String>;          // both bag rows
      pub fn replace_library(&self, lib: &StoredLibrary) -> Result<(), String>;
      pub fn load_library(&self) -> Option<StoredLibrary>;     // None when no rows
  }
  ```

- [ ] **Step 1: Write failing tests in `db.rs`**

```rust
#[test] fn meta_values_survive_reopen() { /* temp dir; open, set_meta("current_image_id","42"), drop, reopen → Some("42") */ }
#[test] fn bags_round_trip_and_clear() { /* save_bag("bag:Global", &[3,1,2]) → load_bag == [3,1,2]; save other bag; clear_bags → both empty; global unaffected by loading hierarchical */ }
#[test] fn replace_library_overwrites_previous_rows() { /* first 2 images, then 1 image → load_library has 1 image and new folders */ }
```
Use a `temp_db(name)` test helper under `#[cfg(test)]` writing to `std::env::temp_dir().join(format!("wallshift-test-{}-{name}.db", std::process::id()))` and delete the file at test start.

- [ ] **Step 2: Run tests to verify they fail**

Run: `cd src-tauri && "$HOME/.cargo/bin/cargo" test db::` — expected: compile error.

- [ ] **Step 3: Implement schema and methods**

```sql
CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS shuffle_bags(key TEXT PRIMARY KEY, ids TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS library_images(image_id INTEGER PRIMARY KEY, path TEXT NOT NULL, folder TEXT NOT NULL, size INTEGER NOT NULL, modified INTEGER NOT NULL, format TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS library_folders(folder TEXT PRIMARY KEY);
CREATE TABLE IF NOT EXISTS library_meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
```
`replace_library` runs in one transaction: delete all rows from the three library tables, then insert. Use the `lock` helper pattern from `state.rs` (recover poisoned mutexes).

- [ ] **Step 4: Run tests**

Run: `cd src-tauri && "$HOME/.cargo/bin/cargo" test db::` — expected: 3 pass.

- [ ] **Step 5: Commit**

```bash
git add -A && git commit -m "Add SQLite store for meta, shuffle bags, and library cache"
```

---

## Task 4: Recursive scanner, library index, and exclusions

**Files:**
- Modify: `src-tauri/src/scanner.rs` (rewrite; keep `scan_directories` only if needed, then delete it), `src-tauri/src/scheduler.rs` + `src-tauri/src/commands.rs` (temporary compile fixes), `src-tauri/Cargo.toml` (add `walkdir = "2"`)
- Create: `src-tauri/src/library.rs`
- Modify: `src-tauri/src/lib.rs` (`mod library;`)

**Interfaces:**
- Consumes: `settings::{FolderExclusion, WallpaperStyle}` from Task 2, `db::{StoredImage, StoredLibrary}` from Task 3.
- Produces (`scanner.rs`):
  ```rust
  pub const SUPPORTED_EXTENSIONS: [&str; 6] = ["jpg", "jpeg", "png", "bmp", "webp", "svg"];
  pub struct ImageEntry { pub id: u64, pub path: String, pub folder: String /* relative, forward slashes, "" for root */, pub file_name: String, pub size: u64, pub modified: u64, pub format: String }
  pub struct ScanIssue { pub path: String, pub kind: ScanIssueKind, pub message: String }
  pub enum ScanIssueKind { MissingRoot, NotADirectory, Unreadable, TooDeep }
  pub struct ScanOutcome { pub root: String, pub images: Vec<ImageEntry>, pub folders: Vec<String>, pub issues: Vec<ScanIssue>, pub scanned_at: i64 }
  pub fn image_id(path: &Path) -> u64;                 // FNV-1a 64 over lowercased path string (Windows is case-insensitive)
  pub fn scan(root: &Path) -> ScanOutcome;             // never panics; sorted by path
  ```
  `folders` = every directory from `root` down to each image's parent folder (relative paths, forward slashes), including the root's direct subfolders that contain images below. `scan` uses `WalkDir::new(root).follow_links(false)` and `filter_entry` to skip reparse-point directories (`file_type().is_symlink()`); an entry error is pushed as `ScanIssue { kind: Unreadable, .. }` and the walk continues. Missing root → one `MissingRoot` issue, empty images. Depth cap: 64 (`TooDeep`).
- Produces (`library.rs`):
  ```rust
  pub struct Library { pub root: PathBuf, pub scanned_at: i64, pub images: Vec<ImageEntry>, pub folders: Vec<String> /* sorted */, pub issues: Vec<ScanIssue> }
  #[derive(Default, Clone, Serialize)]
  pub struct LibrarySummary { pub root: String, pub image_count: usize, pub folder_count: usize, pub excluded_image_count: usize, pub issues: Vec<String>, pub scanned_at: i64, pub missing_root: bool, pub is_empty: bool }
  pub struct FolderNode { pub rel_path: String, pub depth: u32, pub top_level: String, pub direct_images: Vec<u64>, pub has_image_descendant: bool, pub is_leaf: bool }
  impl Library {
      pub fn empty(root: &str) -> Library;
      pub fn from_outcome(outcome: ScanOutcome) -> Library;
      pub fn from_stored(stored: StoredLibrary) -> Library;
      pub fn to_stored(&self) -> StoredLibrary;
      pub fn find(&self, id: u64) -> Option<&ImageEntry>;
      pub fn is_excluded(&self, image: &ImageEntry, settings: &AppSettings) -> bool;
      pub fn included_ids(&self, settings: &AppSettings) -> Vec<u64>;   // sorted; excludes settings.excluded_images and folder rules
      pub fn included_images(&self, settings: &AppSettings) -> Vec<&ImageEntry>;
      pub fn summary(&self, settings: &AppSettings) -> LibrarySummary;
      pub fn folder_nodes(&self, settings: &AppSettings) -> Vec<FolderNode>; // only nodes on paths to included images; direct_images are included ids; leaf = no child with images
  }
  ```
  Folder rule: `excluded_folders` entry with `folder == image.folder` excludes it. With `recursive == true`, it also excludes when `image.folder` starts with `entry.folder + "/"`. Root cannot be excluded (UI hides that action).

- [ ] **Step 1: Write failing tests in `scanner.rs` and `library.rs`**

In `scanner.rs`, with a `temp_tree(name)` helper building the tree under `std::env::temp_dir().join(format!("wallshift-scan-{}-{name}", std::process::id()))`:

```rust
#[test] fn scan_finds_images_at_every_depth() { /* Anime/Naruto/a.jpg, Anime/One Piece/Posters/b.PNG, Cars/BMW/c.webp, root.jpg, notes.txt → 4 images, folders contains "Anime", "Anime/Naruto", "Anime/One Piece", "Anime/One Piece/Posters", "Cars", "Cars/BMW"; txt ignored */ }
#[test] fn scan_ignores_unsupported_and_empty_folders() { /* empty dir + .gif + .exe → 0 images, folders empty */ }
#[test] fn scan_missing_root_reports_issue() { /* nonexistent path → issues[0].kind == MissingRoot, images empty */ }
#[test] fn scan_does_not_follow_directory_symlinks() { /* std::os::windows::fs::symlink_dir outside → link dir; if symlink creation fails (privilege), return early; else linked image must not appear */ }
#[test] fn scan_handles_unicode_and_long_paths() { /* "Anime/進撃の巨人/壁紙 ①.jpg" and a 20-level nested dir with a long name → image found, id stable across two scans, path ends with the name */ }
#[test] fn scan_reports_unreadable_subfolder_and_keeps_going() { /* windows only: dir denied with `icacls <dir> /deny *S-1-1-0:(OI)(CI)(RX)`; if icacls fails, return early; sibling image still found and issues contains Unreadable; restore ACL afterwards */ }
#[test] fn scan_of_file_path_reports_not_a_directory() { /* root is a file → NotADirectory */ }
```

In `library.rs`:

```rust
#[test] fn summary_counts_images_and_folders() { /* fixture with the spec example tree (Anime/Naruto 2, Anime/One Piece 1, Gaming/Valorant 1, Cars/BMW 1, root 1): image_count 6, folder_count 7 */ }
#[test] fn excludes_single_image_by_id() { /* excluded_images=[id] → included_ids lacks it, summary.excluded_image_count == 1 */ }
#[test] fn non_recursive_folder_exclusion_keeps_subfolders() { /* exclude "Anime/One Piece" recursive=false → direct image excluded, "Anime/One Piece/Posters/x.jpg" kept */ }
#[test] fn recursive_folder_exclusion_removes_subfolders() { /* exclude "Anime" recursive=true → all Anime images excluded, Gaming/Cars kept */ }
#[test] fn single_level_folder_exclusion_does_not_exclude_children() { /* exclude "Anime" recursive=false → Anime direct images excluded only */ }
#[test] fn folder_nodes_marks_leaves_and_depth_and_top_level() { /* "Anime/Naruto" depth 2 top_level "Anime" is_leaf true; "Anime" has_image_descendant true is_leaf false */ }
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cd src-tauri && "$HOME/.cargo/bin/cargo" test scanner library` — expected: compile error.

- [ ] **Step 3: Implement `scanner.rs` and `library.rs`**

Notes for the implementer: build `folder` with `path.strip_prefix(root)` parent components joined by `/`. `image_id` lowercases the full path string before hashing (FNV-1a 64) so IDs match across case differences. `summary` lists issues as readable strings such as `"1 folder could not be read: D:\\Wallpapers\\Private"`; pass issue messages through `ScanIssue.message`. Do not panic on non-UTF-8 paths: use `to_string_lossy`.

- [ ] **Step 4: Run tests**

Run: `cd src-tauri && "$HOME/.cargo/bin/cargo" test` — expected: all pass (new scanner and library tests plus older ones).

- [ ] **Step 5: Commit**

```bash
git add -A && git commit -m "Add recursive scanner, library index, and folder/image exclusions"
```

---

## Task 5: Randomization engine and stateful selector

**Files:**
- Create: `src-tauri/src/random.rs`, `src-tauri/src/selector.rs`
- Modify: `src-tauri/src/state.rs`, `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/scheduler.rs` (use selector in `advance_wallpaper`; keep sequential/global/hierarchical working end to end)

**Interfaces:**
- Consumes: `library::{Library, FolderNode}`, `db::Db`, `settings::{RandomMode, FolderStrategy, RotationMode}`.
- Produces (`random.rs`, all pure, `rng: &mut impl Rng` is `rand::Rng`):
  ```rust
  pub fn refill_bag(pool: &[u64], current: Option<u64>, rng: &mut impl Rng) -> Vec<u64>;
  pub fn sync_bag(bag: &mut Vec<u64>, pool: &[u64], rng: &mut impl Rng); // drop ids not in pool; append new pool ids not in bag; shuffle
  pub fn pick_global(bag: &mut Vec<u64>, pool: &[u64], current: Option<u64>, rng: &mut impl Rng) -> Option<u64>;
  pub fn eligible_folders(nodes: &[FolderNode], strategy: FolderStrategy, max_depth: Option<u32>, unseen: &HashSet<u64>) -> Vec<usize>; // indices into nodes
  pub fn pick_hierarchical(bag: &mut Vec<u64>, nodes: &[FolderNode], pool: &[u64], strategy: FolderStrategy, max_depth: Option<u32>, current: Option<u64>, rng: &mut impl Rng) -> Option<u64>;
  ```
  Rules: `bag` holds the unseen ids of the current cycle. `pick_global` refills when empty (pool minus `current`), falls back to the full pool when the refill is empty (single-image case), pops one id. `pick_hierarchical`: unseen = ids in `bag`; eligible folders = `eligible_folders(...)`; if none → refill bag (pool minus current, fallback to pool) and recompute; choose folder (Strategy rules below); choose an unseen direct image of that folder uniformly; remove it from `bag`; return it. If `bag` is out of sync with nodes (rescan happened), caller calls `sync_bag` first; new ids are appended to the bag and become selectable at once.
  - `eligible_folders`: keep nodes with `depth <= max_depth` when set (folder depth: top-level folder = 1), `direct_images` containing at least one id in `unseen`, and:
    - `AnyFolder`: any node.
    - `LeafOnly`: `node.is_leaf`.
    - `TopLevelFirst`: any node; folder choice is two-stage (next line).
  - `TopLevelFirst` folder choice: group eligible nodes by `top_level`, choose a top-level uniformly, then a node inside it uniformly. `AnyFolder` and `LeafOnly`: choose one eligible node uniformly. A folder with 1000 images thus has the same weight as a folder with 1.
- Produces (`state.rs`):
  ```rust
  pub struct AppState {
      pub settings: Mutex<AppSettings>,
      pub db: Db,
      pub library: Mutex<Library>,
      pub current: Mutex<Option<CurrentWallpaper>>,
      pub is_paused: Mutex<bool>,
      pub is_fullscreen_paused: Mutex<bool>,
      pub is_battery_paused: Mutex<bool>,
      pub last_change: Mutex<Instant>,
      pub failed_images: Mutex<Vec<u64>>,
      pub last_error: Mutex<Option<String>>,
      pub scan_running: Mutex<bool>,
  }
  pub struct CurrentWallpaper { pub image_id: u64, pub path: String, pub file_name: String, pub folder: String, pub applied_at: i64, pub mode: RotationMode, pub strategy: Option<FolderStrategy> }
  impl AppState { pub fn new(settings: AppSettings, db: Db, library: Library, current: Option<CurrentWallpaper>, last_change: Instant) -> AppState; }
  ```
  The upstream `redo` and `history` stacks and the single `shuffle_bag` are removed from `AppState`. The undo/redo navigation lives in `selector` + `db` meta key `redo_stack` (JSON `Vec<u64>`). In this task `select_previous` pops only `redo_stack` and returns `None` when it is empty; Task 6 adds the history-table fallback.
- Produces (`selector.rs`):
  ```rust
  pub struct Selection { pub image_id: u64, pub mode: RotationMode, pub strategy: Option<FolderStrategy>, pub from_redo: bool }
  pub fn select_next(state: &AppState, settings: &AppSettings, pool_dir: &str, tried: &[u64]) -> Option<Selection>;
  pub fn select_previous(state: &AppState, settings: &AppSettings) -> Option<Selection>;
  pub fn reset_cycle(state: &AppState) -> Result<(), String>; // db.clear_bags + clear redo meta
  ```
  `select_next`: with `RotationMode::Sequential`, take the first included image in path order after the current image's position not in `tried` (wrap around; if the current image is not in the library, start at index 0); store the cursor in meta `seq:<pool_dir_hash>` — simpler: recompute position from `current` each time, no cursor needed. With `Random`: `library.included_ids(settings)` and `library.folder_nodes(settings)`; key = `RandomMode` (two independent bags: `bag:Global`, `bag:Hierarchical`). For Global: `sync_bag`, then loop pop/`pick_global` skipping `tried`. For Hierarchical: `sync_bag`, then loop `pick_hierarchical` skipping `tried` (skip by filtering `tried` out of the folder nodes' `direct_images` before calling). Save the changed bag back to `db` after selection. Caller (`scheduler`) checks file existence at apply time and retries with `tried`.
  `select_previous`: pop `redo_stack` if it has a valid, still-included id; otherwise take the newest history row whose `image_id != current` and still exists. Pushing to `redo_stack` happens in the scheduler's `commit` when going back.
  Note: `pool_dir` is the active root directory string (profile pool). When it differs from `state.library.root`, the scheduler rescans first; bags are keyed per mode and pruned by `sync_bag`, so switching profiles keeps a valid subset and drops the other pool's ids (a new cycle for the other profile is acceptable and is documented).

- [ ] **Step 1: Write failing tests**

`random.rs` tests use `rand::rngs::StdRng::seed_from_u64` and `rand::seq::SliceRandom`:

```rust
#[test] fn refill_bag_excludes_current_and_shuffles() { /* pool 1..=20, current Some(7) → bag has 19 ids, no 7; two seeds differ */ }
#[test] fn pick_global_covers_pool_once_before_repeat() { /* draw 20 from pool 1..=20 → set of 20 distinct ids; 21st draw != 20th (current) */ }
#[test] fn pick_global_single_image_returns_it_again() { /* pool [5], current Some(5) → draw 5, twice in a row */ }
#[test] fn sync_bag_drops_removed_and_adds_new() { /* bag [1,2,3], pool [1,3,4] → contains 1,3,4 and not 2 */ }
#[test] fn pick_hierarchical_exhausts_every_image_once() { /* 4 folders, 12 images; 12 draws distinct and equal to pool */ }
#[test] fn pick_hierarchical_single_image_returns_it_again() { /* one folder one image → returns it twice */ }
#[test] fn any_folder_does_not_favour_large_folder() { /* nodes: A (1000 images), B (1), C (1), D (1), all unseen; 4000 seeded draws; count chosen top-level for A must be in 800..=1200 */ }
#[test] fn leaf_only_skips_parent_folders() { /* Anime (direct img + child Naruto img), Cars/BMW; 100 draws from LeafOnly → never a direct image of Anime itself; images from Naruto and BMW only */ }
#[test] fn top_level_first_is_uniform_across_categories() { /* 2 top-level categories each with 1 folder and 1 image; 1000 draws → each top-level in 400..=600 */ }
#[test] fn max_depth_limits_folders() { /* depth 1 folder A and depth 3 folder A/B/C; max_depth Some(1) → only A's direct images ever chosen */ }
#[test] fn hierarchical_cycles_restart_without_repeating_last() { /* 3 images; draw 4 times → 4th != 3rd */ }
```

`selector.rs` tests build an `AppState` with a temp `Db`, a small `Library`, and default settings:

```rust
#[test] fn global_selection_persists_bag_across_restart() { /* 10 images; draw 4; rebuild AppState from same db + library → next 6 draws are the remaining 6 distinct ids */ }
#[test] fn hierarchical_and_global_bags_are_independent() { /* draw 3 in Global, switch random_mode to Hierarchical, draw 3 → no requirement of overlap; switching back to Global continues where it left off (next draw not among the first 3) */ }
#[test] fn reset_cycle_starts_new_cycle() { /* after reset, first draw is any pool id, bag refilled */ }
#[test] fn sequential_follows_path_order_and_wraps() { /* pool sorted; draws follow order */ }
#[test] fn selection_skips_tried_and_excluded() { /* tried = [next candidate] → returned id differs; excluded id never returned */ }
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cd src-tauri && "$HOME/.cargo/bin/cargo" test random selector` — expected: compile error.

- [ ] **Step 3: Implement `random.rs`, `selector.rs`, and the `AppState` changes**

Update `scheduler.rs` so `advance_wallpaper` uses `selector::select_next` and `restore_previous_wallpaper` uses `selector::select_previous`. Keep `MAX_ATTEMPTS = 3`; failed ids go to `failed_images` and into `tried`. Keep panic-tolerant tick and the training-wheel comment style from upstream.

- [ ] **Step 4: Run tests**

Run: `cd src-tauri && "$HOME/.cargo/bin/cargo" test` — expected: all pass.

- [ ] **Step 5: Commit**

```bash
git add -A && git commit -m "Add global and hierarchical no-repeat randomization with persistent shuffle bags"
```

---

## Task 6: Persistent history

**Files:**
- Create: `src-tauri/src/history.rs`
- Modify: `src-tauri/src/db.rs` (add history table to schema and helpers), `src-tauri/src/scheduler.rs` (record history in commit), `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: `Db` from Task 3.
- Produces (`history.rs`):
  ```rust
  #[derive(Clone, Serialize)]
  pub struct HistoryEntry { pub id: i64, pub image_id: u64, pub path: String, pub file_name: String, pub folder: String, pub mode: RotationMode, pub strategy: Option<FolderStrategy>, pub applied_at: i64, pub missing: bool }
  pub fn record(db: &Db, current: &CurrentWallpaper) -> Result<(), String>; // INSERT; skip if newest row has same image_id
  pub fn list(db: &Db, limit: usize, offset: usize) -> Vec<HistoryEntry>;  // newest first; missing = !Path::exists
  pub fn clear(db: &Db) -> Result<(), String>;
  pub fn latest_id(db: &Db) -> Option<i64>;
  pub fn last_applied_at(db: &Db) -> Option<i64>;
  pub fn recent_used(db: &Db) -> HashMap<u64, i64>; // image_id -> newest applied_at
  ```
  Schema (added to `db.rs` schema creation):
  ```sql
  CREATE TABLE IF NOT EXISTS history(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    image_id INTEGER NOT NULL,
    path TEXT NOT NULL,
    folder TEXT NOT NULL,
    mode TEXT NOT NULL,
    strategy TEXT NOT NULL,
    applied_at INTEGER NOT NULL
  );
  CREATE INDEX IF NOT EXISTS history_applied_at ON history(applied_at DESC);
  ```
  History stores paths and ids only, never copies of images. Thumbnails are keyed by `image_id` and regenerated on demand.

- [ ] **Step 1: Write failing tests in `history.rs`**

```rust
#[test] fn records_newest_first_and_survives_reopen() { /* 3 records with applied_at 100,200,300 → list(10,0) order 300,200,100; reopen db → still there */ }
#[test] fn consecutive_duplicate_is_not_recorded_twice() { /* record same image twice → list len 1 */ }
#[test] fn list_paginates() { /* 5 records → list(2,2) returns 3rd and 4th newest */ }
#[test] fn cleared_history_is_empty_and_bags_are_kept() { /* clear() empties history; a saved bag remains */ }
#[test] fn missing_file_is_flagged() { /* record path under temp dir, delete file → list()[0].missing == true */ }
#[test] fn last_applied_at_returns_newest_timestamp() { /* 3 records → 300 */ }
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cd src-tauri && "$HOME/.cargo/bin/cargo" test history` — expected: compile error.

- [ ] **Step 3: Implement and wire into the scheduler**

After a successful apply in `scheduler::commit`: build `CurrentWallpaper`, write meta keys `current_image_id`, `current_path`, `current_applied_at`, `current_mode`, `current_strategy`, call `history::record`, persist the redo stack when navigating back, and set `last_change`. On startup (`lib.rs` setup), restore `CurrentWallpaper` and `last_change` from meta/history (`history::last_applied_at`), defaulting to `Instant::now()`. Add commands `list_history`, `clear_history`, `apply_history` (applies the entry's image now via `scheduler::apply_explicit(image_id)`, returns `bool`).

- [ ] **Step 4: Run tests**

Run: `cd src-tauri && "$HOME/.cargo/bin/cargo" test` — expected: all pass.

- [ ] **Step 5: Commit**

```bash
git add -A && git commit -m "Add persistent wallpaper history with reapply and clear"
```

---

## Task 7: Scheduling, battery pause, sleep/wake, startup recovery

**Files:**
- Create: `src-tauri/src/power.rs`
- Modify: `src-tauri/Cargo.toml` (`windows` features add `"Win32_System_Power"`), `src-tauri/src/scheduler.rs`, `src-tauri/src/state.rs`

**Interfaces:**
- Consumes: `selector`, `settings`, `db`.
- Produces (`power.rs`):
  ```rust
  pub fn is_on_battery() -> bool;            // GetSystemPowerStatus; ACLineStatus == 0 ⇒ true; unknown ⇒ false
  pub fn is_wake_gap(gap: Duration) -> bool; // gap > 60s
  ```
- Produces (`scheduler.rs` / `state.rs`):
  ```rust
  #[derive(Clone, Copy, Serialize, PartialEq, Eq, Debug)]
  pub enum RotationState { Active, Paused, PausedFullscreen, PausedBattery, Disabled, NoImages }
  pub fn rotation_state(settings: &AppSettings, manually_paused: bool, fullscreen: bool, on_battery: bool, has_images: bool) -> RotationState;
  pub fn next_change_at(last_change_unix: i64, interval_minutes: u32) -> i64;
  pub fn remaining_secs(last_success_unix: i64, interval_minutes: u32, now_unix: i64) -> u64; // interval*60 - (now - last), saturated at 0; full interval when now < last
  pub fn start_scheduler(app: AppHandle);
  pub fn advance_wallpaper(app: &AppHandle, from_manual: bool) -> bool;
  pub fn apply_explicit(app: &AppHandle, image_id: u64) -> bool;
  pub fn restore_previous_wallpaper(app: &AppHandle) -> bool;
  pub fn set_paused(app: &AppHandle, paused: bool) -> bool;
  ```
  Tick rules: the loop keeps `last_tick: Instant`. If `is_wake_gap(last_tick.elapsed())`, log "wake detected; timer restarted", set `last_change = Instant::now()`, persist meta `last_applied_at = now`, continue. Then compute `rotation_state`; store `is_fullscreen_paused` / `is_battery_paused`; if state is not `Active`, skip. Otherwise if elapsed since `last_change` ≥ interval, call `advance_wallpaper(app, false)`. `advance_wallpaper` only resets `last_change` after a successful apply (commit). After a total failure it already backs off one interval (upstream behavior kept). Manual `advance_wallpaper(_, true)`, `restore_previous_wallpaper`, and `apply_explicit` work in every state except when there is no image. `set_paused` flips `is_paused`, logs, emits.
  Events: after any commit, pause change, or scan completion, call `app.emit("state-changed", status_snapshot(state))`.
  Interval changes in `save_settings`: do not move `last_change`; the new interval applies from the last successful change.
  `remaining_secs`: if `now < last_success` (clock moved back) return the full interval. `remaining_secs` computes with `saturating_sub`.

- [ ] **Step 1: Write failing tests**

```rust
// power.rs
#[test] fn wake_gap_is_detected() { /* 61s → true, 60s → false */ }
// scheduler.rs (pure functions; no AppHandle needed)
#[test] fn rotation_state_prioritises_manual_pause() { /* paused=true and fullscreen=true → Paused */ }
#[test] fn rotation_state_reports_fullscreen_battery_and_disabled() { /* fullscreen → PausedFullscreen; battery → PausedBattery; auto_rotate=false → Disabled; no images → NoImages; all clear → Active */ }
#[test] fn remaining_secs_resets_on_clock_backwards() { /* last=1000, interval=15, now=900 → 900; also covers restart with clock moved back */ }
#[test] fn next_change_at_adds_interval_minutes() { /* 1000, 15 → 1900 */ }
#[test] fn interval_is_measured_from_last_success() { /* last success 1000, failed attempt at 1500, now 1600, interval 15 → remaining 300 */ }
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cd src-tauri && "$HOME/.cargo/bin/cargo" test power scheduler` — expected: compile error.

- [ ] **Step 3: Implement**

Rewrite the scheduler loop per the rules above (the upstream loop shape, poisoned-lock recovery, and panic tolerance are kept). `lib.rs` setup passes the restored `Instant` (from `last_applied_at`; if that is in the future, use `Instant::now()`) into `AppState`. Remove `LAST_STATE_LABEL` tooltip logic only if it is replaced by the same behavior using the new `RotationState` labels in `tray` (keep the change-only logging).

- [ ] **Step 4: Run tests**

Run: `cd src-tauri && "$HOME/.cargo/bin/cargo" test` — expected: all pass.

- [ ] **Step 5: Commit**

```bash
git add -A && git commit -m "Improve scheduler: battery pause, wake handling, startup recovery, state events"
```

---

## Task 8: Wallpaper display styles and WebP conversion

**Files:**
- Modify: `src-tauri/Cargo.toml` (add `image = { version = "0.25", default-features = false, features = ["jpeg", "png", "bmp", "webp"] }`, `winreg = "0.52"`), `src-tauri/src/wallpaper.rs`, `src-tauri/src/scheduler.rs` (pass `settings.wallpaper_style`)

**Interfaces:**
- Consumes: `settings::WallpaperStyle`, `paths::convert_cache_dir`, `svg::render_to_cached_png`.
- Produces (`wallpaper.rs`):
  ```rust
  pub fn registry_values(style: WallpaperStyle) -> (&'static str, &'static str); // (WallpaperStyle, TileWallpaper)
  pub fn resolve_display_path(path: &str) -> Result<PathBuf, String>; // existing file → itself; .svg → svg cache PNG (Cover); .webp → convert-cache PNG; missing file → Err
  pub fn save_style(style: WallpaperStyle) -> Result<(), String>;     // HKCU\Control Panel\Desktop WallpaperStyle + TileWallpaper
  pub fn set_wallpaper(path: &str, style: WallpaperStyle) -> Result<(), String>; // resolve, save_style, SPI_SETDESKWALLPAPER, SendNotifyMessageW as upstream
  ```
  Mapping: Fill `("10","0")`, Fit `("6","0")`, Stretch `("2","0")`, Center `("0","0")`, Tile `("0","1")`, Span `("22","0")`.
  WebP: decode with `image::open`, encode PNG into `convert_cache_dir()/{id:016x}-{mtime}.png` (temp file + rename, same pattern as `svg.rs`), any decode/encode error returns `Err("...")` without panicking.
  Multi-display note for `docs/ARCHITECTURE.md`: Windows applies the selected style across all displays with one image; per-monitor different images are not supported (documented limitation).
  Remove the upstream `.webp` warning since WebP now converts to PNG. Keep the non-Windows stub.
  Keep `screen_size()` for SVG (needed from Task 1).

- [ ] **Step 1: Write failing tests in `wallpaper.rs`**

```rust
#[test] fn style_registry_values_match_windows_styles() { /* all 6 variants exact strings */ }
#[test] fn resolve_display_path_returns_existing_jpg() { /* temp .jpg → same path */ }
#[test] fn resolve_display_path_rejects_missing_file() { /* → Err containing "missing" */ }
#[test] fn resolve_display_path_converts_webp_to_cached_png() { /* write tiny valid webp via image crate (2x2 RgbImage) → returned path ends .png, starts with PNG signature, second call returns same path without rewrite */ }
#[test] fn resolve_display_path_rejects_corrupt_webp() { /* file "broken.webp" with b"not an image" → Err, no panic */ }
#[test] fn resolve_display_path_rasterizes_svg() { /* tiny svg → returned path ends .png and has PNG signature */ }
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cd src-tauri && "$HOME/.cargo/bin/cargo" test wallpaper` — expected: compile error.

- [ ] **Step 3: Implement**

Update `set_wallpaper` callers. Keep the upstream comments about `SPIF_UPDATEINIFILE` (no blocking broadcast) and `SendNotifyMessageW`.

- [ ] **Step 4: Run tests**

Run: `cd src-tauri && "$HOME/.cargo/bin/cargo" test` — expected: all pass.

- [ ] **Step 5: Commit**

```bash
git add -A && git commit -m "Add wallpaper display styles and WebP-to-PNG conversion at apply time"
```

---

## Task 9: Thumbnails, media protocol, tray, and full command set

**Files:**
- Create: `src-tauri/src/thumbs.rs`, `src-tauri/src/protocol.rs`
- Modify: `src-tauri/Cargo.toml` (add `tauri-plugin-opener = "2"`, `arboard = "3"`), `src-tauri/src/tray.rs` (rewrite menu), `src-tauri/src/commands.rs` (rewrite command set), `src-tauri/src/lib.rs` (register protocol, plugins, commands, setup scan), `src-tauri/tauri.conf.json` (CSP, window 1120x720, min 960x640, resizable, native decorations, title "WallShift", remove `transparent`)
- Modify: `package.json` (remove `@tauri-apps/plugin-dialog` if unused from frontend; keep `@tauri-apps/api`)

**Interfaces:**
- Consumes: Tasks 2–8.
- Produces (`thumbs.rs`):
  ```rust
  pub const THUMB_MAX_EDGE: u32 = 480;
  pub fn ensure_thumb(image: &ImageEntry) -> Result<PathBuf, String>; // thumbs_dir()/{id:016x}-{modified}.jpg; creates dirs; decodes with image crate; JPEG quality 80; temp+rename; Err on corrupt or missing file
  pub fn dimensions(image: &ImageEntry) -> Option<(u32, u32)>;        // reads image header only (image::image_dimensions)
  ```
- Produces (`protocol.rs`):
  ```rust
  pub const SCHEME: &str = "wshift";
  // routes: /thumb/{image_id} -> ensure_thumb JPEG bytes; /image/{image_id} -> original file bytes with MIME by extension (jpg/png/webp/bmp/svg)
  // unknown id, missing file, bad route → 404; never panics
  pub fn handle(app: &AppHandle, path: &str) -> (u16, String, Vec<u8>); // (status, content_type, body)
  ```
  Register in `lib.rs`: `.register_uri_scheme_protocol("wshift", |ctx, request| { ... })`. Frontend URL on Windows: `http://wshift.localhost/thumb/{id}`. CSP in `tauri.conf.json`: `"default-src 'self'; img-src 'self' http://wshift.localhost https://wshift.localhost data: blob:; style-src 'self' 'unsafe-inline'; connect-src 'self' ipc: http://ipc.localhost"`.
- Produces (`commands.rs`, all registered in `generate_handler!`):
  ```rust
  get_settings() -> AppSettings
  save_settings(new_settings: AppSettings) -> Result<LibrarySummary, String>   // validates; autostart enable/disable; rescans if any root path changed; clears failed_images and bags when roots or exclusions change; emits state-changed
  get_status() -> StatusSnapshot
  next_wallpaper() -> bool
  previous_wallpaper() -> bool
  change_now() -> bool                     // same as next_wallpaper
  set_paused(paused: bool) -> bool
  reset_shuffle_cycle() -> Result<(), String>
  rescan_library() -> Result<LibrarySummary, String>   // scans root (or active pool), updates library + db cache, prunes bags, emits
  get_library_summary() -> LibrarySummary
  list_images(query: ImageQuery) -> ImagePage
  get_folders() -> Vec<FolderSummary>
  set_image_excluded(image_id: u64, excluded: bool) -> Result<LibrarySummary, String>
  set_folder_excluded(folder: String, recursive: bool, excluded: bool) -> Result<LibrarySummary, String>
  list_history(limit: usize, offset: usize) -> Vec<HistoryEntry>
  clear_history() -> Result<(), String>
  apply_history(id: i64) -> bool
  open_in_viewer(image_id: u64) -> Result<(), String>     // tauri-plugin-opener open_path on original file
  reveal_in_explorer(image_id: u64) -> Result<(), String> // explorer /select,<path> (upstream helper)
  copy_image_path(image_id: u64) -> Result<(), String>    // arboard clipboard
  select_folder() -> Result<Option<String>, String>
  set_force_mode(mode: Option<Profile>) -> Result<(), String>
  open_log_file() -> Result<String, String>
  log_error(msg: String)                                  // kept from upstream
  ```
  Structs:
  ```rust
  pub struct StatusSnapshot { pub current: Option<CurrentInfo>, pub rotation_state: RotationState, pub next_change_at: Option<i64>, pub active_profile: Option<String>, pub last_error: Option<String>, pub library: LibrarySummary }
  pub struct CurrentInfo { pub image_id: u64, pub path: String, pub file_name: String, pub folder: String, pub applied_at: i64, pub mode: RotationMode, pub strategy: Option<FolderStrategy> }
  pub struct ImageQuery { pub search: Option<String>, pub folder: Option<String>, pub recursive: bool, pub sort: ImageSort, pub only_excluded: bool, pub limit: usize, pub offset: usize }
  pub enum ImageSort { Name, Recent }
  pub struct ImageItem { pub image_id: u64, pub file_name: String, pub folder: String, pub path: String, pub format: String, pub size: u64, pub width: Option<u32>, pub height: Option<u32>, pub excluded: bool, pub last_used_at: Option<i64>, pub missing: bool }
  pub struct ImagePage { pub total: usize, pub items: Vec<ImageItem> }
  pub struct FolderSummary { pub folder: String, pub depth: u32, pub image_count: usize /* direct */, pub total_count: usize /* recursive */, pub excluded: bool }
  ```
  `list_images`: filter `included ∪ excluded` images (all discovered), `search` case-insensitive substring on `file_name` or `folder`; `folder` prefix filter (recursive when `recursive`); sort by name (case-insensitive path) or `last_used_at` desc then name; `dimensions` is computed lazily here via `thumbs::dimensions` only for the returned page (max `limit` 200; clamp client limit), so a page of 60 decodes at most 60 headers.
- Produces (`tray.rs`): menu ids `open` ("Open WallShift"), `next` ("Next Wallpaper"), `previous` ("Previous Wallpaper"), `change_now` ("Change Now"), `toggle` ("Pause Rotation" / "Resume Rotation", text updated on state change), `settings` ("Settings"), `quit` ("Exit"). Left click opens the window. Tooltip: `WallShift — {Active|Paused|Paused (fullscreen)|Paused (battery)|Rotation off|No wallpapers} — {profile}`. All wallpaper actions run on a worker thread (upstream helper kept).

- [ ] **Step 1: Write failing tests**

```rust
// thumbs.rs
#[test] fn thumb_is_generated_cached_and_bounded() { /* 1600x900 png → thumb exists, dimensions <= 480 on long edge, aspect 16:9; second call does not rewrite (mtime equal) */ }
#[test] fn thumb_returns_error_for_corrupt_image() { /* "bad.jpg" with b"oops" → Err */ }
#[test] fn dimensions_reads_size_without_full_decode() { /* 300x200 png → Some((300,200)) */ }
// protocol.rs (call handle with an AppHandle-less core: factor route parsing into `pub fn parse_route(path:&str) -> Option<Route>` with Route::Thumb(u64)|Route::Image(u64))
#[test] fn route_parsing() { /* "/thumb/42" → Thumb(42); "/image/7" → Image(7); "/thumb/x" and "/other" → None */ }
// commands.rs (pure helper)
#[test] fn image_query_filters_search_folder_sort_and_pagination() { /* extract `fn query_images(library,&settings,recent,&query) -> ImagePage` and test: search matches folder and filename case-insensitively; folder filter recursive true/false; Name sort; Recent sort uses last_used_at desc with never-used last; limit/offset; total is after filtering */ }
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cd src-tauri && "$HOME/.cargo/bin/cargo" test thumbs protocol commands` — expected: compile error.

- [ ] **Step 3: Implement**

Startup flow in `lib.rs`: open `Db`, load settings, load cached library from db (`library::from_stored`) when its root equals `settings.folder_path`, restore `CurrentWallpaper`, build `AppState`, create tray, start scheduler, spawn one background thread that runs `rescan_library` work (scan + save + emit) so startup is not blocked; if `--autostart` is in args, do not show the window. Window `CloseRequested` hides the window (kept from upstream). Remove `resize_window`, `start_drag`, `hide_window` from commands and from `src/App.vue` (old UI is replaced next).

- [ ] **Step 4: Run tests and checks**

Run: `cd src-tauri && "$HOME/.cargo/bin/cargo" test` — expected: all pass.
Run: `cd src-tauri && "$HOME/.cargo/bin/cargo" clippy --all-targets -- -D warnings` — expected: exit 0.

- [ ] **Step 5: Commit**

```bash
git add -A && git commit -m "Add thumbnails, media protocol, tray menu, and full WallShift command set"
```

---

## Task 10: Branding assets and UI foundation

**Files:**
- Create: `src/lib/types.ts`, `src/lib/api.ts`, `src/lib/store.ts`, `src/lib/format.ts`, `src/assets/logo.svg`, `src/components/Sidebar.vue`, `src/components/ConfirmDialog.vue`, `src/components/Thumb.vue`, `src/views/DashboardView.vue`
- Modify: `src-tauri/tauri.conf.json` (icon list from `npx tauri icon`), `src-tauri/icons/*` (regenerated), `src/App.vue` (shell), `src/main.ts`, `src/styles.css`, `index.html`, `tailwind.config.js`, `package.json` (scripts `"check": "vue-tsc --noEmit"`)

**Interfaces:**
- Consumes: all commands from Task 9 and event `state-changed` payload `StatusSnapshot`.
- Produces:
  - `lib/types.ts`: TypeScript interfaces with the exact snake_case fields of `AppSettings`, `StatusSnapshot`, `CurrentInfo`, `LibrarySummary`, `ImageQuery`, `ImageItem`, `ImagePage`, `FolderSummary`, `HistoryEntry`, `RotationState`, `RotationMode`, `RandomMode`, `FolderStrategy`, `WallpaperStyle`, `Profile`.
  - `lib/api.ts`: one typed function per command, same names in camelCase (`getSettings`, `saveSettings`, `getStatus`, `nextWallpaper`, `previousWallpaper`, `changeNow`, `setPaused`, `resetShuffleCycle`, `rescanLibrary`, `getLibrarySummary`, `listImages`, `getFolders`, `setImageExcluded`, `setFolderExcluded`, `listHistory`, `clearHistory`, `applyHistory`, `openInViewer`, `revealInExplorer`, `copyImagePath`, `selectFolder`, `setForceMode`, `openLogFile`). Errors are thrown as `Error` with the Rust message.
  - `lib/format.ts`: `thumbUrl(id: number): string` → `http://wshift.localhost/thumb/${id}`; `imageUrl(id)` → `.../image/${id}`; `formatBytes(n)`, `formatDateTime(unixSecs)`, `formatCountdown(seconds)`, `dirName(path)`.
  - `lib/store.ts`: `useAppState()` returning reactive `{ settings, status, summary, activeView, setView, refreshStatus, refreshSummary, updateSettings(patch, save), actions }`; registers a single `listen<StatusSnapshot>("state-changed", ...)` in `App.vue` mount and cleans it up on unmount. No polling interval for status; the dashboard countdown uses a 1-second `setInterval` that only ticks while the window is visible (`document.visibilityState`) and only updates one ref.
  - Design tokens in `styles.css` / `tailwind.config.js`: dark-by-default palette (background `#0f1115`, surface `#171a21`, raised `#1f2430`, border `#2a3040`, text `#e6e9ef`, muted `#8b94a7`, accent `#5b8cff`, success `#3fb97a`, warning `#e0a23c`, danger `#e5534b`), radius 10/14px, Inter/system font stack, `@keyframes fade-in` 120ms. Keep a light theme variable set for when `theme` is `light`/`system`.
  - `Sidebar.vue`: logo + nav items Dashboard, Collection, History, Profiles, Settings; bottom: rotation dot + state text.
  - `Thumb.vue`: props `{ imageId: number; alt: string; large?: boolean }`; `loading="lazy"`, fixed aspect box, placeholder on error.
  - `ConfirmDialog.vue`: props `{ open, title, message, confirmLabel, danger }`, emits `confirm`, `cancel`.
  - `DashboardView.vue`: large preview of current wallpaper (`imageUrl` or `Thumb`), file name and folder, root directory, image count and folder count, mode summary ("Random · Hierarchical · Any folder" / "Sequential"), next change countdown, rotation state pill, buttons Previous, Next, Change Now, Pause/Resume, Rescan; last error banner; empty state when no folder or no images with a "Choose folder" button that calls `selectFolder` then `saveSettings`.

- [ ] **Step 1: Create the original icon and logo**

Generate a 1024x1024 source icon with `generate_image` (original mark for WallShift: an abstract split-panel "W" or shifting frame motif, flat, dark background, blue accent; no text, no similarity to upstream icons). Save as `src-tauri/icons/app-icon.png`; run `npx tauri icon src-tauri/icons/app-icon.png`; delete generated `android/` and `ios/` icon folders if present. Hand-write `src/assets/logo.svg` with the same motif.

- [ ] **Step 2: Write `types.ts`, `api.ts`, `format.ts`, `store.ts`**

- [ ] **Step 3: Write the shell and Dashboard**

`App.vue`: `<div class="app-shell">` with `<Sidebar>` and `<main>` showing the active view via `v-if` chain (no router dependency); global error banner reads `status.last_error`. `index.html` body classes updated for dark background (no transparent window). `onErrorCaptured` and `window` error listeners from upstream call `logError` (kept).

- [ ] **Step 4: Verify**

Run: `npm run build` — expected: exit 0 (type check + build).
Run: `npm run tauri dev` — expected: window opens with the Dashboard; manual check of Next, Change Now, Pause/Resume, Rescan and empty state. Confirm no status polling requests appear in the Rust log.

- [ ] **Step 5: Commit**

```bash
git add -A && git commit -m "Add WallShift brand assets, typed frontend API, app shell, and Dashboard"
```

---

## Task 11: Collection view

**Files:**
- Create: `src/views/CollectionView.vue`
- Modify: `src/App.vue` (mount view), `src/lib/store.ts` (collection state helpers if needed)

**Interfaces:**
- Consumes: `api.listImages`, `api.getFolders`, `api.setImageExcluded`, `api.setFolderExcluded`, `api.rescanLibrary`, `api.openInViewer`, `api.revealInExplorer`, `api.copyImagePath`, `Thumb.vue`, `ConfirmDialog.vue`.
- Produces: nothing used by later Rust tasks.

- [ ] **Step 1: Build the view**

Top bar: search input (debounced 200 ms), folder select (`All folders` + indented folder tree from `getFolders`), "Include subfolders" toggle, sort select (Name / Recently used), "Show excluded" toggle, Rescan button, counts ("N wallpapers · M folders · X excluded"). Grid: `Thumb` cards with file name and folder; click selects and opens the detail panel (right side, 320px): large preview (`imageUrl`), dimensions `width × height` (or "Unknown"), file size, format, folder path, actions Open, Show in folder, Copy path, Exclude/Include image, and folder actions Exclude folder (with "Include subfolders" checkbox) / Include folder. Excluding asks through `ConfirmDialog` when recursive. Grid loads pages of 120 items with a "Load more" button; when the path filter is recursive the folder's excluded state is shown. After exclude/include or rescan, refresh list and summary.

- [ ] **Step 2: Verify**

Run: `npm run build` — expected: exit 0.
Run: `npm run tauri dev` — manual check: search, folder filter (with and without subfolders), both sorts, open viewer, reveal in Explorer, copy path, exclude image, exclude folder recursive and non-recursive, rescan. Confirm the next automatic rotation never picks an excluded image.

- [ ] **Step 3: Commit**

```bash
git add -A && git commit -m "Add Collection view with search, folder filter, details, and exclusions"
```

---

## Task 12: History, Profiles, and Settings views

**Files:**
- Create: `src/views/HistoryView.vue`, `src/views/ProfilesView.vue`, `src/views/SettingsView.vue`
- Modify: `src/App.vue`

**Interfaces:**
- Consumes: `api.listHistory`, `api.clearHistory`, `api.applyHistory`, `api.openInViewer`, `api.revealInExplorer`, `api.copyImagePath`, `api.saveSettings`, `api.selectFolder`, `api.resetShuffleCycle`, `api.setForceMode`, `api.openLogFile`, `api.getStatus`.

- [ ] **Step 1: Build History view**

List (newest first, pages of 50 with "Load more"): thumbnail, file name, folder, applied date/time, mode label ("Global random" / "Hierarchical random · {strategy}" / "Sequential"). Missing files show a "File missing" badge and disable Reapply/Open. Row actions: Reapply, Show in folder, Copy path. Header actions: Previous, Next, Clear history (ConfirmDialog, danger; disabled when empty).

- [ ] **Step 2: Build Profiles view**

Enable Profiles toggle (`context_rules_enabled`), Work folder and Personal folder pickers, work day checkboxes (Mon–Sun), start/end hour selects, mode select (Automatic / Force Work / Force Personal) calling `setForceMode`, active profile card from `status.active_profile`. All changes save through `saveSettings` after a short debounce or on explicit "Save" (use immediate save for the mode select, and a Save button for the rest).

- [ ] **Step 3: Build Settings view**

Sections:
- **Folder**: root path picker + Rescan; shows `library.root`, counts, scan time, and issues list.
- **Rotation**: automatic rotation toggle (`auto_rotate`); interval preset select (1, 5, 10, 15, 30, 45, 60, 120, 180, 360, 720, 1440) + "Custom" number input 1–1440; rotation order (Random / Sequential); when Random: random mode (Global / Hierarchical); when Hierarchical: folder strategy (Any folder / Leaf folders only / Top-level category first) and max folder depth (Unlimited or 1–10). Save validates via backend and shows the error message inline.
- **Appearance**: wallpaper fit style (Fill, Fit, Stretch, Center, Tile, Span) with a one-line explanation each; theme (Dark, Light, System).
- **Windows**: Start with Windows toggle (`autostart`).
- **Pausing**: Pause on fullscreen apps; Pause while on battery.
- **Shuffle cycle**: "Reset shuffle cycle" button with ConfirmDialog; explains both random modes restart their no-repeat cycle.
- **Maintenance**: Open log file button; shows log path when opened.

Every control saves through `saveSettings({ ...settings })` on change (no separate Save button), and the backend returns the fresh summary/state. Show a small "Saved" transient label on success and the error text on failure.

- [ ] **Step 4: Verify**

Run: `npm run build` — expected: exit 0.
Run: `npm run tauri dev` — manual check of every control: interval custom and presets, mode and strategy switches, style change applied to next wallpaper, fullscreen pause, battery pause, autostart toggle, profile override, history reapply/clear, reset cycle. Confirm no button is inert.

- [ ] **Step 5: Commit**

```bash
git add -A && git commit -m "Add History, Profiles, and Settings views"
```

---

## Task 13: Documentation set

**Files:**
- Create: `README.md`, `CHANGELOG.md`, `THIRD_PARTY_LICENSES.md`, `docs/ARCHITECTURE.md`, `docs/BUILD.md`, `docs/FEATURE_COMPARISON.md`, `docs/TESTING.md` (extend the baseline notes from Task 1)

**Interfaces:** none.

- [ ] **Step 1: Write the docs**

- `README.md`: original WallShift description, feature list, download/build pointers, usage for each view, where data is stored (`%LOCALAPPDATA%\WallShift`, `%APPDATA%\com.wallshift.app`), supported formats, limitations (per-monitor different images, no animated SVG, 1–1440 minute interval), privacy statement. No upstream branding in the product description; credit line pointing to `ATTRIBUTION.md`.
- `CHANGELOG.md`: `## [0.1.0]` with Added/Fixed/Changed lists matching delivered features, plus a short "Origin" note stating WallShift 0.1.0 is derived from ShufflePaper 0.4.0 and linking `ATTRIBUTION.md`.
- `docs/FEATURE_COMPARISON.md`: table from Appendix A with columns Feature | ShufflePaper 0.4.0 | WallShift 0.1.0.
- `docs/ARCHITECTURE.md`: module responsibilities (from File Structure), data flow (scan → library → selector → scheduler → wallpaper), DB schema, change detection rules, shutdown/startup recovery, threads, removal of `resize_window`/`start_drag`/`hide_window`, profile pool behavior for bags, multi-display limitation.
- `docs/BUILD.md`: prerequisites (Node 16+, Rust via rustup, VS Build Tools C++), `npm install`, `npm run tauri dev`, `npm run build`, `npm run tauri build`, outputs, test commands, installer location.
- `docs/TESTING.md`: automated test inventory (module → test names), manual checklist (baseline observations, tray, close-to-tray, autostart, sleep/wake, fullscreen, battery, multi-display styles, missing root, unplugged drive, corrupt image, unicode paths, clean install/uninstall), and a resource measurement procedure: idle after 10 minutes with window hidden — record `WorkingSet64` and `PrivateMemorySize64` via `Get-Process WallShift,msedgewebview2` and CPU over 60 s via two `Get-Process` samples; active — one wallpaper change timing from log timestamps. Leave the results table with "Measured in Task 14" placeholders.
- `THIRD_PARTY_LICENSES.md`: list direct npm and Rust dependencies with versions and licenses (read them from `node_modules/*/package.json` and `cargo metadata` / crate `LICENSE` files; at minimum: Vue MIT, Vite MIT, Tailwind MIT, lucide MIT, Tauri MIT/Apache-2.0, windows crate MIT/Apache-2.0, serde MIT/Apache-2.0, walkdir MIT/Unlicense, rusqlite MIT, image MIT/Apache-2.0, resvg MPL-2.0, rand MIT/Apache-2.0, chrono MIT/Apache-2.0, winreg MIT, arboard MIT/Apache-2.0).

- [ ] **Step 2: Commit**

```bash
git add -A && git commit -m "Write WallShift README, changelog, architecture, build, test, and license docs"
```

---

## Task 14: Release verification and installer

**Files:**
- Modify: `docs/TESTING.md` (recorded results), `CHANGELOG.md` (final date)

**Interfaces:** none.

- [ ] **Step 1: Run the automated checks**

```bash
cd src-tauri && "$HOME/.cargo/bin/cargo" test
cd src-tauri && "$HOME/.cargo/bin/cargo" clippy --all-targets -- -D warnings
npm run build
npm run tauri build
```
Expected: all tests pass, clippy exit 0, type check + Vite build exit 0, installer at `src-tauri/target/release/bundle/nsis/WallShift_0.1.0_x64-setup.exe`, binary `src-tauri/target/release/WallShift.exe`.

- [ ] **Step 2: Run the manual checklist from `docs/TESTING.md`** on a real folder tree like the spec example. Record pass/fail notes. Fix any failure before continuing.

- [ ] **Step 3: Measure resources and record the table**

Run the procedure in `docs/TESTING.md` (idle RAM/CPU after 10 minutes hidden; active change time). Write the measured numbers into the table. Do not write target numbers as results.

- [ ] **Step 4: Install/uninstall test**

Install with the NSIS installer, verify Start Menu entry, tray icon, autostart entry when toggled (Task Manager → Startup apps), then uninstall and confirm `%LOCALAPPDATA%\WallShift` behavior (data kept; remove manually). Record results in `docs/TESTING.md`.

- [ ] **Step 5: Commit**

```bash
git add -A && git commit -m "Record release verification results for WallShift 0.1.0"
```

---

## Appendix A: Upstream Audit (ShufflePaper 0.4.0, commit 3bbd1f6)

### A1. Existing architecture
- Tauri 2 app, crate `shuffle-paper`, identifier `com.shuffle-paper.dev`. Single 480x800 frameless window, close hides to tray. Vue 3 + TS + Tailwind 3.4 in one `src/App.vue` (374 lines). Settings JSON in the Tauri app config dir. No database, no router, no image pipeline.
- Rust modules: `lib.rs` (setup, tray, scheduler, close-to-tray, `--autostart` window suppression), `commands.rs` (12 IPC commands), `scheduler.rs` (1-second loop thread, advance/previous/commit, shuffle bag), `scanner.rs` (30 lines, top-level only), `wallpaper.rs` (SPI_SETDESKWALLPAPER without blocking broadcast, then SendNotifyMessageW), `tray.rs`, `context.rs` (Work/Personal), `fullscreen.rs` (SHQueryUserNotificationState), `logging.rs` (rotating file log + panic hook), `settings.rs` (serde with defaults), `state.rs` (mutexes + poison recovery), `svg.rs` (resvg rasterizer + cache).
- Existing tests: 9 (context 2, logging 2, svg 5).

### A2. Feature inventory
| # | Feature | Status in upstream | Notes |
|---|---|---|---|
| 1 | Wallpaper folder selection | Implemented | Native folder dialog only; readonly path field; no typing/paste. |
| 2 | Shuffle rotation | Implemented | Top-level folder only. |
| 3 | Sequential rotation | Implemented | Sorted by `read_dir` order (not guaranteed sorted). |
| 4 | No immediate repeat (shuffle bag) | Implemented | In memory only; lost on restart; resets when folder settings change. |
| 5 | Interval 1 min–24 h | Partially implemented | UI offers only 1, 5, 15, 30, 60, 240, 1440; backend accepts any `u32` with no validation. |
| 6 | Manual Next | Implemented | Also redo replay. |
| 7 | Manual Previous | Implemented | Up to 50 in memory; lost on restart. |
| 8 | Pause/Resume | Implemented | Tray only, not in the window; state not persisted. |
| 9 | Start with Windows | Implemented | `tauri-plugin-autostart`, `--autostart` arg. |
| 10 | System tray | Implemented | Menu: previous, next, pause/resume, profile submenu, settings, quit. |
| 11 | Background after closing window | Implemented | `CloseRequested` hides window. |
| 12 | Fullscreen pause | Implemented | `SHQueryUserNotificationState`, default on. |
| 13 | Work/Personal profiles | Implemented | Separate folders, fallback to main folder. |
| 14 | Scheduled profile switch + override | Implemented | Weekdays + hour range; `force_mode` persisted; override in tray and UI. |
| 14b | Overnight work hours | Implemented | `start > end` handled. |
| 15 | Wallpaper display modes | Missing | Always Windows default (Fill). No style control. |
| 16 | Image formats | Partially implemented | jpg/jpeg/png/bmp/svg work; webp is listed but Windows SPI usually cannot decode it (upstream only logs a warning). gif not scanned. |
| 17 | Settings persistence | Implemented | JSON, defaults for missing fields, corrupt file silently falls back to defaults. |
| 18 | SVG support | Implemented | Rasterize to cached PNG at primary screen size; animations unsupported. |
| 19 | Logging | Implemented | `%LOCALAPPDATA%\ShufflePaper\logs\shufflepaper.log`, rotates at 1 MB, panic hook. |
| 20 | Recursive scanning | Missing | `fs::read_dir` top level only (the original proposal listed it as a future idea). |
| 21 | History persistence | Missing | Memory only. |
| 22 | Collection browser / previews / search | Missing | No thumbnails at all. |
| 23 | Exclusions | Missing | — |
| 24 | Battery pause | Missing | — |
| 25 | Sleep/wake handling | Missing | 1-second timer simply fires once after wake; shutdown loses `last_change`. |
| 26 | Restart schedule recovery | Missing | `last_change` starts at app launch. |

### A3. Features that already work
Folder selection, shuffle with no-repeat, sequential, next/previous/redo, tray, close-to-tray, autostart, fullscreen pause, Work/Personal profiles with schedule and override, SVG wallpapers, logging with rotation and panic hook, poisoned-mutex recovery, bad-image retry (3 attempts then one-interval backoff), worker-thread wallpaper changes (no UI freeze).

### A4. Missing features (against the WallShift brief)
Recursive scan to any depth, folder/image counts, scan cache, missing-file detection, Global vs Hierarchical random modes, folder strategies and max depth, persistent per-mode shuffle bags, reset cycle, persistent history with thumbnails and actions, collection page (thumbnails, search, filter, sort, details, open, reveal, copy, exclusions), wallpaper styles (Fill/Fit/Stretch/Center/Tile/Span), WebP display support, battery pause, wake handling, sched-ule recovery after restart, custom interval, auto-rotate toggle, dashboard with preview and countdown, modern multi-view UI, installer branding, original icon/logo, attribution and license files.

### A5. Bugs and technical limitations found
1. **`get_status` rescans the top-level folder and calls `SHQueryUserNotificationState` every 2 seconds** from the frontend poll. Any recursive scanner put there would be a serious performance bug; the new design emits events instead.
2. **No input validation on settings**: `interval_minutes: 0` causes a change attempt every second; corrupt JSON silently falls back to defaults with no log entry.
3. **No LICENSE file in the upstream tree** although the README states MIT and the GitHub API reports no license. `initproposal.md` also declares MIT. WallShift must add the license text with the upstream copyright notice and record this in `ATTRIBUTION.md`.
4. **Shuffle bag is in-memory only** and cleared whenever the folder settings change; no history persistence.
5. **Sequential order depends on filesystem enumeration order** (unsorted); not deterministic across machines.
6. **WebP is advertised** (README/proposal) but passed to SPI as-is, which usually fails silently.
7. **No sleep/wake or restart schedule handling**; after hibernation one change fires immediately and the timer restarts, and after a restart the timer starts from zero.
8. **Tray pause label** is static (`Pause/Resume`); pause state exists only in the tooltip.
9. **Old window polling** every 2 s when hidden continues to run (webview stays alive while hidden).
10. **`svg.rs` cache never prunes** old entries (kept; noted as a limitation; cache lives under the app data dir).
11. **Single display assumption** for SVG rasterization (`SM_CXSCREEN`). Kept, documented.
12. **`App.vue` monolith** (374 lines, all UI and logic) does not scale to five views.

### A6. Recommended implementation architecture
- Backend: `paths` → `settings` (validated, backward compatible) → `db` (SQLite: meta, bags, library cache, history) → `scanner` (walkdir, no symlink follow, stable FNV-1a IDs) → `library` (counts, exclusions, folder nodes) → `random` (pure bag/folder algorithms) → `selector` (stateful dispatch, persists bags) → `scheduler` (single owner of rotation, events, wake/battery/fullscreen) → `wallpaper` (styles, WebP/SVG resolve, SPI) → `commands`, `tray`, `protocol`, `thumbs`.
- Frontend: typed API layer, one reactive store fed by `state-changed` events, five views, no polling of the backend except the local 1-second countdown render.
- Data locations: settings in the Tauri config dir; DB, thumbnails, conversion cache, SVG cache, logs under `%LOCALAPPDATA%\WallShift`.

### A7. Development phases → tasks
- Phase 1 audit: this appendix.
- Phase 2 baseline + rebrand: Task 1 (needs Rust toolchain + VS Build Tools installed first).
- Phase 3 core: Tasks 2–6 (scanner, global random, hierarchical random, bags, history), Task 7 (scheduling), Task 4 exclusions, Tasks 9/11 (preview and collection management).
- Phase 4 Windows integration: Tasks 7, 8, 9 (tray, startup, sleep/wake, styles, WebP, fullscreen kept).
- Phase 5 UI: Tasks 10–12.
- Phase 6 testing and release: Tasks 13–14.

### A8. Dependency changes
Add (Rust): `walkdir 2`, `rusqlite 0.32` (bundled), `image 0.25` (jpeg, png, bmp, webp), `winreg 0.52`, `arboard 3`, `tauri-plugin-opener 2`; enable `windows` feature `Win32_System_Power`.
Add (npm): none required (existing `lucide-vue-next`, Vue, Tailwind, Vite, TS, Tauri CLI/API cover the UI).
Remove: nothing from Rust. `@tauri-apps/plugin-dialog` can be removed from `package.json` if the frontend no longer calls the dialog plugin directly (folder picking stays in Rust through `tauri-plugin-dialog`). `resvg`, `rand`, `chrono`, `serde`, `serde_json`, `tauri-plugin-autostart`, `tauri-plugin-dialog` stay. No HTTP client, no telemetry crate.
