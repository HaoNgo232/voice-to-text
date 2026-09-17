use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tempfile::tempdir;
use tokio::sync::Mutex;

use voice_to_text_core::audio::WavFileAudioSource;
use voice_to_text_core::engine::DictationEngine;
use voice_to_text_core::recognizer::FakeSpeechRecognizer;
use voice_to_text_core::storage::{spawn_retention_worker, StorageManager};

fn sample_audio_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("sample_16k_mono.wav")
}

#[tokio::test]
async fn test_zero_respeaking_network_failure_and_retry() {
    let temp_cache = tempdir().expect("create temp dir");
    let fixture_path = sample_audio_path();
    assert!(fixture_path.exists());

    let source = WavFileAudioSource::from_file(&fixture_path).expect("create source");
    let recognizer = Arc::new(FakeSpeechRecognizer::with_error("HTTP 504 Gateway Timeout"));

    let mut engine =
        DictationEngine::with_cache_dir(Box::new(source), recognizer.clone(), temp_cache.path())
            .expect("create engine");

    // 1. User starts and stops dictation session
    engine.start_session().expect("start session");
    let result = engine.stop_and_transcribe().await;

    // 2. Transcription failed due to network timeout
    assert!(result.is_err(), "Must report error to caller");

    // 3. Audio buffer file MUST exist on disk prior to calling STT
    let cached_path = engine
        .last_audio_path()
        .expect("Last audio path must be preserved")
        .to_path_buf();

    assert!(cached_path.exists(), "Audio buffer must be saved on disk");
    assert!(cached_path.to_string_lossy().ends_with(".wav"));
    let filename = cached_path.file_name().unwrap().to_str().unwrap();
    // Filename pattern: <timestamp>_<uuid>.wav
    assert!(
        filename.contains('_'),
        "Filename should match <timestamp>_<uuid>.wav"
    );

    // 4. Zero re-speaking: Network recovers, invoke retry_last()
    recognizer.set_canned_text("Xin chào, tôi đã nói xong và không cần nói lại.");
    let retried = engine
        .retry_last()
        .await
        .expect("retry_last should succeed without needing new audio input");

    assert_eq!(retried, "Xin chào, tôi đã nói xong và không cần nói lại.");

    // 5. Verification: Transcription history contains the successful transcript
    let history = engine.history();
    assert_eq!(history.len(), 1);
    assert_eq!(
        history[0].transcript_text,
        "Xin chào, tôi đã nói xong và không cần nói lại."
    );
    assert_eq!(history[0].audio_file_path, Some(cached_path));
    assert!(history[0].duration_sec > 0.0);
}

#[tokio::test]
async fn test_retention_policy_24h_purges_old_keeps_new_and_preserves_text_history() {
    let temp_cache = tempdir().expect("create temp dir");
    let fixture_path = sample_audio_path();

    let source1 = WavFileAudioSource::from_file(&fixture_path).expect("source 1");
    let recognizer = Arc::new(FakeSpeechRecognizer::with_canned_text(
        "Đoạn âm thanh cũ hơn 24 giờ",
    ));

    let mut engine =
        DictationEngine::with_cache_dir(Box::new(source1), recognizer.clone(), temp_cache.path())
            .expect("create engine");

    // Session 1: Old session
    engine.start_session().expect("start 1");
    engine.stop_and_transcribe().await.expect("transcribe 1");
    let old_audio_path = engine
        .history()
        .last()
        .and_then(|r| r.audio_file_path.clone())
        .expect("audio path 1");
    assert!(old_audio_path.exists());

    // Session 2: New session
    let source2 = WavFileAudioSource::from_file(&fixture_path).expect("source 2");
    recognizer.set_canned_text("Đoạn âm thanh vừa mới nói xong");
    let mut engine =
        DictationEngine::with_cache_dir(Box::new(source2), recognizer.clone(), temp_cache.path())
            .expect("create engine");

    engine.start_session().expect("start 2");
    engine.stop_and_transcribe().await.expect("transcribe 2");
    let new_audio_path = engine
        .history()
        .last()
        .and_then(|r| r.audio_file_path.clone())
        .expect("audio path 2");
    assert!(new_audio_path.exists());

    // Age old_audio_path to 25 hours ago
    let now = SystemTime::now();
    let twenty_five_hours_ago = now - Duration::from_secs(25 * 3600);
    filetime::set_file_mtime(
        &old_audio_path,
        filetime::FileTime::from_system_time(twenty_five_hours_ago),
    )
    .expect("set mtime");

    // Enforce 24h retention policy purge
    let stats = engine
        .purge_expired(Duration::from_secs(24 * 3600))
        .expect("purge expired");

    assert_eq!(
        stats.files_removed, 1,
        "Should remove exactly 1 expired file"
    );
    assert!(stats.bytes_reclaimed > 0);
    assert!(!old_audio_path.exists(), "Old audio buffer must be deleted");
    assert!(
        new_audio_path.exists(),
        "New audio buffer must be kept intact"
    );

    // Verify history records: both text transcripts remain intact!
    let history = engine.history();
    assert_eq!(history.len(), 2);

    let old_record = history
        .iter()
        .find(|r| r.transcript_text == "Đoạn âm thanh cũ hơn 24 giờ")
        .expect("old record exists");
    assert_eq!(
        old_record.audio_file_path, None,
        "Expired audio file path must be cleared to None"
    );

    let new_record = history
        .iter()
        .find(|r| r.transcript_text == "Đoạn âm thanh vừa mới nói xong")
        .expect("new record exists");
    assert_eq!(
        new_record.audio_file_path,
        Some(new_audio_path),
        "Active audio file path must remain populated"
    );
}

