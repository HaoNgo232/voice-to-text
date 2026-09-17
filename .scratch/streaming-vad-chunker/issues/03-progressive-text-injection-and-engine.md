# 03: Progressive Text Injection & Engine Orchestration

Status: ready-for-agent

**What to build:**
Integrate the streaming VAD chunker and pipelined dispatcher into `DictationEngine` and `DesktopService`, allowing text to be injected progressively into active applications while a long dictation session is underway.

**Key Requirements:**
- Dual mode: Support progressive text emission per chunk as well as atomic single-shot consolidation upon session completion.
- Desktop injection: Append each newly arrived chunk transcript to the active cursor position without overwriting previously injected text.
- Android IME integration: Progressive commits via `InputConnection.commitText` for real-time typing on mobile.
- Session consolidation: Store the unified multi-chunk transcript and composite audio recording as a single coherent record in Transcription History.

**Blocked by:** 02

- [ ] Update `DictationEngine` to drive the streaming capture and chunking lifecycle.
- [ ] Implement progressive injection logic in `DesktopService` and Android JNI bridge.
- [ ] Emit real-time state events (`ChunkTranscribed`, partial transcript snippets) to the desktop and mobile UI.
- [ ] Verify Transcription History and 24h Audio Buffer retention handle consolidated multi-chunk sessions cleanly.
