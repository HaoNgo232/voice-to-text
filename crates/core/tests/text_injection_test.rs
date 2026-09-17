use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use tempfile::tempdir;

use voice_to_text_core::audio::WavFileAudioSource;
use voice_to_text_core::engine::DictationEngine;
use voice_to_text_core::error::{DictationError, InjectionError};
use voice_to_text_core::injector::desktop::mock::{MockClipboardBackend, MockKeyboardSimulator};
use voice_to_text_core::injector::{
    AndroidAccessibilityInjector, AndroidInjectionStrategy, ClipboardContent,
    DesktopClipboardInjector, InMemoryRecordingInjector, MockAccessibilityBridge, PasteShortcut,
    TextInjector,
};
use voice_to_text_core::recognizer::FakeSpeechRecognizer;

/// Creates an isolated, hermetic test DictationEngine backed by a temporary directory cache,
/// avoiding pollution of the user's default Transcription History buffer.
fn create_hermetic_test_engine(
    canned_text: &str,
    injector: Arc<dyn TextInjector>,
) -> (DictationEngine, tempfile::TempDir) {
    let fixture_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("sample_16k_mono.wav");

    let audio_source =
        WavFileAudioSource::from_file(&fixture_path).expect("Failed to load WAV fixture");
    let recognizer = Arc::new(FakeSpeechRecognizer::with_canned_text(canned_text));

    // Hermetic storage: never use `DictationEngine::new`, whose default cache dir is
    // `std::env::temp_dir()/voice_to_text_buffer` — the very directory the real daemon
    // reads, so test transcripts would show up as fake rows in the user's
    // Transcription History.
    let temp_cache = tempdir().expect("temp cache dir");
    let engine =
        DictationEngine::with_cache_dir(Box::new(audio_source), recognizer, temp_cache.path())
            .expect("engine")
            .with_injector(injector);

    (engine, temp_cache)
}

#[tokio::test]
async fn test_vietnamese_text_injection_with_in_memory_injector() {
    let complex_vietnamese =
        "Tiếng Việt hoàn chỉnh: Phở bò, bún chả, cà phê trứng và bánh mì Sài Gòn.";
    let injector = Arc::new(InMemoryRecordingInjector::new());

    let (mut engine, _temp_cache) =
        create_hermetic_test_engine(complex_vietnamese, injector.clone());

    // 1. Record and transcribe
    engine.start_recording().expect("Start recording");
    let transcript = engine
        .stop_and_transcribe()
        .await
        .expect("Stop and transcribe");

    assert_eq!(transcript, complex_vietnamese);

    // 2. Assert text injector received the exact Vietnamese characters without distortion
    assert_eq!(injector.count(), 1);
    assert_eq!(
        injector.last_injected().as_deref(),
        Some(complex_vietnamese)
    );

    // 3. Retry without re-speaking also triggers injection
    let retried = engine.retry_last().await.expect("Retry last session");
    assert_eq!(retried, complex_vietnamese);
    assert_eq!(injector.count(), 2);
    assert_eq!(
        injector.injected_texts(),
        vec![
            complex_vietnamese.to_string(),
            complex_vietnamese.to_string()
        ]
    );
}

#[tokio::test]
async fn test_desktop_clipboard_save_paste_restore_lifecycle() {
    let original_clipboard_text = "https://github.com/org/voice-to-text-private-repo-token-9876";
    let mock_cb = MockClipboardBackend::with_initial_text(original_clipboard_text);
    let cb_state = mock_cb.state.clone();
    let mock_kb = MockKeyboardSimulator::new();
    let kb_events = mock_kb.paste_events.clone();

    let desktop_injector = Arc::new(DesktopClipboardInjector::with_drivers(
        Box::new(mock_cb),
        Box::new(mock_kb),
        Duration::from_millis(10), // Brief non-zero delay
        PasteShortcut::CtrlV,
    ));

    let vietnamese_speech = "Chào mừng bạn đến với hệ thống nhập liệu giọng nói!";
    desktop_injector
        .inject(vietnamese_speech)
        .await
        .expect("Desktop injection should succeed");

    // Check step 2: Transcribed text was loaded into clipboard
    let set_text_calls = cb_state.lock().unwrap().set_text_calls.clone();
    assert_eq!(set_text_calls, vec![vietnamese_speech.to_string()]);

    // Check step 3: Ctrl + V event was dispatched
    let events = kb_events.lock().unwrap().clone();
    assert_eq!(events, vec![PasteShortcut::CtrlV]);

    // Check step 5: Original clipboard content was restored
    let current = cb_state.lock().unwrap().current.clone();
    assert_eq!(
        current,
        ClipboardContent::Text(original_clipboard_text.to_string())
    );

    // Restore call history check
    let restore_calls = cb_state.lock().unwrap().restore_calls.clone();
    assert_eq!(
        restore_calls,
        vec![ClipboardContent::Text(original_clipboard_text.to_string())]
    );
}

