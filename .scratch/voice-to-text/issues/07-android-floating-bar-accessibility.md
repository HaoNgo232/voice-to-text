# 07: Android Floating Dictation Bar & Accessibility Service

**What to build:** An Android foreground Accessibility Service that monitors soft keyboard visibility (Gboard, Laban Key, SwiftKey) and dynamically displays a sleek floating mic toolbar directly above the keyboard, enabling voice dictation and direct text injection into the focused input field.

**Blocked by:** 02: Zero Re-speaking Resilience & 24h Audio Buffer

**Status:** resolved

- [x] Implement `AccessibilityService` that observes window changes and soft keyboard visibility.
- [x] Render an overlay window (`Floating Dictation Bar`) anchored directly above the keyboard top edge.
- [x] Automatically show the floating bar when any keyboard appears and hide it when the keyboard is dismissed.
- [x] Tapping the microphone button initiates dictation with live waveform and timer.
- [x] On transcription completion, inject text directly into the focused input node via `AccessibilityNodeInfo.performAction(ACTION_SET_TEXT)` or `ACTION_PASTE`.
- [x] On network failure, switch the floating bar to the retry state exposing an immediate `[Thử lại]` action.

## Comments

- Implemented `AndroidAccessibilityInjector` in `crates/core/src/injector/android.rs` conforming to the `TextInjector` core seam with `AccessibilityBridge` abstraction, supporting `SetText`, `Paste`, and `AutoFallback` strategies, handling Vietnamese diacritics natively.
- Implemented `AndroidAccessibilityBarController` in `crates/desktop/src/android_bar.rs` managing keyboard visibility detection (`KeyboardVisibility::Visible` / `Hidden`), overlay dynamic anchoring above the soft keyboard's top edge, and complete 5-state lifecycle (`idle`, `recording`, `transcribing`, `injected`, `retry`).
- Implemented Android frontend component `FloatingDictationBar` in `crates/desktop/frontend/src/components/indicator/FloatingDictationBar.tsx` and accompanying CSS in `indicator.css` styled according to `minimalist-ui` and matching `prototype/mobile.html`.
- Extended test suites:
  - 6 unit tests in `crates/core/src/injector/android.rs`
  - Integration test in `crates/core/tests/text_injection_test.rs`
  - 4 lifecycle and anchoring tests in `crates/desktop/src/android_bar.rs`
  - 5 Vitest component tests in `crates/desktop/frontend/src/__tests__/components.test.tsx`
- All 62 Rust tests and 38 Vitest tests pass cleanly. Clippy passes with zero warnings (`cargo clippy --all-targets -- -D warnings`).
