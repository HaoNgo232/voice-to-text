use std::sync::Arc;
use std::time::{Duration, Instant};
use tempfile::tempdir;

use voice_to_text_core::injector::desktop::ClipboardContent;
use voice_to_text_core::injector::PasteShortcut;
use voice_to_text_core::recognizer::FakeSpeechRecognizer;
use voice_to_text_desktop::test_utils::{
    create_test_service, create_test_service_with_clipboard_injector,
};
use voice_to_text_desktop::{
    ActivationAction, ActivationMode, ActivationState, DictationState, ShortcutEvent,
};

#[tokio::test]
async fn test_desktop_full_turn_streaming_and_clipboard_injection_lifecycle() {
    let temp_dir = tempdir().expect("tempdir");
    let initial_clipboard = "Dữ liệu văn bản nhạy cảm trước khi đọc chính tả.";
    let canned_ptt = "Push-to-Talk: Toàn bộ phiên thu âm hoàn chỉnh.";
    let canned_toggle = "Toggle: Toàn bộ phiên thu âm hoàn chỉnh.";

    let recognizer = Arc::new(FakeSpeechRecognizer::with_canned_text(canned_ptt));
    let (service, source, cb_state, kb_sim) = create_test_service_with_clipboard_injector(
        recognizer.clone(),
        temp_dir.path(),
        initial_clipboard,
    );

    // Track DictationState transitions
    let recorded_states = Arc::new(std::sync::Mutex::new(Vec::new()));
    let states_sink = recorded_states.clone();
    service
        .add_state_listener(Arc::new(move |state: &DictationState| {
            states_sink.lock().unwrap().push(state.clone());
        }))
        .await;

    let t0 = Instant::now();

    // ==========================================
    // Phase 1: Push-to-Talk Full-Turn Lifecycle
    // ==========================================
    // 1. Hotkey Pressed: Start session
    let act1 = service
        .handle_shortcut_event_at(ShortcutEvent::Pressed, t0)
        .await
        .expect("press");
    assert_eq!(act1, ActivationAction::StartSession);

    // 2. Stream leading, middle, and trailing audio samples into recorder queue
    let ptt_samples: Vec<i16> = (1..=3200).collect();
    source.push_samples(&ptt_samples[0..1000]); // leading
    source.push_samples(&ptt_samples[1000..2800]); // middle
    source.push_samples(&ptt_samples[2800..3200]); // trailing right before release

    // 3. Hotkey Released after 800ms (> 350ms): Stop and transcribe
    let act2 = service
        .handle_shortcut_event_at(ShortcutEvent::Released, t0 + Duration::from_millis(800))
        .await
        .expect("release");
    assert_eq!(act2, ActivationAction::StopAndTranscribe);

    // 4. Assert zero trailing speech truncation & buffer saved to disk
    let engine = service.engine();
    let engine_lock = engine.lock().await;
    let saved_audio = engine_lock.last_audio().expect("saved audio");
    assert_eq!(saved_audio.samples.len(), 3200);
    assert_eq!(saved_audio.samples, ptt_samples);
    let audio_path = engine_lock.last_audio_path().expect("audio path");
    assert!(audio_path.exists());
    drop(engine_lock);

    // 5. Assert clipboard paste and restore occurred
    {
        let state = cb_state.lock().unwrap();
        assert_eq!(state.set_text_calls.last().unwrap(), canned_ptt);
        assert_eq!(kb_sim.events(), vec![PasteShortcut::CtrlV]);
        assert_eq!(
            state.current,
            ClipboardContent::Text(initial_clipboard.to_string())
        );
    }

    // 6. Assert indicator states transitioned: SessionActive -> Transcribing -> Success
    {
        let states = recorded_states.lock().unwrap().clone();
        assert_eq!(states.len(), 3);
        assert_eq!(states[0], DictationState::SessionActive);
        assert_eq!(states[1], DictationState::Transcribing);
        match &states[2] {
            DictationState::Success {
                latency_ms: _,
                transcript_snippet,
            } => {
                assert!(transcript_snippet.contains("Push-to-Talk"));
            }
            other => panic!("Expected Success, got {:?}", other),
        }
    }

    // ==========================================
    // Phase 2: Toggle Mode Full-Turn Lifecycle
    // ==========================================
    recognizer.set_canned_text(canned_toggle);
    let t1 = t0 + Duration::from_secs(3);

    // 1. Quick tap (< 350ms) to start toggle session
    let act3 = service
        .handle_shortcut_event_at(ShortcutEvent::Pressed, t1)
        .await
        .expect("toggle tap press");
    assert_eq!(act3, ActivationAction::StartSession);

    let act4 = service
        .handle_shortcut_event_at(ShortcutEvent::Released, t1 + Duration::from_millis(120))
        .await
        .expect("toggle tap release");
    assert_eq!(act4, ActivationAction::None);
    assert_eq!(
        service.current_activation_state().await,
        ActivationState::ToggleActive
    );

    // 2. Stream audio samples while in toggle session
    let toggle_samples: Vec<i16> = (4000..=6400).collect();
    source.push_samples(&toggle_samples);

    // 3. Second tap 2 seconds later to stop and transcribe
    let t2 = t1 + Duration::from_secs(2);
    let act5 = service
        .handle_shortcut_event_at(ShortcutEvent::Pressed, t2)
        .await
        .expect("toggle second tap press");
    assert_eq!(act5, ActivationAction::StopAndTranscribe);

    let act6 = service
        .handle_shortcut_event_at(ShortcutEvent::Released, t2 + Duration::from_millis(90))
        .await
        .expect("toggle second tap release");
    assert_eq!(act6, ActivationAction::None);
    assert_eq!(
        service.current_activation_state().await,
        ActivationState::Idle
    );

    // 4. Verify toggle audio buffer was saved on disk
    let engine2 = service.engine();
    let engine_lock2 = engine2.lock().await;
    assert_eq!(
        engine_lock2.last_audio().expect("toggle audio").samples,
        toggle_samples
    );
    let toggle_audio_path = engine_lock2.last_audio_path().expect("toggle path");
    assert!(toggle_audio_path.exists());
    drop(engine_lock2);

    // 5. Verify clipboard paste and restore for toggle session
    {
        let state = cb_state.lock().unwrap();
        assert_eq!(state.set_text_calls.last().unwrap(), canned_toggle);
        assert_eq!(
            kb_sim.events(),
            vec![PasteShortcut::CtrlV, PasteShortcut::CtrlV]
        );
        assert_eq!(
            state.current,
            ClipboardContent::Text(initial_clipboard.to_string())
        );
    }
}

