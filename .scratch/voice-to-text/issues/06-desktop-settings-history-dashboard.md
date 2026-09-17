# 06: Desktop Settings & Transcription History Dashboard

**What to build:** The main desktop configuration and history window (opened via the system tray), allowing users to manage their Groq API Key with connection testing, customize global shortcuts, review transcription history with audio playback and one-click copy, and trigger immediate audio cache cleanup.

**Blocked by:** 05: Desktop Floating Indicator (Pill) & Retry Toast UI

**Status:** ready-for-agent

- [ ] Window opens on system tray click and hides on close without terminating the daemon.
- [ ] Implement masked Groq API Key input field with secure local storage and connection testing badge.
- [ ] Display current global hotkey configuration (`Ctrl + Space`) with option to modify.
- [ ] Display activation mode selector (Push-to-Talk vs Toggle vs Auto-hybrid).
- [ ] Display current audio cache size in MB with a one-click `[Dọn dẹp cache tức thì]` action that wipes cached audio files.
- [ ] Render transcription history list displaying timestamp, audio duration, file size, text snippet, audio playback player, and copy button.
- [ ] Built with HTML/CSS/JS frontend adapted directly from `prototype/desktop.html` adhering to `minimalist-ui`.
