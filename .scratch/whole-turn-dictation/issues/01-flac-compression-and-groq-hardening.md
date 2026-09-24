# 01: Pure-Rust FLAC Audio Compression & Groq Client Hardening

**What to build:**
Integrate on-device lossless audio compression using pure Rust into the core audio pipeline and harden the cloud speech recognition client so that voice recordings are compressed to a lightweight format before uploading, eliminating upload bottlenecks on mobile networks and preventing recursive temperature fallback loops on silence.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [x] Audio buffers can be converted to valid lossless FLAC byte streams in pure Rust without external C library dependencies.
- [x] FLAC encoding reduces typical speech audio payload size by at least 40% to 60% compared to uncompressed PCM WAV.
- [x] The speech recognition client transmits audio using the FLAC format, falling back to standard WAV only if encoding fails.
- [x] The speech recognition client sets decoding temperature to 0.0 and applies contextual Vietnamese vocabulary prompts to prevent hallucination during pauses.
- [x] Request timeout and transport settings are configured to prevent socket stalls and silent drops on slow mobile connections.
- [x] Hermetic unit tests verify that FLAC encoding produces decodable audio bit-for-bit equivalent to the source PCM samples.
