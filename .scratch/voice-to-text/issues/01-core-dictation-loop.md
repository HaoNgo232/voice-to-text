# 01: Core Dictation Loop Tracer Bullet

**What to build:** An end-to-end command-line or headless dictation loop that captures microphone audio via `cpal`, formats the audio as standard 16kHz mono WAV, submits it to Groq Whisper Cloud API (`whisper-large-v3-turbo`), and receives accurate transcribed Vietnamese/English text output.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] Capture microphone input as raw PCM audio stream and encode into clean 16kHz mono WAV.
- [ ] Implement `GroqWhisperAdapter` to authenticate and dispatch audio to the Groq Cloud endpoint.
- [ ] Transcribe mixed Vietnamese and English speech with proper diacritics and return the transcript string.
- [ ] Include automated integration test using `FakeSpeechRecognizer` and a canned WAV fixture asserting transcript correctness.
