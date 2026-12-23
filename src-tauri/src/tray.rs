use crate::logging;
use crate::scheduler::{advance_wallpaper, restore_previous_wallpaper, set_paused};
use crate::state::{lock, AppState};
use std::sync::OnceLock;
use std::thread;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, Wry,
};

/// The Pause/Resume item, so its text can follow the rotation state.
static TOGGLE_ITEM: OnceLock<MenuItem<Wry>> = OnceLock::new();

/// Update the tray toggle label to match whether rotation is paused.
pub fn update_toggle_label(paused: bool) {
    if let Some(item) = TOGGLE_ITEM.get() {
        let _ = item.set_text(if paused {
            "Resume Rotation"
        } else {
            "Pause Rotation"
        });
    }
}

/// Run a wallpaper action on a worker thread.
///
/// Tray and menu callbacks are delivered on the Tauri main thread. Applying a
/// wallpaper there used to broadcast a blocking system message from the UI
/// thread itself, which left the window unresponsive and the wallpaper
/// unchanged until the app was restarted.
fn run_off_main_thread(name: &str, task: impl FnOnce() + Send + 'static) {
    if let Err(err) = thread::Builder::new()
        .name(format!("wallshift-{name}"))
        .spawn(task)
    {
        logging::error(format!("could not spawn {name} task: {err}"));
    }
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
        return;
    }
    // Closing the window destroyed it together with its WebView2 processes.
    // Recreate it on a worker thread (creating a webview on the main thread
    // inside an event handler can deadlock on Windows).
    let app = app.clone();
    run_off_main_thread("open", move || {
        if let Err(err) = crate::create_main_window(&app, true) {
            logging::error(format!("could not open main window: {err}"));
        }
    });
}

pub fn create_tray(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let open_i = MenuItem::with_id(app, "open", "Open WallShift", true, None::<&str>)?;
    let next_i = MenuItem::with_id(app, "next", "Next Wallpaper", true, None::<&str>)?;
    let previous_i = MenuItem::with_id(app, "previous", "Previous Wallpaper", true, None::<&str>)?;
    let change_i = MenuItem::with_id(app, "change_now", "Change Now", true, None::<&str>)?;
    let toggle_i = MenuItem::with_id(app, "toggle", "Pause Rotation", true, None::<&str>)?;
    let settings_i = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
    let quit_i = MenuItem::with_id(app, "quit", "Exit", true, None::<&str>)?;
    let _ = TOGGLE_ITEM.set(toggle_i.clone());

    let menu = Menu::with_items(
        app,
        &[
            &open_i,
            &next_i,
            &previous_i,
            &change_i,
            &toggle_i,
            &settings_i,
            &quit_i,
        ],
    )?;

    let icon = app.default_window_icon().cloned();
    if let Some(icon) = icon {
        TrayIconBuilder::with_id("main-tray")
            .icon(icon)
            .tooltip("WallShift")
            .menu(&menu)
            .show_menu_on_left_click(false)
            .on_menu_event(|app, event| match event.id.as_ref() {
                "open" | "settings" => show_main_window(app),
                "next" | "change_now" => {
                    let app = app.clone();
                    run_off_main_thread("next", move || {
                        advance_wallpaper(&app, true);
                    });
                }
                "previous" => {
                    let app = app.clone();
                    run_off_main_thread("previous", move || {
                        restore_previous_wallpaper(&app);
                    });
                }
                "toggle" => {
                    let paused = {
                        let state = app.state::<AppState>();
                        let value = *lock(&state.is_paused);
                        value
                    };
                    set_paused(app, !paused);
                }
                "quit" => {
                    logging::info("exit requested from tray");
                    app.exit(0);
                }
                _ => {}
            })
            .on_tray_icon_event(|tray, event| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                {
                    show_main_window(tray.app_handle());
                }
            })
            .build(app)?;
        Ok(())
    } else {
        Err("No default window icon available for tray".into())
    }
}
