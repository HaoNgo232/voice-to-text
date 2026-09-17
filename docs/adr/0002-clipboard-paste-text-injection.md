# Clipboard Paste Text Injection

To reliably insert Vietnamese text with diacritics into focused inputs across Linux (X11 & Wayland) and Windows without interference from OS-level IME key hooks, the application uses clipboard save-paste-restore rather than simulating individual key events. The target application receives an immediate native paste event (`Ctrl+V`), and the user's prior clipboard content is preserved.
