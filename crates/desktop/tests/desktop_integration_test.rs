use std::sync::Arc;
use std::time::{Duration, Instant};
use tempfile::tempdir;

use voice_to_text_desktop::test_utils::create_test_service;
use voice_to_text_desktop::{ActivationAction, ActivationState, ShortcutEvent};

#[tokio::test]
async fn test_desktop_dual_activation_push_to_talk_and_toggle() {
    let temp_dir = tempdir().expect("tempdir");
    let canned = "Tích hợp desktop daemon và hotkey toàn hệ thống.";
    let (service, injector) = create_test_service(canned, temp_dir.path());
    let t0 = Instant::now();

    // 1. Push-to-Talk execution (Hold > 350ms)
    let act_press = service
        .handle_shortcut_event_at(ShortcutEvent::Pressed, t0)
        .await
        .expect("press");
    assert_eq!(act_press, ActivationAction::StartSession);

    let act_release = service
        .handle_shortcut_event_at(ShortcutEvent::Released, t0 + Duration::from_millis(500))
        .await
        .expect("release");
    assert_eq!(act_release, ActivationAction::StopAndTranscribe);

    assert_eq!(injector.count(), 1);
    assert_eq!(injector.last_injected().as_deref(), Some(canned));
    assert_eq!(
        service.current_activation_state().await,
        ActivationState::Idle
    );

    // 2. Toggle Mode execution (Tap < 350ms, then Tap again later)
    let t1 = t0 + Duration::from_secs(2);
    let act_tap_start = service
        .handle_shortcut_event_at(ShortcutEvent::Pressed, t1)
        .await
        .expect("tap start");
    assert_eq!(act_tap_start, ActivationAction::StartSession);

    let act_tap_release = service
        .handle_shortcut_event_at(ShortcutEvent::Released, t1 + Duration::from_millis(150))
        .await
        .expect("tap release");
    assert_eq!(act_tap_release, ActivationAction::None);
    assert!(matches!(
        service.current_activation_state().await,
        ActivationState::ToggleActive
    ));

    let t2 = t1 + Duration::from_secs(4);
    let act_tap_stop = service
        .handle_shortcut_event_at(ShortcutEvent::Pressed, t2)
        .await
        .expect("tap stop");
    assert_eq!(act_tap_stop, ActivationAction::StopAndTranscribe);

    let act_tap_final_release = service
        .handle_shortcut_event_at(ShortcutEvent::Released, t2 + Duration::from_millis(100))
        .await
        .expect("tap final release");
    assert_eq!(act_tap_final_release, ActivationAction::None);
    assert_eq!(
        service.current_activation_state().await,
        ActivationState::Idle
    );

    assert_eq!(injector.count(), 2);
}

#[tokio::test]
async fn test_desktop_floating_indicator_state_machine_and_retry_toast() {
    let temp_dir = tempdir().expect("tempdir");
    let error_msg = "Không thể kết nối đến Groq API (503 Service Unavailable)";
    let recognizer =
        Arc::new(voice_to_text_core::recognizer::FakeSpeechRecognizer::with_error(error_msg));
    let (service, injector) =
        voice_to_text_desktop::test_utils::create_test_service_with_recognizer(
            recognizer.clone(),
            temp_dir.path(),
        );

    // Track DictationState transitions received by the floating indicator UI
    let recorded_states = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let states_sink = recorded_states.clone();
    service
        .add_state_listener(std::sync::Arc::new(
            move |state: &voice_to_text_desktop::DictationState| {
                states_sink.lock().unwrap().push(state.clone());
            },
        ))
        .await;

    let t0 = Instant::now();

    // 1. Hotkey Pressed: User starts speaking -> Indicator enters SessionActive (sound wave)
    let act1 = service
        .handle_shortcut_event_at(ShortcutEvent::Pressed, t0)
        .await
        .expect("press");
    assert_eq!(act1, ActivationAction::StartSession);

    // 2. Hotkey Released: Finalize audio -> Indicator enters Transcribing (spinner) -> Error (Retry Toast)
    let act2 = service
        .handle_shortcut_event_at(ShortcutEvent::Released, t0 + Duration::from_millis(600))
        .await;
    assert!(act2.is_err());

    {
        let states = recorded_states.lock().unwrap().clone();
        assert_eq!(states.len(), 3);
        assert_eq!(
            states[0],
            voice_to_text_desktop::DictationState::SessionActive
        );
        assert_eq!(
            states[1],
            voice_to_text_desktop::DictationState::Transcribing
        );
        match &states[2] {
            voice_to_text_desktop::DictationState::Error {
                error_message,
                buffer_duration_sec,
            } => {
                assert!(error_message.contains("503"));
                assert!(*buffer_duration_sec >= 0.0);
            }
            other => panic!("Expected Error state for Retry Toast, got: {:?}", other),
        }
    }

    // 3. User clicks [Thử lại (Retry)] on the Retry Toast: Zero re-speaking recovery
    // Update recognizer to succeed
    let recovered_text = "Phục hồi thành công từ Audio Buffer an toàn!";
    recognizer.set_canned_text(recovered_text);

    let retry_res = service.retry_last().await.expect("retry succeeded");
    assert_eq!(retry_res, recovered_text);

    // Assert text injection occurred
    assert_eq!(injector.count(), 1);
    assert_eq!(injector.last_injected().as_deref(), Some(recovered_text));

    // Verify indicator states transitioned through Transcribing -> Success
    {
        let states = recorded_states.lock().unwrap().clone();
        assert_eq!(states.len(), 5);
        assert_eq!(
            states[3],
            voice_to_text_desktop::DictationState::Transcribing
        );
        match &states[4] {
            voice_to_text_desktop::DictationState::Success {
                transcript_snippet, ..
            } => {
                assert!(transcript_snippet.contains("Phục hồi thành công"));
            }
            other => panic!("Expected Success state, got: {:?}", other),
        }
    }

    // 4. Indicator / Session returns to Idle upon dismissal
    service.dismiss().await;
    {
        let states = recorded_states.lock().unwrap().clone();
        assert_eq!(states.len(), 6);
        assert_eq!(states[5], voice_to_text_desktop::DictationState::Idle);
    }
}
