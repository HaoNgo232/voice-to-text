use std::sync::Arc;
use tauri::{AppHandle, Manager, State};
use tracing::info;

use crate::service::DesktopService;

/// Tauri IPC command to re-submit the preserved Audio Buffer without re-speaking.
#[tauri::command]
pub async fn retry_last_dictation(
    service: State<'_, Arc<DesktopService>>,
) -> Result<String, String> {
    info!("Tauri command: retry_last_dictation invoked");
    service.retry_last().await.map_err(|err| err.to_string())
}

/// Tauri IPC command to hide the floating indicator window.
#[tauri::command]
pub async fn hide_indicator_window(app: AppHandle) -> Result<(), String> {
    info!("Tauri command: hide_indicator_window invoked");
    if let Some(indicator_win) = app.get_webview_window("indicator") {
        indicator_win.hide().map_err(|err| err.to_string())?;
    }
    Ok(())
}
