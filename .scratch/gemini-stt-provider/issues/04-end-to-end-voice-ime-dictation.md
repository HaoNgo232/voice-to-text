# 04: End-to-End Voice IME Dictation with Active Provider

**What to build:**
Wire the active STT Provider configuration into the live Android Voice IME lifecycle (`VoiceInputMethodService`). When a user activates speech input in any third-party app, the Voice IME captures audio, compresses it to Ogg Opus, transcribes it using the user's active provider (Groq or Gemini), and commits the recognized text directly into the focused input field via `InputConnection`. If an error occurs, explicit diagnostics are presented and the audio buffer is preserved for retry.

**Blocked by:** 03: Android Provider Settings & Model Selection UI

**Status:** ready-for-agent

- [ ] `VoiceInputMethodService` reads active `stt_provider`, API key, and model on IME startup and re-initializes engine when settings change
- [ ] Displays active provider indicator subtly in the IME keyboard header or status bar
- [ ] Successful dictation with Google Gemini commits verbatim transcribed Vietnamese text into target field via `InputConnection.commitText`
- [ ] Error messages handle provider-specific diagnostics (e.g. "Lỗi Gemini (429): Quá hạn mức request", "Lỗi mạng", "Khóa API không hợp lệ")
- [ ] Audio Buffer is safely preserved in local 24h storage and recorded in Transcription History on both success and failure
- [ ] Single-tap Retry from Transcription History correctly re-invokes the active STT Provider
- [ ] End-to-end verification confirms clean dictation and IME lifecycle without crashes
