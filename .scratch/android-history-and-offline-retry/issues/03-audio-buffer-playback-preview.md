# 03: Audio Buffer Playback Preview

**What to build:**
Implement a safe, lifecycle-aware audio playback controller (`AudioPreviewPlayer`) using Android's native `MediaPlayer`. It handles playing 16kHz WAV audio buffers directly from `audio_file_path`, manages playback state transitions (idle, playing, paused, completed), reports playback progress, and automatically releases native media resources when stopped or when switching between recordings.

**Blocked by:** 02-android-history-bridge-and-viewmodel

**Status:** ready-for-agent

- [ ] `AudioPreviewPlayer` encapsulates `MediaPlayer` with lifecycle safety.
- [ ] Supports play, pause, stop, and track completion callbacks.
- [ ] Safely handles invalid or missing audio buffer files without crashing.
- [ ] Unit/JVM tests verify state transitions and error handling.
