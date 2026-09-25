# Spec: Hardened Streaming VAD Chunking & Autonomous Verification Harness

> [!NOTE]
> Feature này đã hoàn thành thử nghiệm và được thay thế chính thức bởi Whole-Turn Dictation (xem .scratch/whole-turn-dictation/spec.md và docs/research/vad-chunking-vs-whole-recording-stt-analysis.md) nhằm tối ưu độ chính xác dấu tiếng Việt và ngữ cảnh 30s của Whisper.

**Status:** completed / superseded by whole-turn-dictation

## Problem Statement

Users dictating long-form audio (from 1–2 minutes up to several hours) face system failures under monolithic post-session upload:
1. **Hard Provider Ceiling**: Groq Cloud strictly enforces a 25 MB payload limit (~30–45 min of audio).
2. **Transport Failures & Flow-Control Deadlocks**: Multi-megabyte uploads over lossy Wi-Fi/cellular networks trigger socket stalls, packet loss, and HTTP/2 flow-control window deadlocks.
3. **High Perceived Latency**: The user must wait tens of seconds in silence after stopping a long dictation before any text is injected.
4. **All-or-Nothing Risk**: A single transport drop at minute 30 threatens the entire transcript.

Furthermore, naive streaming approaches introduce severe acoustic defects:
- Prepending 200ms audio overlap while passing previous text into Whisper's `prompt` parameter triggers **stuttering word duplication** (the autoregressive decoder predicts words twice) and **hallucination cascades** from cut-off phonemes.
- Naive single-threshold energy VAD drops whispered speech, triggers on breathing or mechanical keyboard clicks, and fails in ambient room noise.
- Slicing audio with hard cuts at arbitrary timestamps (e.g. 28s) bisects Vietnamese tonal syllables and introduces spectral splatter.

The user requires a solution that is rock-solid at any recording length, with an **autonomous self-verification feedback harness** that allows agents to independently verify acoustic, linguistic, and transport correctness without guesswork.

## Solution

A **Hardened Streaming VAD Chunker & Pipelined Assembly Engine** coupled with an **Automated Self-Verification Harness**:

1. **Zero-Overlap Silence Valley Slicing (0ms Overlap)**:
   The audio streamer continuously monitors audio using robust VAD (Silero / Earshot / adaptive multi-feature VAD). When a natural pause ($\ge 350\text{ms}$) is detected in the 10s–22s window, the audio is sliced precisely at the **midpoint of the silence valley** with **0ms overlap**. Slicing through digital zero guarantees zero bisected phonemes and completely prevents word duplication.
2. **Energy-Trough Anti-Hard-Cut Splitter**:
   If continuous speech exceeds 24 seconds without a 350ms pause, the engine analyzes the 18s–24s window to find the global minimum energy trough (inter-word transition, ~100ms), cuts at that valley, and applies a 20ms cosine fade-out and fade-in to eliminate spectral clicks.
3. **Sanitized Prompt Chaining**:
   Only the last complete grammatical sentence or phrase (delimited by punctuation `.` `,` `?` `!`) of the preceding chunk is passed to the next chunk's `prompt`. Known hallucination tokens or empty responses immediately clear the prompt context.
4. **Pipelined Background Upload & Pure-Rust Compression**:
   Sliced chunks are compressed to FLAC via pure-Rust `flacenc` (~100–250 KB per chunk) and concurrently transmitted over HTTP/1.1 in the background with explicit 30s per-chunk timeouts while recording continues uninterrupted.
5. **Progressive Text Injection & Ordered Assembly**:
   Transcripts are received with monotonic sequence numbers (`chunk_index`), validated against stuttering/duplication, and progressively injected into the focused input field.
6. **Self-Verification Feedback Harness**:
   A deterministic, agent-runnable test harness that validates acoustic boundary energy ($\le -40\text{dBFS}$), absence of word duplication (`\b(\w+)\s+\1\b`), ground-truth transcription fidelity, and $O(1)$ memory consumption.

## User Stories

1. As a continuous speaker, I want to dictate without any time limits, so that I can record long thoughts, lectures, and notes without watching a clock or worrying about crashes.
2. As a writer dictating multi-minute texts, I want natural pauses in my speech to trigger background chunk processing, so that my speech is transcribed incrementally as I speak.
3. As a technical professional speaking Vietnamese with English terminology, I want audio chunk slicing to occur strictly at natural silence valleys with 0ms overlap, so that words and tonal diacritics are never repeated or mangled.
4. As a mobile or desktop user on a lossy or congested network, I want each audio chunk to stay under 250 KB, so that network packet drops and retransmissions do not stall or fail the dictation.
5. As a user recording a 30-minute meeting note, I want the system to never exceed the STT Provider's 25 MB request ceiling, so that my long-form audio is always accepted without errors.
6. As a user dictating into a text editor, I want transcribed text to appear progressively on screen as each chunk finishes, so that I can verify the transcription in real time.
7. As a developer or autonomous agent, I want an automated feedback loop test command, so that I can verify acoustic boundary slicing, absence of word duplication, and memory bounds without manual listening.
8. As a user who speaks continuously without pausing for 30 seconds, I want the energy-trough splitter to find an inter-word dip, so that my audio is never severed mid-vowel with spectral clicks.
9. As a user who suddenly disconnects from Wi-Fi during a long session, I want failed chunks to be retried automatically in the background, so that temporary network glitches do not cancel my dictation session.
10. As a user reviewing my past work, I want the entire multi-chunk session to be saved as a single coherent entry in the Transcription History, so that I can play back the complete audio and read the combined transcript easily.
11. As an efficiency-focused user, I want background chunk uploading to use minimal CPU and memory, so that long recordings do not degrade my computer's responsiveness or drain battery.
12. As a user toggling dictation off, I want the final pending chunk to finalize immediately and inject its text within 1–2 seconds, so that ending a long session feels snappy and instant.
13. As a user experiencing a persistent STT Provider outage on one chunk, I want an interactive Retry Toast that indicates exactly which part failed, so that I can retry that specific chunk without re-speaking any part of my audio.
14. As an Android user using the Voice IME, I want streaming dictation to continuously commit text via the InputConnection, so that long-form voice input integrates seamlessly with any active mobile app.
15. As a system administrator or privacy-conscious user, I want the 24-hour Retention Policy to clean up all temporary streaming chunk files automatically, so that disk space remains bounded over time.

