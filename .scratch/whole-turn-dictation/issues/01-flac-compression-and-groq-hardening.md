# 01: Pure-Rust Ogg Opus (RFC 6716 / 7845) & FLAC Audio Compression with 3-Tier Fallback & Groq Client Hardening

**What to build:**
Integrate on-device pure-Rust Ogg Opus (RFC 6716 & RFC 7845) audio compression as the primary transmission format (~3KB/s at 16kHz mono 24 kbps) into the core audio pipeline, with an automatic 3-tier fallback architecture (`Ogg Opus` -> `Lossless FLAC` -> `Uncompressed WAV`). Harden the Groq Whisper cloud speech recognition client to eliminate mobile upload bottlenecks, prevent socket stalls on jittery cellular radios, and avoid hallucination during speech pauses.

**Blocked by:** None (can start immediately)

**Status:** done

- [x] Audio buffers can be encoded to valid Ogg Opus RFC 7845 byte streams in pure Rust (`opus-pure`) without external native C dependencies or shared library linkages.
- [x] Ogg Opus compression achieves ~3KB/s payload size (~16KB for 5s, ~90KB for 30s), reducing cellular upload latency from ~30s down to <2-3s (8x-10x latency reduction).
- [x] Resilient 3-tier fallback pipeline: Groq Whisper client attempts Ogg Opus first; if Opus encoding fails, falls back gracefully to pure-Rust lossless FLAC; if FLAC also fails, falls back to standard PCM WAV.
- [x] Audio buffers can also be converted to lossless FLAC byte streams in pure Rust (`flacenc`), reducing payload size by 40% to 60% compared to uncompressed PCM WAV with bit-for-bit lossless fidelity.
- [x] The speech recognition client sets decoding temperature to 0.0 and primes Vietnamese domain vocabulary prompts to prevent hallucination during pauses.
- [x] Mobile HTTP transport hardened with adaptive timeout (25s-60s), ALPN HTTP/2 multiplexing on Android, TCP keep-alive, and connection recycling on failures.
- [x] Hermetic unit and E2E integration tests verify Ogg Opus encoding, full decode roundtrip, and mock server reception of both Ogg Opus and FLAC fallback payloads.
