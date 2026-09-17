use std::sync::Arc;
use tauri::State;
use tracing::info;

use crate::service::DesktopService;

/// Tauri IPC command to re-submit the preserved Audio Buffer without re-speaking.
#[tauri::command]
pub async fn retry_last_dictation(
    service: State<'_, Arc<DesktopService>>,
) -> Result<String, String> {
    info!("Tauri command: retry_last_dictation invoked");
    service
        .retry_last()
        .await
        .map_err(|err| err.to_string())
}
