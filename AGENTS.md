# Agent Guidelines

Voice-to-text dictation system: Rust workspace (`crates/core` engine + JNI + `crates/desktop` Tauri v2 shell), React 19 / Vite MPA frontend (`crates/desktop/frontend`), and Android Kotlin client (`crates/android/`, ADR-0003 Voice IME).

## Commands

Run from repo root unless noted. Initial setup: `bun install --cwd crates/desktop/frontend`.

| Task | Command |
| :--- | :--- |
| Workspace tests (Rust + Vitest) | `bun run test` |
| Android unit tests | `cd crates/android && ./gradlew test` (Windows: `.\gradlew.bat test`) |
| Dev (Vite HMR + Tauri app) | `bun run dev` |
| Desktop release bundles (`.deb`/`.AppImage`) | `bun run build` |
| Standalone desktop binary | `bun run build:binary` → `./target/release/voice-to-text-desktop` |
| Android dev & install on device | `bun run android:dev` (or `cd crates/android && ./gradlew installDebug`) |
| Android build debug APK | `bun run android:build` (or `cd crates/android && ./gradlew assembleDebug`) |
| Android unit tests | `bun run android:test` (or `cd crates/android && ./gradlew test`) |
| Android inspect live logs | `bun run android:log` |
| Lint (must stay clean, 0 warnings) | `cargo clippy --all-targets -- -D warnings` |
| Format check / apply | `cargo fmt --check` / `cargo fmt` |

Focused verification:

- Single Rust test: `cargo test -p voice-to-text-core <substring>` or `cargo test -p voice-to-text-desktop --test desktop_integration_test`
- Single frontend test: `cd crates/desktop/frontend && bunx vitest run src/__tests__/ipc.test.ts`
- Frontend typecheck + prod build: `cd crates/desktop/frontend && bun run build` (`tsc -b && vite build`)
- Android unit tests: `cd crates/android && ./gradlew test` (Windows: `.\gradlew.bat test`)

## Android Development & Debugging

The Android client lives at `crates/android/` and is implemented as an official Android Voice IME (`InputMethodService`, ADR-0003).

### Prerequisites
- **JDK 21**: Oracle or OpenJDK 21.
- **Android SDK & NDK**: NDK version `29.0.13846066` (or set `ANDROID_NDK_HOME`).
- **Rust Android Targets**:
  ```bash
  rustup target add aarch64-linux-android x86_64-linux-android
  ```

### Cross-platform Rust NDK Build
The Gradle build task `:app:cargoBuild` in `crates/android/app/build.gradle.kts` automatically discovers the Android NDK on Windows, Linux, and macOS, sets up the LLVM toolchains (`CC`, `CXX`, `AR`, `CARGO_TARGET_*_LINKER`), compiles `crates/core` into `libvoice_to_text_core.so`, and places it in `src/main/jniLibs/`.
Running `./gradlew assembleDebug` or `./gradlew installDebug` automatically triggers `cargoBuild`.

### Debugging on a Physical Phone (No Emulator Required)
1. **Enable Developer Options on Phone**:
   - Go to Settings > About Phone > Tap "Build Number" 7 times.
   - Go to Developer Options > Enable "USB Debugging" (or "Wireless Debugging").
2. **Authorize Computer**:
   - Plug phone into PC via USB.
   - Confirm "Always allow from this computer" popup on the phone screen.
   - Verify connection:
     ```bash
     adb devices
     # Output must show: <device_id> device
     ```
3. **Build & Install Directly**:
   ```bash
   cd crates/android
   ./gradlew installDebug       # Linux / macOS
   .\gradlew.bat installDebug   # Windows
   ```
4. **Launch App**:
   ```bash
   adb shell am start -n com.voicetotext.android/.MainActivity
   ```
5. **Inspect Live Logs**:
   ```bash
   adb logcat -s VoiceInputMethodService:D VoiceToTextEngine:D LiveAudioRecorder:D GroqSTT:V VoiceToTextBridge:V
   ```

## Build / launch quirks

