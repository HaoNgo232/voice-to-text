# Agent Guidelines

Voice-to-text dictation system: Rust workspace (`crates/core` engine + JNI + `crates/desktop` Tauri v2 shell), React 19 / Vite MPA frontend (`crates/desktop/frontend`), and Android Kotlin client (`android/`, ADR-0003 Voice IME).

## Commands

Run from repo root unless noted. Initial setup: `bun install --cwd crates/desktop/frontend`.

| Task | Command |
| :--- | :--- |
| Workspace tests (Rust + Vitest) | `bun run test` |
| Android unit tests | `cd android && ./gradlew test` |
| Dev (Vite HMR + Tauri app) | `bun run dev` |
| Desktop release bundles (`.deb`/`.AppImage`) | `bun run build` |
| Standalone desktop binary | `bun run build:binary` → `./target/release/voice-to-text-desktop` |
| Lint (must stay clean, 0 warnings) | `cargo clippy --all-targets -- -D warnings` |
| Format check / apply | `cargo fmt --check` / `cargo fmt` |

Focused verification:

- Single Rust test: `cargo test -p voice-to-text-core <substring>` or `cargo test -p voice-to-text-desktop --test desktop_integration_test`
- Single frontend test: `cd crates/desktop/frontend && bunx vitest run src/__tests__/ipc.test.ts`
- Frontend typecheck + prod build: `cd crates/desktop/frontend && bun run build` (`tsc -b && vite build`)
- Android unit tests: `cd android && ./gradlew test`

## Build / launch quirks

- **Tauri config path**: `tauri.conf.json` lives at `crates/desktop/`; the Tauri CLI resolves only when executed from `crates/desktop` (root npm scripts run `cd crates/desktop && ./frontend/node_modules/.bin/tauri ...`). There is no `src-tauri/` directory; keep it this way.
- **Vite delegation**: `beforeDevCommand`/`beforeBuildCommand` in `tauri.conf.json` invoke `bun run dev` / `bun run build` with cwd = `crates/desktop/frontend` (nearest `package.json`).
- **Package manager**: Bun only (`bun.lock`). Avoid creating npm or pnpm lockfiles.
- **Cargo.lock**: Gitignored and untracked.
- **Tauri codegen**: `crates/desktop/gen/schemas/*.json` are auto-generated outputs; regenerate via `bun run build`, avoid manual edits.
- **Formatting**: `cargo fmt --check` passes cleanly at HEAD; always run `cargo fmt` on touched Rust files.
- **Reference mock**: `crates/desktop/ui/` is a legacy HTML mock kept for visual reference; active UI is in `crates/desktop/frontend/`.
- **System paths**: `.cargo/config.toml` configures local search paths (`/home/hao/.local/lib`, `PKG_CONFIG_PATH`).

## Testing conventions

- **Hermetic test isolation**: Instantiate `DictationEngine` with an isolated directory via `DictationEngine::with_cache_dir(<tempdir>)` or `create_test_service`. Calling `DictationEngine::new` writes to `std::env::temp_dir()/voice_to_text_buffer` and pollutes the user's real transcription history.
- **Mock audio & STT**: Inject `FakeSpeechRecognizer` and `WavFileAudioSource` / `InMemoryRecordingInjector` (`crates/desktop/src/test_utils.rs`). Keep tests independent of physical microphones, audio devices, and external Groq network calls.
- **Layout**: Unit tests inline with code; integration tests in `crates/core/tests/` and `crates/desktop/tests/desktop_integration_test.rs`. Android unit tests in `android/app/src/test/`.
- **IPC contract tests**: Vitest tests (`frontend/src/__tests__/ipc.test.ts`, `components.test.tsx`, jsdom) verify exact Tauri command names and payload schemas.

## Where things are wired

