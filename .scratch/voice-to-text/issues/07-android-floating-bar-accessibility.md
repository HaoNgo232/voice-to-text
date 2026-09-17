# 07: Android Floating Dictation Bar & Accessibility Service

**What to build:** An Android foreground Accessibility Service that monitors soft keyboard visibility (Gboard, Laban Key, SwiftKey) and dynamically displays a sleek floating mic toolbar directly above the keyboard, enabling voice dictation and direct text injection into the focused input field.

**Blocked by:** 02: Zero Re-speaking Resilience & 24h Audio Buffer

**Status:** ready-for-agent

- [ ] Implement `AccessibilityService` that observes window changes and soft keyboard visibility.
- [ ] Render an overlay window (`Floating Dictation Bar`) anchored directly above the keyboard top edge.
- [ ] Automatically show the floating bar when any keyboard appears and hide it when the keyboard is dismissed.
- [ ] Tapping the microphone button initiates dictation with live waveform and timer.
- [ ] On transcription completion, inject text directly into the focused input node via `AccessibilityNodeInfo.performAction(ACTION_SET_TEXT)` or `ACTION_PASTE`.
- [ ] On network failure, switch the floating bar to the retry state exposing an immediate `[Thử lại]` action.
