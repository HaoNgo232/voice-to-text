# 02: Full-Turn Session Capture & Guaranteed Finalization in Core Engine

**What to build:**
Refactor the core dictation engine to record the user's speech continuously as a single unified turn, ensuring that all audio samples spoken right up to the moment recording stops are completely flushed and retained in local disk storage, and dispatched as a whole sentence to cloud speech recognition with sub-second turnaround.

**Blocked by:** 01: Pure-Rust FLAC Audio Compression & Groq Client Hardening

**Status:** ready-for-agent

- [ ] The dictation engine captures incoming audio continuously across the entire session without fragmenting into disconnected speech chunks.
- [ ] Stopping a session immediately flushes all buffered and in-flight audio samples into the session buffer so trailing speech is never truncated.
- [ ] The entire session audio is preserved in the local 24-hour rolling disk cache associated with a unique session ID.
- [ ] Speech recognition receives the complete turn, preserving full acoustic and linguistic context for high Vietnamese transcription accuracy.
- [ ] The retry mechanism allows re-submitting the preserved session audio buffer from disk with zero re-speaking.
- [ ] Unit and integration tests verify that all samples pushed prior to stopping are present in the finalized audio buffer and transcription records.
