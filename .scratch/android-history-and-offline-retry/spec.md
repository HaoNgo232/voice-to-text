# Spec: Android Transcription History Management & Offline Audio Retry

Status: ready-for-agent

## Problem Statement

When users dictate using the Android Voice IME in third-party applications (messaging, note-taking, browsers), network drops, intermittent Wi-Fi/cellular transitions, or cloud STT outages cause dictation requests to fail. 

Currently, when a network error occurs, the raw audio buffer is saved to disk in the 24-hour cache, but the session is completely omitted from persistent transcription history. If the user dismisses the keyboard, switches applications, or closes the app, the failed session becomes inaccessible. The user has no way to view recent dictations, search past transcriptions, inspect failure details, listen back to what they said, or trigger a retry without speaking the entire utterance again.

## Solution

Provide a unified, persistent Transcription History subsystem and a dedicated Android History Management screen (`HistoryActivity`) adhering to the project's `minimalist-ui` guidelines.

The core engine will record both successful and failed dictation sessions with an explicit `Transcription Status` linked to the locally retained 24-hour Audio Buffer. Users can open the History screen directly from the main application launcher or via a dedicated shortcut on the Android Voice IME. From this screen, users can:
- Perform full-text search across past transcripts.
- Filter records by status (All, Failed / Pending Retry, Success).
- Preview and listen to the original audio recording via Android's native media player.
- Re-transcribe failed sessions with a single tap (zero re-speaking).
- Manually copy transcripts to clipboard or share them with other apps.
- Delete individual records or purge history and cached audio buffers.

## User Stories

1. As a mobile dictation user, I want my voice dictation sessions to be saved locally even when the network drops, so that my spoken words are never lost.
2. As a mobile dictation user, I want to access a dedicated Transcription History screen from the Android launcher, so that I can manage my dictations even after the Voice IME keyboard is closed.
3. As a mobile dictation user, I want a quick-access History icon directly on the Voice IME keyboard surface, so that I can jump to past transcripts while composing text in any application.
4. As a mobile dictation user, I want to see a clear visual status on each history card indicating whether recognition succeeded or failed due to network error, so that I immediately understand what needs attention.
5. As a mobile dictation user, I want to tap a "Retry" button on a failed dictation card, so that the local audio buffer is resent to the cloud STT provider without me having to speak again.
6. As a mobile dictation user, I want to see an inline loading indicator while a retry is in flight, so that I know the application is actively processing the audio.
7. As a mobile dictation user, I want the history card to update in-place from "Failed" to "Success" once a retry succeeds, so that my history does not accumulate duplicate entries.
8. As a mobile dictation user, I want a Play/Pause button on each history item that has an active audio buffer, so that I can listen to what I originally spoke before retrying or copying.
9. As a mobile dictation user, I want audio playback to pause automatically when another recording is played or when leaving the History screen, so that audio never plays unexpectedly in the background.
10. As a mobile dictation user, I want a Copy button on each successful history card, so that I can manually paste the transcribed text into any app when I choose.
11. As a mobile dictation user, I want a Share button on each history card, so that I can send the transcript directly to external apps via the Android Sharesheet.
12. As a mobile dictation user, I want a search input bar at the top of the History screen, so that I can filter down transcripts by keywords in real time.
13. As a mobile dictation user, I want status filter chips (All, Failed, Succeeded), so that I can quickly isolate sessions that need to be retried.
14. As a mobile dictation user, I want to see the recording timestamp and duration on each history card, so that I can distinguish between different recordings.
15. As a mobile dictation user, I want an empty-state illustration and explanatory text when no records match my search or filter, so that the interface feels responsive and informative.
16. As a mobile dictation user, I want to delete individual history entries, so that I can remove sensitive or unwanted dictations.
17. As a mobile dictation user, I want a confirmation dialog before clearing all history, so that I do not accidentally delete my entire archive.
18. As a mobile dictation user, I want audio playback controls to be gracefully disabled if the 24-hour retention period has expired for that audio buffer, while retaining the text transcript permanently.
19. As a mobile dictation user, I want a clean, minimalist UI styling with warm-monochrome surfaces, flat borders, and subtle contrast, so that the interface is legible and distraction-free.
20. As a mobile dictation user, I want smooth edge-to-edge system navigation bar padding under Android 15, so that buttons are never obscured by system gesture bars.

