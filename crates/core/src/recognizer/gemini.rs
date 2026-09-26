use std::time::Duration;

use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};

use super::traits::SpeechRecognizer;
use super::util::{build_stt_http_client, format_reqwest_error};
use crate::audio::AudioBuffer;
use crate::error::RecognizerError;

pub const DEFAULT_GEMINI_BASE_URL: &str = "https://generativelanguage.googleapis.com/v1beta";
pub const DEFAULT_GEMINI_MODEL: &str = "gemini-3.8-flash";
pub const GEMINI_3_5_FLASH_LITE: &str = "gemini-3.5-flash-lite";

pub const DEFAULT_GEMINI_SYSTEM_INSTRUCTION: &str =
    "Bạn là một hệ thống chuyển đổi giọng nói thành văn bản (Speech-to-Text). \
     Nhiệm vụ duy nhất của bạn là chuyển âm thanh được cung cấp thành văn bản tiếng Việt chính xác và nguyên văn (verbatim), \
     giữ nguyên các thuật ngữ kỹ thuật tiếng Anh (software, code, AI, UI...). \
     Tuyệt đối không thêm lời chào, bình luận, giải thích, định dạng markdown, hoặc bất kỳ nội dung nào khác ngoài văn bản được nói.";

/// Connection timeout for establishing a TCP connection to Gemini API.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(6);

/// Overall request timeout for transcription uploads.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);

/// TCP keep-alive interval to prevent idle connection drops.
const TCP_KEEPALIVE: Duration = Duration::from_secs(30);

/// Configuration for Google Gemini Speech Recognition API.
#[derive(Debug, Clone)]
pub struct GeminiConfig {
    pub api_key: String,
    pub model: String,
    pub base_url: String,
    pub system_instruction: Option<String>,
    pub user_prompt: Option<String>,
    pub temperature: Option<f32>,
    pub connect_timeout: Duration,
    pub request_timeout: Duration,
    pub tcp_keepalive: Duration,
    pub simulate_opus_failure: bool,
}

impl GeminiConfig {
    pub fn new(api_key: impl Into<String>) -> Self {
        Self {
            api_key: api_key.into(),
            model: DEFAULT_GEMINI_MODEL.to_string(),
            base_url: DEFAULT_GEMINI_BASE_URL.to_string(),
            system_instruction: Some(DEFAULT_GEMINI_SYSTEM_INSTRUCTION.to_string()),
            user_prompt: None,
            temperature: Some(0.0),
            connect_timeout: CONNECT_TIMEOUT,
            request_timeout: REQUEST_TIMEOUT,
            tcp_keepalive: TCP_KEEPALIVE,
            simulate_opus_failure: false,
        }
    }

    pub fn from_env() -> Result<Self, RecognizerError> {
        let key = std::env::var("GEMINI_API_KEY").map_err(|_| RecognizerError::ApiKeyMissing)?;
        if key.trim().is_empty() {
            return Err(RecognizerError::ApiKeyMissing);
        }
        Ok(Self::new(key))
    }

    pub fn with_model(mut self, model: impl Into<String>) -> Self {
        self.model = model.into();
        self
    }

    pub fn with_base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = base_url.into();
        self
    }

    pub fn with_system_instruction(mut self, instruction: impl Into<String>) -> Self {
        self.system_instruction = Some(instruction.into());
        self
    }

    pub fn with_user_prompt(mut self, prompt: impl Into<String>) -> Self {
        self.user_prompt = Some(prompt.into());
        self
    }

    pub fn with_temperature(mut self, temp: f32) -> Self {
        self.temperature = Some(temp);
        self
    }

    pub fn with_connect_timeout(mut self, timeout: Duration) -> Self {
        self.connect_timeout = timeout;
        self
    }

    pub fn with_request_timeout(mut self, timeout: Duration) -> Self {
        self.request_timeout = timeout;
        self
    }

    pub fn with_tcp_keepalive(mut self, keepalive: Duration) -> Self {
        self.tcp_keepalive = keepalive;
        self
    }

    pub fn with_simulate_opus_failure(mut self, simulate: bool) -> Self {
        self.simulate_opus_failure = simulate;
        self
    }

    pub fn generate_content_url(&self) -> String {
        format!(
            "{}/models/{}:generateContent?key={}",
            self.base_url.trim_end_matches('/'),
            self.model,
            self.api_key
        )
    }
}

