pub mod activation;
pub mod android_bar;
pub mod commands;
pub mod service;
pub mod settings;
pub mod test_utils;
pub mod tray;

pub use activation::{
    ActivationAction, ActivationMode, ActivationState, ActivationStateMachine, ShortcutEvent,
    DEFAULT_TAP_THRESHOLD,
};
pub use android_bar::{
    AndroidAccessibilityBarController, FloatingBarState, KeyboardVisibility, OverlayAnchorBounds,
};
pub use commands::{
    cancel_dictation, delete_history_item, get_activation_mode, get_api_key, get_audio_data,
    get_cache_stats, get_hotkey, get_transcription_history, hide_indicator_window,
    hide_main_window, purge_cache, retry_last_dictation, save_api_key, set_activation_mode,
    set_hotkey, stop_dictation, test_groq_connection,
};
pub use service::{
    CacheStatsDto, ConnectionTestResult, DesktopService, DictationState, HistoryItemDto,
    PurgeStatsDto,
};
pub use settings::{DesktopSettings, SettingsStore};
pub use tray::{setup_tray, show_main_window};

use std::sync::Arc;
use tauri::{Emitter, Manager};
use tokio::sync::Mutex;
use tracing::info;

use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use voice_to_text_core::audio::CpalAudioSource;
use voice_to_text_core::engine::DictationEngine;
use voice_to_text_core::injector::DesktopClipboardInjector;
use voice_to_text_core::recognizer::{GroqConfig, GroqWhisperAdapter};

pub fn build_production_engine() -> Result<DictationEngine, Box<dyn std::error::Error>> {
    let settings_store = SettingsStore::default_store();

    let audio_source = Box::new(CpalAudioSource::new());
    let api_key = settings_store
        .get()
        .groq_api_key
        .clone()
        .or_else(|| std::env::var("GROQ_API_KEY").ok());

    let recognizer: Arc<dyn voice_to_text_core::recognizer::SpeechRecognizer> = match api_key {
        Some(key) if !key.trim().is_empty() => {
            info!("Groq API key found in configuration; using GroqWhisperAdapter");
            Arc::new(GroqWhisperAdapter::new(GroqConfig::new(key)))
        }
        _ => {
            tracing::warn!("GROQ_API_KEY not found; using placeholder FakeSpeechRecognizer");
            Arc::new(
                voice_to_text_core::recognizer::FakeSpeechRecognizer::with_canned_text(
                    "Xin chào, đây là bản thử nghiệm nhập liệu tiếng Việt.",
                ),
            )
        }
    };
    let injector = Arc::new(DesktopClipboardInjector::new()?);

    let engine = DictationEngine::new(audio_source, recognizer).with_injector(injector);
    Ok(engine)
}

/// Anchors the floating dictation pill to the bottom-right corner of the primary
/// monitor on startup (otherwise the WM drops the frameless overlay in the middle
/// of the screen). The user can drag it anywhere afterwards; the position is kept.
fn anchor_window_to_bottom_right(
    pill: &tauri::WebviewWindow,
) -> Result<(), Box<dyn std::error::Error>> {
    if let (Some(monitor), size) = (pill.primary_monitor()?, pill.outer_size()?) {
        const MARGIN: u32 = 12;
        let monitor_pos = monitor.position();
        let monitor_size = monitor.size();
        let inset_x = monitor_size
            .width
            .saturating_sub(size.width)
            .saturating_sub(MARGIN);
        let inset_y = monitor_size
            .height
            .saturating_sub(size.height)
            .saturating_sub(MARGIN);
        let x = monitor_pos.x + inset_x as i32;
        let y = monitor_pos.y + inset_y as i32;
        pill.set_position(tauri::PhysicalPosition::new(x, y))?;
    }
    Ok(())
}

