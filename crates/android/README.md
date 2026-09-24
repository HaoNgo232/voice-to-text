# Android Voice IME

Android Voice Input Method Editor (`InputMethodService`) for Vietnamese voice-to-text dictation.

## Architecture

The Android client runs as an official system Voice IME rather than an accessibility or overlay service. This design ensures compatibility with banking and security-restricted apps.

- **Audio Capture & STT**: 16kHz mono PCM capture via `AudioRecord`, fed into the shared Rust `voice-to-text-core` engine compiled via Android NDK. Audio is transcribed using Groq Whisper cloud STT (`whisper-large-v3-turbo`).
- **Text Injection**: Commits UTF-8 text directly into the target application through `InputConnection.commitText(text, 1)` and `requestCursorUpdates()`.
- **Keyboard Handoff**: Registered with `android:imeSubtypeMode="voice"` in `res/xml/method.xml`. When text injection completes, the IME automatically returns focus to the primary keyboard (`KEY_AUTO_SWITCH_BACK`).
- **Window Insets & Edge-to-Edge**: On Android 15 (API 35), the service handles `WindowInsetsCompat.Type.navigationBars()` so the dictation interface stays above the system navigation bar.

## Two-Way Integration with Laban Key & Gboard

Third-party keyboards such as Laban Key query the system for an active voice subtype when their microphone key is pressed.

To route voice input from Laban Key directly into this IME:

1. Open Android Settings > System > Languages & input > On-screen keyboard.
2. Turn off "Google Voice Typing" ("Nhập liệu bằng giọng nói của Google").
3. Ensure "Voice To Text" ("Tiếng Việt (Giọng nói)") is enabled.

With Google Voice Typing disabled, this IME becomes the primary voice subtype provider. Tapping the microphone key in Laban Key switches directly to Voice To Text, and finishing speech automatically switches back to Laban Key.

## Build and Installation

From repo root:

```bash
# Unit tests
bun run android:test

# Build and install to connected phone
bun run android:dev

# Live log inspection
bun run android:log
```
