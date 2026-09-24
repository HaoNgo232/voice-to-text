# 05: End-to-End Verification Harness, Audio Fixtures & Benchmark

**What to build:**
A deterministic, hermetic verification test suite in the core test directory that validates the entire whole-turn dictation pipeline against real speech audio fixtures, verifying FLAC roundtrip fidelity, guaranteed preservation of trailing speech samples, zero re-speaking resilience, and sub-second execution speed without external network dependencies.

**Blocked by:** 03: Android Voice IME & JNI Bridge Whole-Turn Atomic Commit, 04: Desktop Service Full-Turn Dictation & Hotkey Flow

**Status:** ready-for-human

- [x] A verification suite in the core test harness executes all end-to-end tests hermetically in under 5 seconds with zero external network calls.
- [x] Real speech audio fixtures (e.g. 16kHz mono WAV) stream through the dictation pipeline, asserting that the transcribed text matches ground truth.
- [x] Tests assert that audio samples pushed right before stopping the session are 100% accounted for in the preserved disk audio buffer.
- [x] Tests assert that FLAC compression achieves expected reduction ratios without introducing acoustic distortion or clipping.
- [x] Tests assert that network error simulations correctly retain the disk audio buffer and that invoking retry succeeds with identical audio.
- [x] Full workspace verification passes cleanly across unit tests, Android tests, formatting checks, and linter checks with zero warnings.
