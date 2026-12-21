use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

use crate::context::active_pool;
use crate::fullscreen::is_fullscreen_active;
use crate::library::{same_root, Library};
use crate::logging;
use crate::scanner;
use crate::selector::{self, Selection};
use crate::settings::AppSettings;
use crate::state::{lock, AppState, CurrentWallpaper};
use crate::wallpaper::set_wallpaper;

/// How many different images one rotation tick may try before giving up.
/// One unusable file (corrupt, unsupported format) must not turn the whole
/// tick into a silent no-op.
const MAX_ATTEMPTS: usize = 3;

/// Last state reported to the tray, so a change is logged only once instead of
/// every second.
static LAST_STATE_LABEL: Mutex<Option<String>> = Mutex::new(None);

pub fn start_scheduler(app: AppHandle) {
    thread::spawn(move || loop {
        thread::sleep(Duration::from_secs(1));
        // A panic must never end this thread: previously a single unhandled
        // panic silently stopped all wallpaper changes until the app was
        // restarted, with nothing written anywhere.
        if catch_unwind(AssertUnwindSafe(|| tick(&app))).is_err() {
            logging::error("scheduler tick panicked (see the PANIC entry above)");
        }
    });
}

fn tick(app: &AppHandle) {
    let state = app.state::<AppState>();
    let manually_paused = *lock(&state.is_paused);
    if manually_paused {
        return;
    }

    let settings = lock(&state.settings).clone();
    let fullscreen = settings.pause_on_fullscreen && is_fullscreen_active();
    *lock(&state.is_fullscreen_paused) = fullscreen;
    update_tray_tooltip(app, fullscreen, manually_paused, &settings);
    if fullscreen {
        return;
    }
    if active_pool(&settings, chrono::Local::now()).is_empty() {
        return;
    }

    let elapsed = lock(&state.last_change).elapsed().as_secs();
    if elapsed >= settings.interval_minutes as u64 * 60 {
        advance_wallpaper(app, false);
    }
}

/// Make sure the in-memory library matches `pool`, rescanning when the pool
/// folder (or the profile folder) changed. Returns false when the folder has
/// no images at all.
fn ensure_library(state: &AppState, pool: &str) -> bool {
    let needs_scan = {
        let library = lock(&state.library);
        library.root.as_os_str().is_empty()
            || !same_root(&library.root, Path::new(pool))
            || library.scanned_at == 0
    };
    if needs_scan {
        let outcome = scanner::scan(Path::new(pool));
        let library = Library::from_outcome(outcome);
        if let Err(err) = state.db.replace_library(&library.to_stored()) {
            logging::warn(format!("could not cache library: {err}"));
        }
        *lock(&state.library) = library;
    }
    !lock(&state.library).images.is_empty()
}

/// Apply the next wallpaper.
///
/// Returns `true` when a new wallpaper was applied. Tries up to
/// [`MAX_ATTEMPTS`] different images so one bad file cannot leave the desktop
/// (and the countdown) stuck, and backs off a full interval after a total
/// failure instead of retrying once per second.
pub fn advance_wallpaper(app: &AppHandle, from_manual: bool) -> bool {
    let state = app.state::<AppState>();
    let settings = lock(&state.settings).clone();
    let now = chrono::Local::now();
    let pool = active_pool(&settings, now);
    if pool.is_empty() {
        return false;
    }
    if !ensure_library(&state, &pool) {
        return false;
    }

    if from_manual {
        // Manual Next replays images skipped with Previous first.
        if let Some(selection) = selector::take_redo(&state, &settings) {
            if apply_selection(&state, &selection, false, false) {
                return true;
            }
        }
    }

    let mut tried: Vec<u64> = Vec::new();
    for _ in 0..MAX_ATTEMPTS {
        let Some(selection) = selector::select_next(&state, &settings, &pool, &tried) else {
            break;
        };
        tried.push(selection.image_id);
        if apply_selection(&state, &selection, true, false) {
            return true;
        }
    }

    if !tried.is_empty() {
        let message = format!(
            "no wallpaper could be applied from {pool} ({} candidate(s) tried)",
            tried.len()
        );
        logging::error(&message);
        *lock(&state.last_error) = Some(message);
    }
    // Wait a whole interval before trying again so a bad folder does not become
    // a once-per-second retry loop.
    *lock(&state.last_change) = Instant::now();
    false
}

/// Apply the previous wallpaper (redo stack first, history fallback later).
pub fn restore_previous_wallpaper(app: &AppHandle) -> bool {
    let state = app.state::<AppState>();
    let settings = lock(&state.settings).clone();
    let pool = active_pool(&settings, chrono::Local::now());
    if pool.is_empty() {
        return false;
    }
    if !ensure_library(&state, &pool) {
        return false;
    }
    match selector::select_previous(&state, &settings) {
        Some(selection) => apply_selection(&state, &selection, false, true),
        None => false,
    }
}

