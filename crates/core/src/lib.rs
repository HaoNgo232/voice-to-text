pub mod android;
pub mod audio;
pub mod engine;
pub mod error;
pub mod injector;
pub mod recognizer;
pub mod storage;

pub use android::{global_bridge, AndroidAudioSource, AndroidBridgeCore};
pub use audio::{
    AudioBuffer, AudioSource, CpalAudioSource, DynamicAudioSource, WavFileAudioSource,
};
pub use engine::DictationEngine;
pub use error::{AudioError, DictationError, InjectionError, RecognizerError, StorageError};
pub use injector::{
    ClipboardBackend, ClipboardContent, DesktopClipboardInjector, InMemoryRecordingInjector,
    KeyboardSimulator, PasteShortcut, TextInjector, DEFAULT_PASTE_DELAY,
};
pub use recognizer::{
    AudioPayload, FakeSpeechRecognizer, GroqConfig, GroqWhisperAdapter, SpeechRecognizer,
};
pub use storage::{
    spawn_retention_worker, AudioBufferStorage, CacheStats, PurgeStats, StorageManager,
    TranscriptRecord, TranscriptionHistoryStore, TranscriptionStatus, DEFAULT_RETENTION_INTERVAL,
    DEFAULT_RETENTION_MAX_AGE,
};
