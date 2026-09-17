# 01: Pure-Rust Voice Activity Detection (VAD) Audio Chunker

Status: ready-for-agent

**What to build:**
A continuous audio stream processor in `crates/core` that analyzes incoming 16kHz mono audio frames, calculates adaptive RMS energy to identify speech vs. silence periods, and extracts clean, standalone audio chunks.

**Key Requirements:**
- Target chunk length: between 15 and 25 seconds.
- Triggers a chunk cut when silence ($\ge 450\text{ms}$) is detected within the target window.
- If speech continues unbroken past 28 seconds, forces a cut at 28 seconds to stay safely beneath Whisper's 30s ceiling.
- Prepends a 200ms acoustic overlap window from the previous chunk's tail to prevent clipping word boundaries.
- Zero C dependencies: 100% pure-safe Rust running on Desktop and Android NDK.

**Blocked by:** None

- [ ] Implement `VadChunker` with streaming frame intake and adaptive energy thresholding.
- [ ] Implement chunk extraction preserving sample alignment, chunk index, and overlap context.
- [ ] Unit tests verifying silence detection, maximum window enforcement, and boundary overlap integrity.
