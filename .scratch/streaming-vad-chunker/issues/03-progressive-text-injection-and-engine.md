# 03: Progressive Text Injection, Boundary Deduplication Guard & Desktop Integration

**What to build:**
Integrate the streaming chunker and pipelined dispatcher into `DictationEngine` and `DesktopService`, delivering sub-second progressive text injection to the user's active cursor as speech segments complete, with boundary deduplication validation and unified transcription history consolidation.

**Blocked by:** 02: Pipelined Chunk Dispatcher & Sanitized Prompt Chaining with Circuit Breaker

**Status:** ready-for-agent

- [ ] Connect `VadChunker` and `PipelinedChunkDispatcher` into `DictationEngine`'s streaming capture loop.
- [ ] Implement `BoundaryDuplicationValidator` scanning chunk seams with regex `\b(\w{2,})\s+\1\b` to strip duplicate tokens caused by room echoes.
- [ ] Implement progressive desktop text injection in `DesktopService` appending newly validated chunk transcripts via clipboard paste without disturbing active cursor state.
- [ ] Emit Tauri IPC event `dictation-chunk-completed` with progressive word counts for the desktop indicator overlay.
- [ ] Consolidate the entire multi-chunk session into a single coherent entry in `TranscriptionHistory` and the 24-hour rolling `AudioBuffer`.
- [ ] Integration tests verifying progressive injection, boundary deduplication, and cancellation cleanup.
