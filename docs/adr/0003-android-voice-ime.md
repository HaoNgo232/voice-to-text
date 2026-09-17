# 0003: Android Voice IME (InputMethodService) Text Injection Architecture

## Context
The previous exploration proposed an Android Accessibility Service coupled with a `SYSTEM_ALERT_WINDOW` floating overlay bar to detect soft keyboard presentation and inject text across applications.

However, modern Android security standards and high-security mobile applications (specifically banking, financial services, and identity apps) strictly inspect system accessibility states and overlay windows. When active, these apps immediately terminate or demand disabling `AccessibilityService` and `SYSTEM_ALERT_WINDOW` permissions to mitigate screen-overlay and key-injection vulnerabilities. Furthermore, major third-party keyboards (Gboard, Laban Key) are closed ecosystems without third-party plugin extension APIs.

## Decision
We supersede the accessibility overlay approach with an official **Android Voice Input Method Editor (`InputMethodService`)** architecture.

1. **System Registration:**
   The Android application registers as an official Voice IME in `AndroidManifest.xml` with `BIND_INPUT_METHOD` permission and the `android.view.InputMethod` action.
2. **Minimal Permissions:**
   Requires only `RECORD_AUDIO` (Microphone). Does not require `AccessibilityService` or `SYSTEM_ALERT_WINDOW` (Overlay). Banking applications run unimpeded.
3. **Direct Text Injection:**
   Voice transcription commits text directly into any active input field using standard Android `InputConnection.commitText(text, 1)` and `requestCursorUpdates()`.
4. **Fast Keyboard Switching:**
   Provides an immediate one-tap return to the user's primary soft keyboard (Gboard, Laban Key) via `switchInputMethod()` / `shouldOfferSwitchingToNextInputMethod()`.
5. **Core Dictation Engine Reuse:**
   Reuses the shared Rust `DictationEngine` via JNI/NDK bindings (`crates/core`), preserving the 16kHz audio capture pipeline, Groq Whisper cloud STT, 24h Audio Buffer resilience, and one-tap retry mechanism.

## Consequences
- Full compatibility with banking and security-restricted Android applications.
- Zero accessibility node traversal latency or focus-loss injection failures.
- Eliminates fragile keyboard window boundary calculations and orientation clipping bugs.
- Requires user to enable Voice IME in Android Language & Input settings during initial onboarding.
