# 03: Android Voice IME & JNI Bridge Whole-Turn Atomic Commit

**What to build:**
Update the Android Voice IME client and native JNI bridge to record the user's complete speech turn, flush in-flight audio samples cleanly when the user taps stop or releases push-to-talk, upload the lightweight compressed audio, and commit the complete transcribed sentence atomically into the active editor without cursor jumping or dropping the end of the sentence.

**Blocked by:** 02: Full-Turn Session Capture & Guaranteed Finalization in Core Engine

**Status:** ready-for-agent

- [ ] The Android JNI bridge captures audio continuously from the live microphone stream without dropping trailing audio buffers upon session termination.
- [ ] Stopping a session returns the complete transcribed text of the entire turn in a single response.
- [ ] The Voice IME commits the transcribed text into the focused input field in one atomic operation via Android's input connection.
- [ ] The active cursor position updates cleanly to the end of the newly committed text without oscillation or screen flicker.
- [ ] If network connection fails, the user can tap an inline retry button to re-send the preserved session audio buffer without having to re-speak.
- [ ] Hermetic unit tests in the Android test suite verify end-to-end recording, stopping, text commitment, and retry behavior using mock bridge delegates.
