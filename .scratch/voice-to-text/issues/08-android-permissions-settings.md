# 08: Android Onboarding Permissions & Mobile Settings

**What to build:** The Android mobile app settings and onboarding interface that guides users through granting Accessibility Service, Overlay (Display over other apps), and Microphone permissions, configuring their Groq API Key, and managing mobile transcription history.

**Blocked by:** 07: Android Floating Dictation Bar & Accessibility Service

**Status:** completed

- [x] Present step-by-step onboarding cards with direct system intent links to grant Accessibility Service, System Alert Window (Overlay), and Record Audio permissions.
- [x] Provide status indicators reflecting the live state of all required permissions.
- [x] Include Groq API Key configuration field with secure storage and connection test.
- [x] Display activation mode preferences (Tap to toggle vs Hold to talk).
- [x] Provide mobile transcription history review and audio cache cleanup button.
- [x] Styled with the warm light editorial theme matching `prototype/mobile.html`.

## Comments

- Implemented Android permissions seam and models in `crates/core/src/android/permissions.rs`:
  - `AndroidPermissionType` (`AccessibilityService`, `Overlay`, `RecordAudio`) with intent actions (`android.settings.ACCESSIBILITY_SETTINGS`, `android.settings.action.MANAGE_OVERLAY_PERMISSION`, `android.settings.APPLICATION_DETAILS_SETTINGS`), descriptions, and manifest permission metadata.
  - `PermissionState` (`Granted`, `Denied`) and `AndroidPermissionsState` aggregator with `all_granted()`, `missing_permissions()`, and state mutation methods.
  - `AndroidPermissionBridge` trait seam and `MockAndroidPermissionBridge` + `AndroidPermissionManager` for hermetic testing.
- Implemented Android mobile settings model and manager in `crates/core/src/android/settings.rs`:
  - `MobileActivationMode` (`AutoHybrid`, `PushToTalk`, `Toggle`) with Vietnamese descriptions matching the prototype.
  - `SttEngineInfo` specification card model (Groq Cloud, whisper-large-v3-turbo, ~240ms latency, 24h audio buffer).
  - `AndroidSettings` and `AndroidSettingsManager` managing API key masking, validation, onboarding completeness checks, and connection test outcomes.
  - Re-exported all new types via `crates/core/src/android/mod.rs` and `crates/core/src/lib.rs`.
- Created frontend mobile components and styles:
  - `PermissionCard.tsx` under `crates/desktop/frontend/src/components/mobile/` supporting live status badge, toggle switch, and system intent action dispatch.
  - `MobileSettingsView.tsx` under `crates/desktop/frontend/src/components/mobile/` supporting onboarding progress overview, permission management, Groq API key configuration with reveal toggle & connection test, activation mode segmented buttons, mobile transcription history list, instant audio cache cleanup (`[Dọn dẹp cache tức thì]`), and STT engine specifications card.
  - Created `crates/desktop/frontend/src/styles/mobile.css` styled with the warm light editorial theme (`#F7F6F3` canvas, `#FFFFFF` surface, off-black `#111111`, muted pastels, clean typography).
  - Updated `types.ts` with mobile DTOs (`AndroidPermissionType`, `AndroidPermissionState`, `AndroidPermissionsState`, `AndroidPermissionInfo`, `AndroidSttEngineInfo`, `AndroidSettingsDto`).
  - Updated `utils/ipc.ts` mock handler with mobile commands (`get_android_permissions`, `open_android_permission_settings`, `get_android_settings`, `save_android_settings`, `purge_android_cache`).
  - Added mobile preview toggle in `Header.tsx` and `DashboardApp.tsx` for easy desktop preview.
- Testing:
  - 7 new Rust unit tests in `crates/core/src/android/permissions.rs` and `crates/core/src/android/settings.rs` (total 73 Rust tests across workspace).
  - 13 new Vitest unit and integration tests in `crates/desktop/frontend/src/__tests__/mobile_settings.test.tsx` (total 54 Vitest tests passing).
  - Clean check with `cargo clippy --all-targets -- -D warnings` (0 warnings), `cargo fmt`, and full suite pass via `bun run test`.
