use std::sync::Arc;
use std::time::Instant;
use tokio::sync::Mutex;
use tracing::{error, info};

use voice_to_text_core::engine::DictationEngine;
use voice_to_text_core::error::DictationError;

use crate::activation::{ActivationAction, ActivationState, ActivationStateMachine, ShortcutEvent};

use serde::{Deserialize, Serialize};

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
}

impl DesktopService {
    /// Creates a new `DesktopService` wrapping a `DictationEngine`.
    pub fn new(engine: Arc<Mutex<DictationEngine>>) -> Self {
        Self {
            state_machine: Mutex::new(ActivationStateMachine::default()),
            engine,
            state_listeners: Mutex::new(Vec::new()),
        }
    }

    /// Creates a new `DesktopService` with a custom tap threshold duration
    /// for distinguishing between Push-to-Talk and Toggle activation modes.
    pub fn with_tap_threshold(
        engine: Arc<Mutex<DictationEngine>>,
        tap_threshold: std::time::Duration,
    ) -> Self {
        Self {
            state_machine: Mutex::new(ActivationStateMachine::new(tap_threshold)),
            engine,
            state_listeners: Mutex::new(Vec::new()),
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
                if let Err(err) = engine.trigger_press() {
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
                match engine.trigger_release().await {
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_utils::{create_test_service, create_test_service_with_recognizer};
    use std::time::Duration;
    use tempfile::tempdir;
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

    #[test]
    fn test_truncate_snippet_logic() {
        assert_eq!(truncate_snippet("Ngắn gọn", 10), "Ngắn gọn");
        assert_eq!(
            truncate_snippet("Một đoạn văn bản rất dài cần phải được rút gọn lại", 15),
            "Một đoạn văn bả..."
        );
    }
}
