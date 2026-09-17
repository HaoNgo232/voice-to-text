use std::time::Duration;

use async_trait::async_trait;
use reqwest::multipart::{Form, Part};
use reqwest::{Client, ClientBuilder};
use serde::Deserialize;
use tracing::warn;

use super::traits::SpeechRecognizer;
use crate::audio::AudioBuffer;
use crate::error::RecognizerError;

pub const GROQ_API_URL: &str = "https://api.groq.com/openai/v1/audio/transcriptions";
pub const DEFAULT_GROQ_MODEL: &str = "whisper-large-v3-turbo";

/// Connection timeout for establishing a TCP connection to Groq API.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

/// Overall request timeout for transcription uploads.
///
/// Sufficient for ~1 minute of FLAC audio (~600 KB) at 10 KB/s upload.
/// Increase to 180s if longer dictation sessions are expected.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(120);

/// TCP keep-alive interval to prevent idle connection drops.
const TCP_KEEPALIVE: Duration = Duration::from_secs(30);

/// Builds a resilient HTTP client for Groq API communication.
///
/// - **http1_only**: disables HTTP/2 to avoid the 65535-byte flow-control window
///   that stalls large multipart uploads on high-packet-loss networks (PPPoE MTU 1492).
/// - Explicit timeouts prevent silent hangs on flaky Wi-Fi.
fn build_groq_client() -> Client {
    ClientBuilder::new()
        .http1_only()
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(REQUEST_TIMEOUT)
        .tcp_keepalive(TCP_KEEPALIVE)
        .build()
        .expect("failed to build Groq HTTP client")
}

/// Configuration for Groq Whisper Cloud API.
#[derive(Debug, Clone)]
pub struct GroqConfig {
    pub api_key: String,
    pub model: String,
    pub endpoint: String,
    pub language: Option<String>,
    pub prompt: Option<String>,
    pub temperature: Option<f32>,
}

impl GroqConfig {
    pub fn new(api_key: impl Into<String>) -> Self {
        Self {
            api_key: api_key.into(),
            model: DEFAULT_GROQ_MODEL.to_string(),
            endpoint: GROQ_API_URL.to_string(),
            language: Some("vi".to_string()),
            prompt: Some(
                "Nhập liệu giọng nói tiếng Việt và thuật ngữ kỹ thuật tiếng Anh (software, code, AI, UI)."
                    .to_string(),
            ),
            temperature: Some(0.0),
        }
    }

    pub fn from_env() -> Result<Self, RecognizerError> {
        let key = std::env::var("GROQ_API_KEY").map_err(|_| RecognizerError::ApiKeyMissing)?;
        if key.trim().is_empty() {
            return Err(RecognizerError::ApiKeyMissing);
        }
        Ok(Self::new(key))
    }

    pub fn with_language(mut self, language: impl Into<String>) -> Self {
        self.language = Some(language.into());
        self
    }

    pub fn with_prompt(mut self, prompt: impl Into<String>) -> Self {
        self.prompt = Some(prompt.into());
        self
    }

    pub fn with_model(mut self, model: impl Into<String>) -> Self {
        self.model = model.into();
        self
    }
}

#[derive(Deserialize)]
struct GroqTranscriptionResponse {
    text: String,
}

#[derive(Deserialize)]
struct GroqErrorResponse {
    error: Option<GroqErrorDetail>,
}

#[derive(Deserialize)]
struct GroqErrorDetail {
    message: Option<String>,
}

/// Production SpeechRecognizer adapter communicating with Groq Whisper Cloud API.
pub struct GroqWhisperAdapter {
    config: GroqConfig,
    client: Client,
}

impl GroqWhisperAdapter {
    pub fn new(config: GroqConfig) -> Self {
        Self {
            config,
            client: build_groq_client(),
        }
    }

    pub fn from_env() -> Result<Self, RecognizerError> {
        let config = GroqConfig::from_env()?;
        Ok(Self::new(config))
    }

