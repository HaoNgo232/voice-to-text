# 0004: Streaming VAD Chunking Architecture for Arbitrary-Length Dictation

## Context
The initial dictation architecture operated on a monolithic "record-all, upload-at-end" lifecycle: audio was continuously buffered in memory and persisted as a single WAV file upon session stop, after which it was dispatched in a single multipart HTTP request to Groq Whisper Cloud STT (`whisper-large-v3-turbo`).

This model works well for short voice commands (< 30 seconds), but fails critically when users dictate long-form content (lectures, long meeting notes, continuous stream of consciousness from 2 minutes to hours):
1. **Hard Provider Payload Ceiling:** Groq Cloud strictly enforces a 25 MB file limit per HTTP request, causing recordings longer than ~30–45 minutes to be rejected outright.
2. **Network Transport Vulnerability:** Multi-megabyte payloads uploaded over mobile or lossy Wi-Fi (especially with PPPoE MTU 1492 and packet drops) frequently cause socket stalls, HTTP/2 flow-control window deadlocks, or timeouts.
3. **Session Stop Latency:** Users experience an agonizing delay of tens of seconds to minutes after stopping a long dictation session before any text is injected.
4. **All-or-Nothing Failure Risk:** A single transport error at minute 30 threatens the entire transcript.

## Decision
We transition the core dictation pipeline to an asynchronous, real-time **Streaming Voice Activity Detection (VAD) Chunker** architecture:

1. **Pure-Rust RMS Energy & Zero-Crossing VAD:**
   The audio pipeline evaluates incoming 16kHz mono audio frames continuously using an adaptive RMS energy detector. When speech pauses naturally for $\ge 450\text{ms}$ within a target chunk window (15–25 seconds), a chunk boundary is sealed. If speech continues unbroken, a hard cut is enforced at 28 seconds (safely under Whisper's 30s internal window).
2. **Acoustic Overlap Context (200ms):**
   Each subsequent chunk prepends a 200ms audio overlap from the prior chunk's tail. This preserves acoustic continuity across slice points, preventing the truncation of Vietnamese tonal phonemes and English technical terms.
3. **Pipelined Background Uploads:**
   As soon as an audio chunk is sliced, it is compressed to FLAC (~150–250 KB) and dispatched in the background to Groq Whisper over HTTP/1.1 with bounded timeouts. Upload occurs concurrently while subsequent speech is actively being captured.
4. **Dynamic Prompt Stitching:**
   The trailing 100 characters of the preceding chunk's transcript are dynamically passed into the `prompt` parameter of the next chunk request, providing the cloud model with syntactic and semantic context for capitalization, punctuation, and specialized vocabulary.
5. **Ordered Progressive Text Injection:**
   Transcripts are received with monotonic sequence numbers, deduplicated at overlap boundaries, and injected progressively (via clipboard paste on Desktop or `InputConnection.commitText` on Android) or buffered for seamless final assembly.
6. **Isolated Chunk Resilience & O(1) Memory Footprint:**
   The locally retained Audio Buffer tracks chunks independently. If an individual chunk encounters a transient transport failure, only that specific chunk is retried in the background or presented on the Retry Toast, without discarding prior text or disrupting ongoing recording. Audio frames are persisted and released in streaming blocks, keeping RAM usage strictly $O(1)$ regardless of session duration.

## Consequences
- **Positive:**
  - Truly arbitrary dictation duration: users can dictate for minutes or hours without hitting the 25 MB provider limit or network upload timeouts.
  - Sub-second perceived latency: the first text segment appears on screen within ~15–20 seconds into speech; ending a session feels instantaneous as only the final short chunk remains.
  - Zero C dependencies: pure Rust implementation compiles seamlessly across Linux Desktop and Android NDK.
  - Network resilience: 150–250 KB chunks upload reliably even over congested, lossy connections.
- **Trade-offs:**
  - Requires boundary deduplication logic when stitching transcripts at overlap seams.
  - State machine complexity increases to manage concurrent background upload workers and out-of-order response resequencing.
