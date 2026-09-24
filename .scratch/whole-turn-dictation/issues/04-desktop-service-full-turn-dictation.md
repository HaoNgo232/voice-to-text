# 04: Desktop Service Full-Turn Dictation & Hotkey Flow

**What to build:**
Update the desktop background service and activation state machine to coordinate seamless full-turn dictation across both push-to-talk and toggle modes, injecting the complete transcribed sentence into the focused cursor position via clipboard paste and providing clear visual latency feedback on the floating indicator overlay.

**Blocked by:** 02: Full-Turn Session Capture & Guaranteed Finalization in Core Engine

**Status:** ready-for-agent

- [ ] Releasing the push-to-talk hotkey or tapping stop immediately finalizes the entire audio session, preserves the buffer on disk, and initiates transcription.
- [ ] The desktop service pastes the full transcribed text into the active target application and restores the user's previous clipboard contents.
- [ ] The floating indicator overlay transitions cleanly through states (idle, listening, processing, success, error) and displays session duration and transcription snippet.
- [ ] If cloud transcription fails, an interactive retry prompt appears allowing the user to re-submit the preserved audio buffer with zero re-speaking.
- [ ] Integration tests verify the full lifecycle of push-to-talk and toggle modes with simulated audio sources and text injectors.