    pub fn with_api_key(api_key: impl Into<String>) -> Self {
        Self::new(GroqConfig::new(api_key))
    }

    /// Tests connectivity and API key validity against Groq Cloud API.
    pub async fn test_connection(api_key: &str) -> Result<bool, RecognizerError> {
        let trimmed = api_key.trim();
        if trimmed.is_empty() {
            return Err(RecognizerError::ApiKeyMissing);
        }

        #[cfg(test)]
        if trimmed == "mock_valid_key" || trimmed == "test_valid_key" {
            return Ok(true);
        }

        let client = ClientBuilder::new()
            .http1_only()
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| RecognizerError::HttpError(e.to_string()))?;

        let response = client
            .get("https://api.groq.com/openai/v1/models")
            .bearer_auth(trimmed)
            .send()
            .await
            .map_err(|e| RecognizerError::HttpError(e.to_string()))?;

        let status = response.status();
        if status.is_success() {
            Ok(true)
        } else {
            let error_msg = response
                .text()
                .await
                .unwrap_or_else(|_| format!("HTTP {}", status));
            Err(RecognizerError::ApiError {
                status: status.as_u16(),
                message: error_msg,
            })
        }
    }
}

#[async_trait]
impl SpeechRecognizer for GroqWhisperAdapter {
    async fn transcribe(&self, audio: &AudioBuffer) -> Result<String, RecognizerError> {
        let normalized = audio.to_16k_mono();

        // Prefer FLAC (lossless, 40-60% smaller than WAV) to reduce upload payload
        // and avoid HTTP/2 flow-control stalls. Fall back to WAV if encoding fails.
        let (audio_bytes, filename, mime) = match normalized.to_flac_bytes() {
            Ok(flac) => (flac, "audio.flac", "audio/flac"),
            Err(e) => {
                warn!("FLAC encoding failed ({e}), falling back to WAV");
                let wav = normalized
                    .to_wav_bytes()
                    .map_err(|e| RecognizerError::SerializationError(e.to_string()))?;
                (wav, "audio.wav", "audio/wav")
            }
        };

        let audio_part = Part::bytes(audio_bytes)
            .file_name(filename)
            .mime_str(mime)
            .map_err(|e| RecognizerError::SerializationError(e.to_string()))?;

        let mut form = Form::new()
            .part("file", audio_part)
            .text("model", self.config.model.clone())
            .text("response_format", "json");

        if let Some(ref lang) = self.config.language {
            form = form.text("language", lang.clone());
        }

        if let Some(ref prompt) = self.config.prompt {
            form = form.text("prompt", prompt.clone());
        }

        if let Some(temp) = self.config.temperature {
            form = form.text("temperature", temp.to_string());
        }

        let response = self
            .client
            .post(&self.config.endpoint)
            .bearer_auth(&self.config.api_key)
            .multipart(form)
            .send()
            .await
            .map_err(|e| RecognizerError::HttpError(e.to_string()))?;

        let status = response.status();
        let body_bytes = response
            .bytes()
            .await
            .map_err(|e| RecognizerError::HttpError(e.to_string()))?;

        if !status.is_success() {
            let error_msg =
                if let Ok(err_resp) = serde_json::from_slice::<GroqErrorResponse>(&body_bytes) {
                    err_resp
                        .error
                        .and_then(|e| e.message)
                        .unwrap_or_else(|| String::from_utf8_lossy(&body_bytes).to_string())
                } else {
                    String::from_utf8_lossy(&body_bytes).to_string()
                };

            return Err(RecognizerError::ApiError {
                status: status.as_u16(),
                message: error_msg,
            });
        }

        let parsed: GroqTranscriptionResponse = serde_json::from_slice(&body_bytes)
            .map_err(|e| RecognizerError::SerializationError(e.to_string()))?;

        Ok(parsed.text.trim().to_string())
    }
}
