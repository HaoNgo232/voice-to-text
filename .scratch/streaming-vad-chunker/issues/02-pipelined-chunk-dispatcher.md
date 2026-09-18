# 02: Pipelined Chunk Dispatcher & Sanitized Prompt Chaining

Status: ready-for-agent

**What to build:**
An asynchronous background dispatcher in `crates/core` that accepts audio chunks emitted by the VAD chunker, encodes each chunk to FLAC, and concurrently transmits it to the STT Provider (Groq Whisper Cloud) over HTTP/1.1 with sanitized prompt chaining.

**Key Requirements:**
- Bounded concurrency: Tokio actor with a bounded channel (`capacity: 4`), avoiding unbounded memory growth.
- Sanitized Prompt Chaining: Only injects the trailing complete sentence/phrase (delimited by punctuation `[.?!]\s+`) of Chunk $N-1$ into Chunk $N$'s `prompt`. Truncates to $\le 150$ characters.
- Anti-Hallucination Guard: If Chunk $N-1$ returns empty, repetitive, or hallucinated text, immediately clears prompt context.
- Monotonic sequencing: Attaches sequential monotonic indices (`chunk_index: 0, 1, 2...`) to reassemble out-of-order network responses.
- Explicit timeouts: 30s per-chunk timeout over HTTP/1.1 with exponential backoff on transient network drops.

**Blocked by:** 01

- [ ] Implement `PipelinedChunkDispatcher` actor using Tokio mpsc channels.
- [ ] Implement `SanitizedPromptChainer` with punctuation boundary extraction and hallucination circuit-breaker.
- [ ] Implement monotonic resequencer for out-of-order responses.
- [ ] Integration tests using `FakeSpeechRecognizer` verifying prompt chaining and out-of-order reassembly.
