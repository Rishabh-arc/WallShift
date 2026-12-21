use crate::db::Db;
use crate::library::Library;
use crate::settings::{AppSettings, FolderStrategy, RotationMode};
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

/// The wallpaper that is on the desktop right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentWallpaper {
    pub image_id: u64,
    pub path: String,
    pub file_name: String,
    pub folder: String,
    pub applied_at: i64,
    pub mode: RotationMode,
    pub strategy: Option<FolderStrategy>,
}

/// Shared app state. Every field is plain data behind its own mutex.
pub struct AppState {
    pub settings: Mutex<AppSettings>,
    pub db: Db,
    pub library: Mutex<Library>,
    pub current: Mutex<Option<CurrentWallpaper>>,
    pub is_paused: Mutex<bool>,
    pub is_fullscreen_paused: Mutex<bool>,
    pub is_battery_paused: Mutex<bool>,
    /// When the wallpaper last changed successfully (shared across threads).
    pub last_change: Mutex<Instant>,
    /// Wallpaper IDs that could not be applied this session, so an unusable
    /// file is not picked again on every tick.
    pub failed_images: Mutex<Vec<u64>>,
    /// Last wallpaper failure, surfaced to the UI so errors are not invisible.
    pub last_error: Mutex<Option<String>>,
    /// True while a background scan is running.
    pub scan_running: Mutex<bool>,
}

impl AppState {
    pub fn new(
        settings: AppSettings,
        db: Db,
        library: Library,
        current: Option<CurrentWallpaper>,
        last_change: Instant,
    ) -> AppState {
        AppState {
            settings: Mutex::new(settings),
            db,
            library: Mutex::new(library),
            current: Mutex::new(current),
            is_paused: Mutex::new(false),
            is_fullscreen_paused: Mutex::new(false),
            is_battery_paused: Mutex::new(false),
            last_change: Mutex::new(last_change),
            failed_images: Mutex::new(Vec::new()),
            last_error: Mutex::new(None),
            scan_running: Mutex::new(false),
        }
    }
}

/// Lock a mutex, recovering its data even if a previous holder panicked.
///
/// With the usual `.lock().unwrap()` a single panic poisons the mutex and every
/// later lock panics too, turning one recoverable error into a permanently dead
/// app that only a restart could fix. Everything stored here is independent
/// plain data (settings, paths, timestamps) with no invariant that a panic
/// could leave half-updated, so using the inner value is safe.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}
