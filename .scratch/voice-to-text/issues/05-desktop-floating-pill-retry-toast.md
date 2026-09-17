# 05: Desktop Floating Indicator (Pill) & Retry Toast UI

**What to build:** A minimalist, warm-light floating widget on Desktop that provides visual feedback of dictation states (Listening wave, Transcribing spinner, Success) without stealing keyboard focus, and displays an interactive Retry Toast upon network failure with a one-click "Retry" button that re-submits the saved audio buffer.

**Blocked by:** 04: Desktop System Tray Daemon & Global Hotkey (`Ctrl + Space`)

**Status:** ready-for-agent

- [ ] Render a compact, frameless, transparent floating indicator window anchored near screen edge or cursor.
- [ ] Show animated sound wave visualization during active recording.
- [ ] Show transcribing progress indicator when processing audio via Groq Cloud.
- [ ] Flash a transient success checkmark (~1.5s) upon text injection completion.
- [ ] When a network or API error occurs, present the interactive Retry Toast with message confirming audio buffer safety.
- [ ] Clicking `[Thử lại (Retry)]` on the Retry Toast invokes `retry_last()` on `DictationEngine` without requiring user to speak again.
- [ ] Clicking `[Sao chép log]` copies the failure message or partial text to clipboard.
- [ ] Styled strictly with the warm light minimalist aesthetic (`minimalist-ui`).
