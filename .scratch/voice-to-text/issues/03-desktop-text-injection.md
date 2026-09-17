# 03: Desktop Text Injection Adapter (Linux & Windows)

**What to build:** A cross-platform clipboard save-paste-restore adapter that receives a transcribed text string and automatically inserts it into whichever text input currently has cursor focus, without breaking existing clipboard contents or corrupting Vietnamese diacritics.

**Blocked by:** 01: Core Dictation Loop Tracer Bullet

**Status:** ready-for-agent

- [ ] Save the user's current clipboard content (text/image) before injection.
- [ ] Load the transcribed UTF-8 text into the system clipboard.
- [ ] Synthesize a native `Ctrl + V` (or `Shift + Insert`) paste event into the currently focused window on Linux (X11 and Wayland) and Windows.
- [ ] Restore the user's original clipboard contents after a brief delay (~100ms).
- [ ] Correctly insert complex Vietnamese accented strings into external text inputs without IME conflicts.
- [ ] Provide `InMemoryRecordingInjector` test double for automated assertion of injected text.
