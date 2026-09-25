# 03: React Settings & Transcription History Dashboard

**What to build:** Build the React component tree for the main window (`index.html`), providing Groq API key configuration with live connectivity testing, inline hotkey recorder with `<kbd>` badges, Activation Mode selector, audio buffer playback for items within the 24-hour Retention Policy, one-click text copying, and cache statistics & manual purge.

**Blocked by:** 01: Vite + React Scaffolding & Multi-Page Window Setup

**Status:** completed

- [x] Implement `DashboardApp` mounting inside `index.html`.
- [x] Connect Tauri IPC invocations: `get_api_key`, `save_api_key`, `test_groq_connection`, `get_hotkey`, `set_hotkey`, `get_activation_mode`, `set_activation_mode`, `get_history`, `play_history_audio`, `clean_cache`, `get_cache_stats`.
- [x] Implement `ApiKeySettingsCard`: masked input, edit mode, live testing indicator (`res.success`, latency, model details).
- [x] Implement `HotkeySettingsCard`: physical `<kbd>` key display, inline hotkey recorder capturing key combinations cleanly.
- [x] Implement `ActivationModeCard`: segmented selector between Push-to-Talk and Toggle.
- [x] Implement `TranscriptionHistorySection`: list of history items, audio player button invoking `play_history_audio`, copy transcript button, timestamp, and duration display.
- [x] Implement Cache Purge button with cache usage stats and instant UI update.
- [x] Listen to `scroll-to-history` Tauri event to auto-focus history list when opened from tray menu.