#[tokio::test]
async fn test_purge_audio_cache_immediate_cleanup() {
    let temp_cache = tempdir().expect("create temp dir");
    let fixture_path = sample_audio_path();

    let source1 = WavFileAudioSource::from_file(&fixture_path).expect("source 1");
    let recognizer = Arc::new(FakeSpeechRecognizer::with_canned_text("Câu số một"));

    let mut engine =
        DictationEngine::with_cache_dir(Box::new(source1), recognizer.clone(), temp_cache.path())
            .expect("create engine");

    engine.start_session().expect("start 1");
    engine.stop_and_transcribe().await.expect("transcribe 1");
    let path1 = engine
        .history()
        .first()
        .and_then(|r| r.audio_file_path.clone())
        .expect("path 1");

    let source2 = WavFileAudioSource::from_file(&fixture_path).expect("source 2");
    recognizer.set_canned_text("Câu số hai");
    let mut engine =
        DictationEngine::with_cache_dir(Box::new(source2), recognizer.clone(), temp_cache.path())
            .expect("create engine");

    engine.start_session().expect("start 2");
    engine.stop_and_transcribe().await.expect("transcribe 2");
    let path2 = engine
        .history()
        .last()
        .and_then(|r| r.audio_file_path.clone())
        .expect("path 2");

    assert!(path1.exists());
    assert!(path2.exists());
    assert_eq!(engine.history().len(), 2);

    // Call immediate purge_audio_cache()
    let stats = engine.purge_audio_cache().expect("purge cache");

    assert_eq!(stats.files_removed, 2);
    assert!(stats.bytes_reclaimed > 0);

    assert!(!path1.exists(), "File 1 must be purged");
    assert!(!path2.exists(), "File 2 must be purged");

    // History is permanently preserved
    let history = engine.history();
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].transcript_text, "Câu số một");
    assert_eq!(history[0].audio_file_path, None);
    assert_eq!(history[1].transcript_text, "Câu số hai");
    assert_eq!(history[1].audio_file_path, None);
}

#[tokio::test]
async fn test_background_retention_worker_execution() {
    let temp_cache = tempdir().expect("create temp dir");
    let fixture_path = sample_audio_path();

    let source = WavFileAudioSource::from_file(&fixture_path).expect("source");
    let recognizer = Arc::new(FakeSpeechRecognizer::with_canned_text("Bản tin thử nghiệm"));

    let mut engine =
        DictationEngine::with_cache_dir(Box::new(source), recognizer, temp_cache.path())
            .expect("create engine");

    engine.start_session().expect("start");
    engine.stop_and_transcribe().await.expect("transcribe");
    let audio_path = engine
        .history()
        .last()
        .and_then(|r| r.audio_file_path.clone())
        .expect("audio path");
    assert!(audio_path.exists());

    // Backdate file to 30 hours ago
    let now = SystemTime::now();
    let past = now - Duration::from_secs(30 * 3600);
    filetime::set_file_mtime(&audio_path, filetime::FileTime::from_system_time(past))
        .expect("set mtime");

    // Spawn background retention worker with short interval
    let storage_arc = Arc::new(Mutex::new(
        StorageManager::new(temp_cache.path()).expect("new storage"),
    ));

    let worker = spawn_retention_worker(
        storage_arc.clone(),
        Duration::from_millis(50),
        Duration::from_secs(24 * 3600),
    );

    // Allow worker startup pass to complete
    tokio::time::sleep(Duration::from_millis(150)).await;

    // The expired file should be deleted automatically by the background worker
    assert!(
        !audio_path.exists(),
        "Background worker must purge expired file"
    );

    // Abort worker task
    worker.abort();
}