#[tokio::test]
async fn test_desktop_zero_respeaking_retry_resilience() {
    let temp_dir = tempdir().expect("tempdir");
    let initial_clipboard = "Tài liệu đang soạn thảo dở dang...";
    let error_text = "504 Gateway Timeout: Không thể kết nối tới Groq LPU";
    let recovered_text = "Khôi phục thành công từ bộ nhớ đệm mà không cần nói lại.";

    let recognizer = Arc::new(FakeSpeechRecognizer::with_error(error_text));
    let (service, source, cb_state, kb_sim) = create_test_service_with_clipboard_injector(
        recognizer.clone(),
        temp_dir.path(),
        initial_clipboard,
    );

    let recorded_states = Arc::new(std::sync::Mutex::new(Vec::new()));
    let states_sink = recorded_states.clone();
    service
        .add_state_listener(Arc::new(move |state: &DictationState| {
            states_sink.lock().unwrap().push(state.clone());
        }))
        .await;

    let t0 = Instant::now();

    // 1. User starts Push-to-Talk session and speaks
    service
        .handle_shortcut_event_at(ShortcutEvent::Pressed, t0)
        .await
        .expect("press");
    let speech_samples: Vec<i16> = (100..=2500).collect();
    source.push_samples(&speech_samples);

    // 2. User releases hotkey -> cloud call fails with 504 Gateway Timeout
    let res = service
        .handle_shortcut_event_at(ShortcutEvent::Released, t0 + Duration::from_millis(700))
        .await;
    assert!(res.is_err());

    // 3. Audio buffer is safely preserved on disk despite recognizer failure!
    let disk_path = {
        let engine = service.engine();
        let engine_lock = engine.lock().await;
        let last_audio = engine_lock.last_audio().expect("last audio preserved");
        assert_eq!(last_audio.samples, speech_samples);
        let path = engine_lock
            .last_audio_path()
            .expect("disk path")
            .to_path_buf();
        assert!(path.exists());
        path
    };

    // 4. Verify indicator overlay received Error state with duration
    {
        let states = recorded_states.lock().unwrap().clone();
        assert_eq!(states.len(), 3);
        assert_eq!(states[0], DictationState::SessionActive);
        assert_eq!(states[1], DictationState::Transcribing);
        match &states[2] {
            DictationState::Error {
                error_message,
                buffer_duration_sec,
            } => {
                assert!(error_message.contains("504"));
                assert!(*buffer_duration_sec > 0.0);
            }
            other => panic!("Expected Error, got {:?}", other),
        }
    }

    // 5. User clicks Retry on Retry Toast: zero re-speaking!
    // Network is restored -> recognizer will now succeed
    recognizer.set_canned_text(recovered_text);

    let retry_res = service.retry_last().await.expect("retry succeed");
    assert_eq!(retry_res, recovered_text);

    // 6. Verify same audio samples were reused
    {
        let engine = service.engine();
        let engine_lock = engine.lock().await;
        assert_eq!(
            engine_lock.last_audio().expect("audio").samples,
            speech_samples
        );
        assert_eq!(engine_lock.last_audio_path(), Some(disk_path.as_path()));
    }

    // 7. Verify text was injected and previous clipboard content restored
    {
        let state = cb_state.lock().unwrap();
        assert_eq!(state.set_text_calls.last().unwrap(), recovered_text);
        assert_eq!(kb_sim.events(), vec![PasteShortcut::CtrlV]);
        assert_eq!(
            state.current,
            ClipboardContent::Text(initial_clipboard.to_string())
        );
    }

    // 8. Verify indicator states: Transcribing -> Success
    {
        let states = recorded_states.lock().unwrap().clone();
        assert_eq!(states.len(), 5);
        assert_eq!(states[3], DictationState::Transcribing);
        match &states[4] {
            DictationState::Success {
                transcript_snippet, ..
            } => {
                assert!(transcript_snippet.contains("Khôi phục"));
            }
            other => panic!("Expected Success, got {:?}", other),
        }
    }

    // 9. Session returns to Idle upon dismissal
    service.dismiss().await;
    {
        let states = recorded_states.lock().unwrap().clone();
        assert_eq!(states.len(), 6);
        assert_eq!(states[5], DictationState::Idle);
    }
}

