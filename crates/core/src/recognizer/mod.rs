pub mod fake;
pub mod groq;
pub mod traits;

pub use fake::FakeSpeechRecognizer;
pub use groq::{AudioPayload, GroqConfig, GroqWhisperAdapter};
pub use traits::SpeechRecognizer;
