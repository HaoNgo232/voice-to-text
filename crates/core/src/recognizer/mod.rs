pub mod fake;
pub mod groq;
pub mod traits;

pub use fake::FakeSpeechRecognizer;
pub use groq::{GroqConfig, GroqWhisperAdapter};
pub use traits::SpeechRecognizer;
