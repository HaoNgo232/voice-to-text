# 05: Desktop Floating Indicator (Pill) & Retry Toast UI

**What to build:** A minimalist, warm-light floating widget on Desktop that provides visual feedback of dictation states (Listening wave, Transcribing spinner, Success) without stealing keyboard focus, and displays an interactive Retry Toast upon network failure with a one-click "Retry" button that re-submits the saved audio buffer.

**Blocked by:** 04: Desktop System Tray Daemon & Global Hotkey (`Ctrl + Space`)

**Status:** completed

- [x] Render a compact, frameless, transparent floating indicator window anchored near screen edge or cursor.
- [x] Show animated sound wave visualization during active recording.
- [x] Show transcribing progress indicator when processing audio via Groq Cloud.
- [x] Flash a transient success checkmark (~1.5s) upon text injection completion.
- [x] When a network or API error occurs, present the interactive Retry Toast with message confirming audio buffer safety.
- [x] Clicking `[Thử lại (Retry)]` on the Retry Toast invokes `retry_last()` on `DictationEngine` without requiring user to speak again.
- [x] Clicking `[Sao chép log]` copies the failure message or partial text to clipboard.
- [x] Styled strictly with the warm light minimalist aesthetic (`minimalist-ui`).

