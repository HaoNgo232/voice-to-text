# 01: Pure-Rust VAD Chunker with Zero-Overlap & Energy-Trough Splitter

Status: resolved

**What to build:**
A continuous audio stream processor in `crates/core/src/audio/` that analyzes incoming 16kHz mono audio frames, detects natural silence pauses ($\ge 350\text{ms}$), slices chunks strictly at the midpoint of silence valleys with **0ms overlap**, and provides an energy-trough fallback splitter for unbroken speech > 24 seconds.

**Key Requirements:**
- Target chunk length: between 10s and 22s.
- Slice condition 1 (Natural Pause): Detects silence $\ge 350\text{ms}$ ($P_{\text{speech}} < 0.3$); cuts at silence midpoint.
- Strictly **0ms acoustic overlap** (no replayed audio).
- Slice condition 2 (Unbroken Speech > 24s): Analyzes the 18s–24s window for the global minimum energy trough, slices there, and applies a 20ms cosine fade-out and fade-in to prevent spectral clicks.
- Pure Rust: Zero C-FFI dependencies, fully compatible with Desktop and Android NDK.

**Blocked by:** None

- [x] Implement `VadChunker` with streaming frame intake and adaptive silence detection.
- [x] Implement silence valley midpoint slicing with 0ms overlap.
- [x] Implement energy-trough fallback splitter with 20ms cosine crossfade.
- [x] Unit tests asserting that sliced boundaries have energy $\le -40\text{dBFS}$ and that continuous speech is sliced gracefully without clicks.

## Answer

Ticket 01 has been fully implemented and refined in `crates/core/src/audio/vad.rs`:

1. **Silence Valley Midpoint Slicing**:
   - `VadChunker` tracks silence valleys $[t_{\text{silence\_start}}, t_{\text{silence\_end}})$ once audio duration reaches $\ge \text{min\_chunk\_duration\_sec}$ (10s).
   - When speech resumes (silence pause $\ge 350\text{ms}$), or silence persists past $\ge 600\text{ms}$ (`max_silence_duration_sec`), or audio reaches 22s (`max_chunk_duration_sec`) during a pause, the chunker slices strictly at the silence midpoint $t_{\text{slice}} = t_{\text{silence\_start}} + \frac{t_{\text{silence\_end}} - t_{\text{silence\_start}}}{2}$.
   - The remaining buffer starts cleanly from $t_{\text{slice}}$, guaranteeing strict 0ms acoustic overlap and bit-for-bit concatenation with the original audio stream.

2. **Energy-Trough Fallback Splitter (18s–24s Window)**:
   - For unbroken speech extending to `hard_split_duration_sec` (24s) without natural pauses, the chunker searches strictly within $[18.0\text{s}, 24.0\text{s}]$ (with `end_sample` capped at `min(buffer.len(), hard_split_samples)`) for the minimum energy trough across 50ms rolling windows.
   - Slices at the trough midpoint with a 20ms cosine fade-out on the emitted chunk and a 20ms cosine fade-in on the leading boundary of the retained buffer.

3. **$P_{\text{speech}}$ and Adaptive Noise Floor**:
   - Implemented `frame_speech_probability(&self, dbfs: f32) -> f32`, actively used in `push_samples` with the adaptive noise floor. Frames with $P_{\text{speech}} < 0.3$ or energy $\le -40\text{ dBFS}$ are classified as silence.

4. **Standards & Code Cleanliness**:
   - Standardized domain language to "dictation session concludes" per `CONTEXT.md`.
   - Replaced redundant `duration_sec: f32` field on `AudioChunk` with helper method `pub fn duration_seconds(&self) -> f32`.
   - Encapsulated internal DSP functions (`compute_frame_rms_dbfs`, `apply_cosine_fade_in`, `apply_cosine_fade_out`) as `pub(crate)` and consolidated half-wave cosine fade calculations.

