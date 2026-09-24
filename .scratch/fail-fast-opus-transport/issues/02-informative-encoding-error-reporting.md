# 02: Informative Encoding Error Reporting on Android IME & Desktop UI

**What to build:**
Surface distinct, actionable error feedback when audio encoding fails so that developers and users immediately understand the failure reason directly on the Android Voice IME and Desktop Floating Pill UI without inspecting device logcat or terminal logs.

**Blocked by:** 01: Fail-Fast Opus Audio Transport & Removal of Silent Fallbacks

**Status:** ready-for-agent

- [ ] Core recognizer and dictation errors clearly distinguish audio encoding failures from network disconnects and API authentication errors.
- [ ] On the Android Voice IME, encoding failures display a clear Vietnamese Toast/Status message (e.g., "Lỗi nén âm thanh: [lý do]") alongside the Retry option.
- [ ] On the Desktop Floating Pill overlay, encoding errors transition the state machine to an explicit error state showing specific failure feedback and retaining the zero-respeaking retry action.
- [ ] Hermetic unit tests verify that the Android bridge and Desktop service faithfully pass through the distinct error messages to UI listeners.
