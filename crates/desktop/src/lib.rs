pub mod activation;
pub mod service;
pub mod test_utils;
pub mod tray;

pub use activation::{
    ActivationAction, ActivationState, ActivationStateMachine, ShortcutEvent, DEFAULT_TAP_THRESHOLD,
};
pub use service::{DesktopService, DictationState};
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

pub mod commands;

pub use commands::{hide_indicator_window, retry_last_dictation};

pub fn build_production_engine() -> Result<DictationEngine, Box<dyn std::error::Error>> {
    let audio_source = Box::new(CpalAudioSource::new());
    let recognizer: Arc<dyn voice_to_text_core::recognizer::SpeechRecognizer> =
        match std::env::var("GROQ_API_KEY") {
            Ok(key) if !key.trim().is_empty() => {
                info!("Groq API key found in environment; using GroqWhisperAdapter");
                Arc::new(GroqWhisperAdapter::new(GroqConfig::new(key)))
            }
            _ => {
                tracing::warn!(
                    "GROQ_API_KEY not found in environment; using placeholder FakeSpeechRecognizer"
                );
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

pub fn run() {
    tracing_subscriber::fmt::init();
    info!("Starting Voice-to-Text Desktop Daemon...");

    let engine = build_production_engine().expect("Failed to initialize dictation engine");
    let service = Arc::new(DesktopService::new(Arc::new(Mutex::new(engine))));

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
        .manage(service)
        .invoke_handler(tauri::generate_handler![
            retry_last_dictation,
            hide_indicator_window
        ])
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--autostart"]),
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler({
                    let event_tx = event_tx.clone();
                    move |_app, _shortcut, event| {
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

            // Register global hotkey: Ctrl+Space
            let shortcut: Shortcut = "ctrl+space".parse().expect("Valid shortcut syntax");
            app.global_shortcut().register(shortcut)?;
            info!("Registered global shortcut: Ctrl + Space");

            // Attach state listener to emit events and control floating indicator window visibility
            let app_handle = app.handle().clone();
            let state_service = service_for_setup.clone();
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
                                }
                                DictationState::Idle => {
                                    let _ = indicator_win.hide();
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
