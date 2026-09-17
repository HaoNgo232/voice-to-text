pub mod activation;
pub mod service;
pub mod tray;

pub use activation::{
    ActivationAction, ActivationState, ActivationStateMachine, ShortcutEvent, DEFAULT_TAP_THRESHOLD,
};
pub use service::DesktopService;
pub use tray::setup_tray;

use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::info;

use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use voice_to_text_core::audio::CpalAudioSource;
use voice_to_text_core::engine::DictationEngine;
use voice_to_text_core::injector::DesktopClipboardInjector;
use voice_to_text_core::recognizer::{GroqConfig, GroqWhisperAdapter};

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

    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--autostart"]),
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler({
                    let service = service.clone();
                    move |_app, _shortcut, event| {
                        let shortcut_event = match event.state() {
                            ShortcutState::Pressed => ShortcutEvent::Pressed,
                            ShortcutState::Released => ShortcutEvent::Released,
                        };
                        let service = service.clone();
                        tauri::async_runtime::spawn(async move {
                            let _ = service.handle_shortcut_event(shortcut_event).await;
                        });
                    }
                })
                .build(),
        )
        .setup(move |app| {
            setup_tray(app.handle())?;

            // Register Ctrl+Space
            let shortcut: Shortcut = "ctrl+space".parse().expect("Valid shortcut syntax");
            app.global_shortcut().register(shortcut)?;
            info!("Registered global shortcut: Ctrl + Space");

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
