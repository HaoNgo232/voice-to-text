# 01: Pure-Rust VAD Chunker with Zero-Overlap & Energy-Trough Splitter

Status: ready-for-agent

**What to build:**
A continuous audio stream processor in `crates/core/src/audio/` that analyzes incoming 16kHz mono audio frames, detects natural silence pauses ($\ge 350\text{ms}$), slices chunks strictly at the midpoint of silence valleys with **0ms overlap**, and provides an energy-trough fallback splitter for unbroken speech > 24 seconds.

**Key Requirements:**
- Target chunk length: between 10s and 22s.
- Slice condition 1 (Natural Pause): Detects silence $\ge 350\text{ms}$ ($P_{\text{speech}} < 0.3$); cuts at silence midpoint.
- Strictly **0ms acoustic overlap** (no replayed audio).
- Slice condition 2 (Unbroken Speech > 24s): Analyzes the 18s–24s window for the global minimum energy trough, slices there, and applies a 20ms cosine fade-out and fade-in to prevent spectral clicks.
- Pure Rust: Zero C-FFI dependencies, fully compatible with Desktop and Android NDK.

**Blocked by:** None

- [ ] Implement `VadChunker` with streaming frame intake and adaptive silence detection.
- [ ] Implement silence valley midpoint slicing with 0ms overlap.
- [ ] Implement energy-trough fallback splitter with 20ms cosine crossfade.
- [ ] Unit tests asserting that sliced boundaries have energy $\le -40\text{dBFS}$ and that continuous speech is sliced gracefully without clicks.