/// Apply a specific image now (history reapply, UI actions).
pub fn apply_explicit(app: &AppHandle, image_id: u64) -> bool {
    let state = app.state::<AppState>();
    let settings = lock(&state.settings).clone();
    let pool = active_pool(&settings, chrono::Local::now());
    if pool.is_empty() || !ensure_library(&state, &pool) {
        return false;
    }
    let selection = Selection {
        image_id,
        mode: settings.mode,
        strategy: if settings.mode == crate::settings::RotationMode::Random
            && settings.random_mode == crate::settings::RandomMode::Hierarchical
        {
            Some(settings.folder_strategy)
        } else {
            None
        },
        from_redo: false,
    };
    apply_selection(&state, &selection, false, false)
}

/// Pause or resume automatic rotation. Manual actions still work.
pub fn set_paused(app: &AppHandle, paused: bool) -> bool {
    let state = app.state::<AppState>();
    *lock(&state.is_paused) = paused;
    logging::info(if paused {
        "rotation paused by user"
    } else {
        "rotation resumed by user"
    });
    true
}

/// Apply one selected image and update state. Returns false without touching
/// the timer when the image could not be applied, so the caller can try
/// another candidate.
fn apply_selection(
    state: &AppState,
    selection: &Selection,
    fresh_selection: bool,
    push_current_to_redo: bool,
) -> bool {
    let Some(image) = lock(&state.library).find(selection.image_id).cloned() else {
        return false;
    };
    if !Path::new(&image.path).exists() {
        let message = format!("wallpaper file is missing: {}", image.path);
        logging::error(&message);
        *lock(&state.last_error) = Some(message);
        return false;
    }
    if let Err(err) = set_wallpaper(&image.path) {
        let message = format!("failed to apply wallpaper {}: {err}", image.path);
        logging::error(&message);
        *lock(&state.last_error) = Some(message);
        let mut failed = lock(&state.failed_images);
        if !failed.contains(&image.id) {
            failed.push(image.id);
        }
        return false;
    }

    logging::info(format!("wallpaper applied: {}", image.file_name));

    let current = CurrentWallpaper {
        image_id: image.id,
        path: image.path.clone(),
        file_name: image.file_name.clone(),
        folder: image.folder.clone(),
        applied_at: chrono::Utc::now().timestamp(),
        mode: selection.mode,
        strategy: selection.strategy,
    };
    let previous = lock(&state.current).replace(current.clone());

    // Persist what is on the desktop so a restart restores the same state.
    let _ = state.db.set_meta("current_image_id", &current.image_id.to_string());
    let _ = state.db.set_meta("current_path", &current.path);
    let _ = state.db.set_meta("current_applied_at", &current.applied_at.to_string());
    let _ = state
        .db
        .set_meta("current_mode", crate::history::mode_text(current.mode));
    let _ = state.db.set_meta(
        "current_strategy",
        &crate::history::strategy_text(current.strategy),
    );
    if let Err(err) = crate::history::record(&state.db, &current) {
        logging::warn(format!("could not record history: {err}"));
    }

    if fresh_selection {
        let _ = state.db.delete_meta("redo_stack");
    }
    if push_current_to_redo {
        if let Some(prev) = previous {
            selector::push_redo(state, prev.image_id);
        }
    }
    lock(&state.failed_images).retain(|id| *id != image.id);
    *lock(&state.last_error) = None;
    *lock(&state.last_change) = Instant::now();
    true
}

fn update_tray_tooltip(
    app: &AppHandle,
    fullscreen: bool,
    manually_paused: bool,
    settings: &AppSettings,
) {
    let label = if fullscreen {
        "Paused (fullscreen)"
    } else if manually_paused {
        "Paused"
    } else {
        "Active"
    };
    let profile = if settings.context_rules_enabled {
        crate::context::profile_label(Some(crate::context::active_profile(
            settings,
            chrono::Local::now(),
        )))
    } else {
        "Automatic"
    };
    let text = format!("WallShift — {label} — {profile}");

    // Only touch the tray when the text actually changed: the tray API
    // round-trips to the UI thread, and this used to happen once per second.
    // The transition is also logged, because "rotation stopped" is usually a
    // pause state and that was previously invisible.
    {
        let mut last = lock(&LAST_STATE_LABEL);
        if last.as_deref() == Some(text.as_str()) {
            return;
        }
        logging::info(format!("state changed: {label} — profile {profile}"));
        *last = Some(text.clone());
    }

    if let Some(tray) = app.tray_by_id("main-tray") {
        let _ = tray.set_tooltip(Some(text));
    }
}
