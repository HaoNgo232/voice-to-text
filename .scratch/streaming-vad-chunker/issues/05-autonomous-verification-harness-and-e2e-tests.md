# 05: Autonomous Verification Harness, O(1) Memory Bounds & E2E Test Suite

**What to build:**
A comprehensive, deterministic, agent-runnable verification harness in `crates/core/tests/` that quantitatively verifies the entire streaming dictation pipeline against acoustic boundary energy thresholds, absence of word duplication, $O(1)$ memory consumption, and ground-truth transcription fidelity.

**Blocked by:** 03: Progressive Text Injection, Boundary Deduplication Guard & Desktop Integration, 04: Android Voice IME Progressive Commit & JNI Bridge

**Status:** ready-for-agent

- [ ] Implement `streaming_vad_verification_test.rs` executing a hermetic pass in under 5 seconds with zero external network calls.
- [ ] Implement Acoustic Boundary Assertion: inspect raw PCM samples at all slice points, asserting RMS energy $\le -40\text{dBFS}$.
- [ ] Implement Stuttering & Duplication Scanner: scan all assembled text outputs with regex `\b(\w{2,})\s+\1\b`, asserting zero duplicated words across boundaries.
- [ ] Implement Continuous Stream Memory Benchmark: simulate 5-minute continuous dictation stream with `InMemoryRecordingInjector`, asserting $\Delta \text{RAM} < 5\text{ MB}$ ($O(1)$ scaling) and zero leaked Tokio tasks upon session completion or cancellation.
- [ ] Implement Ground-Truth Real Audio Fixture Verification: stream pre-recorded real speech audio fixture through the engine, asserting assembled output matches ground truth.
- [ ] Verify full pass across `bun run test`, `cd android && ./gradlew test`, `cargo clippy --all-targets -- -D warnings`, and `cargo fmt --check`.
