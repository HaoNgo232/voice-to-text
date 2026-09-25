use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::Mutex;
use tracing::{error, info};

use voice_to_text_core::engine::DictationEngine;
use voice_to_text_core::error::DictationError;

use crate::activation::{
    ActivationAction, ActivationMode, ActivationState, ActivationStateMachine, ShortcutEvent,
};
use crate::settings::SettingsStore;

use serde::{Deserialize, Serialize};

/// Base64 encoding helper (RFC 4648 standard)
pub fn base64_encode(bytes: &[u8]) -> String {
    const CHARSET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0];
        let b1 = if chunk.len() > 1 { chunk[1] } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] } else { 0 };

        out.push(CHARSET[(b0 >> 2) as usize] as char);
        out.push(CHARSET[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        if chunk.len() > 1 {
            out.push(CHARSET[(((b1 & 0x0F) << 2) | (b2 >> 6)) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(CHARSET[(b2 & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CacheStatsDto {
    pub file_count: usize,
    pub bytes: u64,
    pub megabytes: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PurgeStatsDto {
    pub files_removed: usize,
    pub bytes_reclaimed: u64,
    pub megabytes_reclaimed: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistoryItemDto {
    pub id: String,
    pub timestamp: String,
    pub timestamp_epoch_ms: i64,
    pub duration_sec: f32,
    pub transcript_text: String,
    pub has_audio: bool,
    pub audio_size_bytes: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConnectionTestResult {
    pub success: bool,
    pub message: String,
}

/// Visual / feedback state emitted by the dictation lifecycle to the floating indicator window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", content = "payload")]
pub enum DictationState {
    /// System is idle, ready for user activation.
    Idle,
    /// Active voice input session: user is speaking, audio is being captured into buffer.
    SessionActive,
    /// Transcribing: audio capture finalized, dispatching audio buffer to STT provider.
    Transcribing,
    /// Success: transcription finished, text injected into focused cursor position.
    Success {
        latency_ms: u64,
        transcript_snippet: String,
    },
    /// Error: network disconnection or cloud API failure, presenting interactive Retry Toast.
    Error {
        error_message: String,
        buffer_duration_sec: f32,
    },
}

pub type StateListener = Arc<dyn Fn(&DictationState) + Send + Sync + 'static>;

/// Truncates a text snippet to `max_len` unicode characters, appending an ellipsis if truncated.
pub fn truncate_snippet(text: &str, max_len: usize) -> String {
    if text.chars().count() > max_len {
        let s: String = text.chars().take(max_len).collect();
        format!("{s}...")
    } else {
        text.to_string()
    }
}

/// Extracts the audio duration in seconds from the engine's last audio buffer.
pub fn extract_buffer_duration(engine: &DictationEngine) -> f32 {
    engine
        .last_audio()
        .map(|b| b.duration_seconds())
        .unwrap_or(0.0)
}

/// Desktop background service coordinating the global hotkey state machine,
/// dictation session lifecycle, Groq transcription, and text injection.
pub struct DesktopService {
    state_machine: Mutex<ActivationStateMachine>,
    engine: Arc<Mutex<DictationEngine>>,
    state_listeners: Mutex<Vec<StateListener>>,
    settings_store: Mutex<SettingsStore>,
}

impl DesktopService {
    /// Creates a new `DesktopService` wrapping a `DictationEngine`.
    pub fn new(engine: Arc<Mutex<DictationEngine>>) -> Self {
        Self::with_settings_store(engine, SettingsStore::default_store())
    }

    /// Creates a new `DesktopService` with an explicit settings store path.
    pub fn with_settings_path(
        engine: Arc<Mutex<DictationEngine>>,
        settings_file: impl Into<PathBuf>,
    ) -> Self {
        Self::with_settings_store(engine, SettingsStore::new(settings_file))
    }

    /// Creates a new `DesktopService` with a preconfigured `SettingsStore`.
    pub fn with_settings_store(
        engine: Arc<Mutex<DictationEngine>>,
        settings_store: SettingsStore,
    ) -> Self {
        let mode = settings_store.get().activation_mode;
        let mut sm = ActivationStateMachine::default();
        sm.set_mode(mode);
        Self {
            state_machine: Mutex::new(sm),
            engine,
            state_listeners: Mutex::new(Vec::new()),
            settings_store: Mutex::new(settings_store),
        }
    }

    /// Creates a new `DesktopService` with a custom tap threshold duration
    /// for distinguishing between Push-to-Talk and Toggle activation modes.
    pub fn with_tap_threshold(
        engine: Arc<Mutex<DictationEngine>>,
        tap_threshold: std::time::Duration,
    ) -> Self {
        let settings_store = SettingsStore::default_store();
        let mode = settings_store.get().activation_mode;
        let mut sm = ActivationStateMachine::new(tap_threshold);
        sm.set_mode(mode);
        Self {
            state_machine: Mutex::new(sm),
            engine,
            state_listeners: Mutex::new(Vec::new()),
            settings_store: Mutex::new(settings_store),
        }
    }

    /// Registers a state change listener callback.
    pub async fn add_state_listener(&self, listener: StateListener) {
        let mut listeners = self.state_listeners.lock().await;
        listeners.push(listener);
    }

    /// Emits a dictation state change to all registered listeners.
    pub async fn emit_state(&self, state: &DictationState) {
        let listeners = self.state_listeners.lock().await;
        for listener in listeners.iter() {
            listener(state);
        }
    }

    /// Dismisses the active dictation session, stopping audio capture if running,
    /// resetting the activation state machine, and emitting `DictationState::Idle`.
    pub async fn dismiss(&self) {
        {
            let mut sm = self.state_machine.lock().await;
            sm.reset();
        }
        {
            let mut engine = self.engine.lock().await;
            if engine.is_recording() {
                let _ = engine.stop_session();
            }
        }
        self.emit_state(&DictationState::Idle).await;
    }

    /// Explicitly stops audio capture, transcribes the Audio Buffer, injects the text into
    /// the target cursor, and transitions the state machine to Idle.
    pub async fn stop_and_transcribe(&self) -> Result<String, DictationError> {
        {
            let mut sm = self.state_machine.lock().await;
            sm.reset();
        }
        self.emit_state(&DictationState::Transcribing).await;
        let start_transcribe = Instant::now();
        let mut engine = self.engine.lock().await;
        match engine.stop_and_transcribe().await {
            Ok(text) => {
                let latency_ms = start_transcribe.elapsed().as_millis() as u64;
                info!("Explicit stop: Transcription and injection succeeded in {latency_ms}ms: '{text}'");
                let snippet = truncate_snippet(&text, 30);
                self.emit_state(&DictationState::Success {
                    latency_ms,
                    transcript_snippet: snippet,
                })
                .await;
                Ok(text)
            }
            Err(err) => {
                error!("Explicit stop: Transcription / injection failed: {err}");
                let duration = extract_buffer_duration(&engine);
                self.emit_state(&DictationState::Error {
                    error_message: err.to_string(),
                    buffer_duration_sec: duration,
                })
                .await;
                Err(err)
            }
        }
    }

    /// Transitions the dictation session state back to Idle and emits `DictationState::Idle`.
    pub async fn return_to_idle(&self) {
        self.dismiss().await;
    }

    /// Returns a clone of the underlying DictationEngine handle.
    pub fn engine(&self) -> Arc<Mutex<DictationEngine>> {
        self.engine.clone()
    }

    /// Returns the current activation state.
    pub async fn current_activation_state(&self) -> ActivationState {
        self.state_machine.lock().await.state()
    }

    /// Handles a shortcut event (`Pressed` or `Released`) using system time.
    pub async fn handle_shortcut_event(
        &self,
        event: ShortcutEvent,
    ) -> Result<ActivationAction, DictationError> {
        self.handle_shortcut_event_at(event, Instant::now()).await
    }

    /// Handles a shortcut event at a specific timestamp (enables deterministic testing).
    pub async fn handle_shortcut_event_at(
        &self,
        event: ShortcutEvent,
        now: Instant,
    ) -> Result<ActivationAction, DictationError> {
        let action = {
            let mut sm = self.state_machine.lock().await;
            sm.handle_event_at(event, now)
        };

        match action {
            ActivationAction::StartSession => {
                info!("Global hotkey triggered: starting audio capture for dictation session");
                let mut engine = self.engine.lock().await;
                if let Err(err) = engine.start_session() {
                    error!("Failed to start dictation session: {err}");
                    let mut sm = self.state_machine.lock().await;
                    sm.reset();
                    self.emit_state(&DictationState::Error {
                        error_message: err.to_string(),
                        buffer_duration_sec: 0.0,
                    })
                    .await;
                    return Err(err);
                }
                self.emit_state(&DictationState::SessionActive).await;
            }

            ActivationAction::StopAndTranscribe => {
                info!("Global hotkey finalized: stopping dictation session, transcribing, and injecting");
                self.emit_state(&DictationState::Transcribing).await;
                let start_transcribe = Instant::now();
                let mut engine = self.engine.lock().await;
                match engine.stop_and_transcribe().await {
                    Ok(text) => {
                        let latency_ms = start_transcribe.elapsed().as_millis() as u64;
                        info!("Transcription and injection succeeded in {latency_ms}ms: '{text}'");
                        let snippet = truncate_snippet(&text, 30);
                        self.emit_state(&DictationState::Success {
                            latency_ms,
                            transcript_snippet: snippet,
                        })
                        .await;
                    }
                    Err(err) => {
                        error!("Transcription / injection failed: {err}");
                        let duration = extract_buffer_duration(&engine);
                        let mut sm = self.state_machine.lock().await;
                        sm.reset();
                        self.emit_state(&DictationState::Error {
                            error_message: err.to_string(),
                            buffer_duration_sec: duration,
                        })
                        .await;
                        return Err(err);
                    }
                }
            }

            ActivationAction::None => {}
        }

        Ok(action)
    }

    /// Re-submits the last Audio Buffer from the previous Dictation Session without re-speaking.
    pub async fn retry_last(&self) -> Result<String, DictationError> {
        self.emit_state(&DictationState::Transcribing).await;
        let start_retry = Instant::now();
        let mut engine = self.engine.lock().await;
        match engine.retry_last().await {
            Ok(text) => {
                let latency_ms = start_retry.elapsed().as_millis() as u64;
                info!("Retry succeeded in {latency_ms}ms: '{text}'");
                let snippet = truncate_snippet(&text, 30);
                self.emit_state(&DictationState::Success {
                    latency_ms,
                    transcript_snippet: snippet,
                })
                .await;
                Ok(text)
            }
            Err(err) => {
                error!("Retry failed: {err}");
                let duration = extract_buffer_duration(&engine);
                self.emit_state(&DictationState::Error {
                    error_message: err.to_string(),
                    buffer_duration_sec: duration,
                })
                .await;
                Err(err)
            }
        }
    }

    /// Returns the currently configured Groq API key, if any.
    pub async fn get_api_key(&self) -> Option<String> {
        let store = self.settings_store.lock().await;
        store
            .get()
            .groq_api_key
            .clone()
            .or_else(|| std::env::var("GROQ_API_KEY").ok())
    }

    /// Saves and applies a new Groq Cloud API Key.
    pub async fn save_api_key(&self, api_key: String) -> Result<(), String> {
        let trimmed = api_key.trim().to_string();
        {
            let mut store = self.settings_store.lock().await;
            let mut current = store.get().clone();
            current.groq_api_key = if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.clone())
            };
            store.update(current).map_err(|e| e.to_string())?;
        }

        // Apply new key to DictationEngine recognizer
        let adapter: Arc<dyn voice_to_text_core::recognizer::SpeechRecognizer> =
            if trimmed.is_empty() {
                Arc::new(
                    voice_to_text_core::recognizer::FakeSpeechRecognizer::with_canned_text(
                        "Chưa cấu hình Groq API Key.",
                    ),
                )
            } else {
                Arc::new(voice_to_text_core::recognizer::GroqWhisperAdapter::with_api_key(trimmed))
            };
        let mut engine = self.engine.lock().await;
        engine.set_recognizer(adapter);
        info!("Updated dictation engine with new Groq API key");
        Ok(())
    }

    /// Validates a Groq API Key by testing connectivity against Groq Cloud API.
    pub async fn test_groq_connection(
        &self,
        candidate_key: Option<String>,
    ) -> ConnectionTestResult {
        let key = match candidate_key.filter(|k| !k.trim().is_empty()) {
            Some(k) => k,
            None => match self.get_api_key().await {
                Some(k) if !k.trim().is_empty() => k,
                _ => {
                    return ConnectionTestResult {
                        success: false,
                        message: "Chưa cấu hình Groq API Key.".to_string(),
                    };
                }
            },
        };

        match voice_to_text_core::recognizer::GroqWhisperAdapter::test_connection(&key).await {
            Ok(true) => ConnectionTestResult {
                success: true,
                message: "Đã kết nối thành công tới Groq Cloud API.".to_string(),
            },
            Ok(false) => ConnectionTestResult {
                success: false,
                message: "Không thể xác thực với Groq API.".to_string(),
            },
            Err(err) => ConnectionTestResult {
                success: false,
                message: format!("Lỗi kết nối Groq API: {err}"),
            },
        }
    }

    /// Returns the currently active global hotkey.
    pub async fn get_hotkey(&self) -> String {
        let store = self.settings_store.lock().await;
        store.get().hotkey.clone()
    }

    /// Updates the configured hotkey.
    pub async fn set_hotkey(&self, new_hotkey: String) -> Result<(), String> {
        let trimmed = new_hotkey.trim().to_lowercase();
        if trimmed.is_empty() {
            return Err("Phím tắt không được để trống".to_string());
        }
        let mut store = self.settings_store.lock().await;
        let mut current = store.get().clone();
        current.hotkey = trimmed;
        store.update(current).map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Returns the current activation mode.
    pub async fn get_activation_mode(&self) -> ActivationMode {
        self.state_machine.lock().await.mode()
    }

    /// Updates the activation mode and persists it to settings.
    pub async fn set_activation_mode(&self, mode: ActivationMode) -> Result<(), String> {
        {
            let mut sm = self.state_machine.lock().await;
            sm.set_mode(mode);
        }
        let mut store = self.settings_store.lock().await;
        let mut current = store.get().clone();
        current.activation_mode = mode;
        store.update(current).map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Computes and returns audio buffer cache usage statistics.
    pub async fn get_cache_stats(&self) -> Result<CacheStatsDto, DictationError> {
        let engine = self.engine.lock().await;
        let bytes = engine.cache_size()?;
        let file_count = engine.storage().audio_storage().list_audio_files()?.len();
        let megabytes = (bytes as f64) / (1024.0 * 1024.0);
        Ok(CacheStatsDto {
            file_count,
            bytes,
            megabytes,
        })
    }

    /// Immediately wipes all cached audio files while indefinitely preserving transcripts.
    pub async fn purge_cache(&self) -> Result<PurgeStatsDto, DictationError> {
        let mut engine = self.engine.lock().await;
        let stats = engine.purge_audio_cache()?;
        let megabytes_reclaimed = (stats.bytes_reclaimed as f64) / (1024.0 * 1024.0);
        Ok(PurgeStatsDto {
            files_removed: stats.files_removed,
            bytes_reclaimed: stats.bytes_reclaimed,
            megabytes_reclaimed,
        })
    }

    /// Retrieves all historical transcription sessions, sorted with newest first.
    pub async fn get_transcription_history(&self) -> Vec<HistoryItemDto> {
        let engine = self.engine.lock().await;
        let records = engine.history();
        let mut items: Vec<HistoryItemDto> = records
            .into_iter()
            .map(|r| {
                let (has_audio, audio_size_bytes) = match &r.audio_file_path {
                    Some(path) if path.exists() => {
                        let size = std::fs::metadata(path).ok().map(|m| m.len());
                        (true, size)
                    }
                    _ => (false, None),
                };
                HistoryItemDto {
                    id: r.id,
                    timestamp: r.timestamp.to_rfc3339(),
                    timestamp_epoch_ms: r.timestamp.timestamp_millis(),
                    duration_sec: r.duration_sec,
                    transcript_text: r.transcript_text,
                    has_audio,
                    audio_size_bytes,
                }
            })
            .collect();
        items.sort_by_key(|a| std::cmp::Reverse(a.timestamp_epoch_ms));
        items
    }

    /// Retrieves binary audio buffer as base64 data URL for a given session ID.
    pub async fn get_audio_data(&self, id: &str) -> Result<String, String> {
        let engine = self.engine.lock().await;
        let records = engine.history();
        let record = records
            .iter()
            .find(|r| r.id == id)
            .ok_or_else(|| format!("Không tìm thấy bản ghi phiên âm có ID '{id}'"))?;

        let audio_path = record
            .audio_file_path
            .as_ref()
            .ok_or_else(|| "Audio buffer đã bị xóa hoặc hết hạn".to_string())?;

        if !audio_path.exists() {
            return Err("Tệp audio buffer không còn tồn tại trên ổ đĩa".to_string());
        }

        let bytes = std::fs::read(audio_path).map_err(|e| format!("Lỗi đọc tệp audio: {e}"))?;
        let base64_str = base64_encode(&bytes);
        Ok(format!("data:audio/wav;base64,{base64_str}"))
    }

    /// Deletes a specific history record and its associated audio file.
    pub async fn delete_history_item(&self, id: &str) -> Result<bool, String> {
        let mut engine = self.engine.lock().await;
        engine.delete_history_record(id).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_utils::{
        create_test_service, create_test_service_with_clipboard_injector,
        create_test_service_with_dynamic_source, create_test_service_with_recognizer,
    };
    use std::time::Duration;
    use tempfile::tempdir;
    use voice_to_text_core::injector::desktop::ClipboardContent;
    use voice_to_text_core::injector::PasteShortcut;
    use voice_to_text_core::recognizer::FakeSpeechRecognizer;

    #[tokio::test]
    async fn test_service_push_to_talk_workflow() {
        let text = "Việt Nam đất nước tuyệt vời.";
        let temp_dir = tempdir().expect("tempdir");
        let (service, injector) = create_test_service(text, temp_dir.path());
        let t0 = Instant::now();

        // 1. User presses and holds Ctrl+Space
        let act1 = service
            .handle_shortcut_event_at(ShortcutEvent::Pressed, t0)
            .await
            .expect("press");
        assert_eq!(act1, ActivationAction::StartSession);

        // Verify engine is recording
        {
            let engine = service.engine.lock().await;
            assert!(engine.is_recording());
        }

        // 2. Key repeats while held
        let act_rep = service
            .handle_shortcut_event_at(ShortcutEvent::Pressed, t0 + Duration::from_millis(200))
            .await
            .expect("repeat");
        assert_eq!(act_rep, ActivationAction::None);

        // 3. User releases after 1200ms (Push-to-Talk finalized)
        let act_rel = service
            .handle_shortcut_event_at(ShortcutEvent::Released, t0 + Duration::from_millis(1200))
            .await
            .expect("release");
        assert_eq!(act_rel, ActivationAction::StopAndTranscribe);

        // Assert engine injected text directly into cursor
        assert_eq!(injector.count(), 1);
        assert_eq!(injector.last_injected().as_deref(), Some(text));

        // Engine session is no longer active
        {
            let engine = service.engine.lock().await;
            assert!(!engine.is_recording());
            assert_eq!(engine.history().len(), 1);
            assert_eq!(engine.history()[0].transcript_text, text);
        }
    }

    #[tokio::test]
    async fn test_service_toggle_mode_workflow() {
        let text = "Chế độ toggle hoạt động chính xác.";
        let temp_dir = tempdir().expect("tempdir");
        let (service, injector) = create_test_service(text, temp_dir.path());
        let t0 = Instant::now();

        // 1. User taps Ctrl+Space (press & quick release < 350ms)
        let act1 = service
            .handle_shortcut_event_at(ShortcutEvent::Pressed, t0)
            .await
            .expect("press");
        assert_eq!(act1, ActivationAction::StartSession);

        let act2 = service
            .handle_shortcut_event_at(ShortcutEvent::Released, t0 + Duration::from_millis(100))
            .await
            .expect("quick release");
        assert_eq!(act2, ActivationAction::None); // Remains active session!

        assert!(matches!(
            service.current_activation_state().await,
            ActivationState::ToggleActive
        ));

        // 2. User taps again 3 seconds later to stop
        let act3 = service
            .handle_shortcut_event_at(ShortcutEvent::Pressed, t0 + Duration::from_millis(3000))
            .await
            .expect("second press");
        assert_eq!(act3, ActivationAction::StopAndTranscribe);

        // Key release from second tap
        let act4 = service
            .handle_shortcut_event_at(ShortcutEvent::Released, t0 + Duration::from_millis(3100))
            .await
            .expect("second release");
        assert_eq!(act4, ActivationAction::None);
        assert_eq!(
            service.current_activation_state().await,
            ActivationState::Idle
        );

        // Assert text was injected
        assert_eq!(injector.count(), 1);
        assert_eq!(injector.last_injected().as_deref(), Some(text));
    }

    #[tokio::test]
    async fn test_service_with_custom_tap_threshold() {
        let temp_dir = tempdir().expect("tempdir");
        let (base_service, _injector) =
            create_test_service("Ngưỡng tap tùy chỉnh.", temp_dir.path());
        let engine = base_service.engine();
        let custom_service = DesktopService::with_tap_threshold(engine, Duration::from_millis(600));
        let t0 = Instant::now();

        // Quick release at 450ms is below custom 600ms threshold -> stays ToggleActive
        custom_service
            .handle_shortcut_event_at(ShortcutEvent::Pressed, t0)
            .await
            .expect("press");
        custom_service
            .handle_shortcut_event_at(ShortcutEvent::Released, t0 + Duration::from_millis(450))
            .await
            .expect("release");
        assert_eq!(
            custom_service.current_activation_state().await,
            ActivationState::ToggleActive
        );
    }

    #[tokio::test]
    async fn test_service_error_resets_state_and_enables_retry() {
        let temp_dir = tempdir().expect("tempdir");
        let recognizer = Arc::new(FakeSpeechRecognizer::with_error("Cloud API unreachable"));
        let (service, injector) =
            create_test_service_with_recognizer(recognizer.clone(), temp_dir.path());
        let t0 = Instant::now();

        // Push-to-Talk
        service
            .handle_shortcut_event_at(ShortcutEvent::Pressed, t0)
            .await
            .expect("start");

        let err_res = service
            .handle_shortcut_event_at(ShortcutEvent::Released, t0 + Duration::from_millis(1000))
            .await;

        assert!(err_res.is_err());
        // State machine reset to Idle after error
        assert_eq!(
            service.current_activation_state().await,
            ActivationState::Idle
        );

        // Zero re-speaking: configure recognizer to succeed now and retry from Audio Buffer
        recognizer.set_canned_text("Đã khôi phục sau lỗi mạng!");
        let retried = service.retry_last().await.expect("retry");
        assert_eq!(retried, "Đã khôi phục sau lỗi mạng!");
        assert_eq!(injector.count(), 1);
        assert_eq!(
            injector.last_injected().as_deref(),
            Some("Đã khôi phục sau lỗi mạng!")
        );
    }

    #[tokio::test]
    async fn test_service_audio_encoding_error_reporting_and_retry() {
        let temp_dir = tempdir().expect("tempdir");
        let encoding_err = "Speech recognition error: Audio encoding error: Opus encoding failed: Invalid frame rate";
        let recognizer = Arc::new(FakeSpeechRecognizer::with_error(encoding_err));
        let (service, injector) =
            create_test_service_with_recognizer(recognizer.clone(), temp_dir.path());

        let emitted_states = Arc::new(std::sync::Mutex::new(Vec::new()));
        let states_clone = emitted_states.clone();
        service
            .add_state_listener(Arc::new(move |state: &DictationState| {
                states_clone.lock().unwrap().push(state.clone());
            }))
            .await;

        let t0 = Instant::now();
        service
            .handle_shortcut_event_at(ShortcutEvent::Pressed, t0)
            .await
            .expect("start");

        let err_res = service
            .handle_shortcut_event_at(ShortcutEvent::Released, t0 + Duration::from_millis(800))
            .await;

        assert!(err_res.is_err());
        assert_eq!(
            service.current_activation_state().await,
            ActivationState::Idle
        );

        let states = emitted_states.lock().unwrap().clone();
        assert_eq!(states.len(), 3);
        assert_eq!(states[0], DictationState::SessionActive);
        assert_eq!(states[1], DictationState::Transcribing);
        match &states[2] {
            DictationState::Error {
                error_message,
                buffer_duration_sec,
            } => {
                assert!(
                    error_message.contains("Audio encoding error: Opus encoding failed"),
                    "Expected AudioEncodingError message, got: {error_message}"
                );
                assert!(*buffer_duration_sec > 0.0);
            }
            other => panic!("Expected Error state, got {:?}", other),
        }

        // Zero re-speaking retry succeeds
        let recovered = "Khôi phục thành công sau khi sửa lỗi encoding";
        recognizer.set_canned_text(recovered);
        let retried = service.retry_last().await.expect("retry last");
        assert_eq!(retried, recovered);
        assert_eq!(injector.count(), 1);
        assert_eq!(injector.last_injected().as_deref(), Some(recovered));
    }

    #[tokio::test]
    async fn test_service_emits_dictation_states_on_success_lifecycle() {
        let temp_dir = tempdir().expect("tempdir");
        let text = "Kiểm tra chu trình phát sự kiện DictationState.";
        let (service, _) = create_test_service(text, temp_dir.path());

        let emitted_states = Arc::new(std::sync::Mutex::new(Vec::new()));
        let states_clone = emitted_states.clone();
        service
            .add_state_listener(Arc::new(move |state: &DictationState| {
                states_clone.lock().unwrap().push(state.clone());
            }))
            .await;

        let t0 = Instant::now();
        // 1. Press hotkey -> SessionActive
        service
            .handle_shortcut_event_at(ShortcutEvent::Pressed, t0)
            .await
            .expect("press");

        // 2. Release after hold -> Transcribing -> Success
        service
            .handle_shortcut_event_at(ShortcutEvent::Released, t0 + Duration::from_millis(1000))
            .await
            .expect("release");

        let states = emitted_states.lock().unwrap().clone();
        assert_eq!(states.len(), 3);
        assert_eq!(states[0], DictationState::SessionActive);
        assert_eq!(states[1], DictationState::Transcribing);
        match &states[2] {
            DictationState::Success {
                transcript_snippet, ..
            } => {
                assert!(transcript_snippet.contains("Kiểm tra"));
            }
            other => panic!("Expected DictationState::Success, got {:?}", other),
        }
    }

    #[tokio::test]
    async fn test_service_emits_error_and_retry_states() {
        let temp_dir = tempdir().expect("tempdir");
        let recognizer = Arc::new(FakeSpeechRecognizer::with_error("Kết nối timeout"));
        let (service, _) = create_test_service_with_recognizer(recognizer.clone(), temp_dir.path());

        let emitted_states = Arc::new(std::sync::Mutex::new(Vec::new()));
        let states_clone = emitted_states.clone();
        service
            .add_state_listener(Arc::new(move |state: &DictationState| {
                states_clone.lock().unwrap().push(state.clone());
            }))
            .await;

        let t0 = Instant::now();
        service
            .handle_shortcut_event_at(ShortcutEvent::Pressed, t0)
            .await
            .expect("press");
        let _ = service
            .handle_shortcut_event_at(ShortcutEvent::Released, t0 + Duration::from_millis(1000))
            .await;

        {
            let states = emitted_states.lock().unwrap().clone();
            assert_eq!(states.len(), 3);
            assert_eq!(states[0], DictationState::SessionActive);
            assert_eq!(states[1], DictationState::Transcribing);
            match &states[2] {
                DictationState::Error { error_message, .. } => {
                    assert!(error_message.contains("Kết nối timeout"));
                }
                other => panic!("Expected DictationState::Error, got {:?}", other),
            }
        }

        // Retry with zero re-speaking
        recognizer.set_canned_text("Đã hồi phục sau lỗi.");
        let retried = service.retry_last().await.expect("retry");
        assert_eq!(retried, "Đã hồi phục sau lỗi.");

        let states = emitted_states.lock().unwrap().clone();
        assert_eq!(states.len(), 5);
        assert_eq!(states[3], DictationState::Transcribing);
        match &states[4] {
            DictationState::Success {
                transcript_snippet, ..
            } => {
                assert!(transcript_snippet.contains("Đã hồi phục"));
            }
            other => panic!("Expected DictationState::Success, got {:?}", other),
        }
    }

    #[tokio::test]
    async fn test_service_dismiss_and_return_to_idle() {
        let temp_dir = tempdir().expect("tempdir");
        let (service, _) = create_test_service("Hủy phiên làm việc", temp_dir.path());

        let emitted_states = Arc::new(std::sync::Mutex::new(Vec::new()));
        let states_clone = emitted_states.clone();
        service
            .add_state_listener(Arc::new(move |state: &DictationState| {
                states_clone.lock().unwrap().push(state.clone());
            }))
            .await;

        let t0 = Instant::now();
        service
            .handle_shortcut_event_at(ShortcutEvent::Pressed, t0)
            .await
            .expect("press");
        assert_eq!(
            service.current_activation_state().await,
            ActivationState::PressPending { pressed_at: t0 }
        );

        // Dismiss session
        service.dismiss().await;
        assert_eq!(
            service.current_activation_state().await,
            ActivationState::Idle
        );

        let states = emitted_states.lock().unwrap().clone();
        assert_eq!(states.len(), 2);
        assert_eq!(states[0], DictationState::SessionActive);
        assert_eq!(states[1], DictationState::Idle);

        // return_to_idle also emits Idle
        service.return_to_idle().await;
        let states2 = emitted_states.lock().unwrap().clone();
        assert_eq!(states2.len(), 3);
        assert_eq!(states2[2], DictationState::Idle);
    }

    #[tokio::test]
    async fn test_service_stop_and_transcribe_explicit() {
        let temp_dir = tempdir().expect("tempdir");
        let text = "Dừng và chèn thủ công từ giao diện.";
        let (service, injector) = create_test_service(text, temp_dir.path());

        // Start session via hotkey press
        service
            .handle_shortcut_event_at(ShortcutEvent::Pressed, Instant::now())
            .await
            .expect("press");
        assert!(service.engine.lock().await.is_recording());

        // Call stop_and_transcribe explicitly
        let res = service
            .stop_and_transcribe()
            .await
            .expect("stop & transcribe");
        assert_eq!(res, text);
        assert_eq!(injector.count(), 1);
        assert_eq!(injector.last_injected().as_deref(), Some(text));
        assert!(!service.engine.lock().await.is_recording());
        assert_eq!(
            service.current_activation_state().await,
            ActivationState::Idle
        );
    }

    #[test]
    fn test_truncate_snippet_logic() {
        assert_eq!(truncate_snippet("Ngắn gọn", 10), "Ngắn gọn");
        assert_eq!(
            truncate_snippet("Một đoạn văn bản rất dài cần phải được rút gọn lại", 15),
            "Một đoạn văn bả..."
        );
    }

    #[tokio::test]
    async fn test_service_full_turn_streaming_and_recorder_queue_flush() {
        let temp_dir = tempdir().expect("tempdir");
        let expected_text = "Toàn bộ phiên thu âm Push-to-Talk được gom đẩy đủ không mất chữ cuối.";
        let recognizer = Arc::new(FakeSpeechRecognizer::with_canned_text(expected_text));
        let (service, source, injector) =
            create_test_service_with_dynamic_source(recognizer, temp_dir.path());
        let t0 = Instant::now();

        // 1. Press hotkey (PTT start)
        let act1 = service
            .handle_shortcut_event_at(ShortcutEvent::Pressed, t0)
            .await
            .expect("press");
        assert_eq!(act1, ActivationAction::StartSession);
        assert!(service.engine().lock().await.is_recording());

        // 2. Stream leading speech chunk (1000 samples)
        let chunk1: Vec<i16> = (1..=1000).collect();
        source.push_samples(&chunk1);

        // 3. Stream middle speech chunk (2000 samples)
        let chunk2: Vec<i16> = (1001..=3000).collect();
        source.push_samples(&chunk2);

        // 4. Stream trailing speech chunk (500 samples) right before release
        let chunk3: Vec<i16> = (3001..=3500).collect();
        source.push_samples(&chunk3);

        // 5. Release hotkey after 1200ms (> tap_threshold)
        let act2 = service
            .handle_shortcut_event_at(ShortcutEvent::Released, t0 + Duration::from_millis(1200))
            .await
            .expect("release");
        assert_eq!(act2, ActivationAction::StopAndTranscribe);

        // 6. Verify zero trailing truncation: all 3500 samples were flushed and preserved
        let engine = service.engine();
        let engine_lock = engine.lock().await;
        let last_audio = engine_lock.last_audio().expect("last audio");
        assert_eq!(last_audio.samples.len(), 3500);
        let expected_samples: Vec<i16> = (1..=3500).collect();
        assert_eq!(last_audio.samples, expected_samples);

        // 7. Verify audio buffer was safely saved to disk
        let saved_path = engine_lock.last_audio_path().expect("saved audio path");
        assert!(saved_path.exists());
        let loaded_disk_audio = engine_lock
            .storage()
            .load_audio(saved_path)
            .expect("load audio");
        assert_eq!(loaded_disk_audio.samples, expected_samples);

        // 8. Verify transcript injected into cursor
        assert_eq!(injector.count(), 1);
        assert_eq!(injector.last_injected().as_deref(), Some(expected_text));

        // 9. State machine returned to Idle
        drop(engine_lock);
        assert_eq!(
            service.current_activation_state().await,
            ActivationState::Idle
        );
    }

    #[tokio::test]
    async fn test_service_toggle_mode_streaming_and_stop_finalization() {
        let temp_dir = tempdir().expect("tempdir");
        let expected_text = "Toàn bộ phiên thu âm Toggle Mode hoàn chỉnh.";
        let recognizer = Arc::new(FakeSpeechRecognizer::with_canned_text(expected_text));
        let (service, source, injector) =
            create_test_service_with_dynamic_source(recognizer, temp_dir.path());
        let t0 = Instant::now();

        // 1. Quick tap press
        let act1 = service
            .handle_shortcut_event_at(ShortcutEvent::Pressed, t0)
            .await
            .expect("tap press");
        assert_eq!(act1, ActivationAction::StartSession);

        // Quick tap release (< 350ms) -> enters ToggleActive
        let act2 = service
            .handle_shortcut_event_at(ShortcutEvent::Released, t0 + Duration::from_millis(100))
            .await
            .expect("tap release");
        assert_eq!(act2, ActivationAction::None);
        assert_eq!(
            service.current_activation_state().await,
            ActivationState::ToggleActive
        );

        // 2. Stream speech samples continuously during toggle session
        let samples: Vec<i16> = (500..=2500).collect();
        source.push_samples(&samples);

        // 3. User taps second time 2 seconds later to stop and transcribe
        let t1 = t0 + Duration::from_secs(2);
        let act3 = service
            .handle_shortcut_event_at(ShortcutEvent::Pressed, t1)
            .await
            .expect("second press stop");
        assert_eq!(act3, ActivationAction::StopAndTranscribe);

        // Release from second tap
        let act4 = service
            .handle_shortcut_event_at(ShortcutEvent::Released, t1 + Duration::from_millis(80))
            .await
            .expect("second release");
        assert_eq!(act4, ActivationAction::None);
        assert_eq!(
            service.current_activation_state().await,
            ActivationState::Idle
        );

        // 4. Verify all samples are in audio buffer and saved on disk
        let engine = service.engine();
        let engine_lock = engine.lock().await;
        assert_eq!(engine_lock.last_audio().expect("audio").samples, samples);
        let audio_path = engine_lock.last_audio_path().expect("path");
        assert!(audio_path.exists());

        // 5. Verify text injection
        assert_eq!(injector.count(), 1);
        assert_eq!(injector.last_injected().as_deref(), Some(expected_text));
    }

    #[tokio::test]
    async fn test_service_clipboard_save_paste_restore_integration() {
        let temp_dir = tempdir().expect("tempdir");
        let initial_clipboard = "Nội dung clipboard quan trọng trước khi gõ.";
        let transcribed_text = "Hệ thống tự động dán và khôi phục clipboard thành công.";
        let recognizer = Arc::new(FakeSpeechRecognizer::with_canned_text(transcribed_text));

        let (service, source, cb_state, kb_sim) = create_test_service_with_clipboard_injector(
            recognizer,
            temp_dir.path(),
            initial_clipboard,
        );
        let t0 = Instant::now();

        // 1. Start Push-to-Talk session
        service
            .handle_shortcut_event_at(ShortcutEvent::Pressed, t0)
            .await
            .expect("press");

        // 2. Stream audio
        let samples: Vec<i16> = (1..=1600).collect();
        source.push_samples(&samples);

        // 3. Release hotkey (finalizes session and triggers DesktopClipboardInjector)
        let act = service
            .handle_shortcut_event_at(ShortcutEvent::Released, t0 + Duration::from_millis(600))
            .await
            .expect("release");
        assert_eq!(act, ActivationAction::StopAndTranscribe);

        // 4. Verify clipboard operations:
        let state = cb_state.lock().unwrap();
        // Transcribed text was set into clipboard
        assert_eq!(state.set_text_calls, vec![transcribed_text.to_string()]);
        // Paste event (Ctrl+V) was simulated
        assert_eq!(kb_sim.events(), vec![PasteShortcut::CtrlV]);
        // User's original clipboard was restored
        assert_eq!(
            state.current,
            ClipboardContent::Text(initial_clipboard.to_string())
        );
    }
}
