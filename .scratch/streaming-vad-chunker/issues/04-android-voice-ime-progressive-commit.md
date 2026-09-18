# 04: Android Voice IME Progressive Commit & JNI Bridge

**What to build:**
Extend the JNI bridge and Android Kotlin client to receive progressive streaming transcription events from the Rust core engine and commit text progressively to the active editor via Android's `InputConnection`.

**Blocked by:** 03: Progressive Text Injection, Boundary Deduplication Guard & Desktop Integration

**Status:** ready-for-agent

- [ ] Extend `crates/core/src/android/jni_bridge.rs` to support streaming chunk transcription callbacks to Kotlin.
- [ ] Update `android/.../VoiceToTextBridge.kt` and `VoiceToTextEngine.kt` with a chunk stream listener interface.
- [ ] Update `VoiceInputMethodService.kt` to commit each chunk's transcript progressively via `InputConnection.commitText(chunkText, 1)` without cursor oscillation.
- [ ] Ensure proper session lifecycle management on Android: start, streaming chunks, final commit, and error handling.
- [ ] Unit tests in `android/app/src/test/` asserting progressive commit behavior and error recovery.
