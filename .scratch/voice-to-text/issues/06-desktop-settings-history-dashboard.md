# 06: Desktop Settings & Transcription History Dashboard

**What to build:** The main desktop configuration and history window (opened via the system tray), allowing users to manage their Groq API Key with connection testing, customize global shortcuts, review transcription history with audio playback and one-click copy, and trigger immediate audio cache cleanup.

**Blocked by:** 05: Desktop Floating Indicator (Pill) & Retry Toast UI

**Status:** completed

- [x] Window opens on system tray click and hides on close without terminating the daemon.
- [x] Implement masked Groq API Key input field with secure local storage and connection testing badge.
- [x] Display current global hotkey configuration (`Ctrl + Space`) with option to modify.
- [x] Display activation mode selector (Push-to-Talk vs Toggle vs Auto-hybrid).
- [x] Display current audio cache size in MB with a one-click `[Dọn dẹp cache tức thì]` action that wipes cached audio files.
- [x] Render transcription history list displaying timestamp, audio duration, file size, text snippet, audio playback player, and copy button.
- [x] Built with HTML/CSS/JS frontend adapted directly from `prototype/desktop.html` adhering to `minimalist-ui`.

## Comments

### Code Review Findings & Fixes (2026-09-17)
- **P0-1 (IPC Communication)**: Enabled `"withGlobalTauri": true` and configured a strict Content Security Policy (`CSP`) in `tauri.conf.json` so that vanilla JS webviews can invoke Tauri commands securely without extra bundling.
- **P0-2 (Connection Test Field)**: Fixed frontend check in `index.html` to inspect `res.success` (was `res.is_valid`) and `res.message`.
- **P0-3 (File Size Tag)**: Updated `index.html` to compute file size from `item.audio_size_bytes` (`Math.round(bytes / 1024) KB`).
- **P1-1 (Secure Settings Storage)**: Replaced hardcoded `/tmp` paths with `default_settings_path()` pointing to user configuration directory (`~/.config/voice-to-text/settings.json` on Linux/macOS, `%APPDATA%/voice-to-text/settings.json` on Windows) with Unix file permissions set to `0600`.
- **P1-2 & P2-3 (Hotkey Customization & Kbd styling)**: Replaced blocking `prompt()` / `alert()` with an inline hotkey edit form and inline error messaging; formatted key tags into semantic `<kbd>` elements per `minimalist-ui`.
- **P1-3 (Production Backdoor)**: Gated test mock API keys in `crates/core/src/recognizer/groq.rs` under `#[cfg(test)]`.
- **P2-2 (Clean Typography)**: Replaced all unicode `✓` checkmarks across `index.html` and `indicator.html` with clean textual feedback.
- **P2-4 (XSS Prevention)**: Added `escapeHtml` utility and sanitized transcription text and item IDs before injecting into the DOM, attaching copy handlers via closure.
- **P2-5 (Tray History Navigation)**: Added `scroll-to-history` listener in `index.html` to respond to system tray "View History" action.

