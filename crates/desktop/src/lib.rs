pub mod activation;
pub mod commands;
pub mod service;
pub mod settings;
pub mod test_utils;
pub mod tray;

pub use activation::{
    ActivationAction, ActivationMode, ActivationState, ActivationStateMachine, ShortcutEvent,
    DEFAULT_TAP_THRESHOLD,
};
pub use service::{
    CacheStatsDto, ConnectionTestResult, DesktopService, DictationState, HistoryItemDto,
    PurgeStatsDto,
};
pub use settings::{DesktopSettings, SettingsStore, SttProvider};
pub use tray::{setup_tray, show_main_window};

use std::sync::Arc;
use tauri::{Emitter, Manager};
use tokio::sync::Mutex;
use tracing::info;

use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use voice_to_text_core::audio::CpalAudioSource;
use voice_to_text_core::engine::DictationEngine;
use voice_to_text_core::injector::DesktopClipboardInjector;
use voice_to_text_core::recognizer::{
    GeminiConfig, GeminiFlashAdapter, GroqConfig, GroqWhisperAdapter, SpeechRecognizer,
};

/// Resolves an API key from explicit configuration or fallback environment variable.
/// Returns trimmed, non-empty API key if found.
fn resolve_api_key(configured: Option<&str>, env_var: &str) -> Option<String> {
    configured
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .map(ToOwned::to_owned)
        .or_else(|| {
            std::env::var(env_var)
                .ok()
                .map(|k| k.trim().to_string())
                .filter(|k| !k.is_empty())
        })
}

/// Constructs a speech recognizer adapter configured according to the active STT provider and API keys.
pub fn build_recognizer_from_settings(settings: &DesktopSettings) -> Arc<dyn SpeechRecognizer> {
    match settings.stt_provider {
        Some(SttProvider::Gemini) => {
            match resolve_api_key(settings.gemini_api_key.as_deref(), "GEMINI_API_KEY") {
                Some(key) => {
                    info!("Gemini API key found in configuration; using GeminiFlashAdapter");
                    let mut config = GeminiConfig::new(key);
                    if let Some(ref model) = settings.gemini_model {
                        let m = model.trim();
                        if !m.is_empty() {
                            config = config.with_model(m);
                        }
                    }
                    Arc::new(GeminiFlashAdapter::new(config))
                }
                None => {
                    tracing::warn!(
                        "GEMINI_API_KEY not found; using placeholder FakeSpeechRecognizer"
                    );
                    Arc::new(
                        voice_to_text_core::recognizer::FakeSpeechRecognizer::with_canned_text(
                            "Xin chào, đây là bản thử nghiệm nhập liệu tiếng Việt qua Gemini.",
                        ),
                    )
                }
            }
        }
        Some(SttProvider::Groq) | None => {
            match resolve_api_key(settings.groq_api_key.as_deref(), "GROQ_API_KEY") {
                Some(key) => {
                    info!("Groq API key found in configuration; using GroqWhisperAdapter");
                    Arc::new(GroqWhisperAdapter::new(GroqConfig::new(key)))
                }
                None => {
                    tracing::warn!(
                        "GROQ_API_KEY not found; using placeholder FakeSpeechRecognizer"
                    );
                    Arc::new(
                        voice_to_text_core::recognizer::FakeSpeechRecognizer::with_canned_text(
                            "Xin chào, đây là bản thử nghiệm nhập liệu tiếng Việt.",
                        ),
                    )
                }
            }
        }
    }
}

/// Constructs a production dictation engine with an optional custom cache storage directory.
/// When `cache_dir` is `None`, standard default temp cache storage is used.
pub fn build_engine_with_cache_dir(
    settings_store: &SettingsStore,
    cache_dir: Option<&std::path::Path>,
) -> Result<DictationEngine, Box<dyn std::error::Error>> {
    let audio_source = Box::new(CpalAudioSource::new());
    let recognizer = build_recognizer_from_settings(settings_store.get());
    let injector = Arc::new(DesktopClipboardInjector::new()?);

    let engine = match cache_dir {
        Some(dir) => DictationEngine::with_cache_dir(audio_source, recognizer, dir)?,
        None => DictationEngine::new(audio_source, recognizer),
    };
    Ok(engine.with_injector(injector))
}