/// JSON payload structure for Gemini generateContent endpoint.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GeminiGenerateContentRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system_instruction: Option<GeminiContent>,
    pub contents: Vec<GeminiContent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generation_config: Option<GeminiGenerationConfig>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub safety_settings: Option<Vec<GeminiSafetySetting>>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GeminiContent {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    pub parts: Vec<GeminiPart>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GeminiPart {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inline_data: Option<GeminiInlineData>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GeminiInlineData {
    pub mime_type: String,
    pub data: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GeminiGenerationConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GeminiSafetySetting {
    pub category: String,
    pub threshold: String,
}

/// Returns safety settings that disable safety filters across all harm categories
/// specified in the architecture spec (HARASSMENT, HATE_SPEECH, SEXUALLY_EXPLICIT, DANGEROUS_CONTENT)
/// to prevent false-positive drops on speech recognition transcription.
pub fn default_gemini_safety_settings() -> Vec<GeminiSafetySetting> {
    vec![
        GeminiSafetySetting {
            category: "HARM_CATEGORY_HARASSMENT".to_string(),
            threshold: "BLOCK_NONE".to_string(),
        },
        GeminiSafetySetting {
            category: "HARM_CATEGORY_HATE_SPEECH".to_string(),
            threshold: "BLOCK_NONE".to_string(),
        },
        GeminiSafetySetting {
            category: "HARM_CATEGORY_SEXUALLY_EXPLICIT".to_string(),
            threshold: "BLOCK_NONE".to_string(),
        },
        GeminiSafetySetting {
            category: "HARM_CATEGORY_DANGEROUS_CONTENT".to_string(),
            threshold: "BLOCK_NONE".to_string(),
        },
    ]
}

#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GeminiGenerateContentResponse {
    #[serde(default)]
    pub candidates: Vec<GeminiCandidate>,
    #[serde(default)]
    pub prompt_feedback: Option<GeminiPromptFeedback>,
}

#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GeminiCandidate {
    #[serde(default)]
    pub content: Option<GeminiResponseContent>,
    #[serde(default)]
    pub finish_reason: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GeminiResponseContent {
    #[serde(default)]
    pub parts: Vec<GeminiResponsePart>,
    #[serde(default)]
    pub role: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GeminiResponsePart {
    #[serde(default)]
    pub text: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GeminiPromptFeedback {
    #[serde(default)]
    pub block_reason: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
pub struct GeminiErrorResponse {
    pub error: Option<GeminiErrorDetail>,
}

#[derive(Deserialize, Debug, Clone)]
pub struct GeminiErrorDetail {
    pub code: Option<u16>,
    pub message: Option<String>,
    pub status: Option<String>,
}

/// Parses error response from Gemini API into an explicit `RecognizerError`.
fn parse_gemini_error_response(status: reqwest::StatusCode, body: &[u8]) -> RecognizerError {
    let raw = String::from_utf8_lossy(body).to_string();
    let detail_opt = serde_json::from_slice::<GeminiErrorResponse>(body)
        .ok()
        .and_then(|r| r.error);

    let code = detail_opt
        .as_ref()
        .and_then(|d| d.code)
        .unwrap_or_else(|| status.as_u16());
    let msg = detail_opt
        .as_ref()
        .and_then(|d| d.message.clone())
        .unwrap_or_else(|| raw.clone());

    match status.as_u16() {
        429 => RecognizerError::ApiError {
            status: 429,
            message: format!("Gemini rate limit exceeded (HTTP 429): {msg}"),
        },
        400 | 403 => RecognizerError::ApiError {
            status: status.as_u16(),
            message: format!("Gemini invalid key or authentication error (HTTP {code}): {msg}"),
        },
        _ => RecognizerError::ApiError {
            status: status.as_u16(),
            message: format!("Gemini API error (HTTP {code}): {msg}"),
        },
    }
}

/// Production SpeechRecognizer adapter communicating with Google Gemini API via Google AI Studio.
pub struct GeminiFlashAdapter {
    config: GeminiConfig,
    client: Client,
}

impl GeminiFlashAdapter {
    pub fn new(config: GeminiConfig) -> Self {
        let client = build_stt_http_client(
            config.connect_timeout,
            config.request_timeout,
            config.tcp_keepalive,
        );
        Self { config, client }
    }

    pub fn from_env() -> Result<Self, RecognizerError> {
        let config = GeminiConfig::from_env()?;
        Ok(Self::new(config))
    }

    pub fn with_api_key(api_key: impl Into<String>) -> Self {
        Self::new(GeminiConfig::new(api_key))
    }

    pub fn config(&self) -> &GeminiConfig {
        &self.config
    }

    /// Compresses the audio buffer using pure-Rust Ogg Opus and returns base64 string.
    pub fn prepare_audio_base64(audio: &AudioBuffer) -> Result<String, RecognizerError> {
        if audio.is_empty() {
            return Err(RecognizerError::SerializationError(
                "Audio buffer is empty".to_string(),
            ));
        }

        let normalized = audio.to_16k_mono();
        match normalized.to_opus_bytes() {
            Ok(opus) => {
                use base64::Engine as _;
                Ok(base64::prelude::BASE64_STANDARD.encode(&opus))
            }
            Err(e) => Err(RecognizerError::AudioEncodingError(format!(
                "Opus encoding failed: {e}"
            ))),
        }
    }

    /// Prepares the complete JSON request payload for Gemini generateContent.
    pub fn prepare_request(
        &self,
        audio: &AudioBuffer,
    ) -> Result<GeminiGenerateContentRequest, RecognizerError> {
        if self.config.simulate_opus_failure {
            return Err(RecognizerError::AudioEncodingError(
                "Simulated Opus encoding failure for testing fail-fast".to_string(),
            ));
        }

        let base64_audio = Self::prepare_audio_base64(audio)?;

        let system_instruction =
            self.config
                .system_instruction
                .as_ref()
                .map(|inst| GeminiContent {
                    role: None,
                    parts: vec![GeminiPart {
                        text: Some(inst.clone()),
                        inline_data: None,
                    }],
                });

        let mut parts = vec![GeminiPart {
            text: None,
            inline_data: Some(GeminiInlineData {
                mime_type: "audio/ogg; codecs=opus".to_string(),
                data: base64_audio,
            }),
        }];

        if let Some(ref prompt) = self.config.user_prompt {
            parts.push(GeminiPart {
                text: Some(prompt.clone()),
                inline_data: None,
            });
        }

        let contents = vec![GeminiContent {
            role: Some("user".to_string()),
            parts,
        }];

        let generation_config = Some(GeminiGenerationConfig {
            temperature: self.config.temperature,
        });

        let safety_settings = Some(default_gemini_safety_settings());

        Ok(GeminiGenerateContentRequest {
            system_instruction,
            contents,
            generation_config,
            safety_settings,
        })
    }

    /// Tests connectivity and API key validity against Google AI Studio API.
    pub async fn test_connection(api_key: &str) -> Result<bool, RecognizerError> {
        Self::test_connection_with_base_url(api_key, DEFAULT_GEMINI_BASE_URL).await
    }

    /// Tests connectivity with a configurable base URL (for hermetic testing).
    pub async fn test_connection_with_base_url(
        api_key: &str,
        base_url: &str,
    ) -> Result<bool, RecognizerError> {
        let trimmed = api_key.trim();
        if trimmed.is_empty() {
            return Err(RecognizerError::ApiKeyMissing);
        }

        let client = build_stt_http_client(CONNECT_TIMEOUT, Duration::from_secs(10), TCP_KEEPALIVE);

        let url = format!("{}/models?key={}", base_url.trim_end_matches('/'), trimmed);

        let response = client
            .get(&url)
            .header("x-goog-api-key", trimmed)
            .send()
            .await
            .map_err(|e| RecognizerError::HttpError(format_reqwest_error(&e)))?;

        let status = response.status();
        if status.is_success() {
            Ok(true)
        } else {
            let body_bytes = response
                .bytes()
                .await
                .map_err(|e| RecognizerError::HttpError(format_reqwest_error(&e)))?;
            Err(parse_gemini_error_response(status, &body_bytes))
        }
    }
}

#[async_trait]
impl SpeechRecognizer for GeminiFlashAdapter {
    async fn transcribe(&self, audio: &AudioBuffer) -> Result<String, RecognizerError> {
        let t_start = std::time::Instant::now();
        let request_payload = self.prepare_request(audio)?;
        let t_payload = t_start.elapsed();

        crate::android::log_info(
            "GeminiSTT",
            &format!(
                "Starting transcribe: audio={:.2}s ({} samples), model={}, payload ready in {:.1?}",
                audio.duration_seconds(),
                audio.samples.len(),
                self.config.model,
                t_payload
            ),
        );

        let url = self.config.generate_content_url();

        // Adaptive timeout: generous baseline (25s + 0.5s per audio second, clamped between 25s and 60s).
        let attempt_timeout =
            Duration::from_secs((25.0 + (audio.duration_seconds() * 0.5)).clamp(25.0, 60.0) as u64);

        let req = self
            .client
            .post(&url)
            .header("x-goog-api-key", &self.config.api_key)
            .json(&request_payload);

        crate::android::log_info(
            "GeminiSTT",
            &format!("Dispatching request (timeout={attempt_timeout:?})"),
        );

        let response = match tokio::time::timeout(attempt_timeout, req.send()).await {
            Ok(Ok(resp)) => {
                crate::android::log_info(
                    "GeminiSTT",
                    &format!(
                        "Received response headers in {:.2?} (status={})",
                        t_start.elapsed(),
                        resp.status()
                    ),
                );
                resp
            }
            Ok(Err(e)) => {
                let err_str = format_reqwest_error(&e);
                crate::android::log_error(
                    "GeminiSTT",
                    &format!(
                        "Transcription request failed in {:.2?}: {err_str}",
                        t_start.elapsed()
                    ),
                );
                return Err(RecognizerError::HttpError(err_str));
            }
            Err(_) => {
                crate::android::log_error(
                    "GeminiSTT",
                    &format!("Transcription request timed out after {attempt_timeout:?}"),
                );
                return Err(RecognizerError::HttpError(format!(
                    "Transcription request timed out after {attempt_timeout:?}"
                )));
            }
        };

        let status = response.status();
        let body_bytes = response
            .bytes()
            .await
            .map_err(|e| RecognizerError::HttpError(format_reqwest_error(&e)))?;

        if !status.is_success() {
            let error = parse_gemini_error_response(status, &body_bytes);
            crate::android::log_error("GeminiSTT", &format!("API Error: {error:?}"));
            return Err(error);
        }

        let parsed: GeminiGenerateContentResponse = serde_json::from_slice(&body_bytes)
            .map_err(|e| RecognizerError::SerializationError(e.to_string()))?;

        if let Some(ref feedback) = parsed.prompt_feedback {
            if let Some(ref reason) = feedback.block_reason {
                return Err(RecognizerError::ApiError {
                    status: 400,
                    message: format!("Gemini prompt blocked: {reason}"),
                });
            }
        }

        let first_candidate = match parsed.candidates.into_iter().next() {
            Some(cand) => cand,
            None => {
                return Ok(String::new());
            }
        };

        if let Some(ref reason) = first_candidate.finish_reason {
            if reason == "SAFETY" {
                return Err(RecognizerError::ApiError {
                    status: 400,
                    message: "Gemini candidate blocked by safety filter".to_string(),
                });
            }
        }

        let text = first_candidate
            .content
            .map(|c| {
                c.parts
                    .into_iter()
                    .filter_map(|p| p.text)
                    .collect::<Vec<_>>()
                    .join("")
            })
            .unwrap_or_default();

        let trimmed_text = text.trim().to_string();

        crate::android::log_info(
            "GeminiSTT",
            &format!(
                "Transcription completed successfully in {:.2?} total! text_len={}",
                t_start.elapsed(),
                trimmed_text.len()
            ),
        );

        Ok(trimmed_text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine as _;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[test]
    fn test_gemini_config_defaults() {
        let config = GeminiConfig::new("test_api_key");
        assert_eq!(config.api_key, "test_api_key");
        assert_eq!(config.model, DEFAULT_GEMINI_MODEL);
        assert_eq!(config.model, "gemini-3.8-flash");
        assert_eq!(config.base_url, DEFAULT_GEMINI_BASE_URL);
        assert_eq!(
            config.base_url,
            "https://generativelanguage.googleapis.com/v1beta"
        );
        assert_eq!(config.temperature, Some(0.0));
        assert!(config.user_prompt.is_none());
        assert!(config.system_instruction.is_some());
        assert!(config
            .system_instruction
            .as_ref()
            .unwrap()
            .contains("Speech-to-Text"));
        assert_eq!(
            config.generate_content_url(),
            "https://generativelanguage.googleapis.com/v1beta/models/gemini-3.8-flash:generateContent?key=test_api_key"
        );
    }

    #[test]
    fn test_gemini_config_flash_lite_model() {
        let config = GeminiConfig::new("my_key").with_model(GEMINI_3_5_FLASH_LITE);
        assert_eq!(config.model, "gemini-3.5-flash-lite");
        assert_eq!(
            config.generate_content_url(),
            "https://generativelanguage.googleapis.com/v1beta/models/gemini-3.5-flash-lite:generateContent?key=my_key"
        );
    }

    #[test]
    fn test_prepare_audio_base64_opus() {
        let samples: Vec<i16> = (0..1600).map(|i| (i as i16) * 10).collect();
        let buf = AudioBuffer::new(16000, 1, samples);

        let base64_str =
            GeminiFlashAdapter::prepare_audio_base64(&buf).expect("base64 prep should succeed");
        assert!(!base64_str.is_empty());

        let decoded = base64::prelude::BASE64_STANDARD
            .decode(&base64_str)
            .expect("valid base64");
        assert!(decoded.len() > 4);
        assert_eq!(
            &decoded[..4],
            b"OggS",
            "Decoded data must be valid Ogg Opus"
        );
    }

    #[test]
    fn test_prepare_audio_base64_empty_buffer_fails() {
        let buf = AudioBuffer::empty();
        let err = GeminiFlashAdapter::prepare_audio_base64(&buf).unwrap_err();
        assert!(matches!(err, RecognizerError::SerializationError(_)));
    }

    #[test]
    fn test_prepare_request_structure() {
        let samples: Vec<i16> = (0..1600).map(|i| (i as i16) * 10).collect();
        let buf = AudioBuffer::new(16000, 1, samples);

        let adapter = GeminiFlashAdapter::with_api_key("test_key");
        let req = adapter.prepare_request(&buf).expect("request prep");

        // Verify system instruction
        let sys = req
            .system_instruction
            .as_ref()
            .expect("system instruction present");
        assert!(sys.parts[0].text.as_ref().unwrap().contains("nguyên văn"));

        // Verify contents - only audio inline data when no user_prompt is configured
        assert_eq!(req.contents.len(), 1);
        let content = &req.contents[0];
        assert_eq!(content.role, Some("user".to_string()));
        assert_eq!(content.parts.len(), 1);

        // First part is inline Ogg Opus audio
        let audio_part = &content.parts[0];
        let inline_data = audio_part
            .inline_data
            .as_ref()
            .expect("inline data present");
        assert_eq!(inline_data.mime_type, "audio/ogg; codecs=opus");
        let raw_opus = base64::prelude::BASE64_STANDARD
            .decode(&inline_data.data)
            .unwrap();
        assert_eq!(&raw_opus[..4], b"OggS");

        // Verify generationConfig
        let gen_cfg = req
            .generation_config
            .as_ref()
            .expect("generationConfig present");
        assert_eq!(gen_cfg.temperature, Some(0.0));

        // Verify safetySettings - 4 spec harm categories
        let safety = req
            .safety_settings
            .as_ref()
            .expect("safetySettings present");
        assert_eq!(safety.len(), 4);
        for s in safety {
            assert_eq!(s.threshold, "BLOCK_NONE");
        }

        // Verify JSON serialization format (camelCase keys)
        let serialized = serde_json::to_string(&req).expect("serialize json");
        assert!(serialized.contains("\"systemInstruction\""));
        assert!(serialized.contains("\"inlineData\""));
        assert!(serialized.contains("\"mimeType\":\"audio/ogg; codecs=opus\""));
        assert!(serialized.contains("\"generationConfig\":{\"temperature\":0.0}"));
        assert!(serialized.contains("\"safetySettings\""));
        assert!(serialized.contains("\"threshold\":\"BLOCK_NONE\""));
    }

    #[test]
    fn test_prepare_request_with_optional_user_prompt() {
        let samples: Vec<i16> = (0..1600).map(|i| (i as i16) * 10).collect();
        let buf = AudioBuffer::new(16000, 1, samples);

        let config = GeminiConfig::new("test_key").with_user_prompt("Custom prompt");
        let adapter = GeminiFlashAdapter::new(config);
        let req = adapter.prepare_request(&buf).expect("request prep");

        assert_eq!(req.contents[0].parts.len(), 2);
        assert_eq!(
            req.contents[0].parts[1].text.as_deref(),
            Some("Custom prompt")
        );
    }

    #[test]
    fn test_prepare_request_simulated_opus_failure() {
        let samples: Vec<i16> = (0..1600).map(|i| (i as i16) * 10).collect();
        let buf = AudioBuffer::new(16000, 1, samples);

        let config = GeminiConfig::new("test_key").with_simulate_opus_failure(true);
        let adapter = GeminiFlashAdapter::new(config);

        let err = adapter.prepare_request(&buf).unwrap_err();
        match err {
            RecognizerError::AudioEncodingError(msg) => {
                assert!(msg.contains("Simulated Opus encoding failure"));
            }
            other => panic!("Expected AudioEncodingError, got {other:?}"),
        }
    }

    #[test]
    fn test_parse_successful_response() {
        let json = r#"{
            "candidates": [
                {
                    "content": {
                        "parts": [
                            {"text": "  Xin chào các bạn, đây là "},
                            {"text": "hệ thống nhận diện giọng nói.  "}
                        ],
                        "role": "model"
                    },
                    "finishReason": "STOP"
                }
            ]
        }"#;

        let parsed: GeminiGenerateContentResponse =
            serde_json::from_str(json).expect("valid parse");
        assert_eq!(parsed.candidates.len(), 1);
        let text = parsed.candidates[0]
            .content
            .as_ref()
            .unwrap()
            .parts
            .iter()
            .filter_map(|p| p.text.as_deref())
            .collect::<Vec<_>>()
            .join("");
        assert_eq!(
            text.trim(),
            "Xin chào các bạn, đây là hệ thống nhận diện giọng nói."
        );
    }

    #[test]
    fn test_parse_empty_candidates_deserialization() {
        let json_empty_candidates = r#"{"candidates": []}"#;
        let parsed: GeminiGenerateContentResponse =
            serde_json::from_str(json_empty_candidates).expect("valid parse");
        assert!(parsed.candidates.is_empty());

        let json_no_parts =
            r#"{"candidates": [{"content": {"parts": []}, "finishReason": "STOP"}]}"#;
        let parsed2: GeminiGenerateContentResponse =
            serde_json::from_str(json_no_parts).expect("valid parse");
        assert_eq!(parsed2.candidates.len(), 1);
        assert!(parsed2.candidates[0]
            .content
            .as_ref()
            .unwrap()
            .parts
            .is_empty());
    }

    #[test]
    fn test_parse_error_responses() {
        // HTTP 429 Rate Limit
        let err_429 = r#"{"error": {"code": 429, "message": "Resource has been exhausted (e.g. check quota).", "status": "RESOURCE_EXHAUSTED"}}"#;
        let parsed =
            parse_gemini_error_response(reqwest::StatusCode::TOO_MANY_REQUESTS, err_429.as_bytes());
        match parsed {
            RecognizerError::ApiError { status, message } => {
                assert_eq!(status, 429);
                assert!(message.contains("rate limit exceeded (HTTP 429)"));
                assert!(message.contains("Resource has been exhausted"));
            }
            other => panic!("Expected ApiError 429, got {other:?}"),
        }

        // HTTP 400 Invalid Key
        let err_400 = r#"{"error": {"code": 400, "message": "API key not valid. Please pass a valid API key.", "status": "INVALID_ARGUMENT"}}"#;
        let parsed =
            parse_gemini_error_response(reqwest::StatusCode::BAD_REQUEST, err_400.as_bytes());
        match parsed {
            RecognizerError::ApiError { status, message } => {
                assert_eq!(status, 400);
                assert!(message.contains("invalid key or authentication error (HTTP 400)"));
                assert!(message.contains("API key not valid"));
            }
            other => panic!("Expected ApiError 400, got {other:?}"),
        }

        // HTTP 403 Forbidden
        let err_403 = r#"{"error": {"code": 403, "message": "Method doesn't allow unregistered callers.", "status": "PERMISSION_DENIED"}}"#;
        let parsed =
            parse_gemini_error_response(reqwest::StatusCode::FORBIDDEN, err_403.as_bytes());
        match parsed {
            RecognizerError::ApiError { status, message } => {
                assert_eq!(status, 403);
                assert!(message.contains("invalid key or authentication error (HTTP 403)"));
            }
            other => panic!("Expected ApiError 403, got {other:?}"),
        }

        // Non-JSON error
        let parsed = parse_gemini_error_response(
            reqwest::StatusCode::INTERNAL_SERVER_ERROR,
            b"Internal server error",
        );
        match parsed {
            RecognizerError::ApiError { status, message } => {
                assert_eq!(status, 500);
                assert!(message.contains("Internal server error"));
            }
            other => panic!("Expected ApiError 500, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn test_connection_empty_key_fails() {
        let res = GeminiFlashAdapter::test_connection("   ").await;
        assert!(matches!(res, Err(RecognizerError::ApiKeyMissing)));
    }

    async fn read_http_request(socket: &mut tokio::net::TcpStream) -> String {
        let mut data = Vec::new();
        let mut buf = [0u8; 4096];
        let mut content_length = None;
        let mut header_len = None;

        loop {
            let n = socket.read(&mut buf).await.expect("socket read");
            if n == 0 {
                break;
            }
            data.extend_from_slice(&buf[..n]);

            if header_len.is_none() {
                if let Some(pos) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                    let h_len = pos + 4;
                    header_len = Some(h_len);
                    let headers_str = String::from_utf8_lossy(&data[..h_len]);
                    for line in headers_str.lines() {
                        let lower = line.to_ascii_lowercase();
                        if lower.starts_with("content-length:") {
                            let len_str = line["content-length:".len()..].trim();
                            if let Ok(cl) = len_str.parse::<usize>() {
                                content_length = Some(cl);
                            }
                        }
                    }
                }
            }

            if let (Some(h_len), Some(cl)) = (header_len, content_length) {
                if data.len() >= h_len + cl {
                    break;
                }
            } else if header_len.is_some() && content_length.is_none() {
                // If there's no Content-Length header, headers are enough (e.g. GET request)
                break;
            }
        }

        String::from_utf8_lossy(&data).to_string()
    }

    struct MockGeminiServerHandle {
        adapter: GeminiFlashAdapter,
        server_task: tokio::task::JoinHandle<String>,
        base_url: String,
    }

    async fn spawn_mock_gemini_server(
        api_key: &str,
        status_line: &str,
        response_body: &str,
    ) -> MockGeminiServerHandle {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let body_owned = response_body.to_string();
        let status_line_owned = status_line.to_string();

        let server_task = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let req_str = read_http_request(&mut socket).await;

            let response = format!(
                "HTTP/1.1 {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                status_line_owned,
                body_owned.len(),
                body_owned
            );
            socket.write_all(response.as_bytes()).await.unwrap();
            socket.flush().await.unwrap();
            req_str
        });

        let base_url = format!("http://{addr}/v1beta");
        let config = GeminiConfig::new(api_key)
            .with_base_url(&base_url)
            .with_request_timeout(Duration::from_secs(5));

        let adapter = GeminiFlashAdapter::new(config);

        MockGeminiServerHandle {
            adapter,
            server_task,
            base_url,
        }
    }

    #[tokio::test]
    async fn test_gemini_transcribe_with_mock_server() {
        let body = r#"{
            "candidates": [
                {
                    "content": {
                        "parts": [
                            {"text": "Xin chào đây là bản dịch từ Google Gemini Flash"}
                        ],
                        "role": "model"
                    },
                    "finishReason": "STOP"
                }
            ]
        }"#;
        let mock = spawn_mock_gemini_server("custom_gemini_key", "200 OK", body).await;

        let samples: Vec<i16> = (0..1600).map(|i| (i as i16) * 10).collect();
        let audio = AudioBuffer::new(16000, 1, samples);

        let result = mock
            .adapter
            .transcribe(&audio)
            .await
            .expect("transcribe success");
        assert_eq!(result, "Xin chào đây là bản dịch từ Google Gemini Flash");

        let req_str = mock.server_task.await.unwrap();
        assert!(req_str.contains(
            "POST /v1beta/models/gemini-3.8-flash:generateContent?key=custom_gemini_key HTTP/1.1"
        ));
        assert!(req_str.contains("x-goog-api-key: custom_gemini_key"));
        assert!(req_str.contains("audio/ogg; codecs=opus"));
        assert!(req_str.contains("BLOCK_NONE"));
        assert!(req_str.contains("temperature\":0.0"));
    }

    #[tokio::test]
    async fn test_gemini_transcribe_empty_candidates_returns_empty_string() {
        let body = r#"{"candidates": []}"#;
        let mock = spawn_mock_gemini_server("custom_gemini_key", "200 OK", body).await;

        let samples: Vec<i16> = (0..1600).map(|i| (i as i16) * 10).collect();
        let audio = AudioBuffer::new(16000, 1, samples);

        let result = mock
            .adapter
            .transcribe(&audio)
            .await
            .expect("transcribe success");
        assert_eq!(result, "");
    }

    #[tokio::test]
    async fn test_gemini_transcribe_candidate_no_parts_returns_empty_string() {
        let body = r#"{"candidates": [{"content": {"parts": []}, "finishReason": "STOP"}]}"#;
        let mock = spawn_mock_gemini_server("custom_gemini_key", "200 OK", body).await;

        let samples: Vec<i16> = (0..1600).map(|i| (i as i16) * 10).collect();
        let audio = AudioBuffer::new(16000, 1, samples);

        let result = mock
            .adapter
            .transcribe(&audio)
            .await
            .expect("transcribe success");
        assert_eq!(result, "");
    }

    #[tokio::test]
    async fn test_gemini_transcribe_safety_block_returns_api_error_400() {
        let body = r#"{"candidates": [{"finishReason": "SAFETY"}]}"#;
        let mock = spawn_mock_gemini_server("custom_gemini_key", "200 OK", body).await;

        let samples: Vec<i16> = (0..1600).map(|i| (i as i16) * 10).collect();
        let audio = AudioBuffer::new(16000, 1, samples);

        let err = mock.adapter.transcribe(&audio).await.unwrap_err();
        match err {
            RecognizerError::ApiError { status, message } => {
                assert_eq!(status, 400);
                assert!(message.contains("blocked by safety filter"));
            }
            other => panic!("Expected ApiError 400, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn test_gemini_transcribe_prompt_feedback_block_returns_api_error_400() {
        let body = r#"{"promptFeedback": {"blockReason": "SAFETY"}, "candidates": []}"#;
        let mock = spawn_mock_gemini_server("custom_gemini_key", "200 OK", body).await;

        let samples: Vec<i16> = (0..1600).map(|i| (i as i16) * 10).collect();
        let audio = AudioBuffer::new(16000, 1, samples);

        let err = mock.adapter.transcribe(&audio).await.unwrap_err();
        match err {
            RecognizerError::ApiError { status, message } => {
                assert_eq!(status, 400);
                assert!(message.contains("prompt blocked: SAFETY"));
            }
            other => panic!("Expected ApiError 400, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn test_gemini_transcribe_429_rate_limit() {
        let body = r#"{"error": {"code": 429, "message": "Quota exceeded", "status": "RESOURCE_EXHAUSTED"}}"#;
        let mock = spawn_mock_gemini_server("my_key", "429 Too Many Requests", body).await;

        let samples: Vec<i16> = (0..1600).map(|i| (i as i16) * 10).collect();
        let audio = AudioBuffer::new(16000, 1, samples);

        let err = mock.adapter.transcribe(&audio).await.unwrap_err();
        match err {
            RecognizerError::ApiError { status, message } => {
                assert_eq!(status, 429);
                assert!(message.contains("rate limit exceeded"));
                assert!(message.contains("Quota exceeded"));
            }
            other => panic!("Expected ApiError 429, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn test_gemini_transcribe_400_invalid_key() {
        let body = r#"{"error": {"code": 400, "message": "API key not valid", "status": "INVALID_ARGUMENT"}}"#;
        let mock = spawn_mock_gemini_server("bad_key", "400 Bad Request", body).await;

        let samples: Vec<i16> = (0..1600).map(|i| (i as i16) * 10).collect();
        let audio = AudioBuffer::new(16000, 1, samples);

        let err = mock.adapter.transcribe(&audio).await.unwrap_err();
        match err {
            RecognizerError::ApiError { status, message } => {
                assert_eq!(status, 400);
                assert!(message.contains("invalid key or authentication error (HTTP 400)"));
                assert!(message.contains("API key not valid"));
            }
            other => panic!("Expected ApiError 400, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn test_connection_with_mock_server_success() {
        let body = r#"{"models": [{"name": "models/gemini-3.8-flash"}]}"#;
        let mock = spawn_mock_gemini_server("live_test_key", "200 OK", body).await;

        let res =
            GeminiFlashAdapter::test_connection_with_base_url("live_test_key", &mock.base_url)
                .await
                .expect("connection test success");
        assert!(res);

        let req_str = mock.server_task.await.unwrap();
        assert!(req_str.contains("GET /v1beta/models?key=live_test_key HTTP/1.1"));
        assert!(req_str.contains("x-goog-api-key: live_test_key"));
    }

    #[tokio::test]
    async fn test_connection_with_mock_server_403() {
        let body =
            r#"{"error": {"code": 403, "message": "Forbidden", "status": "PERMISSION_DENIED"}}"#;
        let mock = spawn_mock_gemini_server("forbidden_key", "403 Forbidden", body).await;

        let err =
            GeminiFlashAdapter::test_connection_with_base_url("forbidden_key", &mock.base_url)
                .await
                .unwrap_err();

        match err {
            RecognizerError::ApiError { status, message } => {
                assert_eq!(status, 403);
                assert!(message.contains("invalid key or authentication error (HTTP 403)"));
            }
            other => panic!("Expected ApiError 403, got {other:?}"),
        }
    }
}
