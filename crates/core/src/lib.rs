pub mod audio;
pub mod engine;
pub mod error;
pub mod recognizer;

pub use audio::{AudioBuffer, AudioSource, CpalAudioSource, WavFileAudioSource};
pub use engine::DictationEngine;
pub use error::{AudioError, DictationError, RecognizerError};
pub use recognizer::{FakeSpeechRecognizer, GroqConfig, GroqWhisperAdapter, SpeechRecognizer};
