# Voice to Text Context

Cross-platform low-latency voice-to-text dictation system that auto-injects transcribed speech into focused input fields.

## Language

**Dictation Session**:
A single continuous voice input cycle from user activation, audio recording, cloud STT transcription, to text injection.
_Avoid_: Recording, task, voice command

**Audio Buffer**:
The locally stored raw audio of the current and recent dictation sessions, preserved for immediate retries without re-speaking.
_Avoid_: Audio file, voice memo, temp recording

**Text Injection**:
The mechanism of inserting transcribed text directly into the currently focused input field across desktop and mobile.
_Avoid_: Auto-typing, paste action, text inputting

**Transcription History**:
The local storage of past transcripts and audio references, subject to automatic cleanup to conserve disk space.
_Avoid_: Chat history, logs, voice log

**Floating Dictation Bar**:
The lightweight overlay widget on Android that attaches above the active soft keyboard to trigger voice input.
_Avoid_: Virtual keyboard, custom IME, floating bubble

**Activation Mode**:
The interaction pattern for triggering dictation (supporting both Push-to-Talk and Toggle).
_Avoid_: Trigger style, listen mode

**Retention Policy**:
The automated cleanup strategy that purges audio recordings after 24 hours while indefinitely keeping lightweight text transcripts.
_Avoid_: Cache expiry, garbage collection

**STT Provider**:
The low-latency cloud speech recognition service (defaulting to Groq Whisper).
_Avoid_: AI model, voice engine

**Retry Toast**:
The interactive system notification shown on failure, allowing one-click retry from the current Audio Buffer or manual clipboard copying.
_Avoid_: Error popup, alert dialog
