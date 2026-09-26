# 01: Persistent Transcription Status and Session Retry in Core

**What to build:**
Enable `crates/core` to record both successful and failed dictation sessions in `Transcription History` (`transcription_history.json`). Add `TranscriptionStatus` enum (`Success` / `Failed { error_message: String }`) to `TranscriptRecord`. When cloud STT fails due to network drop or API error, immediately persist a `Failed` record referencing the 24-hour Audio Buffer file on disk. Implement `retry_session(session_id)` on `DictationEngine` to re-submit saved audio buffers without re-speaking and perform an in-place update of the record upon success. Expose JNI methods on `AndroidBridgeCore`: `getHistoryJson()`, `retrySession()`, `deleteHistoryRecord()`, `clearAllHistory()`.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

- [ ] `TranscriptionStatus` enum added to `TranscriptRecord` with backwards-compatible serde (`Success` default).
- [ ] `StorageManager` supports recording failed sessions and updating records in-place on retry.
- [ ] `DictationEngine::handle_transcription_result` records failures immediately with audio buffer path.
- [ ] `DictationEngine::retry_session` loads audio from disk, re-transcribes, and updates record to `Success`.
- [ ] JNI export functions added for `getHistoryJson`, `retrySession`, `deleteHistoryRecord`, `clearAllHistory`.
- [ ] Hermetic tests verify failure persistence, retention sync, and in-place retry updates.
