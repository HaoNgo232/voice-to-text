# 02: Multi-Provider JNI Bridge & Native Connection Verification

**What to build:**
Expose multi-provider STT initialization and native connection testing across the Android JNI boundary. The Android application can instruct the Rust core to initialize using either Groq or Google Gemini with a specific model and API key. The bridge also allows Android to test Groq and Gemini API keys directly without starting an audio capture session.

**Blocked by:** 01: Core Gemini Speech Recognition Engine & Connection Test

**Status:** ready-for-agent

- [ ] `AndroidBridgeCore::init_engine` extended or updated to accept provider choice (`groq` or `gemini`) and optional model name
- [ ] Factory logic initializes `GroqWhisperAdapter` when provider is `"groq"` and `GeminiFlashAdapter` when provider is `"gemini"`
- [ ] JNI export `Java_com_voicetotext_android_VoiceToTextBridge_initEngineWithProvider` (or backward-compatible extension) implemented
- [ ] JNI export `Java_com_voicetotext_android_VoiceToTextBridge_testConnection` exposed for verifying API keys asynchronously
- [ ] Pre-warm routine in `start_listening` resolves DNS for the active provider host (`api.groq.com` or `generativelanguage.googleapis.com`)
- [ ] Kotlin `VoiceToTextBridge` and `VoiceToTextEngine` updated with matching native signatures
- [ ] Rust bridge unit tests verify initialization and error handling for both Groq and Gemini configurations
