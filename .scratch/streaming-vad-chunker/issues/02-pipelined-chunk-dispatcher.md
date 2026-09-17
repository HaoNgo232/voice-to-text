# 02: Asynchronous Pipelined Chunk Dispatcher & Prompt Stitching

Status: ready-for-agent

**What to build:**
A background dispatcher in `crates/core` that accepts audio chunks emitted by the VAD chunker, encodes each chunk to FLAC, and concurrently transmits it to the STT Provider (Groq Whisper Cloud) over HTTP/1.1.

**Key Requirements:**
- Concurrency with bounded capacity: process multiple chunks without starving audio recording or exceeding memory limits.
- Context continuity: dynamically pass the tail of the preceding chunk's text (up to 100 characters) into the next chunk's `prompt` parameter for phonetic and punctuation continuity.
- Maintain monotonic sequencing (`chunk_index`), allowing responses to arrive out-of-order over the network and reassembling them deterministically.
- Exponential backoff retry on transient network errors for individual chunks.

**Blocked by:** 01

- [ ] Implement `PipelinedChunkDispatcher` actor with Tokio mpsc channels.
- [ ] Implement dynamic prompt chaining across sequential chunks.
- [ ] Implement out-of-order response resequencing and deduplication at overlap boundaries.
- [ ] Integration tests using `FakeSpeechRecognizer` with simulated out-of-order latency.
