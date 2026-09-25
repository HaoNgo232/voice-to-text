# 07: Android Floating Dictation Bar & Accessibility Service

**What to build:** An Android foreground Accessibility Service that monitors soft keyboard visibility (Gboard, Laban Key, SwiftKey) and dynamically displays a sleek floating mic toolbar directly above the keyboard, enabling voice dictation and direct text injection into the focused input field.

**Blocked by:** 02: Zero Re-speaking Resilience & 24h Audio Buffer

**Status:** completed

- [x] Implement `AccessibilityService` that observes window changes and soft keyboard visibility.
- [x] Render an overlay window (`Floating Dictation Bar`) anchored directly above the keyboard top edge.
- [x] Automatically show the floating bar when any keyboard appears and hide it when the keyboard is dismissed.
- [x] Tapping the microphone button initiates dictation with live waveform and timer.
- [x] On transcription completion, inject text directly into the focused input node via `AccessibilityNodeInfo.performAction(ACTION_SET_TEXT)` or `ACTION_PASTE`.
- [x] On network failure, switch the floating bar to the retry state exposing an immediate `[Thử lại]` action.

## Comments

- Implemented `AndroidAccessibilityInjector` in `crates/core/src/injector/android.rs` conforming to the `TextInjector` core seam with `AccessibilityBridge` abstraction, supporting `SetText` and `Paste` strategies, handling Vietnamese diacritics natively.
- Refactored crate boundaries: Relocated `AndroidAccessibilityBarController` and floating bar models from `crates/desktop` into `crates/core/src/android/bar.rs` (exposed via `crates/core/src/android/mod.rs` and `voice_to_text_core::android::*`), ensuring `crates/desktop` remains strictly a Tauri desktop daemon shell without mobile logic.
- Cleaned up baseline smells:
  - Removed unrequested `AndroidInjectionStrategy::AutoFallback` to strictly adhere to `SetText` and `Paste`.
  - De-duplicated `perform_set_text` and `perform_paste` implementations in `MockAccessibilityBridge` through a unified `record_action` helper.
- Frontend component and UI enhancements:
  - Fixed full-bar click issue: Restricted recording triggers strictly to the microphone icon button (`.f-bar-mic`) rather than full toolbar clicks.
  - Implemented press-and-hold (Push-to-Talk) support alongside tap-to-toggle with a 350ms duration threshold via pointer events.
  - Enabled microphone button click in `retry` state to trigger immediate new dictation sessions.
  - Replaced `--pastel-yellow-*` colors on retry mic and `.btn-bar-pill.warning` with Pale Red (`#FDEBEC` / `--pastel-red-*`) conforming to Spec §7 and `minimalist-ui`.
- Extended test suites:
  - 6 unit tests in `crates/core/src/injector/android.rs`
  - Integration test in `crates/core/tests/text_injection_test.rs`
  - 5 lifecycle, anchoring, and retry tests in `crates/core/src/android/bar.rs`
  - 8 Vitest component tests in `crates/desktop/frontend/src/__tests__/components.test.tsx`
- All 66 Rust tests and 41 Vitest tests pass cleanly. Clippy passes with zero warnings (`cargo clippy --all-targets -- -D warnings`).
