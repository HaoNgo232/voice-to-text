pub mod fake;
pub mod gemini;
pub mod groq;
pub mod traits;
pub mod util;

pub use fake::FakeSpeechRecognizer;
pub use gemini::{GeminiConfig, GeminiFlashAdapter, DEFAULT_GEMINI_MODEL, GEMINI_3_5_FLASH_LITE};
pub use groq::{AudioPayload, GroqConfig, GroqWhisperAdapter};
pub use traits::SpeechRecognizer;
