use async_trait::async_trait;

use crate::audio::AudioBuffer;
use crate::error::RecognizerError;

/// Seam for cloud or local speech recognition providers.
#[async_trait]
pub trait SpeechRecognizer: Send + Sync {
    /// Transcribes the given audio buffer into text.
    async fn transcribe(&self, audio: &AudioBuffer) -> Result<String, RecognizerError>;
}
