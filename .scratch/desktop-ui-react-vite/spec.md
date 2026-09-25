# Specification: Desktop UI Migration to React and Vite

**Status:** completed

## Problem Statement

The current Desktop UI of the Voice-to-Text application relies on monolithic vanilla HTML, CSS, and JavaScript files (`index.html` and `indicator.html`). While lightweight and functional, manipulating raw DOM nodes directly and managing UI states (such as active Dictation Sessions, real-time waveform states, audio playback buffers, inline hotkey configurations, and Transcription History item lists) across thousands of lines of imperative JavaScript increases code maintenance overhead, complicates component reuse, makes automated UI unit testing difficult, and lacks compile-time type safety for Tauri v2 IPC payloads.

## Solution

Migrate the Desktop frontend architecture to a modern React 19 + TypeScript + Vite multi-page application (MPA) housed cleanly within `crates/desktop/frontend`. 

The architecture will generate two static entrypoints:
1. `index.html`: The Desktop Settings & Transcription History Dashboard window.
2. `indicator.html`: The lightweight, transparent, frameless Floating Dictation Pill & Retry Toast overlay window.

The frontend will leverage `@tauri-apps/api` for strict type-safe IPC communication with the Rust `DesktopService` backend, maintain the existing `minimalist-ui` aesthetic (Warm Bone `#F7F6F3`, off-black `#111111`, no heavy gradients/shadows), utilize `lucide-react` for clean SVG iconography, and build into a high-performance production distribution bundle seamlessly integrated into `tauri.conf.json`.

## User Stories

1. As a desktop user, I want the Settings and Transcription History Dashboard to load instantly and run smoothly, so that I can configure my dictation preferences with zero perceptible lag.
2. As a desktop user, I want to see my Groq API Key masked with a toggle to view or edit, so that my credentials remain secure while being easy to update.
3. As a desktop user, I want to click a "Test Connection" button to verify my Groq API key validity in real time with clear visual status feedback, so that I know my STT Provider is reachable before starting a Dictation Session.
4. As a desktop user, I want to configure the global shortcut via an interactive inline `<kbd>` hotkey recorder, so that I can bind my preferred key combination without manual text editing.
5. As a desktop user, I want to choose my preferred Activation Mode (Push-to-Talk or Toggle) via a clean segmented control, so that voice capture fits my typing style.
6. As a desktop user, I want to view my past Transcription History sorted chronologically, so that I can easily reference past dictations.
7. As a desktop user, I want to listen to audio from the Audio Buffer directly inside each history entry if recorded within the 24-hour Retention Policy, so that I can audit what was spoken.
8. As a desktop user, I want to copy the transcribed text of any history item to my clipboard with one click and clear visual confirmation, so that I can paste it into other tools.
9. As a desktop user, I want to view current local cache disk usage in megabytes and trigger "Purge Cache" on demand, so that I can free up disk space whenever needed.
10. As a desktop user, I want the Floating Dictation Pill overlay window to remain completely transparent, frameless, and non-focusable, so that it never steals focus from my active text input during a Dictation Session.
11. As a desktop user, I want the Floating Dictation Pill to display an animated waveform during active speech and an accurate timer counting elapsed seconds, so that I have clear real-time feedback of my voice input.
12. As a desktop user, I want the Floating Dictation Pill to transition to a spinning indicator when audio is being transcribed by the STT Provider, so that I know the cloud recognition process is running.
13. As a desktop user, I want the Floating Dictation Pill to display a success badge showing round-trip latency upon successful Text Injection and automatically hide after 1.5 seconds, so that my screen stays clear.
14. As a desktop user, I want an interactive Retry Toast to appear whenever a network or API failure occurs, clearly stating that my Audio Buffer has been preserved, so that I know I do not need to re-speak.
15. As a desktop user, I want a "Retry" button on the Retry Toast to immediately re-dispatch the exact same Audio Buffer to the STT Provider without speaking again, so that temporary network dropouts are easily resolved.
16. As a desktop user, I want a "Copy Log" button on the Retry Toast to copy error details and any partial transcript to my clipboard, so that I can diagnose issues or recover transcribed words.
17. As a desktop developer, I want all Tauri IPC commands and event payloads to have strict TypeScript interfaces, so that frontend-backend contract mismatches are caught at build time.
18. As a desktop developer, I want the Vite build process to output both `index.html` and `indicator.html` into `frontend/dist`, so that Tauri v2 bundles them into desktop binaries cleanly without manual file copying.

