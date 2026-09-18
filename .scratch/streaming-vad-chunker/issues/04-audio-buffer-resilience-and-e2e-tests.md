# 04: Autonomous Verification Harness, O(1) Memory Bounds & E2E Test Suite

Status: ready-for-agent

**What to build:**
A comprehensive, deterministic, agent-runnable verification harness in `crates/core/tests/` that quantitatively verifies the entire streaming dictation pipeline against acoustic boundary criteria, absence of word duplication, $O(1)$ memory consumption, and ground-truth transcription fidelity.

**Key Requirements:**
- Single Verification Command:
  ```bash
  cargo test -p voice-to-text-core --test streaming_vad_verification_test
  ```
  Runs in under 5 seconds with zero external network calls (hermetic).
- Acoustic Slicing Verification:
  Inspects raw PCM samples at all generated slice points; asserts RMS energy $\le -40\text{dBFS}$ (verifying cuts fall cleanly in silence).
- Stuttering & Duplication Scanner:
  Scans all assembled text outputs with regex `\b(\w{2,})\s+\1\b` and cross-chunk token intersection; asserts 0 duplicated words across boundaries.
- Continuous Stream Memory & Task Leak Test:
  Simulates a 5-minute continuous dictation stream with `InMemoryRecordingInjector`; asserts resident memory growth $\Delta \text{RAM} < 5\text{ MB}$ ($O(1)$ scaling) and confirms 0 leaked Tokio background tasks upon session completion or cancellation.
- Ground Truth Audio Fixture Test:
  Streams pre-recorded real Vietnamese speech (e.g. the 49.2s fixture) through the chunker; asserts that assembled output matches ground truth without missing words or phonetic cuts.
- Quality Gates: Full pass across `bun run test`, `cd android && ./gradlew test`, `cargo clippy --all-targets -- -D warnings`, and `cargo fmt --check`.

**Blocked by:** 03

- [ ] Implement `streaming_vad_verification_test.rs` with acoustic boundary checks and duplication scanner.
- [ ] Implement 5-minute simulated continuous stream memory benchmark test.
- [ ] Implement ground-truth real audio fixture verification.
- [ ] Verify single-chunk isolated retry mechanism without re-speaking or re-transcribing successful chunks.
