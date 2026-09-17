use std::sync::Arc;
use std::time::Instant;
use tokio::sync::Mutex;
use tracing::{error, info};

use voice_to_text_core::engine::DictationEngine;
use voice_to_text_core::error::DictationError;

use crate::activation::{ActivationAction, ActivationState, ActivationStateMachine, ShortcutEvent};

/// Desktop background service coordinating the global hotkey state machine,
/// dictation session lifecycle, Groq transcription, and text injection.
pub struct DesktopService {
    state_machine: Mutex<ActivationStateMachine>,
    engine: Arc<Mutex<DictationEngine>>,
}

impl DesktopService {
    /// Creates a new `DesktopService` wrapping a `DictationEngine`.
    pub fn new(engine: Arc<Mutex<DictationEngine>>) -> Self {
        Self {
            state_machine: Mutex::new(ActivationStateMachine::default()),
            engine,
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
        }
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
                    return Err(err);
                }
            }

            ActivationAction::StopAndTranscribe => {
                info!("Global hotkey finalized: stopping dictation session, transcribing, and injecting");
                let mut engine = self.engine.lock().await;
                match engine.trigger_release().await {
                    Ok(text) => {
                        info!("Transcription and injection succeeded: '{text}'");
                    }
                    Err(err) => {
                        error!("Transcription / injection failed: {err}");
                        let mut sm = self.state_machine.lock().await;
                        sm.reset();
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
        let mut engine = self.engine.lock().await;
        engine.retry_last().await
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
}
