# 01: Core Gemini Speech Recognition Engine & Connection Test

**What to build:**
Enable speech recognition through Google Gemini (`gemini-3.8-flash` and `gemini-3.5-flash-lite`) via Google AI Studio API in the Rust core engine. When given an audio recording, the engine compresses the speech using pure-Rust Ogg Opus (~3 KB/s), encodes it inline as base64 within a JSON request, and transcribes the speech verbatim in Vietnamese while preserving English technical terminology without conversational filler or safety filter drops. Also provides a lightweight API key connection verification method.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] `GeminiFlashAdapter` implements the `SpeechRecognizer` trait in `crates/core/src/recognizer/gemini.rs`
- [ ] Supports both `gemini-3.8-flash` (default) and `gemini-3.5-flash-lite` models
- [ ] Encodes audio buffer into pure-Rust Ogg Opus base64 inline payload (`audio/ogg; codecs=opus`)
- [ ] Configures strict verbatim system prompt, `temperature: 0.0`, and `BLOCK_NONE` safety settings across all harm categories
- [ ] Correctly parses successful candidate text and returns trimmed transcription
- [ ] Explicitly handles HTTP 429 (Rate Limit Exceeded) and HTTP 400/403 (Invalid Key) error responses
- [ ] Implements lightweight `test_connection(api_key)` method querying models endpoint
- [ ] Hermetic unit tests cover request serialization, response parsing, error responses, and mock connection testing
- [ ] Registered and exported cleanly in `crates/core/src/recognizer/mod.rs`
