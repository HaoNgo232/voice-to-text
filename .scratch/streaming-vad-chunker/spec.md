# Spec: Streaming VAD Chunking for Arbitrary-Length Dictation Sessions

Status: ready-for-agent

## Problem Statement

Users who dictate for longer durations (ranging from 1–2 minutes up to several hours, similar to AI note-taking and lecture transcription apps) experience catastrophic failures under the current monolithic one-shot upload model:

1. **Hard Provider Limits**: The STT Provider (Groq Whisper Cloud) strictly enforces a maximum payload limit of 25 MB per HTTP request, causing recordings longer than ~30–45 minutes to be outright rejected regardless of network speed.
2. **Network Timeouts and Packet Loss Stalls**: Even with FLAC compression, an extended dictation session produces a multi-megabyte payload. Under variable or lossy network conditions (such as high packet loss or PPPoE MTU limits), uploading a massive monolithic file after a session ends triggers socket timeouts or flow-control failures, resulting in an HTTP client error.
3. **High Latency at Session Termination**: The user must wait tens of seconds to minutes after finishing their speech before any text appears, creating an agonizing delay and poor perception of responsiveness.
4. **All-or-Nothing Risk**: A single transport disruption at the end of a 30-minute session puts the entire transcript at risk, forcing reliance on manual retry instead of continuous, safe persistence.

The user expects the dictation system to be completely time-agnostic and rock-solid: they should be able to speak freely for as long as they want without ever worrying about timeouts, file size limits, or system crashes.

## Solution

Transform the dictation pipeline from a monolithic "record-all, upload-at-end" flow into an autonomous, real-time **Streaming VAD Chunker & Pipeline**:

1. **Intelligent Voice Activity Detection (VAD) Chunking**: As the user speaks, the audio capture subsystem continuously evaluates audio energy levels (RMS and zero-crossing rates) to detect natural pauses and silence boundaries (e.g., quiet intervals $\ge 400\text{--}500\text{ms}$).
2. **Natural Boundary Slicing with Acoustic Overlap**: The engine automatically seals a chunk when a natural silence gap occurs between 15s and 25s, or forces a split at a configurable maximum window (e.g., 28s) with a 200ms acoustic overlap window to ensure tonal Vietnamese phonemes and English technical terms are never severed mid-word.
3. **Pipelined Background Transcription**: Completed audio chunks are immediately compressed and dispatched to the STT Provider in the background *while subsequent speech is actively being recorded*.
4. **Progressive Text Injection & Ordered Reconstruction**: Transcribed chunks are sequenced and either progressively injected into the focused input field or assembled seamlessly into the continuous transcript with intelligent punctuation and spacing normalization.
5. **Continuous Audio Buffer Persistence**: The rolling Audio Buffer retains all chunk boundaries locally, ensuring that if a single chunk encounters a network failure, only that specific chunk is retried in the background without affecting the active recording or previously committed text.

## User Stories

1. As a continuous speaker, I want to dictate without any time limits, so that I can record long thoughts, notes, and documents without watching a clock or worrying about crashes.
2. As a writer dictating multi-minute texts, I want natural pauses in my speech to trigger background chunk processing, so that my speech is transcribed incrementally as I speak.
3. As a technical professional speaking Vietnamese with English terminology, I want audio chunk slicing to preserve acoustic word boundaries with overlap, so that words and tonal diacritics are never mangled at slice points.
4. As a mobile or desktop user on a lossy or congested network, I want each audio chunk to stay under 1 MB, so that network packet drops and retransmissions do not stall or fail the entire dictation.
5. As a user recording a 30-minute lecture or meeting note, I want the system to never exceed the STT Provider's 25 MB request ceiling, so that my long-form audio is always accepted without errors.
6. As a user dictating into a text editor, I want transcribed text to appear progressively on screen as each chunk finishes, so that I can verify the transcription in real time instead of waiting until the entire session stops.
7. As a user who suddenly disconnects from Wi-Fi during a long session, I want failed chunks to be retried automatically in the background, so that temporary network glitches do not cancel my dictation session.
8. As a user reviewing my past work, I want the entire multi-chunk session to be saved as a single coherent entry in the Transcription History, so that I can play back the complete audio and read the combined transcript easily.
9. As an efficiency-focused user, I want background chunk uploading to use minimal CPU and memory, so that long recordings do not degrade my computer's responsiveness or drain excessive battery.
10. As a user toggling dictation off, I want the final pending chunk to finalize immediately and inject its text within 1–2 seconds, so that ending a long session feels snappy and instant.
11. As a user experiencing a persistent STT Provider outage on one chunk, I want an interactive Retry Toast that indicates exactly which part failed, so that I can retry that specific chunk without re-speaking any part of my audio.
12. As an Android user using the Floating Dictation Bar, I want streaming dictation to continuously commit text via the InputConnection, so that long-form voice input integrates seamlessly with any active mobile app.
13. As a system administrator or privacy-conscious user, I want the 24-hour Retention Policy to clean up all temporary streaming chunk files automatically, so that disk space remains bounded over time.

