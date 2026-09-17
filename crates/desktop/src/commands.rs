use std::sync::Arc;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};
use tracing::info;

use crate::activation::ActivationMode;
use crate::service::{
    CacheStatsDto, ConnectionTestResult, DesktopService, HistoryItemDto, PurgeStatsDto,
};

/// Tauri IPC command to retrieve the current Groq API Key.
#[tauri::command]
pub async fn get_api_key(
    service: State<'_, Arc<DesktopService>>,
) -> Result<Option<String>, String> {
    info!("Tauri command: get_api_key invoked");
    Ok(service.get_api_key().await)
}

/// Tauri IPC command to save and apply a new Groq API Key.
#[tauri::command]
pub async fn save_api_key(
    service: State<'_, Arc<DesktopService>>,
    api_key: String,
) -> Result<(), String> {
    info!("Tauri command: save_api_key invoked");
    service.save_api_key(api_key).await
}

/// Tauri IPC command to test Groq API connectivity and validity.
#[tauri::command]
pub async fn test_groq_connection(
    service: State<'_, Arc<DesktopService>>,
    candidate_key: Option<String>,
) -> Result<ConnectionTestResult, String> {
    info!("Tauri command: test_groq_connection invoked");
    Ok(service.test_groq_connection(candidate_key).await)
}

/// Tauri IPC command to retrieve the current global shortcut string.
#[tauri::command]
pub async fn get_hotkey(service: State<'_, Arc<DesktopService>>) -> Result<String, String> {
    info!("Tauri command: get_hotkey invoked");
    Ok(service.get_hotkey().await)
}

/// Tauri IPC command to reconfigure the global shortcut binding.
#[tauri::command]
pub async fn set_hotkey(
    app: AppHandle,
    service: State<'_, Arc<DesktopService>>,
    hotkey: String,
) -> Result<(), String> {
    info!("Tauri command: set_hotkey invoked with '{hotkey}'");
    let old_hotkey = service.get_hotkey().await;

    // Validate new shortcut syntax
    let new_sc: Shortcut = hotkey
        .parse()
        .map_err(|e| format!("Cú pháp phím tắt không hợp lệ: {e}"))?;

    // Try unregistering old shortcut from OS
    if let Ok(old_sc) = old_hotkey.parse::<Shortcut>() {
        let _ = app.global_shortcut().unregister(old_sc);
    }

    // Register new shortcut in OS global shortcut manager
    if let Err(err) = app.global_shortcut().register(new_sc) {
        // If registration fails, try restoring previous shortcut
        if let Ok(old_sc) = old_hotkey.parse::<Shortcut>() {
            let _ = app.global_shortcut().register(old_sc);
        }
        return Err(format!("Không thể đăng ký phím tắt '{hotkey}': {err}"));
    }

    service.set_hotkey(hotkey).await?;
    info!("Global shortcut successfully updated to '{new_sc}'");
    Ok(())
}

/// Tauri IPC command to get the current activation mode.
#[tauri::command]
pub async fn get_activation_mode(
    service: State<'_, Arc<DesktopService>>,
) -> Result<ActivationMode, String> {
    info!("Tauri command: get_activation_mode invoked");
    Ok(service.get_activation_mode().await)
}

/// Tauri IPC command to update the activation mode.
#[tauri::command]
pub async fn set_activation_mode(
    service: State<'_, Arc<DesktopService>>,
    mode: ActivationMode,
) -> Result<(), String> {
    info!("Tauri command: set_activation_mode invoked with '{mode:?}'");
    service.set_activation_mode(mode).await
}

/// Tauri IPC command to query audio buffer cache size in MB.
#[tauri::command]
pub async fn get_cache_stats(
    service: State<'_, Arc<DesktopService>>,
) -> Result<CacheStatsDto, String> {
    info!("Tauri command: get_cache_stats invoked");
    service.get_cache_stats().await.map_err(|e| e.to_string())
}

/// Tauri IPC command to immediately purge cached audio buffers.
#[tauri::command]
pub async fn purge_cache(service: State<'_, Arc<DesktopService>>) -> Result<PurgeStatsDto, String> {
    info!("Tauri command: purge_cache invoked");
    service.purge_cache().await.map_err(|e| e.to_string())
}

/// Tauri IPC command to retrieve transcription history records.
#[tauri::command]
pub async fn get_transcription_history(
    service: State<'_, Arc<DesktopService>>,
) -> Result<Vec<HistoryItemDto>, String> {
    info!("Tauri command: get_transcription_history invoked");
    Ok(service.get_transcription_history().await)
}

/// Tauri IPC command to retrieve binary audio buffer as base64 data URL.
#[tauri::command]
pub async fn get_audio_data(
    service: State<'_, Arc<DesktopService>>,
    id: String,
) -> Result<String, String> {
    info!("Tauri command: get_audio_data invoked for id '{id}'");
    service.get_audio_data(&id).await
}

/// Tauri IPC command to delete a specific history record and its audio.
#[tauri::command]
pub async fn delete_history_item(
    service: State<'_, Arc<DesktopService>>,
    id: String,
) -> Result<bool, String> {
    info!("Tauri command: delete_history_item invoked for id '{id}'");
    service.delete_history_item(&id).await
}

/// Tauri IPC command to hide the main settings window.
#[tauri::command]
pub async fn hide_main_window(app: AppHandle) -> Result<(), String> {
    info!("Tauri command: hide_main_window invoked");
    if let Some(main_win) = app.get_webview_window("main") {
        main_win.hide().map_err(|err| err.to_string())?;
    }
    Ok(())
}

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

/// Tauri IPC command to cancel active dictation session without transcribing and hide indicator.
#[tauri::command]
pub async fn cancel_dictation(
    app: AppHandle,
    service: State<'_, Arc<DesktopService>>,
) -> Result<(), String> {
    info!("Tauri command: cancel_dictation invoked");
    service.dismiss().await;
    if let Some(indicator_win) = app.get_webview_window("indicator") {
        indicator_win.hide().map_err(|err| err.to_string())?;
    }
    Ok(())
}

/// Tauri IPC command to manually stop recording and transcribe audio (e.g. from floating indicator button).
#[tauri::command]
pub async fn stop_dictation(service: State<'_, Arc<DesktopService>>) -> Result<String, String> {
    info!("Tauri command: stop_dictation invoked");
    service
        .stop_and_transcribe()
        .await
        .map_err(|err| err.to_string())
}