- **Tauri config path**: `tauri.conf.json` lives at `crates/desktop/`; the Tauri CLI resolves only when executed from `crates/desktop` (root npm scripts run `cd crates/desktop && ./frontend/node_modules/.bin/tauri ...`). There is no `src-tauri/` directory; keep it this way.
- **Vite delegation**: `beforeDevCommand`/`beforeBuildCommand` in `tauri.conf.json` invoke `bun run dev` / `bun run build` with cwd = `crates/desktop/frontend` (nearest `package.json`).
- **Package manager**: Bun only (`bun.lock`). Avoid creating npm or pnpm lockfiles.
- **Cargo.lock**: Gitignored and untracked.
- **Tauri codegen**: `crates/desktop/gen/schemas/*.json` are auto-generated outputs; regenerate via `bun run build`, avoid manual edits.
- **Formatting**: `cargo fmt --check` passes cleanly at HEAD; always run `cargo fmt` on touched Rust files.
- **Reference mock**: `crates/desktop/ui/` is a legacy HTML mock kept for visual reference; active UI is in `crates/desktop/frontend/`.
- **System paths**: `.cargo/config.toml` configures local search paths for host tools. Do not put hardcoded machine-specific paths for NDK here.

## Testing conventions

- **Hermetic test isolation**: Instantiate `DictationEngine` with an isolated directory via `DictationEngine::with_cache_dir(<tempdir>)` or `create_test_service`. Calling `DictationEngine::new` writes to `std::env::temp_dir()/voice_to_text_buffer` and pollutes the user's real transcription history.
- **Mock audio & STT**: Inject `FakeSpeechRecognizer` and `WavFileAudioSource` / `InMemoryRecordingInjector` (`crates/desktop/src/test_utils.rs`). Keep tests independent of physical microphones, audio devices, and external Groq network calls.
- **Layout**: Unit tests inline with code; integration tests in `crates/core/tests/` and `crates/desktop/tests/desktop_integration_test.rs`. Android unit tests in `crates/android/app/src/test/`.
- **IPC contract tests**: Vitest tests (`frontend/src/__tests__/ipc.test.ts`, `components.test.tsx`, jsdom) verify exact Tauri command names and payload schemas.

## Where things are wired

- `crates/core`:
  - `engine::DictationEngine`: Core dictation loop (capture → buffer → STT → inject).
  - `audio/`: Audio capture pipeline, PCM 16kHz mono, and pure-Rust Ogg Opus audio compression (`opus.rs`).
  - `recognizer/`: Groq Whisper cloud STT (`whisper-large-v3-turbo`) with fail-fast Ogg Opus transport, and `FakeSpeechRecognizer` for tests/offline.
  - `injector/`: Text injection via clipboard paste on desktop (ADR-0002) and accessibility/IME interfaces.
  - `storage/`: Transcription history SQLite/JSON storage and 24h rolling audio buffer.
  - JNI bridge (`jni_bridge.rs`) exporting native C symbols for Android IME bindings.
- `crates/desktop`:
  - `lib.rs`: Daemon entrypoint (engine, system tray, global shortcut, window orchestration).
  - `service.rs`: `DesktopService` managing activation state machine and dictation engine.
  - `activation.rs`: Dual-activation state machine (tap-to-toggle vs hold-to-talk, 350ms threshold).
  - `commands.rs`: Tauri IPC command handlers.
  - `settings.rs`: Persistent configuration at `~/.config/voice-to-text/settings.json` (0600 permissions).
- `crates/android`:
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
- **Domain vocabulary**: Stick to canonical terms from `CONTEXT.md` ("Dictation Session", "Whole-Turn Dictation", "Audio Buffer", "Audio Payload", "Fail-Fast Transport", "Text Injection"). Consult ADRs before altering architectural seams.
- **Pre-commit verification**: Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `bun run test`, and `(cd crates/android && ./gradlew test)`. Use conventional commit prefixes (`feat:`, `fix:`, `docs:`, `refactor:`, `test:`).

## Context pointers

- `Issue tracking`: Local ticket specs at `.scratch/<feature>/issues/<NN>-<slug>.md`. Process: [`docs/agents/issue-tracker.md`](docs/agents/issue-tracker.md).
- `Triage states`: Canonical labels (`needs-triage`, `ready-for-agent`, `ready-for-human`, `wontfix`). Rules: [`docs/agents/triage-labels.md`](docs/agents/triage-labels.md).
- `Domain context`: Ubiquitous language and constraints in `CONTEXT.md`; architectural decisions in `docs/adr/`. Guidelines: [`docs/agents/domain.md`](docs/agents/domain.md).