## Implementation Decisions

### 1. Frontend Directory Structure & Multi-Page Vite Setup
The new frontend application will live in `crates/desktop/frontend/`:
- Bundler: Vite with `@vitejs/plugin-react` and TypeScript.
- Multi-page configuration in `vite.config.ts`:
  - `main`: resolves to `crates/desktop/frontend/index.html` (mounts `<Dashboard />`)
  - `indicator`: resolves to `crates/desktop/frontend/indicator.html` (mounts `<Indicator />`)
- Package manager: `pnpm`.
- Production build output: `crates/desktop/frontend/dist/`.

### 2. Tauri v2 Configuration (`tauri.conf.json`) Integration
- `build.frontendDist`: set to `"../frontend/dist"`.
- `build.beforeDevCommand`: `"pnpm --prefix crates/desktop/frontend dev"`.
- `build.beforeBuildCommand`: `"pnpm --prefix crates/desktop/frontend build"`.
- `build.devUrl`: `"http://localhost:5173"`.
- Maintain `withGlobalTauri: false` (or standard `@tauri-apps/api` ESM imports) with strict Content Security Policy allowing script execution only from bundled chunks.

### 3. Component Hierarchy
- **Dashboard App (`index.html`)**:
  - `Header`: System brand title, version, and global status badge.
  - `SettingsSection`:
    - `ApiKeyCard`: Masked input, edit mode toggle, live `test_groq_connection` trigger.
    - `HotkeyCard`: Display `<kbd>` tokens, inline keystroke listener recorder with `set_hotkey`.
    - `ActivationModeCard`: Radio/segmented control between Push-to-Talk and Toggle.
  - `HistorySection`:
    - `HistoryHeader`: Cache disk usage summary and "Purge Cache" confirmation trigger.
    - `HistoryList`: Virtual or mapped list of `HistoryCard` items with audio playback controls (`play_history_audio`), timestamp, duration, audio size, and copy button.
- **Indicator App (`indicator.html`)**:
  - `DictationPill`: Floating container handling states (`Idle`, `SessionActive`, `Transcribing`, `Success`, `Error`). Renders CSS/SVG animated sound wave and elapsed time timer.
  - `RetryToast`: Visible on `Error` state, presenting Audio Buffer retention reassurance, "Retry" button (calling `retry_last_dictation`), "Copy Log" button, and dismiss button.

### 4. Styling & Icons
- Strict adherence to `.agents/skills/minimalist-ui/SKILL.md`: Warm Bone (`#F7F6F3`), off-black (`#111111`), subtle borders (`#EAEAEA`), muted pastels for states (red for error, blue for transcribing, green for success).
- Icons provided by `lucide-react` to eliminate inline SVGs.

## Testing Decisions

- **Single High-Level Seam:** The frontend compilation and type-check build seam (`pnpm build`). A successful build guarantees that:
  - TypeScript types conform to all Tauri command payloads and event schemas.
  - Vite generates both entrypoint bundles (`index.html` and `indicator.html`) with valid asset references in `dist/`.
- **Backend Cargo Verification:** `cargo test --workspace` and `cargo check -p voice-to-text-desktop` must pass without regressions, ensuring `tauri.conf.json` path changes resolve correctly.
- **IPC Contract Mocking:** Standard Vitest component tests can mock `@tauri-apps/api/core` (`invoke`) and `@tauri-apps/api/event` (`listen`) to verify that user actions (Save API key, Record hotkey, Retry last dictation) emit the expected Tauri commands.

## Out of Scope

- Android UI changes (Tickets 07 and 08 remain separate under their respective Kotlin/Android modules).
- Core audio capture or STT engine modifications (the Rust core remains untouched).
- Re-architecting backend SQLite or storage schemas.

## Further Notes

- Existing single-file HTML implementations in `crates/desktop/ui/` can be archived or replaced once the Vite build output is confirmed functional and tested.
