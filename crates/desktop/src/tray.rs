use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Runtime};
use tracing::{error, info};

pub const MENU_OPEN_SETTINGS: &str = "open_settings";
pub const MENU_VIEW_HISTORY: &str = "view_history";
pub const MENU_QUIT: &str = "quit";

/// Sets up the desktop system tray icon with context menu:
/// - "Open Settings"
/// - "View History"
/// - "Quit"
///
/// Clicking tray icon toggles the main window visibility.
/// Clicking "Quit" terminates the daemon.
pub fn setup_tray<R: Runtime>(app: &AppHandle<R>) -> Result<(), Box<dyn std::error::Error>> {
    let open_settings =
        MenuItem::with_id(app, MENU_OPEN_SETTINGS, "Open Settings", true, None::<&str>)?;
    let view_history =
        MenuItem::with_id(app, MENU_VIEW_HISTORY, "View History", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, MENU_QUIT, "Quit", true, None::<&str>)?;

    let menu = Menu::with_items(app, &[&open_settings, &view_history, &quit])?;

    let icon_bytes = include_bytes!("../icons/icon.png");
    let icon = tauri::image::Image::from_bytes(icon_bytes)?;

    let _tray = TrayIconBuilder::with_id("main-tray")
        .icon(icon)
        .tooltip("Voice-to-Text Dictation")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            MENU_OPEN_SETTINGS => {
                info!("Tray menu: Open Settings");
                show_or_create_window(app, None);
            }
            MENU_VIEW_HISTORY => {
                info!("Tray menu: View History");
                show_or_create_window(app, Some("history"));
            }
            MENU_QUIT => {
                info!("Tray menu: Quit");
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
                let app = tray.app_handle();
                toggle_window_visibility(app);
            }
        })
        .build(app)?;

    Ok(())
}

/// Shows the main settings/history window without stealing focus on initial boot.
pub fn show_or_create_window<R: Runtime>(app: &AppHandle<R>, section: Option<&str>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();

        if let Some(sec) = section {
            if sec == "history" {
                let _ = window.eval(
                    "if (window.scrollToHistory) { window.scrollToHistory(); } else { const el = document.getElementById('history-panel') || document.querySelector('.card:last-child'); if (el) el.scrollIntoView({ behavior: 'smooth' }); }",
                );
            }
        }
    } else {
        error!("Main window not found in app handle");
    }
}

/// Toggles the main window between shown and hidden.
pub fn toggle_window_visibility<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window("main") {
        if window.is_visible().unwrap_or(false) {
            let _ = window.hide();
        } else {
            let _ = window.show();
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
    }
}
