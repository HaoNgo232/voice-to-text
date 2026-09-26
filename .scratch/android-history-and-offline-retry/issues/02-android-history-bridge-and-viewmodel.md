# 02: Android History Bridge and Model Layer

**What to build:**
Connect Android Kotlin layer to the Rust core history APIs through `VoiceToTextBridge` and `VoiceToTextEngine`. Provide data model `TranscriptionHistoryItem` with parsed `TranscriptionStatus`, formatted timestamps, and duration. Add high-level suspend methods for `getHistory()`, `retrySession(sessionId)`, `deleteRecord(sessionId)`, and `clearAllHistory()`. Include unit tests for history parsing, status mapping, and filtering.

**Blocked by:** 01-persistent-transcription-status-and-session-retry

**Status:** ready-for-agent

- [ ] `VoiceToTextBridge` external JNI methods declared for history operations.
- [ ] `VoiceToTextEngine` provides coroutine-safe wrappers with error handling.
- [ ] Data classes defined for history items and status representations.
- [ ] Unit tests verify JSON parsing, status deserialization, and filter logic.
