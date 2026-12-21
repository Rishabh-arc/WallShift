mod commands;
mod context;
mod db;
mod library;
mod fullscreen;
mod history;
mod logging;
mod paths;
mod power;
mod random;
mod selector;
mod scanner;
mod scheduler;
mod settings;
mod state;
mod svg;
mod tray;
mod wallpaper;

use state::AppState;
use std::time::{Duration, Instant};
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Record panics before anything else can fail: without this a background
    // panic killed its thread and left no trace anywhere.
    logging::install_panic_hook();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--autostart"]),
        ))
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::save_settings,
            commands::get_status,
            commands::next_wallpaper,
            commands::previous_wallpaper,
            commands::select_folder,
            commands::log_error,
            commands::hide_window,
            commands::resize_window,
            commands::start_drag,
            commands::set_force_mode,
            commands::open_log_file,
            commands::list_history,
            commands::clear_history,
            commands::apply_history,
        ])
        .setup(|app| {
            let settings = settings::load_settings(app.handle());
            logging::info(format!(
                "WallShift {} starting — mode={:?}, interval={} min, folder={}, context_rules={}, pause_on_fullscreen={}",
                env!("CARGO_PKG_VERSION"),
                settings.mode,
                settings.interval_minutes,
                settings.folder_path,
                settings.context_rules_enabled,
                settings.pause_on_fullscreen,
            ));

            let db = match crate::db::Db::open(&paths::db_path()) {
                Ok(db) => db,
                Err(err) => {
                    logging::error(format!("could not open database: {err}"));
                    let fallback = std::env::temp_dir().join("wallshift-fallback.db");
                    crate::db::Db::open(&fallback).expect("fallback database must open")
                }
            };
            // Reuse the cached library when it belongs to the same root folder;
            // a fresh scan runs in the background after startup (Task 9).
            let library = match db.load_library() {
                Some(stored)
                    if !settings.folder_path.is_empty()
                        && crate::library::same_root(
                            std::path::Path::new(&stored.root),
                            std::path::Path::new(&settings.folder_path),
                        ) =>
                {
                    crate::library::Library::from_stored(stored)
                }
                _ => crate::library::Library::empty(&settings.folder_path),
            };
            let current = restore_current(&db, &library);
            let last_change = restore_last_change(&db);
            logging::info(format!(
                "restored state: {} image(s) cached, current={}",
                library.images.len(),
                current
                    .as_ref()
                    .map(|c| c.file_name.clone())
                    .unwrap_or_else(|| "none".to_string())
            ));
            app.manage(AppState::new(settings, db, library, current, last_change));

            // A tray failure must not take the whole app down with a bare
            // panic and no window, which is what `.expect(...)` used to do.
            if let Err(err) = tray::create_tray(app.handle()) {
                logging::error(format!("failed to create tray icon: {err}"));
            }
            scheduler::start_scheduler(app.handle().clone());

            let args: Vec<String> = std::env::args().collect();
            if !args.contains(&"--autostart".to_string()) {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }

            Ok(())
        })
        .on_window_event(|window, event| match event {
            tauri::WindowEvent::CloseRequested { api, .. } => {
                if let Err(err) = window.hide() {
                    logging::error(format!("could not hide window: {err}"));
                }
                api.prevent_close();
            }
            _ => {}
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

/// Rebuild the current wallpaper from the last saved state.
fn restore_current(
    db: &db::Db,
    library: &library::Library,
) -> Option<state::CurrentWallpaper> {
    let path = db.get_meta("current_path")?;
    let image_id = db
        .get_meta("current_image_id")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or_else(|| scanner::image_id(std::path::Path::new(&path)));
    let cached = library.find(image_id);
    let file_name = std::path::Path::new(&path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.clone());
    let mode = history::parse_mode(&db.get_meta("current_mode").unwrap_or_default());
    let strategy = history::parse_strategy(&db.get_meta("current_strategy").unwrap_or_default());
    Some(state::CurrentWallpaper {
        image_id,
        folder: cached.map(|c| c.folder.clone()).unwrap_or_default(),
        file_name,
        path,
        applied_at: db
            .get_meta("current_applied_at")
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(0),
        mode,
        strategy,
    })
}

/// The timer continues from the last successful change, even across a restart.
/// A timestamp in the future (clock moved back) starts the interval now.
fn restore_last_change(db: &db::Db) -> Instant {
    let last = db
        .get_meta("last_applied_at")
        .and_then(|v| v.parse::<i64>().ok())
        .or_else(|| history::last_applied_at(db));
    match last {
        Some(last) if last > 0 => {
            let elapsed = (chrono::Utc::now().timestamp() - last).max(0) as u64;
            Instant::now()
                .checked_sub(Duration::from_secs(elapsed))
                .unwrap_or_else(Instant::now)
        }
        _ => Instant::now(),
    }
}
