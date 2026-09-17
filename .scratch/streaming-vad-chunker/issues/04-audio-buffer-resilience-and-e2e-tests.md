# 04: Multi-Minute Resilience, Chunk Retry & End-to-End Test Suite

Status: ready-for-agent

**What to build:**
Comprehensive end-to-end tests and error recovery mechanisms validating that the dictation system functions reliably across multi-minute and arbitrarily long sessions without memory leaks, chunk drops, or unhandled failures.

**Key Requirements:**
- Simulate extended 2-minute, 5-minute, and 10-minute continuous dictation streams in hermetic test harnesses.
- Test isolated chunk failure: when Chunk $N$ fails, verify that only Chunk $N$ is retried via the Retry Toast or background retry, while Chunks $1 \dots N-1$ and $N+1$ remain intact.
- Verify $O(1)$ memory consumption: confirm that internal buffers do not grow unbounded in memory during long recordings.
- Full workspace test pass across Rust, React Vitest, Android Kotlin tests, clippy, and cargo fmt.

**Blocked by:** 03

- [ ] Implement simulated multi-minute streaming integration test in `crates/core/tests/`.
- [ ] Implement isolated single-chunk retry verification with `FakeSpeechRecognizer`.
- [ ] Verify cancellation mid-flight gracefully halts all active chunk workers without leaks.
- [ ] Run full test suite (`bun run test`, `cd android && ./gradlew test`, `cargo clippy`).
