# 10: Android Voice IME (InputMethodService) & Quick Switcher

**What to build:** An official Android Voice Input Method (`InputMethodService`) that presents a clean voice dictation keyboard interface, enables one-tap switching between Gboard/Laban Key and the Voice IME, and requires zero accessibility or overlay permissions so banking apps run unimpeded.

**Blocked by:** 09: Android Project Scaffold & Rust Core JNI Bindings

**Status:** ready-for-human

- [x] Register `InputMethodService` in `AndroidManifest.xml` with `BIND_INPUT_METHOD` permission and standard input method configuration XML.
- [x] Build minimalist voice dictation keyboard view with large central microphone button, live waveform animation, and session timer.
- [x] Implement quick-switch button (globe/keyboard icon 🌐) returning the user back to their previous soft keyboard via `switchInputMethod()`.
- [x] Support tap-to-toggle and press-and-hold (Push-to-Talk) activation modes within the Voice IME view.
- [x] Guide user to enable Voice IME in Android system settings during initial setup if not active.
- [x] Adhere to `minimalist-ui` warm monochrome aesthetic with clean Vietnamese typography.