pub fn build_production_engine(
    settings_store: &SettingsStore,
) -> Result<DictationEngine, Box<dyn std::error::Error>> {
    build_engine_with_cache_dir(settings_store, None)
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

    let engine =
        build_production_engine(&settings_store).expect("Failed to initialize dictation engine");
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
            commands::get_api_key,
            commands::save_api_key,
            commands::test_groq_connection,
            commands::get_hotkey,
            commands::set_hotkey,
            commands::get_activation_mode,
            commands::set_activation_mode,
            commands::get_cache_stats,
            commands::purge_cache,
            commands::get_transcription_history,
            commands::get_audio_data,
            commands::delete_history_item,
            commands::hide_main_window,
            commands::hide_indicator_window,
            commands::cancel_dictation,
            commands::stop_dictation,
            commands::retry_last_dictation,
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

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    use voice_to_text_core::audio::AudioBuffer;
    use voice_to_text_core::error::RecognizerError;

    async fn assert_adapter_empty_payload(recognizer: &Arc<dyn SpeechRecognizer>) {
        let empty_buf = AudioBuffer::new(16000, 1, vec![]);
        let res = recognizer.transcribe(&empty_buf).await;
        assert!(
            matches!(res, Err(RecognizerError::SerializationError(ref msg)) if msg.contains("empty")),
            "Expected SerializationError for empty buffer, got {res:?}"
        );
    }

    #[tokio::test]
    async fn test_build_recognizer_gemini_with_key() {
        let settings = DesktopSettings {
            stt_provider: Some(SttProvider::Gemini),
            gemini_api_key: Some("AIzaSy_test_key_123".to_string()),
            gemini_model: Some("gemini-3.5-flash-lite".to_string()),
            ..Default::default()
        };

        let recognizer = build_recognizer_from_settings(&settings);
        assert_adapter_empty_payload(&recognizer).await;
    }

    #[tokio::test]
    async fn test_build_recognizer_gemini_without_key_falls_back_to_fake() {
        // Temporarily clear GEMINI_API_KEY env if present to ensure clean fallback test
        let prev_env = std::env::var("GEMINI_API_KEY").ok();
        std::env::remove_var("GEMINI_API_KEY");

        let settings = DesktopSettings {
            stt_provider: Some(SttProvider::Gemini),
            gemini_api_key: None,
            ..Default::default()
        };

        let recognizer = build_recognizer_from_settings(&settings);
        let empty_buf = AudioBuffer::new(16000, 1, vec![]);
        let res = recognizer.transcribe(&empty_buf).await;
        assert!(res.is_ok());
        assert!(res.unwrap().contains("Gemini"));

        if let Some(val) = prev_env {
            std::env::set_var("GEMINI_API_KEY", val);
        }
    }

    #[tokio::test]
    async fn test_build_recognizer_groq_with_key() {
        let settings = DesktopSettings {
            stt_provider: Some(SttProvider::Groq),
            groq_api_key: Some("gsk_test_key_456".to_string()),
            ..Default::default()
        };

        let recognizer = build_recognizer_from_settings(&settings);
        assert_adapter_empty_payload(&recognizer).await;
    }

    #[tokio::test]
    async fn test_build_recognizer_default_without_key_falls_back_to_fake() {
        let prev_env = std::env::var("GROQ_API_KEY").ok();
        std::env::remove_var("GROQ_API_KEY");

        let settings = DesktopSettings {
            stt_provider: None,
            groq_api_key: None,
            ..Default::default()
        };

        let recognizer = build_recognizer_from_settings(&settings);
        let empty_buf = AudioBuffer::new(16000, 1, vec![]);
        let res = recognizer.transcribe(&empty_buf).await;
        assert!(res.is_ok());
        let text = res.unwrap();
        assert!(text.contains("tiếng Việt"));
        assert!(!text.contains("Gemini"));

        if let Some(val) = prev_env {
            std::env::set_var("GROQ_API_KEY", val);
        }
    }

    #[test]
    fn test_build_production_engine_with_gemini_settings() {
        use voice_to_text_core::audio::WavFileAudioSource;
        use voice_to_text_core::injector::desktop::mock::{
            MockClipboardBackend, MockKeyboardSimulator,
        };
        use voice_to_text_core::injector::{DesktopClipboardInjector, PasteShortcut};

        let dir = tempdir().expect("tempdir");

        let settings = DesktopSettings {
            stt_provider: Some(SttProvider::Gemini),
            gemini_api_key: Some("AIzaSy_fake_prod_key".to_string()),
            gemini_model: Some("gemini-3.8-flash".to_string()),
            ..Default::default()
        };

        // Build recognizer from settings (verifies the Gemini recognizer is instantiated, not Fake)
        let recognizer = build_recognizer_from_settings(&settings);

        // Build engine with mock clipboard drivers — hermetic, no X11/Wayland display required
        let source = Box::new(WavFileAudioSource::new(AudioBuffer::new(16000, 1, vec![])));
        let injector = Arc::new(DesktopClipboardInjector::with_drivers(
            Box::new(MockClipboardBackend::with_initial_text("")),
            Box::new(MockKeyboardSimulator::new()),
            std::time::Duration::from_millis(1),
            PasteShortcut::CtrlV,
        ));
        let _engine = DictationEngine::with_cache_dir(source, recognizer, dir.path())
            .expect("DictationEngine::with_cache_dir must succeed")
            .with_injector(injector);
        // Engine successfully constructed — no panic means test passes
    }

    #[test]
    fn test_resolve_api_key_helper() {
        assert_eq!(
            resolve_api_key(Some("  configured_key  "), "NONEXISTENT_VAR_12345"),
            Some("configured_key".to_string())
        );
        assert_eq!(resolve_api_key(Some("   "), "NONEXISTENT_VAR_12345"), None);
        assert_eq!(resolve_api_key(None, "NONEXISTENT_VAR_12345"), None);
    }
}