## Implementation Decisions

### 1. Architectural Pipeline & Slicing Mechanics
- **Audio Capture & Ring Buffer**: The audio capture subsystem ingests 16kHz mono audio frames into a memory-bounded ring buffer.
- **Silence Valley Midpoint Slicer (0ms Overlap)**:
  - Pause threshold: $\ge 350\text{ms}$ of continuous non-speech ($P_{\text{speech}} < 0.3$).
  - Target window: 10s to 22s.
  - Slicing location: Exactly at $t_{\text{slice}} = t_{\text{silence\_start}} + \frac{\text{duration}}{2}$.
  - Overlap: Strictly **0ms**.
- **Energy-Trough Splitter (Continuous Speech Fallback)**:
  - Trigger: No silence detected by $t = 24.0\text{s}$.
  - Search window: $18.0\text{s} \le t \le 24.0\text{s}$.
  - Algorithm: Evaluates rolling 50ms energy moving average to find the global minimum valley.
  - Boundary conditioning: 20ms cosine fade-out on Chunk $N$, 20ms cosine fade-in on Chunk $N+1$.
- **Sanitized Prompt Chainer**:
  - Extracts the tail complete sentence from Chunk $N-1$ using regex punctuation boundaries (`[.?!]\s+`).
  - Limits prompt length to 150 characters to prevent token bloat.
  - Clears prompt if Chunk $N-1$ was empty, repetitive, or flagged as hallucination.
- **Concurrent Chunk Dispatcher**:
  - Tokio actor managing background worker tasks with a bounded channel (`capacity: 4`).
  - Compresses each slice to FLAC using `flacenc` in pure Rust.
  - Submits via HTTP/1.1 with 30s timeout per chunk.
- **Ordered Assembly & Progressive Injection**:
  - Maintains monotonic sequence index (`chunk_index: 0, 1, 2...`).
  - Resequences out-of-order responses.
  - Validates boundary words to assert no duplicate tokens exist before triggering injection.

### 2. Autonomous Verification & Feedback Loop Harness
A dedicated test suite and verification binary (`crates/core/tests/streaming_vad_verification_test.rs`):
- **Acoustic Boundary Assertion**: Inspects raw samples at slice points; asserts RMS energy $\le -40\text{dBFS}$ (silence confirmation).
- **Duplication & Stuttering Scanner**: Scans assembled transcripts with regex `\b(\w{2,})\s+\1\b` and token n-gram set intersection across chunk seams; fails if consecutive identical words appear.
- **Synthetic & Real Audio Fixture Harness**:
  - Uses `InMemoryRecordingInjector` to stream pre-recorded real Vietnamese speech (e.g. 49.2s fixture) and synthetic speech-pause audio.
  - Compares the assembled output against known ground-truth transcript.
- **Memory & Resource Leak Tracker**:
  - Runs a 5-minute simulated continuous audio stream; asserts resident memory remains flat ($\Delta \text{RAM} < 5\text{ MB}$).
  - Asserts all background Tokio tasks terminate upon session cancellation.

## Testing Decisions

### Seam Strategy
- **Primary Seam**: `DictationEngine::stop_and_transcribe()` and `DictationEngine::stream_audio_chunk()`.
- **Harness Command**:
  ```bash
  cargo test -p voice-to-text-core --test streaming_vad_verification_test
  ```
  Runs completely hermetic in under 5 seconds, using mock STT adapters and audio fixtures.

### What Makes a Good Test
- Tests only external behavior: transcript accuracy, absence of word duplication, memory flatness, and chunk boundary silence.
- Does not test internal private fields or magic numbers.

### Prior Art
- `crates/core/tests/dictation_loop_test.rs` and `crates/core/tests/audio_buffer_resilience_test.rs`.

## Out of Scope
- Direct WebSocket streaming for Groq Whisper (Groq does not provide a public WebSocket API; REST chunking is required).
- Heavy deep-learning ASR on-device (whisper.cpp / Sherpa-ONNX model deployment on mobile).

## Further Notes
- This architecture combines the zero-subscription cost of Groq Whisper Cloud with the sub-second perceived responsiveness of streaming dictation, without suffering from the acoustic mutilation and stuttering of naive overlap approaches.
