use std::sync::Arc;
use tempfile::tempdir;

use voice_to_text_core::audio::DynamicAudioSource;
use voice_to_text_core::engine::DictationEngine;
use voice_to_text_core::injector::InMemoryRecordingInjector;
use voice_to_text_core::recognizer::FakeSpeechRecognizer;

#[tokio::test]
async fn test_full_turn_continuous_capture_no_trailing_truncation() {
    let temp_cache = tempdir().expect("create temp dir");
    let source = DynamicAudioSource::new(16000, 1);
    let expected_transcript =
        "Đây là một câu hoàn chỉnh được thu âm liên tục không bị cắt cụt đuôi.";
    let recognizer = Arc::new(FakeSpeechRecognizer::with_canned_text(expected_transcript));
    let injector = Arc::new(InMemoryRecordingInjector::new());

    let mut engine = DictationEngine::with_cache_dir(
        Box::new(source.clone()),
        recognizer.clone(),
        temp_cache.path(),
    )
    .expect("create engine")
    .with_injector(injector.clone());

    // 1. Start continuous full-turn session
    engine.start_session().expect("start session");
    assert!(engine.is_recording());

    // 2. Stream audio continuously across multiple simulated speech chunks (e.g. 5 chunks)
    let mut total_expected_samples: Vec<i16> = Vec::new();
    for chunk_idx in 0..5 {
        let chunk: Vec<i16> =
            ((chunk_idx * 1000) as i16..((chunk_idx + 1) * 1000) as i16).collect();
        total_expected_samples.extend_from_slice(&chunk);
        source.push_samples(&chunk);
    }

    // 3. Immediately before trigger release, stream trailing speech chunk (in-flight speech)
    let trailing_chunk: Vec<i16> = vec![9999, 8888, 7777, 6666, 5555];
    total_expected_samples.extend_from_slice(&trailing_chunk);
    source.push_samples(&trailing_chunk);

    // 4. Stop capture, guarantee drain of all samples, save to disk, and transcribe
    let result = engine
        .stop_and_transcribe()
        .await
        .expect("stop and transcribe");
    assert_eq!(result, expected_transcript);
    assert!(!engine.is_recording());

    // 5. Assert: Audio buffer contains ALL samples from chunk 0 through trailing chunk without truncation
    let last_audio = engine.last_audio().expect("last audio buffer");
    assert_eq!(
        last_audio.samples.len(),
        total_expected_samples.len(),
        "Buffer length must exactly match sum of all streamed chunks"
    );
    assert_eq!(
        last_audio.samples, total_expected_samples,
        "Audio samples must match exactly in order without dropped trailing frames"
    );

    // 6. Assert: Audio was safely retained in 24-hour rolling cache with unique session UUID
    let cached_path = engine
        .last_audio_path()
        .expect("last audio path must exist")
        .to_path_buf();
    assert!(cached_path.exists());
    let filename = cached_path.file_name().unwrap().to_str().unwrap();
    assert!(
        filename.ends_with(".wav"),
        "Audio buffer must be saved with .wav extension"
    );

    let session_id = engine.last_session_id().expect("session ID");
    assert!(!session_id.is_empty());
    assert!(filename.contains(session_id));

    // 7. Assert: Text injector received the exact Vietnamese transcript
    assert_eq!(injector.count(), 1);
    assert_eq!(
        injector.last_injected().as_deref(),
        Some(expected_transcript)
    );

    // 8. Assert: History store recorded the turn
    let history = engine.history();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].id, session_id);
    assert_eq!(history[0].transcript_text, expected_transcript);
    assert_eq!(history[0].audio_file_path, Some(cached_path.clone()));
    let expected_duration = total_expected_samples.len() as f32 / 16000.0;
    assert!((history[0].duration_sec - expected_duration).abs() < 1e-4);
}

#[tokio::test]
async fn test_full_turn_retry_resilience_from_disk_after_failure() {
    let temp_cache = tempdir().expect("create temp dir");
    let source = DynamicAudioSource::new(16000, 1);
    let failing_recognizer = Arc::new(FakeSpeechRecognizer::with_error(
        "HTTP 503 Service Unavailable",
    ));

    let mut engine = DictationEngine::with_cache_dir(
        Box::new(source.clone()),
        failing_recognizer.clone(),
        temp_cache.path(),
    )
    .expect("create engine");

    // Start session and feed 3 seconds of audio (48,000 samples)
    engine.start_session().expect("start session");
    let test_samples: Vec<i16> = (0..48000).map(|i| (i % 1000) as i16).collect();
    source.push_samples(&test_samples);

    // Stop and transcribe fails due to network outage
    let fail_result = engine.stop_and_transcribe().await;
    assert!(fail_result.is_err());

    // Complete audio turn MUST be safely stored in the 24h rolling cache
    let saved_path = engine
        .last_audio_path()
        .expect("Audio must be saved to disk even on transcription error")
        .to_path_buf();
    assert!(saved_path.exists());

    // Disk buffer must contain the full 48,000 samples
    let loaded = engine
        .storage()
        .load_audio(&saved_path)
        .expect("load from disk");
    assert_eq!(loaded.samples.len(), 48000);
    assert_eq!(loaded.samples, test_samples);

    // Simulate app restart / memory wipe by instantiating a completely new engine instance
    drop(engine);

    let recovered_source = DynamicAudioSource::new(16000, 1);
    let recovered_text = "Nội dung được gửi lại từ bộ nhớ đệm đĩa mà không cần nói lại.";
    let ok_recognizer = Arc::new(FakeSpeechRecognizer::with_canned_text(recovered_text));

    let mut new_engine = DictationEngine::with_cache_dir(
        Box::new(recovered_source),
        ok_recognizer,
        temp_cache.path(),
    )
    .expect("create new engine");

    // Verify initial in-memory state is empty
    assert!(new_engine.last_session().is_none());

    // Zero re-speaking retry: new_engine recovers audio buffer from disk cache!
    let retried_text = new_engine
        .retry_last()
        .await
        .expect("retry_last must recover from disk cache");
    assert_eq!(retried_text, recovered_text);

    // Verify new_engine state and history updated
    let last_audio = new_engine.last_audio().expect("last audio");
    assert_eq!(last_audio.samples.len(), 48000);
    assert_eq!(last_audio.samples, test_samples);

    let history = new_engine.history();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].transcript_text, recovered_text);
    assert_eq!(history[0].audio_file_path, Some(saved_path));
}