#[tokio::test]
async fn test_desktop_dashboard_settings_and_history_integration() {
    let temp_dir = tempdir().expect("tempdir");
    let canned = "Kiểm tra tích hợp Dashboard cài đặt và lịch sử phiên âm.";
    let (service, _injector) = create_test_service(canned, temp_dir.path());

    // 1. Perform a dictation session in PushToTalk mode to generate history and audio cache
    service
        .set_activation_mode(ActivationMode::PushToTalk)
        .await
        .expect("set ptt mode");

    let t0 = Instant::now();
    service
        .handle_shortcut_event_at(ShortcutEvent::Pressed, t0)
        .await
        .expect("start");
    service
        .handle_shortcut_event_at(ShortcutEvent::Released, t0 + Duration::from_millis(500))
        .await
        .expect("release");

    // 2. Query history and verify record
    let history = service.get_transcription_history().await;
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].transcript_text, canned);
    assert!(history[0].has_audio);

    // 3. Verify base64 audio data retrieval
    let audio_b64 = service
        .get_audio_data(&history[0].id)
        .await
        .expect("audio data");
    assert!(audio_b64.starts_with("data:audio/wav;base64,"));

    // 4. Query cache stats
    let cache_stats = service.get_cache_stats().await.expect("cache stats");
    assert!(cache_stats.file_count >= 1);
    assert!(cache_stats.bytes > 0);

    // 5. Settings persistence (API Key, Hotkey, Activation Mode)
    assert_eq!(service.get_api_key().await, None);
    service
        .save_api_key("gsk_test_key_12345".to_string())
        .await
        .expect("save key");
    assert_eq!(
        service.get_api_key().await.as_deref(),
        Some("gsk_test_key_12345")
    );

    assert_eq!(service.get_hotkey().await, "ctrl+space");
    service
        .set_hotkey("alt+space".to_string())
        .await
        .expect("set hotkey");
    assert_eq!(service.get_hotkey().await, "alt+space");

    assert_eq!(
        service.get_activation_mode().await,
        ActivationMode::PushToTalk
    );
    service
        .set_activation_mode(ActivationMode::Toggle)
        .await
        .expect("set mode");
    assert_eq!(service.get_activation_mode().await, ActivationMode::Toggle);

    // 6. Purge cache: audio file is deleted, text transcript is preserved
    let purge_res = service.purge_cache().await.expect("purge");
    assert_eq!(purge_res.files_removed, 1);

    let cache_after = service.get_cache_stats().await.expect("cache after");
    assert_eq!(cache_after.file_count, 0);
    assert_eq!(cache_after.bytes, 0);

    // Transcript text still exists in history, but has_audio is now false!
    let history_after = service.get_transcription_history().await;
    assert_eq!(history_after.len(), 1);
    assert_eq!(history_after[0].transcript_text, canned);
    assert!(!history_after[0].has_audio);

    // 7. Delete history item
    let deleted = service
        .delete_history_item(&history_after[0].id)
        .await
        .expect("delete item");
    assert!(deleted);
    let history_final = service.get_transcription_history().await;
    assert_eq!(history_final.len(), 0);
}
