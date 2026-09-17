use std::sync::Arc;
use std::time::{Duration, Instant};
use tempfile::tempdir;
use tokio::sync::Mutex;

use voice_to_text_core::audio::{AudioBuffer, WavFileAudioSource};
use voice_to_text_core::engine::DictationEngine;
use voice_to_text_core::injector::InMemoryRecordingInjector;
use voice_to_text_core::recognizer::FakeSpeechRecognizer;

use voice_to_text_desktop::{ActivationAction, ActivationState, DesktopService, ShortcutEvent};

#[tokio::test]
async fn test_desktop_dual_activation_push_to_talk_and_toggle() {
    let temp_dir = tempdir().expect("tempdir");
    let dummy_buffer = AudioBuffer::new(16000, 1, vec![1, 2, 3]);
    let source = WavFileAudioSource::new(dummy_buffer);
    let canned = "Tích hợp desktop daemon và hotkey toàn hệ thống.";
    let recognizer = Arc::new(FakeSpeechRecognizer::with_canned_text(canned));
    let injector = Arc::new(InMemoryRecordingInjector::new());

    let engine = DictationEngine::with_cache_dir(Box::new(source), recognizer, temp_dir.path())
        .expect("engine")
        .with_injector(injector.clone());

    let service = DesktopService::new(Arc::new(Mutex::new(engine)));
    let t0 = Instant::now();

    // 1. Push-to-Talk execution (Hold > 350ms)
    let act_press = service
        .handle_shortcut_event_at(ShortcutEvent::Pressed, t0)
        .await
        .expect("press");
    assert_eq!(act_press, ActivationAction::StartRecording);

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
    assert_eq!(act_tap_start, ActivationAction::StartRecording);

    let act_tap_release = service
        .handle_shortcut_event_at(ShortcutEvent::Released, t1 + Duration::from_millis(150))
        .await
        .expect("tap release");
    assert_eq!(act_tap_release, ActivationAction::None);
    assert!(matches!(
        service.current_activation_state().await,
        ActivationState::ToggleRecording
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
