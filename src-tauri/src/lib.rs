mod commands;
mod context;
mod db;
mod library;
mod fullscreen;
mod history;
mod ids;
mod logging;
mod memory;
mod paths;
mod power;
mod protocol;
mod random;
mod selector;
mod scanner;
mod scheduler;
mod settings;
mod state;
mod svg;
mod thumbs;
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
        .plugin(tauri_plugin_opener::init())
        .register_uri_scheme_protocol(protocol::SCHEME, |ctx, request| {
            let (status, content_type, body) = protocol::handle(ctx.app_handle(), request.uri().path());
            tauri::http::Response::builder()
                .status(status)
                .header("Content-Type", content_type)
                .header("Access-Control-Allow-Origin", "*")
                .header("Cache-Control", "no-store")
                .body(body)
                .unwrap_or_else(|_| tauri::http::Response::new(Vec::new()))
        })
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
            commands::change_now,
            commands::set_paused,
            commands::reset_shuffle_cycle,
            commands::rescan_library,
            commands::get_library_summary,
            commands::list_images,
            commands::get_folders,
            commands::set_image_excluded,
            commands::set_folder_excluded,
            commands::list_history,
            commands::clear_history,
            commands::apply_history,
            commands::apply_image,
            commands::open_in_viewer,
            commands::reveal_in_explorer,
            commands::copy_image_path,
            commands::select_folder,
            commands::set_force_mode,
            commands::open_log_file,
            commands::log_error,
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

            // Scan in the background so startup is not blocked by a big
            // folder tree.
            let scan_handle = app.handle().clone();
            let spawn_result = std::thread::Builder::new()
                .name("wallshift-startup-scan".to_string())
                .spawn(move || {
                    let folder = {
                        let state = scan_handle.state::<AppState>();
                        let folder = state::lock(&state.settings).folder_path.clone();
                        folder
                    };
                    if !folder.is_empty() {
                        if let Err(err) = commands::rescan_library_inner(&scan_handle) {
                            logging::error(format!("startup scan failed: {err}"));
                        }
                    }
                });
            if let Err(err) = spawn_result {
                logging::error(format!("could not start scan thread: {err}"));
            }

            let args: Vec<String> = std::env::args().collect();
            if !args.contains(&"--autostart".to_string()) {
                if let Err(err) = create_main_window(app.handle(), true) {
                    logging::error(format!("could not create main window: {err}"));
                }
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                // Close to tray: destroy the window and its WebView2 processes
                // instead of keeping them hidden. The tray Open item creates
                // the window again. This keeps memory near zero in the tray.
                api.prevent_close();
                if let Some(webview) = window.app_handle().get_webview_window(window.label()) {
                    if let Err(err) = webview.destroy() {
                        logging::error(format!("could not destroy window: {err}"));
                    }
                }
                crate::memory::trim_working_set();
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|_app, event| {
            // The window is destroyed while the app stays in the tray, so there
            // are moments with no open windows. Do not exit on that.
            if let tauri::RunEvent::ExitRequested { api, code: None, .. } = event {
                api.prevent_exit();
            }
        });
}

/// Create the main window. Called at start (normal launch) and from the tray
/// after the window was destroyed by closing it.
pub fn create_main_window(
    app: &tauri::AppHandle,
    show: bool,
) -> tauri::Result<tauri::WebviewWindow> {
    let window = tauri::WebviewWindowBuilder::new(
        app,
        "main",
        tauri::WebviewUrl::App("index.html".into()),
    )
    .title("WallShift")
    .inner_size(1120.0, 720.0)
    .min_inner_size(960.0, 640.0)
    .resizable(true)
    .visible(false)
    .additional_browser_args(BROWSER_ARGS)
    .build()?;
    if show {
        let _ = window.show();
        let _ = window.set_focus();
    }
    Ok(window)
}

/// WebView2 flags that keep CPU and memory low for a small tray app: no GPU
/// process, a single renderer process, and no background sync or update work.
/// The default wry flags must be repeated because setting this replaces them.
const BROWSER_ARGS: &str = "--disable-gpu --renderer-process-limit=1 --disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --disable-background-networking --disable-sync --disable-default-apps --no-first-run --disable-extensions --disable-component-update";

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
