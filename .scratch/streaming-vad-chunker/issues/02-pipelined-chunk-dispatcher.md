# 02: Pipelined Chunk Dispatcher & Sanitized Prompt Chaining with Circuit Breaker

**What to build:**
An asynchronous background dispatcher in `crates/core` that accepts audio chunks emitted by the `VadChunker`, encodes each chunk to lossless FLAC via `flacenc`, and concurrently transmits it to the STT Provider (Groq Whisper Cloud) over HTTP/1.1 with sanitized prompt chaining, hallucination circuit breakers, and monotonic chunk sequencing.

**Blocked by:** 01: Pure-Rust VAD Chunker with Zero-Overlap & Energy-Trough Splitter

**Status:** ready-for-agent

- [ ] Implement `PipelinedChunkDispatcher` actor using bounded Tokio mpsc channels (`capacity: 4`) ensuring bounded memory.
- [ ] Implement pure-Rust FLAC encoding on incoming chunks via `AudioBuffer::to_flac_bytes()`.
- [ ] Implement `SanitizedPromptChainer` extracting only the trailing complete sentence (`[.?!]\s+`, clamped to $\le 150$ characters).
- [ ] Implement Hallucination Circuit Breaker: immediately clear prompt context if previous chunk returns empty, repetitive, or error tokens.
- [ ] Implement monotonic resequencer assigning sequential indices (`chunk_index: 0, 1, 2...`) to guarantee ordered text delivery regardless of network race conditions.
- [ ] Implement bounded network retry with 30s timeout and exponential backoff over HTTP/1.1.
- [ ] Unit and integration tests with `FakeSpeechRecognizer` verifying ordered reassembly, prompt sanitization, and circuit breaker activation under error conditions.
