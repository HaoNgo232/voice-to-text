# Spec: Multi-Provider STT Architecture & Google Gemini Integration

Status: ready-for-agent

## Problem Statement

Currently, the `voice-to-text` system relies exclusively on a single cloud Speech-to-Text (STT) provider (Groq Cloud Whisper `whisper-large-v3-turbo`). While Groq delivers sub-500ms latency, users face two major limitations:
1. **Single Point of Failure & Quota Exhaustion:** When Groq's daily rate limits are reached or when temporary network/API outages occur, users have no alternative STT Provider and are blocked from dictating.
2. **Vietnamese Technical Code-Switching Challenges:** In developer and technical dictation contexts (e.g. speaking Vietnamese interspersed with English programming terms like *pull request, git rebase, docker, refactor, memory leak*), acoustic-only ASR models occasionally produce phonetic misinterpretations.

Users need a generous, high-accuracy alternative provider that excels at technical terminology and can be easily chosen and configured.

## Solution

Extend the `voice-to-text` engine to support multi-provider STT with first-class integration of **Google Gemini** (`gemini-3.8-flash` and `gemini-3.5-flash-lite`) via Google AI Studio API alongside Groq Whisper.

The system will:
- Introduce a modular `GeminiFlashAdapter` inside the Rust core (`crates/core`) implementing the existing `SpeechRecognizer` trait.
- Transmit compressed pure-Rust Ogg Opus audio (~3 KB/s) as inline base64 data via Gemini's `generateContent` REST endpoint, eliminating multi-step file uploads.
- Enforce strict verbatim Speech-to-Text transcription with zero conversational commentary, zero temperature, and disabled safety blocks.
- Provide a clean, manual STT Provider selection in the Android client (`MainActivity`) with dedicated configuration cards/tabs for Groq and Gemini, model selection for Gemini (`gemini-3.8-flash` vs `gemini-3.5-flash-lite`), and real-time connection testing.
- Adhere strictly to the project's **Fail-Fast Transport** principle with explicit error reporting on failures.
- Maintain architecture parity so that future Desktop (`crates/desktop`) implementation can reuse the exact same core provider logic with zero refactoring.

## User Stories

1. As a mobile dictation user, I want to choose between Groq Whisper and Google Gemini as my active STT Provider, so that I can use the service that best fits my needs.
2. As a mobile dictation user, I want to use Google Gemini for dictation, so that I can take advantage of Google AI Studio's generous daily free tier without needing a credit card.
3. As a developer dictating in Vietnamese with English technical jargon (e.g., "pull request", "refactor", "docker"), I want Gemini to accurately recognize technical words, so that I do not have to manually edit misheard phonetic text.
4. As a mobile dictation user, I want to select between `gemini-3.8-flash` (recommended for highest semantic fidelity) and `gemini-3.5-flash-lite` (optimized for lowest latency), so that I can tune performance to my preference.
5. As a mobile dictation user, I want a dedicated configuration card or tab for Google Gemini in the Android app settings, so that I can cleanly enter and update my Gemini API Key.
6. As a mobile dictation user, I want a dedicated configuration card or tab for Groq in the Android app settings, so that my existing Groq setup remains intact and easily accessible.
7. As a mobile dictation user, I want a "Test Connection" button for Google Gemini in the Android settings, so that I can immediately verify whether my API key is valid before starting dictation.
8. As a mobile dictation user, I want a "Test Connection" button for Groq in the Android settings, so that I can verify my Groq credentials in the same consistent interface.
9. As a mobile dictation user, I want clear, friendly error messages if a connection test fails (e.g., "Invalid API Key" or "Network Error"), so that I know exactly how to fix the issue.
10. As a mobile dictation user, I want my selected STT Provider and API keys to be securely persisted on my device, so that I do not have to reconfigure them after rebooting or updating the app.
11. As a mobile dictation user, I want the Android Voice IME to seamlessly use my chosen STT Provider when I activate dictation in any app, so that text is committed directly to the focused input field.
12. As a mobile dictation user, I want audio compression to use pure-Rust Ogg Opus regardless of which provider is active, so that my mobile data usage is minimal (~45 KB per 15s turn).
13. As a mobile dictation user, I want Gemini transcription to return only the exact spoken words with no AI greetings, explanations, or conversational filler, so that injected text is completely clean.
14. As a mobile dictation user, I want emotional, colloquial, or emphatic spoken Vietnamese to not be dropped by safety filters, so that casual messages are transcribed reliably.
15. As a mobile dictation user, I want explicit error notifications (e.g. rate limit HTTP 429) if the chosen provider fails, so that I know why dictation did not succeed instead of silent failure.
16. As a mobile dictation user, I want failed dictation sessions with Gemini to be saved to my local 24-hour Audio Buffer and Transcription History, so that I can retry without re-speaking.
17. As a mobile dictation user, I want switching providers in settings to take effect immediately in the Voice IME without requiring a full system restart, so that the experience is smooth.
18. As a desktop developer, I want the core speech recognition abstraction in Rust to support Gemini out-of-the-box, so that when Desktop development resumes, no engine re-architecture is required.

## Implementation Decisions

