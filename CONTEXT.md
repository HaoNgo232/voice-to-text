# Voice to Text Context

Cross-platform low-latency voice-to-text dictation system that auto-injects transcribed speech into focused input fields.

## Language

**Dictation Session**:
A single continuous voice input cycle from user activation, audio recording, cloud STT transcription, to text injection.
_Avoid_: Recording, task, voice command

**Whole-Turn Dictation**:
An atomic dictation cycle where the complete speech utterance (from trigger to stop) is captured and transcribed as a single continuous context, preserving Vietnamese diacritics and Whisper cross-attention.
_Avoid_: VAD chunking, audio slicing, partial sentence chopping

**Audio Buffer**:
The locally preserved raw audio samples of recent dictation sessions, stored on disk for 24 hours to enable zero-respeaking retries.
_Avoid_: Audio file, voice memo, temp recording

**Audio Payload**:
The ephemeral, highly compressed in-memory byte stream (Ogg Opus at 24 kbps) prepared strictly for network transmission to the STT Provider.
_Avoid_: Upload file, disk audio, WAV multipart

**Fail-Fast Transport**:
The architectural policy where audio serialization or compression failures terminate immediately with explicit error reporting (<1ms), without silent fallback to heavy formats.
_Avoid_: Silent degradation, fallback loop, automatic WAV fallback

**Text Injection**:
The mechanism of inserting transcribed text directly into the focused input field (clipboard paste on desktop, InputConnection.commitText on Android).
_Avoid_: Auto-typing, paste action, text inputting

**Transcription History**:
The persistent local storage of past transcripts and audio references, recording both completed and failed dictation sessions with their Transcription Status to enable offline inspection and zero-respeaking retries.
_Avoid_: Chat history, logs, voice log

**Transcription Status**:
The terminal state of a dictation session in history: either Success (with transcribed text) or Failed (with an error diagnostic and an Audio Buffer reference enabling deferred retry).
_Avoid_: Task state, job status, log level


**Android Voice IME**:
The official Android InputMethodService client that replaces the soft keyboard for voice input and atomically commits text.
_Avoid_: Accessibility overlay, floating bar, keyboard helper

**Desktop Floating Pill**:
The lightweight, transparent, always-on-top overlay indicator on desktop showing current recording and transcription status.
_Avoid_: Modal window, notification banner, status bar icon

**Activation Mode**:
The interaction pattern for triggering dictation (supporting both Push-to-Talk and Toggle).
_Avoid_: Trigger style, listen mode

**Retention Policy**:
The automated cleanup strategy that purges audio recordings after 24 hours while indefinitely keeping lightweight text transcripts.
_Avoid_: Cache expiry, garbage collection

**STT Provider**:
The low-latency cloud speech recognition service (supporting Groq Whisper `whisper-large-v3-turbo` and Google Gemini multimodal STT `gemini-3.8-flash` / `gemini-3.5-flash-lite`).
_Avoid_: AI model, voice engine

**Retry Toast**:
The interactive notification shown on failure, allowing one-click retry from the current Audio Buffer with zero re-speaking.
_Avoid_: Error popup, alert dialog
