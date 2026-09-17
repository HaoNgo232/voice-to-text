pub mod android;
pub mod audio;
pub mod engine;
pub mod error;
pub mod injector;
pub mod recognizer;
pub mod storage;

pub use android::{
    AndroidAccessibilityBarController, AndroidPermissionBridge, AndroidPermissionManager,
    AndroidPermissionType, AndroidPermissionsState, AndroidSettings, AndroidSettingsManager,
    ConnectionTestOutcome, FloatingBarState, KeyboardVisibility, MobileActivationMode,
    MockAndroidPermissionBridge, OverlayAnchorBounds, PermissionState, SttEngineInfo,
};
pub use audio::{AudioBuffer, AudioSource, CpalAudioSource, WavFileAudioSource};
pub use engine::DictationEngine;
pub use error::{AudioError, DictationError, InjectionError, RecognizerError, StorageError};
pub use injector::{
    AccessibilityBridge, AccessibilityNodeTarget, AndroidAccessibilityInjector,
    AndroidInjectionRecord, AndroidInjectionStrategy, ClipboardBackend, ClipboardContent,
    DesktopClipboardInjector, InMemoryRecordingInjector, KeyboardSimulator,
    MockAccessibilityBridge, PasteShortcut, TextInjector, DEFAULT_PASTE_DELAY,
};
pub use recognizer::{FakeSpeechRecognizer, GroqConfig, GroqWhisperAdapter, SpeechRecognizer};
pub use storage::{
    spawn_retention_worker, AudioBufferStorage, CacheStats, PurgeStats, StorageManager,
    TranscriptRecord, TranscriptionHistoryStore, DEFAULT_RETENTION_INTERVAL,
    DEFAULT_RETENTION_MAX_AGE,
};
