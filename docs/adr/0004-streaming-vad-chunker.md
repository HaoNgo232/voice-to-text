# 0004: Hardened Streaming VAD Chunking Architecture & Self-Verification Harness

## Context
The monolithic "record-all, upload-at-end" lifecycle fails critically for long-form dictation (> 1–2 minutes up to hours):
1. **Groq Cloud Payload Ceiling:** Enforces a 25 MB limit per request (~30–45 minutes of audio).
2. **Transport Vulnerability:** Multi-megabyte uploads over lossy Wi-Fi/cellular networks trigger socket stalls, packet loss retransmissions, and HTTP/2 flow-control window deadlocks (`PROTOCOL_ERROR`).
3. **End-of-Turn Delay:** Users must wait tens of seconds in silence after stopping a long dictation before text is injected.
4. **All-or-Nothing Risk:** A single network glitch at the end jeopardizes the entire transcript.

### Flaws Identified in the Initial Draft
Our research investigation ([`docs/research/streaming-stt-architecture-verification.md`](../research/streaming-stt-architecture-verification.md)) revealed critical flaws in naive streaming designs:
- **The 200ms Overlap Fallacy:** Prepending 200ms audio overlap while passing preceding text into Whisper's `prompt` parameter triggers **stuttering word duplication** (the autoregressive decoder predicts words twice) and **hallucination cascades** from bisected phonemes.
- **Naive Energy/RMS VAD Failures:** Fails on whispered speech (dropped), pre-speech breathing (false trigger), keyboard typing (false bursts), and ambient noise (failure to detect silence).
- **The 28s Hard Cut Catastrophe:** Arbitrary time cuts slice through Vietnamese monosyllabic tonal contours, creating spectral splatter and decoder hallucinations.

## Decision
We adopt the **Hardened Chunked REST Architecture** with an embedded **Autonomous Self-Verification Feedback Harness**:

```
[ 16kHz Mono Microphone Input ]
               │
               ▼
    [ Ring Audio Buffer ]
               │
               ▼
   [ Robust VAD (Silero / Earshot / Adaptive Energy) ]
               │
               ├── Speech Active: Accumulate in Active Chunk
               │
               └── Silence Valley (Pause ≥ 350ms in 10s–22s Window)?
                             │
                             ├── YES ──> Slice at Midpoint of Silence Valley
                             │           ZERO ACOUSTIC OVERLAP (0ms overlap)
                             │           Compress to FLAC (Pure-Rust flacenc)
                             │           Dispatch Background HTTP/1.1 POST to Groq
                             │           Chaining: Sanitize Last Complete Sentence into Prompt
                             │
                             └── NO (Speech Continuous > 24s)?
                                         │
                                         └── Execute Energy-Trough Splitter (Anti-Hard-Cut)
                                             Identify Local Minimum Energy in 18s–24s
                                             Apply 20ms Cosine Crossfade
```

### 1. Zero-Overlap Silence Valley Slicing (0ms Overlap)
- When natural speech pauses for $\ge 350\text{ms}$, the acoustic signal at that moment is background room tone / digital zero.
- The cut is positioned precisely at the **midpoint of the silence valley**.
- Overlap is strictly **0ms**. This mathematically eliminates word duplication, stuttering, and sub-syllabic phoneme bisection.

### 2. Robust Voice Activity Detection & Anti-Hard-Cut Splitter
- Replaces naive single-threshold RMS with adaptive neural/energy profiling (Silero VAD / `earshot`).
- **Energy-Trough Splitter:** If speech continues unbroken past 24 seconds, the engine searches the 18s–24s window for the local minimum energy trough (corresponding to inter-word transitions, 80–150ms). It applies a 20ms cosine fade-out on Chunk 1 and a 20ms cosine fade-in on Chunk 2 to eliminate spectral clicks.

### 3. Sanitized Prompt Chaining
- Only the **last complete sentence or phrase** (delimited by punctuation `.` `,` `?` `!`) is injected into the next chunk's `prompt` parameter.
- If a chunk returns empty, repetitive, or known hallucination tokens, the prompt context is cleared immediately to prevent error bleed.

### 4. Pipelined Transport & Pure-Rust Compression
- Audio chunks are compressed to lossless FLAC via `flacenc` (100% pure Rust, zero C-FFI, cross-platform Android NDK & Desktop).
- Chunks (100–250 KB) upload concurrently in the background over HTTP/1.1 with explicit 30s timeouts.

### 5. Autonomous Verification & Feedback Loop Harness
To allow autonomous agents and CI to deterministically verify the pipeline's effectiveness without manual listening:
1. **Acoustic Boundary Verification:** Asserts that all chunk cuts occur in audio segments with energy $\le -40\text{dBFS}$.
2. **Text Continuity & Duplication Assertion:** A validator checks resulting concatenated transcripts for consecutive repeated words (`\b(\w+)\s+\1\b`), missing tokens, and Levenshtein alignment against ground truth.
3. **Hermetic Multi-Minute Test Harness:** `InMemoryRecordingInjector` streams synthetic and real speech audio (2-minute, 5-minute) with simulated silence pauses and network faults into `DictationEngine`, asserting $O(1)$ memory consumption and zero task leaks.

## Consequences
- **Positive:**
  - Complete elimination of word repetition, stuttering, and boundary hallucinations.
  - Unlimited continuous recording duration (no Groq 25 MB ceiling, no network timeouts).
  - Sub-second perceived latency: text streams in progressively after each natural phrase.
  - Fully verifiable: autonomous agents can execute a single CLI command to validate end-to-end correctness.
- **Trade-offs:**
  - Requires maintaining the automated verification harness and test audio fixtures.
