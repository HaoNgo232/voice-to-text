use std::path::Path;
use std::sync::Arc;
use tokio::sync::Mutex;
use voice_to_text_core::audio::{AudioBuffer, WavFileAudioSource};
use voice_to_text_core::engine::DictationEngine;
use voice_to_text_core::injector::InMemoryRecordingInjector;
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