- `crates/core`:
  - `engine::DictationEngine`: Core dictation loop (capture → buffer → STT → inject).
  - `audio/`: Audio capture pipeline and WAV serialization (16kHz mono).
  - `recognizer/`: Groq Whisper cloud STT (`whisper-large-v3-turbo`) and `FakeSpeechRecognizer` for tests/offline.
  - `injector/`: Text injection via clipboard paste on desktop (ADR-0002) and accessibility/IME interfaces.
  - `storage/`: Transcription history SQLite/JSON storage and 24h rolling audio buffer.
  - `android/`: JNI bridge (`jni_bridge.rs`), permissions seam, and settings management for Android.
- `crates/desktop`:
  - `lib.rs`: Daemon entrypoint (engine, system tray, global shortcut, window orchestration).
  - `service.rs`: `DesktopService` managing activation state machine and dictation engine.
  - `activation.rs`: Dual-activation state machine (tap-to-toggle vs hold-to-talk, 350ms threshold).
  - `commands.rs`: Tauri IPC command handlers.
  - `settings.rs`: Persistent configuration at `~/.config/voice-to-text/settings.json` (0600 permissions).
- `android/`:
  - `VoiceInputMethodService.kt`: Native Android Voice IME (`InputMethodService`) committing text via `InputConnection` (ADR-0003).
  - `MainActivity.kt`: Onboarding, microphone permissions, and IME enable flow.
  - `VoiceToTextBridge.kt` / `VoiceToTextEngine.kt`: Kotlin JNI wrapper bindings to `crates/core`.
- **Audio buffer retention**: Buffers stored at `std::env::temp_dir()/voice_to_text_buffer` (24h TTL, 6h retention interval).
- **Offline fallback**: Missing API keys fallback silently to `FakeSpeechRecognizer` with canned Vietnamese sample text.

## Change checklist

- **New Tauri command**:
  1. Implement in `crates/desktop/src/commands.rs`.
  2. Register in `invoke_handler` in `crates/desktop/src/lib.rs`.
  3. Add mock handler to `safeInvoke` in `crates/desktop/frontend/src/utils/ipc.ts`.
  4. Mirror TypeScript interface in `crates/desktop/frontend/src/types.ts`.
  5. Add IPC contract assertion in Vitest.
- **Tauri permissions & capabilities**: JS calls to Tauri core/plugin APIs require explicit grants in `crates/desktop/capabilities/default.json`. Rebuild to regenerate `gen/schemas/capabilities.json`.
- **Frontend MPA routes**: Multi-page app entries (`index.html` → dashboard, `indicator.html` → pill overlay) configured in `crates/desktop/frontend/vite.config.ts`.
- **Dictation indicator overlay**: Window is transparent, always-on-top, and non-focusable. Register the global `Escape` cancel hotkey strictly while dictation is active; unregister on session termination.
- **UI styling & localization**:
  - All user-facing copy and error messages are in **Vietnamese**.
  - Styling follows `minimalist-ui`: `#111111` off-black, `#F7F6F3` warm bone surface, muted accents, flat borders, no gradients or heavy drop shadows.
- **Domain vocabulary**: Stick to canonical terms from `CONTEXT.md` ("Dictation Session", "Audio Buffer", "Text Injection"). Consult ADRs before altering architectural seams.
- **Pre-commit verification**: Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `bun run test`, and `(cd android && ./gradlew test)`. Use conventional commit prefixes (`feat:`, `fix:`, `docs:`, `refactor:`, `test:`).

## Context pointers

- `Issue tracking`: Local ticket specs at `.scratch/<feature>/issues/<NN>-<slug>.md`. Process: [`docs/agents/issue-tracker.md`](file:///home/hao/orca/projects/voice-to-text/docs/agents/issue-tracker.md).
- `Triage states`: Canonical labels (`needs-triage`, `ready-for-agent`, `ready-for-human`, `wontfix`). Rules: [`docs/agents/triage-labels.md`](file:///home/hao/orca/projects/voice-to-text/docs/agents/triage-labels.md).
- `Domain context`: Ubiquitous language and constraints in `CONTEXT.md`; architectural decisions in `docs/adr/`. Guidelines: [`docs/agents/domain.md`](file:///home/hao/orca/projects/voice-to-text/docs/agents/domain.md).
