use std::path::PathBuf;
use std::sync::Arc;
use voice_to_text_core::audio::{AudioBuffer, WavFileAudioSource};
use voice_to_text_core::engine::DictationEngine;
use voice_to_text_core::recognizer::FakeSpeechRecognizer;

#[tokio::test]
async fn test_dictation_loop_success_flow() {
    let fixture_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("sample_16k_mono.wav");

    assert!(fixture_path.exists(), "Audio fixture must exist");

    let expected_transcript = "Xin chào, đây là bài kiểm tra Voice to Text với Groq Whisper.";

    // Configure seams
    let audio_source =
        WavFileAudioSource::from_file(&fixture_path).expect("Failed to create WavFileAudioSource");
    let recognizer = Arc::new(FakeSpeechRecognizer::with_canned_text(expected_transcript));

    let temp_dir = tempfile::tempdir().expect("Failed to create tempdir");
    let mut engine = DictationEngine::with_cache_dir(
        Box::new(audio_source),
        recognizer.clone(),
        temp_dir.path(),
    )
    .expect("Failed to create DictationEngine");

    // Step 1: Start recording
    engine.start_recording().expect("Failed to start recording");
    assert!(engine.is_recording());

    // Step 2: Stop and transcribe
    let transcript = engine
        .stop_and_transcribe()
        .await
        .expect("Transcription failed");

    // Step 3: Assert transcript correctness (Vietnamese diacritics + English technical terms)
    assert_eq!(transcript, expected_transcript);
    assert!(!engine.is_recording());

    // Step 4: Verify Audio Buffer is preserved in memory as 16kHz mono WAV
    let last_audio = engine.last_audio().expect("Audio buffer should be saved");
    assert_eq!(last_audio.sample_rate, 16000);
    assert_eq!(last_audio.channels, 1);
    assert!(!last_audio.is_empty());

    // Step 5: Test zero re-speaking resilience via retry_last()
    let retried_transcript = engine
        .retry_last()
        .await
        .expect("retry_last should succeed without re-speaking");
    assert_eq!(retried_transcript, expected_transcript);
}

#[tokio::test]
async fn test_dictation_loop_network_error_preserves_audio_buffer() {
    let fixture_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("sample_16k_mono.wav");

    let audio_source =
        WavFileAudioSource::from_file(&fixture_path).expect("Failed to create WavFileAudioSource");
    let recognizer = Arc::new(FakeSpeechRecognizer::with_error("Connection timeout"));

    let temp_dir = tempfile::tempdir().expect("Failed to create tempdir");
    let mut engine = DictationEngine::with_cache_dir(
        Box::new(audio_source),
        recognizer.clone(),
        temp_dir.path(),
    )
    .expect("Failed to create DictationEngine");

    engine.start_recording().expect("Start recording failed");
    let result = engine.stop_and_transcribe().await;

    // Must return an error
    assert!(result.is_err());

    // Crucially: Audio Buffer is NOT lost! It is preserved for zero re-speaking retry
    let last_audio = engine
        .last_audio()
        .expect("Audio buffer must be preserved on failure");
    assert_eq!(last_audio.sample_rate, 16000);
    assert_eq!(last_audio.channels, 1);

    // If network recovers, retry_last succeeds
    recognizer.set_canned_text("Đã khôi phục kết nối.");
    let retried = engine
        .retry_last()
        .await
        .expect("Retry after recovery must succeed");
    assert_eq!(retried, "Đã khôi phục kết nối.");
}

#[test]
fn test_audio_buffer_wav_roundtrip() {
    let fixture_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("sample_16k_mono.wav");

    let audio_buffer = AudioBuffer::from_wav_file(&fixture_path)
        .expect("Failed to load WAV file into AudioBuffer");

    assert_eq!(audio_buffer.sample_rate, 16000);
    assert_eq!(audio_buffer.channels, 1);
    assert!(!audio_buffer.samples.is_empty());

    let wav_bytes = audio_buffer.to_wav_bytes().expect("Failed to encode WAV");
    let decoded = AudioBuffer::from_wav_bytes(&wav_bytes).expect("Failed to decode WAV");

    assert_eq!(decoded.sample_rate, audio_buffer.sample_rate);
    assert_eq!(decoded.channels, audio_buffer.channels);
    assert_eq!(decoded.samples, audio_buffer.samples);
}
