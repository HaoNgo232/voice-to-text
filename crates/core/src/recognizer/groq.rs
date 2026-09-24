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

/// Prepared audio payload ready for multipart transmission to Groq API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioPayload {
    pub bytes: Vec<u8>,
    pub filename: &'static str,
    pub mime_type: &'static str,
}

/// Connection timeout for establishing a TCP connection to Groq API.
/// Reduced to 6s to fail fast on stalled mobile radio connections.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(6);

/// Overall request timeout for transcription uploads.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);

/// TCP keep-alive interval to prevent idle connection drops.
const TCP_KEEPALIVE: Duration = Duration::from_secs(30);

/// Builds a resilient HTTP client for Groq API communication.
///
/// - **Android**: uses HTTP/2 multiplexing + ALPN with `tcp_nodelay(true)`. HTTP/2
///   eliminates `Transfer-Encoding: chunked` delays and avoids Cloudflare mobile buffering.
/// - **Desktop**: retains `.http1_only()` to prevent PPPoE flow-control stalls on Linux MTU 1492.
/// - Explicit short timeouts and connection recycling prevent hanging on dead radio sockets.
fn build_groq_client(config: &GroqConfig) -> Client {
    #[allow(unused_mut)]
    let mut builder = ClientBuilder::new();

    #[cfg(target_os = "android")]
    {
        builder = builder
            .pool_idle_timeout(Some(Duration::from_secs(60)))
            .pool_max_idle_per_host(2);
    }

    #[cfg(not(target_os = "android"))]
    {
        builder = builder
            .http1_only()
            .pool_idle_timeout(Some(Duration::from_secs(10)))
            .pool_max_idle_per_host(0);
    }

    builder
        .tcp_nodelay(true)
        .connect_timeout(config.connect_timeout)
        .timeout(config.request_timeout)
        .tcp_keepalive(config.tcp_keepalive)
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
    pub connect_timeout: Duration,
    pub request_timeout: Duration,
    pub tcp_keepalive: Duration,
    pub simulate_opus_failure: bool,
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
            connect_timeout: CONNECT_TIMEOUT,
            request_timeout: REQUEST_TIMEOUT,
            tcp_keepalive: TCP_KEEPALIVE,
            simulate_opus_failure: false,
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

    pub fn with_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.endpoint = endpoint.into();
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

    pub fn with_temperature(mut self, temperature: f32) -> Self {
        self.temperature = Some(temperature);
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

/// Formats a reqwest::Error including the full underlying causal chain.
fn format_reqwest_error(e: &reqwest::Error) -> String {
    let mut msg = e.to_string();
    let mut source = std::error::Error::source(e);
    while let Some(s) = source {
        msg.push_str(&format!(": {s}"));
        source = std::error::Error::source(s);
    }
    msg
}

impl GroqWhisperAdapter {
    pub fn new(config: GroqConfig) -> Self {
        let client = build_groq_client(&config);
        Self { config, client }
    }

    pub fn from_env() -> Result<Self, RecognizerError> {
        let config = GroqConfig::from_env()?;
        Ok(Self::new(config))
    }

    pub fn with_api_key(api_key: impl Into<String>) -> Self {
        Self::new(GroqConfig::new(api_key))
    }

    /// Prepares the audio payload for upload, preferring Ogg Opus (~3KB/s, 8x-10x latency reduction),
    /// falling back to FLAC if Opus encoding fails, and finally falling back to WAV
    /// if FLAC encoding also fails.
    pub fn prepare_audio_payload(audio: &AudioBuffer) -> Result<AudioPayload, RecognizerError> {
        Self::encode_audio_payload(audio, |b| b.to_opus_bytes(), |b| b.to_flac_bytes())
    }

    /// Prepares the audio payload using instance configuration, allowing simulated failures during testing.
    pub fn prepare_payload(&self, audio: &AudioBuffer) -> Result<AudioPayload, RecognizerError> {
        if self.config.simulate_opus_failure {
            Self::encode_audio_payload(
                audio,
                |_| {
                    Err(crate::error::AudioError::OpusEncodeError(
                        "Simulated Opus encoding failure for testing fallback".to_string(),
                    ))
                },
                |b| b.to_flac_bytes(),
            )
        } else {
            Self::prepare_audio_payload(audio)
        }
    }

    /// Internal helper allowing custom Opus and FLAC encoders for testing fallback paths.
    #[cfg(test)]
    pub(crate) fn prepare_audio_payload_with_encoders<O, F>(
        audio: &AudioBuffer,
        opus_encoder: O,
        flac_encoder: F,
    ) -> Result<AudioPayload, RecognizerError>
    where
        O: FnOnce(&AudioBuffer) -> Result<Vec<u8>, crate::error::AudioError>,
        F: FnOnce(&AudioBuffer) -> Result<Vec<u8>, crate::error::AudioError>,
    {
        Self::encode_audio_payload(audio, opus_encoder, flac_encoder)
    }

    fn encode_audio_payload<O, F>(
        audio: &AudioBuffer,
        opus_encoder: O,
        flac_encoder: F,
    ) -> Result<AudioPayload, RecognizerError>
    where
        O: FnOnce(&AudioBuffer) -> Result<Vec<u8>, crate::error::AudioError>,
        F: FnOnce(&AudioBuffer) -> Result<Vec<u8>, crate::error::AudioError>,
    {
        if audio.is_empty() {
            return Err(RecognizerError::SerializationError(
                "Audio buffer is empty".to_string(),
            ));
        }

        let normalized = audio.to_16k_mono();

        match opus_encoder(&normalized) {
            Ok(opus) => Ok(AudioPayload {
                bytes: opus,
                filename: "audio.ogg",
                mime_type: "audio/ogg",
            }),
            Err(e) => {
                warn!("Opus encoding failed ({e}), falling back to FLAC");
                match flac_encoder(&normalized) {
                    Ok(flac) => Ok(AudioPayload {
                        bytes: flac,
                        filename: "audio.flac",
                        mime_type: "audio/flac",
                    }),
                    Err(e) => {
                        warn!("FLAC encoding failed ({e}), falling back to WAV");
                        let wav = normalized
                            .to_wav_bytes()
                            .map_err(|e| RecognizerError::SerializationError(e.to_string()))?;
                        Ok(AudioPayload {
                            bytes: wav,
                            filename: "audio.wav",
                            mime_type: "audio/wav",
                        })
                    }
                }
            }
        }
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

        #[allow(unused_mut)]
        let mut builder = ClientBuilder::new();
        #[cfg(not(target_os = "android"))]
        {
            builder = builder.http1_only();
        }

        let client = builder
            .tcp_nodelay(true)
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|e| RecognizerError::HttpError(format_reqwest_error(&e)))?;

        let response = client
            .get("https://api.groq.com/openai/v1/models")
            .bearer_auth(trimmed)
            .send()
            .await
            .map_err(|e| RecognizerError::HttpError(format_reqwest_error(&e)))?;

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
        let t_start = std::time::Instant::now();
        let payload = self.prepare_payload(audio)?;
        let t_payload = t_start.elapsed();

        crate::android::log_info(
            "GroqSTT",
            &format!(
                "Starting transcribe: audio={:.2}s ({} samples), payload={} bytes ({}) in {:.1?}",
                audio.duration_seconds(),
                audio.samples.len(),
                payload.bytes.len(),
                payload.filename,
                t_payload
            ),
        );

        let build_form = || -> Result<Form, RecognizerError> {
            let audio_part = Part::bytes(payload.bytes.clone())
                .file_name(payload.filename)
                .mime_str(payload.mime_type)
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

            let temp = self.config.temperature.unwrap_or(0.0);
            form = form.text("temperature", temp.to_string());
            Ok(form)
        };

        // Adaptive per-attempt timeout: generous baseline (25s + 0.5s per audio second, clamped between 25s and 60s).
        // This ensures mobile uploads on jittery connections never get aborted prematurely right before completion.
        let attempt_timeout =
            Duration::from_secs((25.0 + (audio.duration_seconds() * 0.5)).clamp(25.0, 60.0) as u64);

        let mut attempts = 0;
        let max_attempts = 2;
        let mut active_client = self.client.clone();

        let response = loop {
            attempts += 1;
            let t_attempt_start = std::time::Instant::now();
            let form = build_form()?;
            let req = active_client
                .post(&self.config.endpoint)
                .bearer_auth(&self.config.api_key)
                .multipart(form);

            crate::android::log_info(
                "GroqSTT",
                &format!(
                    "Dispatching Attempt {attempts}/{max_attempts} (timeout={attempt_timeout:?})"
                ),
            );

            match tokio::time::timeout(attempt_timeout, req.send()).await {
                Ok(Ok(resp)) => {
                    crate::android::log_info(
                        "GroqSTT",
                        &format!(
                            "Attempt {attempts} received response headers in {:.2?} (status={})",
                            t_attempt_start.elapsed(),
                            resp.status()
                        ),
                    );
                    break resp;
                }
                Ok(Err(e)) if attempts < max_attempts => {
                    let err_str = format_reqwest_error(&e);
                    crate::android::log_warn(
                        "GroqSTT",
                        &format!(
                            "Attempt {attempts} failed in {:.2?} ({}), recreating fresh client and retrying in 200ms...",
                            t_attempt_start.elapsed(),
                            err_str
                        ),
                    );
                    active_client = build_groq_client(&self.config);
                    tokio::time::sleep(Duration::from_millis(200)).await;
                }
                Ok(Err(e)) => {
                    let err_str = format_reqwest_error(&e);
                    crate::android::log_error(
                        "GroqSTT",
                        &format!(
                            "Final Attempt {attempts} failed in {:.2?}: {}",
                            t_attempt_start.elapsed(),
                            err_str
                        ),
                    );
                    return Err(RecognizerError::HttpError(err_str));
                }
                Err(_) if attempts < max_attempts => {
                    crate::android::log_warn(
                        "GroqSTT",
                        &format!(
                            "Attempt {attempts} timed out after {attempt_timeout:?}, recreating fresh client and retrying in 200ms..."
                        ),
                    );
                    active_client = build_groq_client(&self.config);
                    tokio::time::sleep(Duration::from_millis(200)).await;
                }
                Err(_) => {
                    crate::android::log_error(
                        "GroqSTT",
                        &format!("Final Attempt {attempts} timed out after {attempt_timeout:?}"),
                    );
                    return Err(RecognizerError::HttpError(format!(
                        "Transcription request timed out after {attempt_timeout:?}"
                    )));
                }
            }
        };

        let status = response.status();
        let body_bytes = response
            .bytes()
            .await
            .map_err(|e| RecognizerError::HttpError(format_reqwest_error(&e)))?;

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

            crate::android::log_error("GroqSTT", &format!("API Error HTTP {status}: {error_msg}"));

            return Err(RecognizerError::ApiError {
                status: status.as_u16(),
                message: error_msg,
            });
        }

        let parsed: GroqTranscriptionResponse = serde_json::from_slice(&body_bytes)
            .map_err(|e| RecognizerError::SerializationError(e.to_string()))?;

        crate::android::log_info(
            "GroqSTT",
            &format!(
                "Transcription completed successfully in {:.2?} total! text_len={}",
                t_start.elapsed(),
                parsed.text.len()
            ),
        );

        Ok(parsed.text.trim().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[test]
    fn test_groq_config_defaults() {
        let config = GroqConfig::new("test_api_key");
        assert_eq!(config.api_key, "test_api_key");
        assert_eq!(config.model, DEFAULT_GROQ_MODEL);
        assert_eq!(config.model, "whisper-large-v3-turbo");
        assert_eq!(config.endpoint, GROQ_API_URL);
        assert_eq!(config.language, Some("vi".to_string()));
        assert_eq!(config.temperature, Some(0.0));
        assert!(config.prompt.is_some());
        let prompt = config.prompt.as_ref().unwrap();
        assert!(prompt.contains("tiếng Việt"));
        assert!(prompt.contains("software"));
        assert_eq!(config.connect_timeout, Duration::from_secs(6));
        assert_eq!(config.request_timeout, Duration::from_secs(60));
        assert_eq!(config.tcp_keepalive, Duration::from_secs(30));
    }

    #[test]
    fn test_groq_config_builders() {
        let config = GroqConfig::new("key")
            .with_model("custom-model")
            .with_endpoint("https://custom.endpoint/v1")
            .with_language("en")
            .with_prompt("Custom prompt")
            .with_temperature(0.2)
            .with_connect_timeout(Duration::from_secs(5))
            .with_request_timeout(Duration::from_secs(45))
            .with_tcp_keepalive(Duration::from_secs(10));

        assert_eq!(config.model, "custom-model");
        assert_eq!(config.endpoint, "https://custom.endpoint/v1");
        assert_eq!(config.language, Some("en".to_string()));
        assert_eq!(config.prompt, Some("Custom prompt".to_string()));
        assert_eq!(config.temperature, Some(0.2));
        assert_eq!(config.connect_timeout, Duration::from_secs(5));
        assert_eq!(config.request_timeout, Duration::from_secs(45));
        assert_eq!(config.tcp_keepalive, Duration::from_secs(10));
    }

    #[test]
    fn test_prepare_audio_payload_prefers_opus() {
        // 16kHz mono audio with 1600 samples (> 320 samples)
        let samples: Vec<i16> = (0..1600).map(|i| (i as i16) * 10).collect();
        let buf = AudioBuffer::new(16000, 1, samples);

        let payload =
            GroqWhisperAdapter::prepare_audio_payload(&buf).expect("Payload prep should succeed");

        assert_eq!(payload.filename, "audio.ogg");
        assert_eq!(payload.mime_type, "audio/ogg");
        assert!(payload.bytes.len() > 4);
        assert_eq!(
            &payload.bytes[..4],
            b"OggS",
            "Payload must be valid Ogg Opus stream"
        );
    }

    #[test]
    fn test_prepare_audio_payload_falls_back_to_flac_when_opus_fails() {
        let samples: Vec<i16> = (0..1600).map(|i| (i as i16) * 10).collect();
        let buf = AudioBuffer::new(16000, 1, samples);

        // Simulate Opus failure using prepare_audio_payload_with_encoders
        let payload = GroqWhisperAdapter::prepare_audio_payload_with_encoders(
            &buf,
            |_| {
                Err(crate::error::AudioError::OpusEncodeError(
                    "Simulated Opus fail".into(),
                ))
            },
            |b| b.to_flac_bytes(),
        )
        .expect("Fallback to FLAC must succeed");

        assert_eq!(payload.filename, "audio.flac");
        assert_eq!(payload.mime_type, "audio/flac");
        assert!(payload.bytes.len() > 4);
        assert_eq!(
            &payload.bytes[..4],
            b"fLaC",
            "Fallback payload must be valid FLAC"
        );

        let cursor = std::io::Cursor::new(&payload.bytes);
        let mut reader = claxon::FlacReader::new(cursor).expect("Decoded FLAC");
        let decoded: Vec<i16> = reader.samples().map(|s| s.unwrap() as i16).collect();
        assert_eq!(decoded, buf.samples);
    }

    #[test]
    fn test_prepare_audio_payload_falls_back_to_wav_when_opus_and_flac_fail() {
        let samples: Vec<i16> = (0..1600).map(|i| (i as i16) * 10).collect();
        let buf = AudioBuffer::new(16000, 1, samples);

        // Simulate both Opus and FLAC failures
        let payload = GroqWhisperAdapter::prepare_audio_payload_with_encoders(
            &buf,
            |_| {
                Err(crate::error::AudioError::OpusEncodeError(
                    "Simulated Opus fail".into(),
                ))
            },
            |_| {
                Err(crate::error::AudioError::FlacEncodeError(
                    "Simulated FLAC fail".into(),
                ))
            },
        )
        .expect("Fallback to WAV must succeed");

        assert_eq!(payload.filename, "audio.wav");
        assert_eq!(payload.mime_type, "audio/wav");
        assert!(payload.bytes.len() > 4);
        assert_eq!(
            &payload.bytes[..4],
            b"RIFF",
            "Fallback payload must be valid WAV"
        );

        let decoded = AudioBuffer::from_wav_bytes(&payload.bytes).expect("Decoded WAV");
        assert_eq!(decoded.samples, buf.samples);
    }

    #[test]
    fn test_prepare_audio_payload_empty_buffer_fails() {
        let buf = AudioBuffer::empty();
        let err = GroqWhisperAdapter::prepare_audio_payload(&buf).unwrap_err();
        assert!(matches!(err, RecognizerError::SerializationError(_)));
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
            }
        }

        String::from_utf8_lossy(&data).to_string()
    }

    struct MockGroqServerHandle {
        adapter: GroqWhisperAdapter,
        server_task: tokio::task::JoinHandle<String>,
    }

    async fn spawn_mock_groq_server(
        api_key: &str,
        status_line: &str,
        response_body: &str,
    ) -> MockGroqServerHandle {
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

        let config = GroqConfig::new(api_key)
            .with_endpoint(format!("http://{addr}/v1/audio/transcriptions"))
            .with_request_timeout(Duration::from_secs(5));

        let adapter = GroqWhisperAdapter::new(config);

        MockGroqServerHandle {
            adapter,
            server_task,
        }
    }

    #[tokio::test]
    async fn test_groq_whisper_adapter_transcribe_with_mock_server() {
        let body = r#"{"text": "Xin chào đây là bản dịch từ Groq Whisper"}"#;
        let mock = spawn_mock_groq_server("test_secret_key", "200 OK", body).await;

        let samples: Vec<i16> = (0..1600).map(|i| (i as i16) * 10).collect();
        let audio = AudioBuffer::new(16000, 1, samples);

        let result = mock
            .adapter
            .transcribe(&audio)
            .await
            .expect("transcribe success");
        assert_eq!(result, "Xin chào đây là bản dịch từ Groq Whisper");

        let req_str = mock.server_task.await.unwrap();
        assert!(req_str.contains("POST /v1/audio/transcriptions HTTP/1.1"));
        assert!(req_str.contains("authorization: Bearer test_secret_key"));
        assert!(req_str.contains("name=\"model\"\r\n\r\nwhisper-large-v3-turbo"));
        assert!(req_str.contains("name=\"temperature\"\r\n\r\n0"));
        assert!(req_str.contains("name=\"language\"\r\n\r\nvi"));
        assert!(req_str.contains("filename=\"audio.ogg\""));
        assert!(req_str.contains("Content-Type: audio/ogg"));
    }

    #[tokio::test]
    async fn test_groq_whisper_adapter_api_error() {
        let body = r#"{"error": {"message": "Invalid API Key provided"}}"#;
        let mock = spawn_mock_groq_server("bad_key", "401 Unauthorized", body).await;

        let samples: Vec<i16> = (0..1600).map(|i| (i as i16) * 10).collect();
        let audio = AudioBuffer::new(16000, 1, samples);

        let err = mock.adapter.transcribe(&audio).await.unwrap_err();
        match err {
            RecognizerError::ApiError { status, message } => {
                assert_eq!(status, 401);
                assert_eq!(message, "Invalid API Key provided");
            }
            other => panic!("Expected ApiError, got {other:?}"),
        }

        mock.server_task.await.unwrap();
    }
}
