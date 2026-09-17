# 11: Android Live Audio Recording & Direct InputConnection Text Injection

**What to build:** Real-time audio recording on Android via `AudioRecord` streamed to the Rust Core STT pipeline, direct UTF-8 text injection into the focused target input via `InputConnection.commitText(text, 1)`, and interactive retry resilience on network failure.

**Blocked by:** 10: Android Voice IME (InputMethodService) & Quick Switcher

**Status:** ready-for-agent

- [ ] Request runtime `RECORD_AUDIO` permission gracefully when microphone is first tapped.
- [ ] Capture 16kHz mono PCM audio via Android `AudioRecord` and stream into `DictationEngine`'s Audio Buffer.
- [ ] On transcription completion, inject text directly into the active cursor position via `currentInputConnection.commitText(text, 1)` with full Vietnamese diacritics support.
- [ ] On network or API failure, display inline retry prompt with `[Thử lại]` button executing `retry_last()` without requiring user re-speaking.
- [ ] Automatically switch back to the user's primary keyboard upon successful text injection (configurable in settings).
- [ ] Hermetic tests verify audio pipeline, `InputConnection` text commit, and retry loop behavior.
