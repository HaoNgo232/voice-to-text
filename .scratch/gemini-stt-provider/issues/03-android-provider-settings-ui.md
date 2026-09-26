# 03: Android Provider Settings & Model Selection UI

**What to build:**
Provide a clean settings interface in the Android client (`MainActivity` and `ImeUiHelper`) allowing users to choose their active STT Provider (Groq vs Google Gemini), configure credentials, select Gemini models (`gemini-3.8-flash` vs `gemini-3.5-flash-lite`), and verify connectivity with immediate visual feedback.

**Blocked by:** 02: Multi-Provider JNI Bridge & Native Connection Verification

**Status:** ready-for-agent

- [ ] `ImeUiHelper` constants and helpers added for `stt_provider`, `gemini_api_key`, and `gemini_model` backed by `SharedPreferences`
- [ ] Default values set to provider `"groq"` and Gemini model `"gemini-3.8-flash"`
- [ ] `MainActivity` layout upgraded to feature dedicated configuration cards/tabs for Groq and Google Gemini following `minimalist-ui`
- [ ] Groq card includes Groq API Key input field, Save button, and "Kiểm tra kết nối Groq" button
- [ ] Gemini card includes Gemini API Key input field, Model selector dropdown (`gemini-3.8-flash` / `gemini-3.5-flash-lite`), Save button, and "Kiểm tra kết nối Gemini" button
- [ ] Connection test triggers background verification via `VoiceToTextEngine` and displays inline Toast/status message (Success or error diagnostic)
- [ ] UI styling strictly adheres to `minimalist-ui`: warm bone surfaces (`#F7F6F3`), off-black text (`#111111`), 1px flat borders, 12dp corner radius, zero gradients
- [ ] Unit tests in `crates/android/app/src/test/` verify preferences read/write and default behavior