#[tokio::test]
async fn test_desktop_clipboard_image_restoration_lifecycle() {
    let sample_image_bytes = vec![137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13];
    let mock_cb = MockClipboardBackend::with_initial_image(64, 64, sample_image_bytes.clone());
    let cb_state = mock_cb.state.clone();
    let mock_kb = MockKeyboardSimulator::new();

    let desktop_injector = Arc::new(DesktopClipboardInjector::with_drivers(
        Box::new(mock_cb),
        Box::new(mock_kb),
        Duration::from_millis(5),
        PasteShortcut::CtrlV,
    ));

    desktop_injector
        .inject("Dán văn bản trong khi clipboard đang chứa ảnh")
        .await
        .expect("Injection should succeed");

    // Clipboard must be restored to the exact initial image
    let current = cb_state.lock().unwrap().current.clone();
    assert_eq!(
        current,
        ClipboardContent::Image {
            width: 64,
            height: 64,
            bytes: sample_image_bytes,
        }
    );
}

#[tokio::test]
async fn test_desktop_clipboard_shift_insert_shortcut_integration() {
    let mock_cb = MockClipboardBackend::default();
    let mock_kb = MockKeyboardSimulator::new();
    let kb_events = mock_kb.paste_events.clone();

    let desktop_injector = Arc::new(DesktopClipboardInjector::with_drivers(
        Box::new(mock_cb),
        Box::new(mock_kb),
        Duration::from_millis(5),
        PasteShortcut::ShiftInsert,
    ));

    desktop_injector
        .inject("git commit -m 'feat: text injection'")
        .await
        .expect("Injection should succeed");

    let events = kb_events.lock().unwrap().clone();
    assert_eq!(events, vec![PasteShortcut::ShiftInsert]);
}

#[tokio::test]
async fn test_injection_failure_preserves_audio_buffer_in_dictation_engine() {
    let canned_text = "Nội dung thử nghiệm";
    let injector = Arc::new(InMemoryRecordingInjector::with_error(
        "Wayland portal rejected paste",
    ));

    let (mut engine, _temp_cache) = create_hermetic_test_engine(canned_text, injector.clone());

    engine.start_recording().expect("Start recording");
    let result = engine.stop_and_transcribe().await;

    // DictationEngine returns DictationError::Injection
    assert!(matches!(
        result,
        Err(DictationError::Injection(InjectionError::SimulationError(ref msg)))
            if msg == "Wayland portal rejected paste"
    ));

    // Audio buffer is NOT lost! It remains preserved for retry
    assert!(engine.last_audio().is_some());
    assert!(engine.last_audio_path().is_some());

    // Once injection issue resolves, retry succeeds
    injector.set_error(None);
    let retry_res = engine
        .retry_last()
        .await
        .expect("Retry after injection fix");
    assert_eq!(retry_res, "Nội dung thử nghiệm");
    assert_eq!(injector.count(), 1);
    assert_eq!(
        injector.last_injected().as_deref(),
        Some("Nội dung thử nghiệm")
    );
}

#[tokio::test]
async fn test_android_accessibility_injection_with_dictation_engine() {
    let bridge = Arc::new(MockAccessibilityBridge::new());
    let android_injector = Arc::new(AndroidAccessibilityInjector::with_strategy(
        bridge.clone(),
        AndroidInjectionStrategy::SetText,
    ));

    let vietnamese_speech =
        "Hệ thống nhận diện giọng nói tự động chèn vào trường nhập liệu Android";
    let (mut engine, _temp_cache) =
        create_hermetic_test_engine(vietnamese_speech, android_injector.clone());

    // Record and finalize dictation session
    engine.start_recording().expect("Start recording");
    let transcript = engine
        .stop_and_transcribe()
        .await
        .expect("Stop and transcribe");

    assert_eq!(transcript, vietnamese_speech);

    // Verify bridge performed ACTION_SET_TEXT on focused node with exact Vietnamese text
    let records = bridge.records();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].text, vietnamese_speech);
    assert_eq!(records[0].strategy_used, AndroidInjectionStrategy::SetText);
    assert_eq!(records[0].target.class_name, "android.widget.EditText");
}

#[tokio::test]
async fn test_android_ime_injection_with_dictation_engine() {
    use voice_to_text_core::injector::{AndroidImeInjector, MockInputConnectionBridge};

    let bridge = Arc::new(MockInputConnectionBridge::new());
    let ime_injector = Arc::new(AndroidImeInjector::new(bridge.clone()));

    let vietnamese_speech = "Bàn phím nhập liệu giọng nói trực tiếp qua InputConnection";
    let (mut engine, _temp_cache) =
        create_hermetic_test_engine(vietnamese_speech, ime_injector.clone());

    // Record and finalize dictation session
    engine.start_recording().expect("Start recording");
    let transcript = engine
        .stop_and_transcribe()
        .await
        .expect("Stop and transcribe");

    assert_eq!(transcript, vietnamese_speech);

    // Verify bridge committed text directly via commitText
    let committed = bridge.committed();
    assert_eq!(committed.len(), 1);
    assert_eq!(committed[0].0, vietnamese_speech);
    assert_eq!(committed[0].1, 1);
    assert_eq!(bridge.last_committed().as_deref(), Some(vietnamese_speech));

    // Also verify retry_last triggers commitText as well
    let retried = engine.retry_last().await.expect("Retry last");
    assert_eq!(retried, vietnamese_speech);
    assert_eq!(bridge.committed().len(), 2);
}
