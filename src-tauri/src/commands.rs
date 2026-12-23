use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

use crate::context::{active_pool, active_profile, profile_label, Profile};
use crate::history::{self, HistoryEntry};
use crate::library::{Library, LibrarySummary};
use crate::logging;
use crate::scanner::{self, ImageEntry};
use crate::scheduler::{
    advance_wallpaper, apply_explicit, next_change_at, restore_previous_wallpaper, rotation_state,
    set_paused as scheduler_set_paused, RotationState,
};
use crate::selector;
use crate::settings::{
    save_settings as save_settings_to_disk, AppSettings, FolderExclusion, FolderStrategy,
    RotationMode, WallpaperStyle,
};
use crate::state::{lock, AppState};

#[derive(Serialize, Clone)]
pub struct CurrentInfo {
    #[serde(with = "crate::ids::single")]
    pub image_id: u64,
    pub path: String,
    pub file_name: String,
    pub folder: String,
    pub applied_at: i64,
    pub mode: RotationMode,
    pub strategy: Option<FolderStrategy>,
}

#[derive(Serialize, Clone)]
pub struct StatusSnapshot {
    pub current: Option<CurrentInfo>,
    pub rotation_state: RotationState,
    pub next_change_at: Option<i64>,
    pub active_profile: Option<String>,
    pub last_error: Option<String>,
    pub library: LibrarySummary,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ImageSort {
    Name,
    Recent,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ImageQuery {
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub folder: Option<String>,
    #[serde(default)]
    pub recursive: bool,
    #[serde(default = "default_sort")]
    pub sort: ImageSort,
    #[serde(default)]
    pub only_excluded: bool,
    #[serde(default = "default_limit")]
    pub limit: usize,
    #[serde(default)]
    pub offset: usize,
}

fn default_sort() -> ImageSort {
    ImageSort::Name
}

fn default_limit() -> usize {
    60
}

#[derive(Serialize, Clone)]
pub struct ImageItem {
    #[serde(with = "crate::ids::single")]
    pub image_id: u64,
    pub file_name: String,
    pub folder: String,
    pub path: String,
    pub format: String,
    pub size: u64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub excluded: bool,
    pub last_used_at: Option<i64>,
    pub missing: bool,
}

#[derive(Serialize, Clone)]
pub struct ImagePage {
    pub total: usize,
    pub items: Vec<ImageItem>,
}

#[derive(Serialize, Clone)]
pub struct FolderSummary {
    pub folder: String,
    pub depth: u32,
    /// Included images directly inside this folder.
    pub image_count: usize,
    /// Included images inside this folder and all subfolders.
    pub total_count: usize,
    pub excluded: bool,
}

/// Build the full state snapshot that the UI reads from `get_status` and from
/// `state-changed` events.
pub fn status_snapshot(app: &AppHandle) -> StatusSnapshot {
    let state = app.state::<AppState>();
    let settings = lock(&state.settings).clone();
    let manually_paused = *lock(&state.is_paused);
    let fullscreen = settings.pause_on_fullscreen && crate::fullscreen::is_fullscreen_active();
    let on_battery = settings.pause_on_battery && crate::power::is_on_battery();
    let (summary, has_images) = {
        let library = lock(&state.library);
        let summary = library.summary(&settings);
        let has_images = library.has_included(&settings);
        (summary, has_images)
    };
    let rotation = rotation_state(&settings, manually_paused, fullscreen, on_battery, has_images);
    let last_success = state
        .db
        .get_meta("last_applied_at")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or_else(|| {
            let elapsed = lock(&state.last_change).elapsed().as_secs() as i64;
            chrono::Utc::now().timestamp() - elapsed
        });
    let next = if rotation == RotationState::Active {
        Some(next_change_at(last_success, settings.interval_minutes))
    } else {
        None
    };
    let current = lock(&state.current).as_ref().map(|c| CurrentInfo {
        image_id: c.image_id,
        path: c.path.clone(),
        file_name: c.file_name.clone(),
        folder: c.folder.clone(),
        applied_at: c.applied_at,
        mode: c.mode,
        strategy: c.strategy,
    });
    let active_profile = if settings.context_rules_enabled {
        Some(profile_label(Some(active_profile(&settings, chrono::Local::now()))).to_string())
    } else {
        None
    };
    let last_error = lock(&state.last_error).clone();
    StatusSnapshot {
        current,
        rotation_state: rotation,
        next_change_at: next,
        active_profile,
        last_error,
        library: summary,
    }
}

/// Tell the frontend that state changed. One event, no polling.
pub fn emit_state(app: &AppHandle) {
    let snapshot = status_snapshot(app);
    if let Err(err) = app.emit("state-changed", snapshot) {
        logging::warn(format!("could not emit state-changed: {err}"));
    }
}

/// Scan the active root folder, store the library, prune bags to the new
/// pool, and emit the new state.
pub fn rescan_library_inner(app: &AppHandle) -> Result<LibrarySummary, String> {
    let state = app.state::<AppState>();
    let settings = lock(&state.settings).clone();
    let pool = active_pool(&settings, chrono::Local::now());
    if pool.is_empty() {
        // No folder is selected (or the profile folder is empty). Clear the
        // cached library so old counts and previews do not stay visible.
        let library = Library::empty(&settings.folder_path);
        if let Err(err) = state.db.replace_library(&library.to_stored()) {
            logging::warn(format!("could not cache library: {err}"));
        }
        for key in ["bag:Global", "bag:Hierarchical"] {
            let _ = state.db.save_bag(key, &[]);
        }
        let _ = state.db.delete_meta("redo_stack");
        *lock(&state.library) = library;
        emit_state(app);
        return Ok(lock(&state.library).summary(&settings));
    }
    *lock(&state.scan_running) = true;
    let outcome = scanner::scan(Path::new(&pool));
    let library = Library::from_outcome(outcome);
    if let Err(err) = state.db.replace_library(&library.to_stored()) {
        logging::warn(format!("could not cache library: {err}"));
    }
    let ids = library.included_ids(&settings);
    for key in ["bag:Global", "bag:Hierarchical"] {
        let bag = state.db.load_bag(key);
        if !bag.is_empty() {
            let pruned: Vec<u64> = bag.into_iter().filter(|id| ids.contains(id)).collect();
            if let Err(err) = state.db.save_bag(key, &pruned) {
                logging::warn(format!("could not prune bag {key}: {err}"));
            }
        }
    }
    let summary = library.summary(&settings);
    *lock(&state.library) = library;
    *lock(&state.scan_running) = false;
    emit_state(app);
    Ok(summary)
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> AppSettings {
    lock(&state.settings).clone()
}

#[tauri::command(async)]
pub fn save_settings(
    app: AppHandle,
    new_settings: AppSettings,
) -> Result<LibrarySummary, String> {
    new_settings.validate()?;
    let state = app.state::<AppState>();
    let roots_changed;
    let style_changed;
    {
        let mut settings = lock(&state.settings);
        roots_changed = settings.folder_path != new_settings.folder_path
            || settings.work_folder != new_settings.work_folder
            || settings.personal_folder != new_settings.personal_folder
            || settings.context_rules_enabled != new_settings.context_rules_enabled;
        style_changed = settings.wallpaper_style != new_settings.wallpaper_style;
        let exclusions_changed = settings.excluded_images != new_settings.excluded_images
            || settings.excluded_folders != new_settings.excluded_folders;
        if roots_changed || exclusions_changed {
            let _ = state.db.clear_bags();
            let _ = state.db.delete_meta("redo_stack");
            lock(&state.failed_images).clear();
        }
        *settings = new_settings.clone();
    }

    use tauri_plugin_autostart::ManagerExt;
    let autolaunch = app.autolaunch();
    if new_settings.autostart {
        if let Err(err) = autolaunch.enable() {
            logging::warn(format!("could not enable autostart: {err}"));
        }
    } else if let Err(err) = autolaunch.disable() {
        logging::warn(format!("could not disable autostart: {err}"));
    }

    save_settings_to_disk(&app, &new_settings)?;

    if roots_changed {
        let _ = rescan_library_inner(&app)?;
    } else {
        emit_state(&app);
    }

    // A new fit style must show on the wallpaper that is on the desktop now,
    // not only after the next rotation.
    if style_changed {
        apply_style_to_current(&app, new_settings.wallpaper_style);
    }

    let state = app.state::<AppState>();
    let settings = lock(&state.settings).clone();
    let summary = lock(&state.library).summary(&settings);
    Ok(summary)
}

/// Re-apply the current wallpaper with `style` so a style change is visible at
/// once. Does not record history and does not reset the rotation timer.
fn apply_style_to_current(app: &AppHandle, style: WallpaperStyle) {
    let state = app.state::<AppState>();
    let Some(path) = lock(&state.current).as_ref().map(|c| c.path.clone()) else {
        return;
    };
    if !Path::new(&path).exists() {
        logging::warn(format!(
            "could not apply the new fit style: wallpaper file is missing: {path}"
        ));
        return;
    }
    match crate::wallpaper::set_wallpaper(&path, style) {
        Ok(()) => logging::info(format!("wallpaper style applied to current wallpaper: {style:?}")),
        Err(err) => logging::warn(format!("could not apply the new fit style: {err}")),
    }
}

#[tauri::command]
pub fn get_status(app: AppHandle) -> StatusSnapshot {
    status_snapshot(&app)
}

#[tauri::command(async)]
pub fn next_wallpaper(app: AppHandle) -> bool {
    advance_wallpaper(&app, true)
}

#[tauri::command(async)]
pub fn previous_wallpaper(app: AppHandle) -> bool {
    restore_previous_wallpaper(&app)
}

#[tauri::command(async)]
pub fn change_now(app: AppHandle) -> bool {
    advance_wallpaper(&app, true)
}

#[tauri::command]
pub fn set_paused(app: AppHandle, paused: bool) -> bool {
    scheduler_set_paused(&app, paused)
}

#[tauri::command(async)]
pub fn reset_shuffle_cycle(app: AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    selector::reset_cycle(&state)?;
    logging::info("shuffle cycle reset by user");
    emit_state(&app);
    Ok(())
}

#[tauri::command(async)]
pub fn rescan_library(app: AppHandle) -> Result<LibrarySummary, String> {
    rescan_library_inner(&app)
}

#[tauri::command]
pub fn get_library_summary(app: AppHandle) -> LibrarySummary {
    let state = app.state::<AppState>();
    let settings = lock(&state.settings).clone();
    let summary = lock(&state.library).summary(&settings);
    summary
}

/// Filter, sort, and paginate the library for the Collection view.
pub fn query_images(
    library: &Library,
    settings: &AppSettings,
    recent: &HashMap<u64, i64>,
    query: &ImageQuery,
) -> ImagePage {
    let search = query
        .search
        .as_ref()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty());
    let folder_filter = query
        .folder
        .as_ref()
        .map(|f| f.trim_matches('/').to_string())
        .filter(|f| !f.is_empty());

    let mut rows: Vec<&ImageEntry> = library
        .images
        .iter()
        .filter(|img| {
            let excluded = library.is_excluded(img, settings);
            if query.only_excluded && !excluded {
                return false;
            }
            if let Some(needle) = &search {
                let in_name = img.file_name.to_lowercase().contains(needle);
                let in_folder = img.folder.to_lowercase().contains(needle);
                if !in_name && !in_folder {
                    return false;
                }
            }
            if let Some(folder) = &folder_filter {
                let matches = if query.recursive {
                    img.folder == *folder || img.folder.starts_with(&format!("{folder}/"))
                } else {
                    img.folder == *folder
                };
                if !matches {
                    return false;
                }
            }
            true
        })
        .collect();

    match query.sort {
        ImageSort::Name => rows.sort_by(|a, b| {
            a.path
                .to_lowercase()
                .cmp(&b.path.to_lowercase())
                .then_with(|| a.path.cmp(&b.path))
        }),
        ImageSort::Recent => rows.sort_by(|a, b| {
            let ra = recent.get(&a.id).copied();
            let rb = recent.get(&b.id).copied();
            match (ra, rb) {
                (Some(x), Some(y)) => y.cmp(&x),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            }
            .then_with(|| {
                a.path
                    .to_lowercase()
                    .cmp(&b.path.to_lowercase())
                    .then_with(|| a.path.cmp(&b.path))
            })
        }),
    }

    let total = rows.len();
    let limit = query.limit.clamp(1, 200);
    let items = rows
        .into_iter()
        .skip(query.offset)
        .take(limit)
        .map(|img| {
            let dims = crate::thumbs::dimensions(img);
            ImageItem {
                image_id: img.id,
                file_name: img.file_name.clone(),
                folder: img.folder.clone(),
                path: img.path.clone(),
                format: img.format.clone(),
                size: img.size,
                width: dims.map(|d| d.0),
                height: dims.map(|d| d.1),
                excluded: library.is_excluded(img, settings),
                last_used_at: recent.get(&img.id).copied(),
                missing: !Path::new(&img.path).exists(),
            }
        })
        .collect();
    ImagePage { total, items }
}

#[tauri::command(async)]
pub fn list_images(app: AppHandle, query: ImageQuery) -> ImagePage {
    let state = app.state::<AppState>();
    let settings = lock(&state.settings).clone();
    let recent = history::recent_used(&state.db);
    let library = lock(&state.library);
    query_images(&library, &settings, &recent, &query)
}

#[tauri::command(async)]
pub fn get_folders(app: AppHandle) -> Vec<FolderSummary> {
    let state = app.state::<AppState>();
    let settings = lock(&state.settings).clone();
    let library = lock(&state.library);
    // One pass over the images instead of one pass per folder.
    let mut counts: HashMap<String, (usize, usize)> = HashMap::new();
    for img in library
        .images
        .iter()
        .filter(|img| !library.is_excluded(img, &settings))
    {
        counts.entry(img.folder.clone()).or_default().0 += 1;
        let mut prefix = String::new();
        for part in img.folder.split('/') {
            if !prefix.is_empty() {
                prefix.push('/');
            }
            prefix.push_str(part);
            counts.entry(prefix.clone()).or_default().1 += 1;
        }
    }
    library
        .folders
        .iter()
        .map(|folder| {
            let (direct, total) = counts.get(folder).copied().unwrap_or((0, 0));
            FolderSummary {
                folder: folder.clone(),
                depth: folder.split('/').count() as u32,
                image_count: direct,
                total_count: total,
                excluded: Library::folder_excluded(folder, &settings),
            }
        })
        .collect()
}

#[tauri::command(async)]
pub fn set_image_excluded(
    app: AppHandle,
    image_id: String,
    excluded: bool,
) -> Result<LibrarySummary, String> {
    let image_id = crate::ids::parse(&image_id)?;
    let state = app.state::<AppState>();
    let settings = {
        let mut settings = lock(&state.settings);
        if excluded {
            if !settings.excluded_images.contains(&image_id) {
                settings.excluded_images.push(image_id);
            }
        } else {
            settings.excluded_images.retain(|id| *id != image_id);
        }
        settings.clone()
    };
    save_settings_to_disk(&app, &settings)?;
    let _ = state.db.clear_bags();
    let _ = state.db.delete_meta("redo_stack");
    lock(&state.failed_images).clear();
    emit_state(&app);
    let summary = lock(&state.library).summary(&settings);
    Ok(summary)
}

#[tauri::command(async)]
pub fn set_folder_excluded(
    app: AppHandle,
    folder: String,
    recursive: bool,
    excluded: bool,
) -> Result<LibrarySummary, String> {
    let folder = folder.trim_matches('/').to_string();
    if folder.is_empty() {
        return Err("the root folder cannot be excluded".to_string());
    }
    let state = app.state::<AppState>();
    let settings = {
        let mut settings = lock(&state.settings);
        settings.excluded_folders.retain(|rule| rule.folder != folder);
        if excluded {
            settings.excluded_folders.push(FolderExclusion {
                folder: folder.clone(),
                recursive,
            });
        }
        settings.clone()
    };
    save_settings_to_disk(&app, &settings)?;
    let _ = state.db.clear_bags();
    let _ = state.db.delete_meta("redo_stack");
    lock(&state.failed_images).clear();
    logging::info(format!(
        "folder exclusion changed: {folder} (recursive={recursive}, excluded={excluded})"
    ));
    emit_state(&app);
    let summary = lock(&state.library).summary(&settings);
    Ok(summary)
}

#[tauri::command]
pub fn list_history(state: State<'_, AppState>, limit: usize, offset: usize) -> Vec<HistoryEntry> {
    history::list(&state.db, limit.min(500), offset)
}

#[tauri::command(async)]
pub fn clear_history(app: AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    history::clear(&state.db)?;
    emit_state(&app);
    Ok(())
}

/// Apply the image of a history row again. Returns false when the image is
/// missing or cannot be applied.
#[tauri::command(async)]
pub fn apply_history(app: AppHandle, id: i64) -> bool {
    let state = app.state::<AppState>();
    match history::find(&state.db, id) {
        Some(entry) => apply_explicit(&app, entry.image_id),
        None => false,
    }
}

/// Set a specific image from the Collection as the wallpaper right now.
/// Records history and restarts the rotation timer, like picking it in History.
#[tauri::command(async)]
pub fn apply_image(app: AppHandle, image_id: String) -> Result<bool, String> {
    let id = crate::ids::parse(&image_id)?;
    let applied = apply_explicit(&app, id);
    if applied {
        logging::info(format!("wallpaper set from collection: image {id}"));
    }
    Ok(applied)
}

fn library_image(app: &AppHandle, image_id: u64) -> Result<ImageEntry, String> {
    let state = app.state::<AppState>();
    let image = lock(&state.library).find(image_id).cloned();
    image.ok_or_else(|| format!("image {image_id} is not in the library"))
}

#[tauri::command(async)]
pub fn open_in_viewer(app: AppHandle, image_id: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let image = library_image(&app, crate::ids::parse(&image_id)?)?;
    if !Path::new(&image.path).exists() {
        return Err(format!("file is missing: {}", image.path));
    }
    app.opener()
        .open_path(image.path.clone(), None::<&str>)
        .map_err(|e| format!("could not open {}: {e}", image.path))
}

#[tauri::command(async)]
pub fn reveal_in_explorer(app: AppHandle, image_id: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let image = library_image(&app, crate::ids::parse(&image_id)?)?;
    app.opener()
        .reveal_item_in_dir(&image.path)
        .map_err(|e| format!("could not show {} in Explorer: {e}", image.path))
}

#[tauri::command(async)]
pub fn copy_image_path(app: AppHandle, image_id: String) -> Result<(), String> {
    let image = library_image(&app, crate::ids::parse(&image_id)?)?;
    let mut clipboard =
        arboard::Clipboard::new().map_err(|e| format!("clipboard is not available: {e}"))?;
    clipboard
        .set_text(image.path.clone())
        .map_err(|e| format!("could not copy path: {e}"))
}

#[tauri::command]
pub async fn select_folder(app: AppHandle) -> Result<Option<String>, String> {
    let folder = app.dialog().file().blocking_pick_folder();
    Ok(folder.map(|f| f.to_string()))
}

#[tauri::command(async)]
pub fn set_force_mode(app: AppHandle, mode: Option<Profile>) -> Result<(), String> {
    let state = app.state::<AppState>();
    let settings = {
        let mut settings = lock(&state.settings);
        settings.force_mode = mode;
        settings.clone()
    };
    let _ = state.db.clear_bags();
    let _ = state.db.delete_meta("redo_stack");
    lock(&state.failed_images).clear();
    logging::info(format!(
        "profile override: {}",
        profile_label(mode)
    ));
    save_settings_to_disk(&app, &settings)?;
    emit_state(&app);
    Ok(())
}

/// Frontend errors are appended to the same log file as the backend ones
/// instead of a stray `frontend_error.log` next to the working directory, which
/// nobody could find.
#[tauri::command(async)]
pub fn log_error(msg: String) {
    logging::error(format!("frontend: {msg}"));
}

/// Reveal the log file in the system file manager and return its path.
#[tauri::command(async)]
pub fn open_log_file(app: AppHandle) -> Result<String, String> {
    use tauri_plugin_opener::OpenerExt;
    let path = logging::log_path().to_path_buf();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    logging::info(format!("opening log file at {}", path.display()));
    app.opener()
        .reveal_item_in_dir(&path)
        .map_err(|err| format!("could not open {}: {err}", path.display()))?;
    Ok(path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scanner;

    fn fixture(name: &str) -> (Library, AppSettings) {
        let root = std::env::temp_dir().join(format!(
            "wallshift-cmd-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        for file in [
            "Anime/Naruto/Kakashi.jpg",
            "Anime/Naruto/Sasuke.png",
            "Anime/One Piece/Luffy.webp",
            "Cars/BMW/M3.jpg",
            "root.jpg",
        ] {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"x").unwrap();
        }
        (
            Library::from_outcome(scanner::scan(&root)),
            AppSettings::default(),
        )
    }

    fn query(limit: usize, offset: usize) -> ImageQuery {
        ImageQuery {
            search: None,
            folder: None,
            recursive: false,
            sort: ImageSort::Name,
            only_excluded: false,
            limit,
            offset,
        }
    }

    #[test]
    fn image_query_filters_search_folder_sort_and_pagination() {
        let (library, settings) = fixture("query");
        let recent: HashMap<u64, i64> = HashMap::new();

        let page = query_images(&library, &settings, &recent, &query(60, 0));
        assert_eq!(page.total, 5);
        assert_eq!(page.items.len(), 5);
        let names: Vec<&str> = page.items.iter().map(|i| i.file_name.as_str()).collect();
        assert_eq!(
            names,
            vec!["Kakashi.jpg", "Sasuke.png", "Luffy.webp", "M3.jpg", "root.jpg"]
        );

        // Search matches file name and folder case-insensitively.
        let mut q = query(60, 0);
        q.search = Some("naruto".into());
        assert_eq!(query_images(&library, &settings, &recent, &q).total, 2);
        q.search = Some("BMW".into());
        let by_folder = query_images(&library, &settings, &recent, &q);
        assert_eq!(by_folder.total, 1);
        assert_eq!(by_folder.items[0].file_name, "M3.jpg");

        // Folder filter non-recursive vs recursive.
        let mut q = query(60, 0);
        q.folder = Some("Anime".into());
        assert_eq!(query_images(&library, &settings, &recent, &q).total, 0);
        q.recursive = true;
        assert_eq!(query_images(&library, &settings, &recent, &q).total, 3);

        // Pagination keeps total as the filtered count.
        let mut q = query(2, 0);
        q.search = Some("anime".into());
        let first = query_images(&library, &settings, &recent, &q);
        assert_eq!(first.total, 3);
        assert_eq!(first.items.len(), 2);
        q.offset = 2;
        let second = query_images(&library, &settings, &recent, &q);
        assert_eq!(second.total, 3);
        assert_eq!(second.items.len(), 1);

        // Recent sort: used images first (newest first), never used last.
        let luffy = library
            .images
            .iter()
            .find(|i| i.file_name == "Luffy.webp")
            .unwrap()
            .id;
        let m3 = library
            .images
            .iter()
            .find(|i| i.file_name == "M3.jpg")
            .unwrap()
            .id;
        let mut recent = HashMap::new();
        recent.insert(luffy, 100);
        recent.insert(m3, 300);
        let mut q = query(60, 0);
        q.sort = ImageSort::Recent;
        let page = query_images(&library, &settings, &recent, &q);
        assert_eq!(page.items[0].file_name, "M3.jpg");
        assert_eq!(page.items[1].file_name, "Luffy.webp");
        assert_eq!(page.items[0].last_used_at, Some(300));
        let tail = &page.items[2..];
        assert!(tail.iter().all(|i| i.last_used_at.is_none()));
    }
}
