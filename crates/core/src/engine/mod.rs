use std::sync::Arc;

use crate::audio::{AudioBuffer, AudioSource};
use crate::error::DictationError;
use crate::recognizer::SpeechRecognizer;

/// Deep module encapsulating audio capture, buffer retention, retry logic,
/// and speech recognition dispatch.
pub struct DictationEngine {
    audio_source: Box<dyn AudioSource>,
    recognizer: Arc<dyn SpeechRecognizer>,
    last_audio_buffer: Option<AudioBuffer>,
}

impl DictationEngine {
    /// Constructs a new DictationEngine with injected audio source and speech recognizer seams.
    pub fn new(audio_source: Box<dyn AudioSource>, recognizer: Arc<dyn SpeechRecognizer>) -> Self {
        Self {
            audio_source,
            recognizer,
            last_audio_buffer: None,
        }
    }

    /// Starts capturing audio through the audio source.
    pub fn start_recording(&mut self) -> Result<(), DictationError> {
        if self.audio_source.is_recording() {
            return Err(DictationError::AlreadyRecording);
        }
        self.audio_source.start()?;
        Ok(())
    }

    /// Stops audio capture and returns the captured AudioBuffer.
    /// Preserves the buffer in memory for zero re-speaking resilience.
    pub fn stop_recording(&mut self) -> Result<AudioBuffer, DictationError> {
        if !self.audio_source.is_recording() {
            return Err(DictationError::NotRecording);
        }

        let audio = self.audio_source.stop()?;
        self.last_audio_buffer = Some(audio.clone());
        Ok(audio)
    }

    /// Stops capturing audio and immediately dispatches it to the speech recognizer.
    /// Even if recognition fails, the raw audio buffer remains preserved for immediate retry.
    pub async fn stop_and_transcribe(&mut self) -> Result<String, DictationError> {
        let audio = self.stop_recording()?;
        let transcript = self.recognizer.transcribe(&audio).await?;
        Ok(transcript)
    }

    /// Re-submits the last captured audio buffer to the speech recognizer
    /// without requiring the user to re-speak.
    pub async fn retry_last(&self) -> Result<String, DictationError> {
        let audio = self
            .last_audio_buffer
            .as_ref()
            .ok_or(DictationError::NoPreviousSession)?;

        let transcript = self.recognizer.transcribe(audio).await?;
        Ok(transcript)
    }

    /// Returns a reference to the last captured audio buffer if any.
    pub fn last_audio(&self) -> Option<&AudioBuffer> {
        self.last_audio_buffer.as_ref()
    }

    /// Checks if audio recording is currently active.
    pub fn is_recording(&self) -> bool {
        self.audio_source.is_recording()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::WavFileAudioSource;
    use crate::recognizer::FakeSpeechRecognizer;

    #[tokio::test]
    async fn test_engine_state_guards() {
        let dummy_buffer = AudioBuffer::new(16000, 1, vec![1, 2, 3]);
        let source = WavFileAudioSource::new(dummy_buffer);
        let recognizer = Arc::new(FakeSpeechRecognizer::with_canned_text("test"));
        let mut engine = DictationEngine::new(Box::new(source), recognizer);

        // Cannot stop when not recording
        assert!(matches!(
            engine.stop_recording(),
            Err(DictationError::NotRecording)
        ));

        // Cannot retry when no previous session exists
        assert!(matches!(
            engine.retry_last().await,
            Err(DictationError::NoPreviousSession)
        ));

        // Start recording
        assert!(engine.start_recording().is_ok());

        // Cannot start again while recording
        assert!(matches!(
            engine.start_recording(),
            Err(DictationError::AlreadyRecording)
        ));

        // Stop recording
        assert!(engine.stop_recording().is_ok());
    }
}