pub fn run() {
    tracing_subscriber::fmt::init();
    info!("Starting Voice-to-Text Desktop Daemon...");

    let settings_store = SettingsStore::default_store();

    let engine = build_production_engine().expect("Failed to initialize dictation engine");
    let service = Arc::new(DesktopService::with_settings_store(
        Arc::new(Mutex::new(engine)),
        settings_store,
    ));

    // Sequential asynchronous FIFO queue for global shortcut events
    let (event_tx, mut event_rx) = tokio::sync::mpsc::channel::<ShortcutEvent>(64);

    let service_worker = service.clone();
    tauri::async_runtime::spawn(async move {
        while let Some(event) = event_rx.recv().await {
            if let Err(err) = service_worker.handle_shortcut_event(event).await {
                tracing::error!("Failed to handle shortcut event: {err}");
            }
        }
    });

    let service_for_setup = service.clone();

    tauri::Builder::default()
        .manage(service.clone())
        .invoke_handler(tauri::generate_handler![
            get_api_key,
            save_api_key,
            test_groq_connection,
            get_hotkey,
            set_hotkey,
            get_activation_mode,
            set_activation_mode,
            get_cache_stats,
            purge_cache,
            get_transcription_history,
            get_audio_data,
            delete_history_item,
            hide_main_window,
            hide_indicator_window,
            cancel_dictation,
            stop_dictation,
            retry_last_dictation,
        ])
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--autostart"]),
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler({
                    let event_tx = event_tx.clone();
                    let service_escape = service.clone();
                    let escape_sc: Shortcut = "escape".parse().expect("Valid escape shortcut");
                    move |_app, shortcut, event| {
                        // Global Escape cancels active dictation session immediately
                        if shortcut == &escape_sc && event.state() == ShortcutState::Pressed {
                            let s = service_escape.clone();
                            tauri::async_runtime::spawn(async move {
                                info!(
                                    "Global Escape triggered: dismissing active dictation session"
                                );
                                s.dismiss().await;
                            });
                            return;
                        }

                        let shortcut_event = match event.state() {
                            ShortcutState::Pressed => ShortcutEvent::Pressed,
                            ShortcutState::Released => ShortcutEvent::Released,
                        };
                        if let Err(err) = event_tx.try_send(shortcut_event) {
                            tracing::error!("Failed to enqueue shortcut event: {err}");
                        }
                    }
                })
                .build(),
        )
        .setup(move |app| {
            setup_tray(app.handle())?;

            // Register global hotkey from settings
            let hotkey_str = tauri::async_runtime::block_on(service_for_setup.get_hotkey());
            let shortcut: Shortcut = hotkey_str
                .parse()
                .unwrap_or_else(|_| "ctrl+space".parse().expect("Valid fallback shortcut"));
            app.global_shortcut().register(shortcut)?;
            info!("Registered global shortcut: {hotkey_str}");

            // Anchor the Floating Dictation Pill to the bottom-right corner of the primary
            // monitor on startup (otherwise the WM drops the frameless overlay in the middle
            // of the screen). The user can drag it anywhere afterwards; the position is kept.
            if let Some(pill) = app.get_webview_window("indicator") {
                if let Err(err) = anchor_window_to_bottom_right(&pill) {
                    tracing::warn!("Failed to anchor indicator window to bottom-right: {err}");
                }
            }

            // Attach state listener to emit events and control floating indicator window visibility
            let app_handle = app.handle().clone();
            let state_service = service_for_setup.clone();
            let escape_sc: Shortcut = "escape".parse().expect("Valid escape shortcut");
            tauri::async_runtime::spawn(async move {
                state_service
                    .add_state_listener(Arc::new(move |state: &DictationState| {
                        let _ = app_handle.emit("dictation-state-changed", state);

                        if let Some(indicator_win) = app_handle.get_webview_window("indicator") {
                            match state {
                                DictationState::SessionActive
                                | DictationState::Transcribing
                                | DictationState::Error { .. }
                                | DictationState::Success { .. } => {
                                    let _ = indicator_win.show();
                                    // Dynamically register Escape key while indicator is active
                                    let _ = app_handle.global_shortcut().register(escape_sc);
                                }
                                DictationState::Idle => {
                                    let _ = indicator_win.hide();
                                    // Cleanly unregister Escape key when idle so normal apps retain Escape
                                    let _ = app_handle.global_shortcut().unregister(escape_sc);
                                }
                            }
                        }
                    }))
                    .await;
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                // Do not terminate application when closing window; hide to tray instead!
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running voice-to-text desktop application");
}
