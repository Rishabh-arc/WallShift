use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

use crate::context::{active_profile, profile_label, Profile};
use crate::history::{self, HistoryEntry};
use crate::library::{same_root, LibrarySummary};
use crate::logging;
use crate::scheduler::{advance_wallpaper, apply_explicit, restore_previous_wallpaper};
use crate::settings::{save_settings as save_settings_to_disk, AppSettings, FolderStrategy, RotationMode};
use crate::scheduler::{next_change_at, rotation_state, RotationState};
use crate::state::{lock, AppState};

#[derive(Serialize)]
pub struct AppStatus {
    pub current_image: Option<String>,
    pub total_images: usize,
    pub is_paused: bool,
    pub paused_fullscreen: bool,
    pub time_remaining: u64,
    pub can_previous: bool,
    pub active_profile: String,
    /// Last wallpaper failure, so the UI can show it instead of failing silently.
    pub last_error: Option<String>,
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> AppSettings {
    lock(&state.settings).clone()
}

#[tauri::command(async)]
pub fn save_settings(app: AppHandle, new_settings: AppSettings) -> Result<(), String> {
    new_settings.validate()?;
    let state = app.state::<AppState>();
    {
        let mut settings = lock(&state.settings);
        let roots_changed = settings.folder_path != new_settings.folder_path
            || settings.work_folder != new_settings.work_folder
            || settings.personal_folder != new_settings.personal_folder
            || settings.context_rules_enabled != new_settings.context_rules_enabled;
        let exclusions_changed = settings.excluded_images != new_settings.excluded_images
            || settings.excluded_folders != new_settings.excluded_folders;
        if roots_changed || exclusions_changed {
            let _ = state.db.clear_bags();
            let _ = state.db.delete_meta("redo_stack");
            // Folders changed: forget which files previously failed.
            lock(&state.failed_images).clear();
        }
        if roots_changed {
            let new_root = new_settings.folder_path.clone();
            if !lock(&state.library).root.as_os_str().is_empty()
                && !same_root(&lock(&state.library).root, std::path::Path::new(&new_root))
            {
                *lock(&state.library) = crate::library::Library::empty(&new_root);
            }
        }
        *settings = new_settings.clone();
    }

    use tauri_plugin_autostart::ManagerExt;
    let autolaunch = app.autolaunch();
    if new_settings.autostart {
        let _ = autolaunch.enable();
    } else {
        let _ = autolaunch.disable();
    }
    save_settings_to_disk(&app, &new_settings)
}

#[derive(Serialize, Clone)]
pub struct CurrentInfo {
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
        let has_images = !library.included_ids(&settings).is_empty();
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

/// Runs off the main thread (`async`): it touches the file system and the shell
/// notification state.
#[tauri::command(async)]
pub fn get_status(app: AppHandle) -> AppStatus {
    let state = app.state::<AppState>();
    let settings = lock(&state.settings).clone();
    let paused_fullscreen =
        settings.pause_on_fullscreen && crate::fullscreen::is_fullscreen_active();
    *lock(&state.is_fullscreen_paused) = paused_fullscreen;
    let manually_paused = *lock(&state.is_paused);
    let is_paused = manually_paused || paused_fullscreen;
    let current_image = lock(&state.current).as_ref().map(|c| c.path.clone());
    let can_previous = state.db.get_meta("redo_stack").is_some();
    let now = chrono::Local::now();
    let total_images = lock(&state.library).images.len();
    let time_remaining = if is_paused {
        0
    } else {
        let elapsed = lock(&state.last_change).elapsed().as_secs();
        let interval = settings.interval_minutes as u64 * 60;
        interval.saturating_sub(elapsed)
    };
    let last_error = lock(&state.last_error).clone();

    AppStatus {
        current_image,
        total_images,
        is_paused,
        paused_fullscreen,
        time_remaining,
        can_previous,
        active_profile: profile_label(if settings.context_rules_enabled {
            Some(active_profile(&settings, now))
        } else {
            None
        })
        .to_string(),
        last_error,
    }
}

#[tauri::command]
pub fn list_history(state: State<'_, AppState>, limit: usize, offset: usize) -> Vec<HistoryEntry> {
    history::list(&state.db, limit.min(500), offset)
}

#[tauri::command(async)]
pub fn clear_history(app: AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    history::clear(&state.db)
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

/// `async` keeps the blocking wallpaper call off the Tauri main thread, so the
/// window keeps responding while the wallpaper is applied.
#[tauri::command(async)]
pub fn next_wallpaper(app: AppHandle) -> bool {
    advance_wallpaper(&app, true)
}

#[tauri::command(async)]
pub fn previous_wallpaper(app: AppHandle) -> bool {
    restore_previous_wallpaper(&app)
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
    save_settings_to_disk(&app, &settings)
}

#[tauri::command]
pub fn start_drag(app: AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.start_dragging();
    }
}

#[tauri::command]
pub fn resize_window(app: AppHandle, width: f64, height: f64) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_size(tauri::LogicalSize::new(width, height));
    }
}

#[tauri::command]
pub fn hide_window(app: AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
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
pub fn open_log_file() -> Result<String, String> {
    let path = logging::log_path().to_path_buf();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    logging::info(format!("opening log file at {}", path.display()));
    reveal_in_file_manager(&path).map_err(|err| format!("could not open {}: {err}", path.display()))?;
    Ok(path.to_string_lossy().into_owned())
}

#[cfg(target_os = "windows")]
fn reveal_in_file_manager(path: &std::path::Path) -> std::io::Result<()> {
    std::process::Command::new("explorer")
        .arg(format!("/select,{}", path.display()))
        .spawn()
        .map(|_| ())
}

#[cfg(target_os = "macos")]
fn reveal_in_file_manager(path: &std::path::Path) -> std::io::Result<()> {
    std::process::Command::new("open")
        .arg("-R")
        .arg(path)
        .spawn()
        .map(|_| ())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn reveal_in_file_manager(path: &std::path::Path) -> std::io::Result<()> {
    let target = path.parent().unwrap_or(path);
    std::process::Command::new("xdg-open")
        .arg(target)
        .spawn()
        .map(|_| ())
}