1. **Single Trait Seam Preservation (`SpeechRecognizer`)**:
   - The core dictation loop (`DictationEngine`) remains strictly agnostic to cloud vendors.
   - All speech recognition providers implement the asynchronous trait:
     ```
     SpeechRecognizer:
       transcribe(audio: &AudioBuffer) -> Result<String, RecognizerError>
     ```

2. **Core Gemini Adapter (`GeminiFlashAdapter`)**:
   - Communicates directly with Google AI Studio REST API:
     `POST https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent?key={api_key}`
   - Models supported: `gemini-3.8-flash` (default) and `gemini-3.5-flash-lite`.
   - Audio payload is compressed using pure-Rust `opus-pure` to `audio/ogg; codecs=opus`, base64-encoded, and embedded inline in the JSON body via `inline_data`. This avoids multi-stage file uploads.
   - Configures deterministic decoding with `temperature: 0.0`.
   - Injects a strict system instruction enforcing verbatim STT without conversational preamble, markdown fences, or translations.
   - Sets safety thresholds to `BLOCK_NONE` across all harm categories (`HARASSMENT`, `HATE_SPEECH`, `SEXUALLY_EXPLICIT`, `DANGEROUS_CONTENT`) to prevent dropped utterances during casual speech.
   - Connection testing utilizes a lightweight query to the Google AI Studio models endpoint (`GET /v1beta/models?key={api_key}`).

3. **Manual Selection Policy (No Automatic Fallback)**:
   - Per explicit architectural decision, provider switching is manual.
   - If the active provider encounters an error (HTTP 429 quota exhaustion, invalid key, network timeout), the engine immediately reports the error via `RecognizerError` conforming to **Fail-Fast Transport**.

4. **JNI Bridge Enhancements**:
   - Extend the Android JNI bridge (`AndroidBridgeCore`) to accept the active provider (`groq` or `gemini`) and model identifier during engine initialization.
   - Expose native connection testing helper functions (`testGroqConnection`, `testGeminiConnection`) to allow UI verification without invoking a full audio session.

5. **Android Configuration & Settings UI**:
   - `SharedPreferences` manages:
     - `stt_provider`: `"groq"` or `"gemini"` (default: `"groq"`)
     - `groq_api_key`: String
     - `gemini_api_key`: String
     - `gemini_model`: `"gemini-3.8-flash"` or `"gemini-3.5-flash-lite"` (default: `"gemini-3.8-flash"`)
   - `MainActivity` layout features clean segmented cards/tabs:
     - Groq Card: API key input field + Test Connection button.
     - Gemini Card: API key input field + Model selection dropdown + Test Connection button.
   - UI styling strictly follows `minimalist-ui`: warm bone surfaces (`#F7F6F3`), off-black text (`#111111`), 1px subtle borders, 12dp corner radius, zero gradients.

6. **Desktop Settings Parity**:
   - `DesktopSettings` in `crates/desktop/src/settings.rs` is expanded with optional `gemini_api_key`, `stt_provider`, and `gemini_model` fields, ensuring the settings schema is forward-compatible.

## Testing Decisions

1. **Testing Philosophy**:
   - Tests must evaluate observable external behavior across well-defined seams rather than internal implementation details.
   - Audio and network dependencies must remain hermetic and independent of physical microphones, hardware devices, or live internet connections during CI test runs.

2. **Seams to Test**:
   - **Seam 1: `GeminiFlashAdapter` Request/Response & Serialization**:
     - Unit tests verifying JSON serialization of inline Ogg Opus base64 audio, verbatim system prompt formatting, and `BLOCK_NONE` safety settings.
     - Unit tests verifying deserialization of valid candidates, API errors (HTTP 400, 403, 429), and empty responses.
     - Mock connection test validation for empty vs valid keys.
   - **Seam 2: JNI Engine Initialization & Bridge Contract**:
     - JNI bridge unit tests verifying initialization with both Groq and Gemini providers, ensuring engine lifecycle remains robust.
   - **Seam 3: Android Preferences & Engine Configuration**:
     - Android unit tests verifying `ImeUiHelper` correctly reads, writes, and defaults `stt_provider`, `gemini_api_key`, and `gemini_model`.
     - Android unit tests asserting that `VoiceToTextEngine` dispatches the configured provider down to the JNI bridge.

3. **Prior Art in Codebase**:
   - `crates/core/src/recognizer/groq.rs` tests (mock payload validation and response parsing).
   - `crates/core/src/android/jni_bridge.rs` tests (hermetic testing with `FakeSpeechRecognizer` and temporary directories).
   - `crates/android/app/src/test/` Kotlin unit tests.

## Out of Scope

- Deepgram, Cloudflare Workers AI, or local on-device Whisper models (deferred for future phases).
- Automatic silent background failover between Groq and Gemini (explicitly deferred per user instruction).
- Live real-time audio streaming WebSockets (the system remains strictly turn-based Whole-Turn Dictation with Audio Buffer retention).
- Desktop GUI redesign (focus is mobile Android Voice IME; desktop settings are maintained for schema compatibility).

## Further Notes

- Google Gemini models tokenize audio at a fixed rate of 32 tokens/second. The 1,500 daily requests allowance provides between 375 to 750 minutes of continuous dictation daily.
- The pure-Rust Ogg Opus encoder reduces a 15-second 16kHz audio buffer from 480 KB (uncompressed WAV) down to ~45 KB, easily fitting within Gemini's 20 MB inline JSON payload ceiling.
