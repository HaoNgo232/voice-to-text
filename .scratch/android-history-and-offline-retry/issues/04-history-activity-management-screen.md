# 04: History Activity Management Screen

**What to build:**
Create `HistoryActivity` with `minimalist-ui` styling (#F7F6F3 background, flat borders, warm monochrome surfaces). Implement real-time keyword search, filter chips (All, Failed / Pending Retry, Success), and responsive history cards. Each card displays timestamp, duration, status badge, transcript text or failure cause, audio playback toggle via `AudioPreviewPlayer`, one-tap Retry with inline loading spinner and in-place update, manual Copy to clipboard, system Share sheet trigger, and delete record. Add a "Clear All History" action with confirmation dialog. Ensure edge-to-edge system navigation bar padding under Android 15.

**Blocked by:** 03-audio-buffer-playback-preview

**Status:** ready-for-agent

- [ ] `HistoryActivity` layout and UI components styled per `minimalist-ui`.
- [ ] Real-time search query filtering and status filter chips working smoothly.
- [ ] One-tap Retry dispatches STT via `VoiceToTextEngine` and updates card in-place.
- [ ] Audio playback controls integrated with `AudioPreviewPlayer`.
- [ ] Copy and Share actions function properly with user feedback.
- [ ] Delete single item and Clear All with confirmation dialog.
- [ ] Android 15 edge-to-edge window insets applied.
