use std::path::Path;
use std::sync::Arc;
use tokio::sync::Mutex;
use voice_to_text_core::audio::{AudioBuffer, DynamicAudioSource, WavFileAudioSource};
use voice_to_text_core::engine::DictationEngine;
use voice_to_text_core::injector::desktop::mock::{
    MockClipboardBackend, MockClipboardState, MockKeyboardSimulator,
};
use voice_to_text_core::injector::{
    DesktopClipboardInjector, InMemoryRecordingInjector, PasteShortcut,
};
use voice_to_text_core::recognizer::{FakeSpeechRecognizer, SpeechRecognizer};

use crate::service::DesktopService;

/// Creates a test service with a canned text recognizer and in-memory injector.
pub fn create_test_service(
    canned_text: &str,
    cache_dir: &Path,
) -> (DesktopService, Arc<InMemoryRecordingInjector>) {
    let recognizer = Arc::new(FakeSpeechRecognizer::with_canned_text(canned_text));
    create_test_service_with_recognizer(recognizer, cache_dir)
}

/// Creates a test service with a custom recognizer and in-memory injector.
pub fn create_test_service_with_recognizer(
    recognizer: Arc<dyn SpeechRecognizer>,
    cache_dir: &Path,
) -> (DesktopService, Arc<InMemoryRecordingInjector>) {
    let dummy_buffer = AudioBuffer::new(16000, 1, vec![1, 2, 3]);
    let source = WavFileAudioSource::new(dummy_buffer);
    let injector = Arc::new(InMemoryRecordingInjector::new());

    let engine = DictationEngine::with_cache_dir(Box::new(source), recognizer, cache_dir)
        .expect("engine")
        .with_injector(injector.clone());

    let settings_file = cache_dir.join("settings.json");
    let service = DesktopService::with_settings_path(Arc::new(Mutex::new(engine)), settings_file);
    (service, injector)
}

/// Creates a test service with DynamicAudioSource, allowing dynamic streaming of PCM samples during tests.
pub fn create_test_service_with_dynamic_source(
    recognizer: Arc<dyn SpeechRecognizer>,
    cache_dir: &Path,
) -> (
    DesktopService,
    DynamicAudioSource,
    Arc<InMemoryRecordingInjector>,
) {
    let source = DynamicAudioSource::new(16000, 1);
    let injector = Arc::new(InMemoryRecordingInjector::new());

    let engine = DictationEngine::with_cache_dir(Box::new(source.clone()), recognizer, cache_dir)
        .expect("engine")
        .with_injector(injector.clone());

    let settings_file = cache_dir.join("settings.json");
    let service = DesktopService::with_settings_path(Arc::new(Mutex::new(engine)), settings_file);
    (service, source, injector)
}

/// Creates a test service with DynamicAudioSource and DesktopClipboardInjector backed by mock drivers.
pub fn create_test_service_with_clipboard_injector(
    recognizer: Arc<dyn SpeechRecognizer>,
    cache_dir: &Path,
    initial_text: &str,
) -> (
    DesktopService,
    DynamicAudioSource,
    Arc<std::sync::Mutex<MockClipboardState>>,
    MockKeyboardSimulator,
) {
    let source = DynamicAudioSource::new(16000, 1);
    let mock_cb = MockClipboardBackend::with_initial_text(initial_text);
    let cb_state = mock_cb.state.clone();
    let mock_kb = MockKeyboardSimulator::new();
    let kb_sim = mock_kb.clone();

    let injector = Arc::new(DesktopClipboardInjector::with_drivers(
        Box::new(mock_cb),
        Box::new(mock_kb),
        std::time::Duration::from_millis(1),
        PasteShortcut::CtrlV,
    ));

    let engine = DictationEngine::with_cache_dir(Box::new(source.clone()), recognizer, cache_dir)
        .expect("engine")
        .with_injector(injector);

    let settings_file = cache_dir.join("settings.json");
    let service = DesktopService::with_settings_path(Arc::new(Mutex::new(engine)), settings_file);
    (service, source, cb_state, kb_sim)
}
