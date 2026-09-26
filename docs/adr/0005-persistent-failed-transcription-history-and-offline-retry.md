# 0005: Persistent Failed Transcription History and Offline Retry Architecture

## Context
When speech recognition fails (due to network timeout, offline connectivity, or cloud API limits), raw PCM audio is preserved in the local 24-hour Audio Buffer (`.wav` on disk). However, previous architecture only persisted successful transcription sessions to `transcription_history.json`.

If the Android Voice IME was dismissed, switched away from, or the application process was killed by the OS, the user had no mechanism to locate the failed dictation session, inspect what was spoken, or trigger a retry without re-speaking the entire utterance.

## Decision
We extend the core transcription history store and Android architecture to persist both successful and failed dictation sessions:

1. **Explicit Transcription Status in Core:**
   `TranscriptRecord` records a typed `TranscriptionStatus` (`Success` or `Failed { error_message: String }`). When a cloud STT call fails, `DictationEngine` immediately persists the record into `transcription_history.json` with the failure diagnostic and a direct reference to the saved Audio Buffer file.

2. **Zero-Respeaking Deferred Retry (`retry_session`):**
   `DictationEngine` provides an idempotent `retry_session(session_id)` method. When invoked, it loads the preserved Audio Buffer from disk, re-submits to the STT provider, and upon success performs an in-place update of the existing record from `Failed` to `Success`.

3. **Thin JNI Contract:**
   The Android bridge communicates history and retry requests via clean JSON strings (`getHistoryJson`, `retrySession`, `deleteHistoryRecord`, `clearAllHistory`), avoiding complex JNI reflection and memory coupling.

4. **Dedicated History Management Activity (`HistoryActivity`):**
   A dedicated Activity accessible from both `MainActivity` and a quick-action shortcut on `Android Voice IME`. Implements:
   - Full-text search across transcripts.
   - Status filtering (All / Failed / Success).
   - Audio playback preview via native `android.media.MediaPlayer` using the preserved 24-hour Audio Buffer.
   - One-tap retry with loading state.
   - Manual clipboard copy and system share.
   - Record and cache cleanup.

## Consequences
- Survives process death: Failed dictations are never lost if the user closes the app or switches tasks before connectivity is restored.
- In-place history updates prevent duplicate records or inconsistent states when retries succeed.
- Zero-respeaking user experience preserved even hours after network drop (up to 24h retention window).
- Requires JNI bridge extension and new Activity registration in `AndroidManifest.xml`.
