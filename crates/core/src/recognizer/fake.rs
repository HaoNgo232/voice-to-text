use async_trait::async_trait;
use std::sync::{Arc, Mutex};

use super::traits::SpeechRecognizer;
use crate::audio::AudioBuffer;
use crate::error::RecognizerError;

#[derive(Default)]
struct FakeState {
    canned_text: String,
    simulated_error: Option<String>,
    received_buffers: Vec<AudioBuffer>,
}

/// Test adapter returning canned transcripts or simulating network timeouts and API errors.
#[derive(Clone, Default)]
pub struct FakeSpeechRecognizer {
    state: Arc<Mutex<FakeState>>,
}

impl FakeSpeechRecognizer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_canned_text(text: impl Into<String>) -> Self {
        let recognizer = Self::new();
        recognizer.set_canned_text(text);
        recognizer
    }

    pub fn with_error(err: impl Into<String>) -> Self {
        let recognizer = Self::new();
        recognizer.set_error(err);
        recognizer
    }

    pub fn set_canned_text(&self, text: impl Into<String>) {
        if let Ok(mut state) = self.state.lock() {
            state.canned_text = text.into();
            state.simulated_error = None;
        }
    }

    pub fn set_error(&self, err: impl Into<String>) {
        if let Ok(mut state) = self.state.lock() {
            state.simulated_error = Some(err.into());
        }
    }

    pub fn clear_error(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.simulated_error = None;
        }
    }

    pub fn received_buffers(&self) -> Vec<AudioBuffer> {
        self.state
            .lock()
            .map(|s| s.received_buffers.clone())
            .unwrap_or_default()
    }
}

#[async_trait]
impl SpeechRecognizer for FakeSpeechRecognizer {
    async fn transcribe(&self, audio: &AudioBuffer) -> Result<String, RecognizerError> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| RecognizerError::SimulationError("Mutex poisoned".to_string()))?;

        state.received_buffers.push(audio.clone());

        if let Some(ref err) = state.simulated_error {
            return Err(RecognizerError::SimulationError(err.clone()));
        }

        Ok(state.canned_text.clone())
    }
}
