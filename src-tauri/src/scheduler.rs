use serde::Serialize;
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

/// Why rotation is or is not running right now.
#[derive(Clone, Copy, Serialize, PartialEq, Eq, Debug)]
pub enum RotationState {
    Active,
    Paused,
    PausedFullscreen,
    PausedBattery,
    Disabled,
    NoImages,
}

impl RotationState {
    pub fn label(self) -> &'static str {
        match self {
            RotationState::Active => "Active",
            RotationState::Paused => "Paused",
            RotationState::PausedFullscreen => "Paused (fullscreen)",
            RotationState::PausedBattery => "Paused (battery)",
            RotationState::Disabled => "Rotation off",
            RotationState::NoImages => "No wallpapers",
        }
    }
}

/// Decide the rotation state. Manual pause wins over everything, then the
/// automatic-rotation switch, then fullscreen and battery pauses.
pub fn rotation_state(
    settings: &AppSettings,
    manually_paused: bool,
    fullscreen: bool,
    on_battery: bool,
    has_images: bool,
) -> RotationState {
    if manually_paused {
        return RotationState::Paused;
    }
    if !settings.auto_rotate {
        return RotationState::Disabled;
    }
    if fullscreen {
        return RotationState::PausedFullscreen;
    }
    if on_battery {
        return RotationState::PausedBattery;
    }
    if !has_images {
        return RotationState::NoImages;
    }
    RotationState::Active
}

/// Unix time of the next planned change.
pub fn next_change_at(last_change_unix: i64, interval_minutes: u32) -> i64 {
    last_change_unix + interval_minutes as i64 * 60
}

/// Seconds left until the next change, measured from the last success.
/// A clock that moved backwards starts a fresh interval instead of firing a
/// burst of changes.
#[allow(dead_code)]
pub fn remaining_secs(last_success_unix: i64, interval_minutes: u32, now_unix: i64) -> u64 {
    let interval = interval_minutes as i64 * 60;
    if now_unix < last_success_unix {
        return interval.max(0) as u64;
    }
    (interval - (now_unix - last_success_unix)).max(0) as u64
}

/// Last state reported to the tray, so a change is logged only once instead of
/// every second.
static LAST_STATE_LABEL: Mutex<Option<String>> = Mutex::new(None);

pub fn start_scheduler(app: AppHandle) {
    thread::spawn(move || {
        let mut last_tick = Instant::now();
        let mut last_trim = Instant::now();
        loop {
            thread::sleep(Duration::from_secs(1));
            // Release unused pages back to Windows every half minute so the
            // idle app stays small and does not grow over the day.
            if last_trim.elapsed() >= Duration::from_secs(30) {
                last_trim = Instant::now();
                crate::memory::trim_working_set();
            }
            let gap = last_tick.elapsed();
            last_tick = Instant::now();
            let tick_app = app.clone();
            // A panic must never end this thread: previously a single
            // unhandled panic silently stopped all wallpaper changes until the
            // app was restarted, with nothing written anywhere.
            if catch_unwind(AssertUnwindSafe(|| {
                if crate::power::is_wake_gap(gap) {
                    handle_wake(&tick_app);
                } else {
                    tick(&tick_app);
                }
            }))
            .is_err()
            {
                logging::error("scheduler tick panicked (see the PANIC entry above)");
            }
        }
    });
}

/// After sleep or hibernation: restart the timer from now and do at most the
/// one change the next normal tick decides. Never replay missed intervals.
fn handle_wake(app: &AppHandle) {
    let state = app.state::<AppState>();
    *lock(&state.last_change) = Instant::now();
    let now = chrono::Utc::now().timestamp();
    let _ = state.db.set_meta("last_applied_at", &now.to_string());
    logging::info("wake detected; timer restarted");
    crate::commands::emit_state(app);
}