## Implementation Decisions

1. **Unified Storage Model with Explicit Terminal Status**:
   - The core storage model records both completed and failed dictation sessions in persistent history.
   - Each transcript record contains an explicit `Transcription Status`:
     ```
     TranscriptionStatus:
       - Success
       - Failed (with error diagnostic message)
     ```
   - Previous schema entries lacking this field default gracefully to `Success` for backwards compatibility.
   - When cloud STT fails due to network drop or API errors, the engine creates a `Failed` record referencing the preserved Audio Buffer file immediately.

2. **In-Place History Updates on Deferred Retry**:
   - Deferred retries operate on an existing session identifier.
   - Upon successful recognition of an existing session's Audio Buffer, the existing record is updated in-place (status changes to `Success`, transcript text is populated, audio reference is retained).
   - No duplicate record is spawned.

3. **Thin JSON Contract at the Native JNI Seam**:
   - Communication between the Rust core and Android JVM passes through a minimal JSON contract.
   - Operations exposed: retrieving the history record array as JSON, retrying a session by identifier, deleting an entry, and clearing all history.
   - Eliminates complex JNI field reflection and memory synchronization.

4. **Dedicated Android History Activity (`HistoryActivity`)**:
   - Implemented as an independent Activity component registered in the Android manifest.
   - Styled with the project's warm-monochrome palette (`#F7F6F3` background, `#FFFFFF` cards, `#E5E5E5` borders, `#111111` typography).
   - Inset-aware for edge-to-edge displays on Android 15.

5. **Native Android MediaPlayer for Audio Playback Preview**:
   - Audio playback is handled entirely through Android's native `MediaPlayer` reading 16kHz mono WAV files directly from the app cache directory.
   - Controlled via a single playback controller ensuring only one recording plays at any given time and resources release on Activity lifecycle stop.

6. **Voice IME Entry Point**:
   - The Voice IME card incorporates a history shortcut button adjacent to the settings gear icon.
   - Tapping it requests the IME to dismiss and launches `HistoryActivity` with appropriate task flags.

7. **Main Activity Entry Point**:
   - The primary onboarding Activity exposes a prominent History card linking to `HistoryActivity`.

## Testing Decisions

- **Hermetic Testing through the Storage and Engine Seams**:
  - Tests verify external behavior across the public interface rather than internal file manipulation.
  - Rust unit tests in `crates/core` verify:
    - Adding failed records and persisting to JSON.
    - Synchronizing audio status when files are purged after 24h.
    - In-place updates when retrying a failed session.
    - Zero-respeaking recovery from disk when memory state is absent.
  - Fake speech recognizer and isolated temporary directories isolate tests from physical network and host filesystem.
- **Android Unit Tests**:
  - Android unit tests verify JSON parsing, status filtering, and search matching without launching physical devices or mocking Android system frameworks.
- **Prior Art**:
  - Follows established patterns in `crates/core/src/storage/manager.rs` (`test_storage_manager_purge_and_retention_preserves_history`) and `crates/android/app/src/test/`.

## Out of Scope

- Multi-track audio editing or trimming within the history player.
- Cloud syncing or backup of audio buffer files (strictly local 24-hour cache).
- Automatic background polling retry when network comes back online (retry is explicit user-initiated action).
- Desktop Tauri frontend changes (desktop already possesses its own React history dashboard).

## Further Notes

- In compliance with project guidelines, all user-facing copy, labels, and error messages on the Android UI will be localized in **Vietnamese**.
- Audio buffer cleanup strictly obeys ADR-0001 and ADR-0005: 24-hour TTL with automatic dereferencing on retention sync.
