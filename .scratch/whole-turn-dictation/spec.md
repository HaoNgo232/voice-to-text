# Spec: Whole-Turn Contextual Dictation with Pure-Rust FLAC Compression and Temperature-Hardened Groq STT

**Status:** ready-for-agent

## Problem Statement

When dictating on desktop or mobile, users frequently experience degraded transcription accuracy, lost phonemes, and cut-off trailing speech:
1. **Context Starvation and Audio Slicing**: Slicing continuous speech into small chunks (2 to 5 seconds) via energy-based voice activity detection breaks Whisper's fixed 30-second context window. Without preceding and following acoustic context, Vietnamese tone marks, homophones, and compound words are misrecognized or hallucinated.
2. **Trailing In-Flight Speech Truncation**: When the user finishes speaking and releases the push-to-talk button or taps stop, pending audio in the buffer is dropped or fails string-prefix matching, leaving the end of the user's sentence uncommitted.
3. **Misdiagnosed Upload Latency**: Large multipart uploads previously failed or timed out not because Groq inference was slow (Groq LPU processes Whisper at 216x real-time speed, ~300ms for 30 seconds of audio), but because raw 16kHz uncompressed WAV audio was uploaded over mobile networks and Whisper's default temperature fallback loop triggered on background silence.

## Solution

A robust, turn-based dictation architecture that treats each speech utterance (from button press to release, or natural pause) as a coherent whole turn:
1. **Full-Turn Acoustic and Linguistic Integrity**: Maintain continuous audio capture during the speech turn without splitting into isolated REST requests. Send the entire turn (5 to 60 seconds) in a single request so Whisper can leverage its full 30-second cross-attention context for Vietnamese grammar and tones.
2. **Pure-Rust FLAC On-Device Compression**: Compress audio to lossless FLAC on-device before transmission, reducing payload size by 50-70% (~150-250 KB for a 30-second dictation) and eliminating network upload bottlenecks on mobile networks.
3. **Temperature-Hardened Groq Client**: Configure Groq requests with temperature fixed at 0.0 and prompt context, preventing the recursive temperature fallback loop (0.0 to 1.0) on silence pauses.
4. **Guaranteed Final Turn Drain**: When the user stops recording, immediately flush and encode all remaining buffered audio samples without dropping the trailing clause, committing 100% of the transcribed text directly to the focused cursor or input connection.
5. **Zero Re-Speaking Resilience**: Retain the complete compressed audio in the 24-hour rolling disk cache so network hiccups can be retried instantly with zero re-speaking.

## User Stories

1. As a smartphone user, I want my entire spoken sentence to be transcribed accurately with correct Vietnamese diacritics and grammar, so that I do not have to manually edit misrecognized words.
2. As a smartphone user, I want the words I say right before tapping stop or releasing the mic button to be fully captured, so that the end of my sentence is never cut off.
3. As a user on a mobile 4G network, I want my voice recording to be compressed efficiently before uploading, so that transcription does not stall or time out on slow connections.
4. As a desktop user, I want sub-second transcription when I release my global hotkey, so that my thought flow is not interrupted by long waiting periods.
5. As an Android user using the Voice IME, I want my transcribed text to be committed into my active chat or note app in one smooth operation, so that the cursor does not jump or duplicate words.
6. As a user in a noisy environment, I want the speech recognizer to avoid hallucinating repetitive words during pauses, so that my text remains clean.
7. As a user whose mobile network drops momentarily during upload, I want to tap Retry and have my previous recording re-sent immediately, so that I never have to re-speak my sentence.
8. As a power user dictating long paragraphs, I want my audio to be preserved locally in a rolling buffer for 24 hours, so that I can audit or recover recent dictations if needed.
9. As a developer, I want all audio processing and FLAC encoding to be implemented in pure Rust without external C dependencies, so that it compiles seamlessly across Windows, Linux, and Android NDK.
10. As a developer, I want hermetic unit and integration tests that verify the full turn lifecycle without making real network calls, so that CI builds remain fast, deterministic, and offline.

## Implementation Decisions

- **Single-Turn Complete Dispatch**: Each dictation session from trigger press to trigger release constitutes one single turn. The engine captures audio into a dedicated session buffer, finalizes capture immediately upon stop, and uploads the entire turn in one HTTP request to Groq Cloud STT.
- **Pure-Rust Lossless FLAC Encoding**: Integrate `flacenc` in `crates/core` to encode 16kHz mono PCM samples into FLAC bytes prior to network transmission, falling back to standard WAV only if FLAC encoding encounters an unrecoverable error.
- **Groq Whisper Request Hardening**: Configure the Groq client with:
  - Model: `whisper-large-v3-turbo` (sub-400ms latency on Groq LPUs).
  - Temperature: `0.0` (deterministic decoding, avoiding internal temperature fallback loop).
  - Language: `"vi"` (explicit Vietnamese token priming).
  - Prompt: Contextual technical and natural Vietnamese vocabulary hints (max 224 tokens).
  - HTTP/1.1 transport with 30s timeout to bypass HTTP/2 flow control stalls.
- **Direct Input Injection on Session Completion**:
  - Desktop: Inject full transcribed text directly via clipboard paste and cursor restore.
  - Android IME: Commit full transcribed text in a single atomic call to `InputConnection.commitText(transcript, 1)` and update cursor immediately.
- **Session Finalization Guarantee**: Both Desktop service and Android JNI bridge must flush all captured PCM samples from the live recorder queue into the active session buffer before initiating transcription.
- **Local Audio Storage**: Preserve the full WAV/FLAC audio file in the 24-hour rolling disk cache associated with a unique UUID session ID in SQLite/JSON history.

## Testing Decisions

- **Testing Seams**: Test at the boundary of `DictationEngine::stop_and_transcribe` and `AndroidBridgeCore::stop_and_transcribe` using `FakeSpeechRecognizer` and `InMemoryRecordingInjector`.
- **Hermetic Speed**: All unit and integration tests must run in under 5 seconds with zero external network access.
- **Acoustic and Encoding Integrity**: Test pure-Rust FLAC encoding against standard WAV decoding to assert bit-level roundtrip fidelity and payload reduction.
- **Turn Finalization Assertion**: Assert that all PCM samples pushed immediately before session stop are included in the transcribed audio buffer.
- **Input Injection Verification**: Assert that `InputConnection.commitText` receives the exact Vietnamese transcript with diacritics in one operation.

## Out of Scope

- Multi-party speaker diarization (distinguishing multiple speakers in one room).
- On-device local neural ASR models (e.g. on-device Whisper or Conformer weights on mobile).
- Real-time WebRTC audio-to-audio streaming (ChatGPT Advanced Voice / Gemini Live style).

## Further Notes

- Groq `whisper-large-v3-turbo` benchmarks demonstrate real-time processing factor of ~216x, allowing a 30-second speech recording to be transcribed in 250-380ms.
- Retaining full sentence audio eliminates the need for boundary deduplication regexes, monotonic chunk resequencers, and prompt chaining circuit breakers.