fn tick(app: &AppHandle) {
    let state = app.state::<AppState>();
    let settings = lock(&state.settings).clone();
    let manually_paused = *lock(&state.is_paused);
    let fullscreen = settings.pause_on_fullscreen && is_fullscreen_active();
    let on_battery = settings.pause_on_battery && crate::power::is_on_battery();
    *lock(&state.is_fullscreen_paused) = fullscreen;
    *lock(&state.is_battery_paused) = on_battery;
    let has_images = lock(&state.library).has_included(&settings);
    let rotation = rotation_state(&settings, manually_paused, fullscreen, on_battery, has_images);
    update_tray_tooltip(app, rotation, &settings, manually_paused);
    if rotation != RotationState::Active {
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
    let pool = active_pool(&settings, chrono::Local::now());
    if pool.is_empty() {
        return false;
    }
    if !ensure_library(&state, &pool) {
        crate::commands::emit_state(app);
        return false;
    }

    if from_manual {
        // Manual Next replays images skipped with Previous first.
        if let Some(selection) = selector::take_redo(&state, &settings) {
            if apply_selection(app, &state, &selection, false, false) {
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
        if apply_selection(app, &state, &selection, true, false) {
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
    // a once-per-second retry loop. Manual actions work in every state.
    if !from_manual {
        *lock(&state.last_change) = Instant::now();
    }
    crate::commands::emit_state(app);
    false
}

/// Apply the previous wallpaper (redo stack first, then history).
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
        Some(selection) => apply_selection(app, &state, &selection, false, true),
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
    apply_selection(app, &state, &selection, false, false)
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
    crate::commands::emit_state(app);
    true
}

/// Apply one selected image and update state. Returns false without touching
/// the timer when the image could not be applied, so the caller can try
/// another candidate.
fn apply_selection(
    app: &AppHandle,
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
    let style = lock(&state.settings).wallpaper_style;
    if let Err(err) = set_wallpaper(&image.path, style) {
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
    let _ = state
        .db
        .set_meta("current_image_id", &current.image_id.to_string());
    let _ = state.db.set_meta("current_path", &current.path);
    let _ = state
        .db
        .set_meta("current_applied_at", &current.applied_at.to_string());
    let _ = state
        .db
        .set_meta("current_mode", crate::history::mode_text(current.mode));
    let _ = state.db.set_meta(
        "current_strategy",
        &crate::history::strategy_text(current.strategy),
    );
    let _ = state
        .db
        .set_meta("last_applied_at", &current.applied_at.to_string());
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
    crate::commands::emit_state(app);
    true
}

fn update_tray_tooltip(
    app: &AppHandle,
    rotation: RotationState,
    settings: &AppSettings,
    manually_paused: bool,
) {
    let label = rotation.label();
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

    // The tray item round-trips to the UI thread, so only touch it when the
    // state (and therefore the label) actually changed.
    crate::tray::update_toggle_label(manually_paused);
    if let Some(tray) = app.tray_by_id("main-tray") {
        let _ = tray.set_tooltip(Some(text));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::AppSettings;

    #[test]
    fn rotation_state_prioritises_manual_pause() {
        let settings = AppSettings::default();
        assert_eq!(
            rotation_state(&settings, true, true, true, false),
            RotationState::Paused
        );
    }

    #[test]
    fn rotation_state_reports_fullscreen_battery_and_disabled() {
        let mut settings = AppSettings::default();
        assert_eq!(
            rotation_state(&settings, false, true, false, true),
            RotationState::PausedFullscreen
        );
        assert_eq!(
            rotation_state(&settings, false, false, true, true),
            RotationState::PausedBattery
        );
        assert_eq!(
            rotation_state(&settings, false, false, false, false),
            RotationState::NoImages
        );
        assert_eq!(
            rotation_state(&settings, false, false, false, true),
            RotationState::Active
        );
        settings.auto_rotate = false;
        assert_eq!(
            rotation_state(&settings, false, false, false, true),
            RotationState::Disabled
        );
    }

    #[test]
    fn remaining_secs_resets_on_clock_backwards() {
        assert_eq!(remaining_secs(1000, 15, 900), 900);
        assert_eq!(remaining_secs(1000, 15, 1000), 900);
        assert_eq!(remaining_secs(1000, 15, 1899), 1);
        assert_eq!(remaining_secs(1000, 15, 5000), 0);
    }

    #[test]
    fn next_change_at_adds_interval_minutes() {
        assert_eq!(next_change_at(1000, 15), 1900);
        assert_eq!(next_change_at(1000, 1), 1060);
    }

    #[test]
    fn interval_is_measured_from_last_success() {
        // Last success at 1000; a failed attempt at 1500 changes nothing.
        assert_eq!(remaining_secs(1000, 15, 1600), 300);
    }
}
