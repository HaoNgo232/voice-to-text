# 0003: Android Voice IME (InputMethodService) Text Injection Architecture

## Context
The previous exploration proposed an Android Accessibility Service coupled with a `SYSTEM_ALERT_WINDOW` floating overlay bar to detect soft keyboard presentation and inject text across applications.

However, modern Android security standards and high-security mobile applications (specifically banking, financial services, and identity apps) strictly inspect system accessibility states and overlay windows. When active, these apps immediately terminate or demand disabling `AccessibilityService` and `SYSTEM_ALERT_WINDOW` permissions to mitigate screen-overlay and key-injection vulnerabilities. Furthermore, major third-party keyboards (Gboard, Laban Key) are closed ecosystems without third-party plugin extension APIs.

## Decision
We supersede the accessibility overlay approach with an official **Android Voice Input Method Editor (`InputMethodService`)** architecture.

1. **System Registration:**
   The Android application registers as an official Voice IME in `AndroidManifest.xml` with `BIND_INPUT_METHOD` permission and the `android.view.InputMethod` action, declaring a voice subtype (`android:imeSubtypeMode="voice"`) in `method.xml`.
2. **Minimal Permissions:**
   Requires only `RECORD_AUDIO` (Microphone). Does not require `AccessibilityService` or `SYSTEM_ALERT_WINDOW` (Overlay). Banking applications run unimpeded.
3. **Direct Text Injection:**
   Voice transcription commits text directly into any active input field using standard Android `InputConnection.commitText(text, 1)` and `requestCursorUpdates()`.
4. **Fast Keyboard Switching & Subtype Hand-off:**
   Provides a two-way dictation flow with primary soft keyboards (Laban Key, Gboard):
   - When Google Voice Typing is disabled in system settings, primary keyboards query the system for the active voice subtype and hand off directly to this IME when the user taps their native mic button.
   - On text commit, `switchToPreviousKeyboard()` automatically returns focus to the primary keyboard (`KEY_AUTO_SWITCH_BACK`).
5. **Edge-to-Edge Navigation Bar Insets:**
   Under Android 15 (API 35+), `InputMethodService` applies `WindowInsetsCompat.Type.navigationBars()` to prevent system navigation bars from overlapping interactive elements, and aligns window navigation bar colors with the minimalist palette.
6. **Core Dictation Engine Reuse:**
   Reuses the shared Rust `DictationEngine` via JNI/NDK bindings (`crates/core`), preserving the 16kHz audio capture pipeline, Groq Whisper cloud STT, 24h Audio Buffer resilience, and one-tap retry mechanism.

## Consequences
- Full compatibility with banking and security-restricted Android applications.
- Seamless two-way integration with Laban Key and other primary keyboards without proprietary plugins.
- Zero accessibility node traversal latency or focus-loss injection failures.
- Robust UI alignment across 3-button and gesture navigation on Android 15.
- Requires user to enable Voice IME in Android Language & Input settings during initial onboarding.
