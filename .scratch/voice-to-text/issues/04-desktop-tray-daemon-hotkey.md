# 04: Desktop System Tray Daemon & Global Hotkey (`Ctrl + Space`)

**What to build:** A desktop background daemon that lives in the system tray with auto-start on boot capability, listening for the global hotkey `Ctrl + Space` across the entire operating system to start/stop dictation and inject text into the active cursor without popping open any window.

**Blocked by:** 02: Zero Re-speaking Resilience & 24h Audio Buffer, 03: Desktop Text Injection Adapter (Linux & Windows)

**Status:** ready-for-agent

- [ ] Initialize desktop app in headless/tray mode on launch without displaying the main window.
- [ ] Implement system tray icon with context menu (Open Settings, View History, Quit).
- [ ] Support auto-start on system boot via `tauri-plugin-autostart`.
- [ ] Register global shortcut `Ctrl + Space` using `tauri-plugin-global-shortcut`.
- [ ] Support dual activation mode: tap `Ctrl + Space` quickly to toggle listening; hold down `Ctrl + Space` to Push-to-Talk (auto-submits on key release).
- [ ] Automatically inject transcribed text into the active input field upon dictation completion.