## Implementation Decisions

### 1. Architectural Pipeline & Module Boundaries
- **Audio Capture & VAD Streamer**: Introduce a continuous frame processor that ingests 16kHz mono audio from the input device. It computes running Root Mean Square (RMS) energy to categorize frames into speech vs. silence.
- **Chunk Slicing Policy**:
  - Target chunk duration: 15 to 25 seconds.
  - Silence trigger: Energy dropping below adaptive noise floor for $\ge 450\text{ms}$.
  - Hard cap trigger: 28 seconds (guaranteed under Whisper's internal 30-second context window).
  - Cross-boundary safety: 200ms audio overlap prepended to subsequent chunks to provide acoustic context for the STT decoder.
- **Concurrent Chunk Dispatcher**: A background task pool (Tokio actor) managing asynchronous multipart HTTP uploads to the STT Provider. Each chunk carries a sequential monotonic index (`chunk_index: 0, 1, 2...`).
- **Ordered Transcription Assembler**: Manages received transcripts, ensuring they are ordered correctly even if network responses return out-of-order. It applies whitespace and boundary deduplication (matching overlap text) before triggering Text Injection.
- **Engine State Machine**: Extends the Dictation Session state machine to support progressive emitting of state changes (`ChunkTranscribed`, `Finalizing`, `ProgressiveSuccess`).

### 2. Provider Protocol & Compression Contract
- Every chunk is compressed to FLAC format before transmission. A 20-second chunk produces ~150–250 KB of FLAC data, well within instantaneous upload limits even on 20 KB/s throttled connections.
- Uploads continue using the resilient HTTP/1.1 client with bounded connect (10s) and request (30s per chunk) timeouts, eliminating HTTP/2 flow-control head-of-line blocking.
- The `prompt` parameter sent to the STT Provider dynamically includes the tail 100 characters of the preceding chunk's transcript, establishing continuity for vocabulary, capitalization, and punctuation.

### 3. Text Injection Strategies
- **Desktop**: When in progressive mode, text can be appended to the cursor using clipboard paste or virtual typing, or buffered until explicit user pause/stop depending on the target window's compatibility.
- **Mobile (Android IME)**: Utilizes `InputConnection.commitText` progressively per completed chunk, which soft keyboards natively support without cursor jumping.

## Testing Decisions

### Seam Strategy
- **Primary Seam**: Test at the highest architectural boundary: the `DictationEngine` / `DesktopService` interface.
- **Hermetic Isolation**:
  - Feed simulated audio streams (using `InMemoryRecordingInjector` and synthetic multi-minute sine/silence patterns) directly into the engine.
  - Mock the STT Provider via `FakeSpeechRecognizer` with configurable per-chunk response latencies, out-of-order arrivals, and simulated chunk drops.
- **External Behavior Assertions**:
  - Verify that a 2-minute continuous audio input produces properly sequenced, non-duplicated text segments without dropping words across chunk boundaries.
  - Verify that if Chunk 2 fails while Chunk 1 and Chunk 3 succeed, the retry mechanism only resubmits Chunk 2 while maintaining global ordering.
  - Verify that peak memory usage remains $O(1)$ relative to total session duration (frames are streamed and committed rather than accumulated unbounded in RAM).
  - Verify that canceling a session mid-flight cleanly aborts in-flight chunk uploads and dismisses without orphaned background tasks.

### Prior Art
- Existing unit and integration tests: `crates/core/tests/dictation_loop_test.rs`, `crates/core/tests/audio_buffer_resilience_test.rs`, and `crates/desktop/tests/desktop_integration_test.rs`.

## Out of Scope

- Real-time local Whisper on-device inference (e.g., whisper.cpp/candle on CPU/GPU); the STT Provider remains Groq Whisper Cloud.
- Complex neural VAD models (such as Silero VAD) requiring ONNX Runtime; a lightweight, low-overhead RMS energy + zero-crossing rate detector in pure Rust is sufficient and portable across Android and Linux.
- Live bidirectional WebSocket streaming (Groq API does not currently expose a public streaming transcription WebSocket for Whisper; chunked REST is the production standard).

## Further Notes

- By keeping chunks under 28 seconds and ~250 KB, the system achieves near-streaming behavior with low latency: the user sees the first sentence appear within ~15–20 seconds into speaking, while virtually eliminating any risk of hitting the 25 MB payload limit or transport timeouts regardless of how many hours the session continues.
