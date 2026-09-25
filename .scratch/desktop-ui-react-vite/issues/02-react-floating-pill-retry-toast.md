# 02: React Floating Dictation Pill & Retry Toast Component

**What to build:** Build the React component tree for the frameless, transparent overlay window (`indicator.html`), handling real-time Tauri event listening (`dictation_event`), animated sound waves, elapsed time counter, transcribing indicator, latency badge, and the interactive Retry Toast for error recovery from the local Audio Buffer.

**Blocked by:** 01: Vite + React Scaffolding & Multi-Page Window Setup

**Status:** completed

- [x] Implement `IndicatorApp` mounting inside `indicator.html`.
- [x] Connect Tauri event listener for `dictation_event` using `@tauri-apps/api/event`.
- [x] Render `DictationPill` with state transitions: `Idle`, `SessionActive` (with animated audio wave bars and `00:00` timer), `Transcribing` (spinner), `Success` (latency badge + auto-hide after 1.5s).
- [x] Render `RetryToast` upon `Error` state: message indicating Audio Buffer preservation, `[Thử lại]` button calling `retry_last_dictation`, and `[Sao chép log]` button copying error/partial transcript to clipboard.
- [x] Implement `hide_indicator_window` invoke call on toast dismissal or auto-hide.
- [x] Match existing typography, borders, and animations in `crates/desktop/ui/indicator.html`.
