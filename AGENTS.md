# Agent Guidelines

Dictation daemon: Rust workspace (`crates/core` lib + `crates/desktop` Tauri v2 shell) with a React 19 / Vite MPA frontend in `crates/desktop/frontend`. Android (ADR-0003, `.scratch/voice-to-text/issues/07-08`) is **specified but not implemented** — there is no Android crate.

## Commands

Run from repo root unless noted. Install is required first: `bun install --cwd crates/desktop/frontend`.

| Task | Command |
| :--- | :--- |
| Everything (54 Rust + 33 Vitest) | `bun run test` |
| Dev (Vite HMR + Tauri app) | `bun run dev` |
| Release bundles `.deb`/`.AppImage` | `bun run build` |
| Standalone binary | `bun run build:binary` → `./target/release/voice-to-text-desktop` |
| Lint (passes at HEAD, must stay clean) | `cargo clippy --all-targets -- -D warnings` |
| Format | `cargo fmt` |

Focused verification:

- One Rust test by name: `cargo test -p voice-to-text-core <substring>`, or whole file: `cargo test -p voice-to-text-desktop --test desktop_integration_test`
- One frontend file: `cd crates/desktop/frontend && ./node_modules/.bin/vitest run src/__tests__/ipc.test.ts`
- Frontend typecheck + prod build: `cd crates/desktop/frontend && bun run build` (`tsc -b && vite build`)

## Build / launch quirks

- **There is no `src-tauri/`.** `tauri.conf.json` lives at `crates/desktop/`; the Tauri CLI resolves the app only when run from `crates/desktop` (root scripts do `cd crates/desktop && ./frontend/node_modules/.bin/tauri ...`). Running the `tauri` script inside `frontend/` finds no config (empty App in `tauri info`). A `frontend/src-tauri` symlink was deliberately removed in `6ec3684` — don't re-add one.
- `beforeDevCommand`/`beforeBuildCommand` are `bun run dev` / `bun run build`, executed by Tauri with cwd = `crates/desktop/frontend` (nearest `package.json` at/below the Tauri dir), so they run Vite, not the root scripts.
- Package manager is **bun** (`bun.lock`; migrated from pnpm). Don't add npm/pnpm lockfiles.
- `.cargo/config.toml` hardcodes absolute paths (`/home/hao/.local/lib`, `PKG_CONFIG_PATH=/home/hao/.local/lib/pkgconfig`) and is committed; builds on another machine/user need it adjusted. `prototype/capture_screenshots.py` has the same hardcoded-path problem.
- `Cargo.lock` is gitignored and untracked — `git add Cargo.lock` silently does nothing.
- `crates/desktop/gen/schemas/*.json` are tracked Tauri codegen output; regenerate via a build, never hand-edit.
- `cargo fmt --check` **fails at HEAD** on pre-existing reflow diffs (`activation.rs`, `commands.rs`, `lib.rs`, `service.rs`, `tray.rs`). Format the files you touch; don't report those diffs as a regression.
- `crates/desktop/ui/` is the legacy single-file HTML mock kept as design reference — not built, not served. The live UI is `frontend/`.

## Testing conventions

- Tests are hermetic: they inject `FakeSpeechRecognizer` + `WavFileAudioSource` / `InMemoryRecordingInjector` (`crates/desktop/src/test_utils.rs`). Never add tests needing a microphone, real audio device, or the Groq API.
- **Never call `DictationEngine::new` (or `DictationEngine::new_with_injector`) from a test.** Its default cache dir is `std::env::temp_dir()/voice_to_text_buffer` — the same Transcription History the real daemon reads — so test transcripts show up in the shipped app as rows the user cannot get rid of. Use `DictationEngine::with_cache_dir(<tempdir>)` or `crate::test_utils::create_test_service`. Deviation here is invisible to `cargo test` and only shows up in the app.
- Layout: unit tests inline next to code; integration tests in `crates/core/tests/*.rs` (fixtures in `tests/fixtures/`) and `crates/desktop/tests/desktop_integration_test.rs`.
- Vitest tests are IPC contract tests (`src/__tests__/ipc.test.ts`, `components.test.tsx`, jsdom). They assert exact command names and argument shapes.
- `crates/core/examples/record_and_transcribe.rs` is a manual tracer bullet (real mic + `GROQ_API_KEY`); it is not part of `cargo test`.

## Where things are wired

- `crates/core`: `engine::DictationEngine` (capture → buffer → STT → inject), `audio/`, `recognizer/` (Groq `whisper-large-v3-turbo`; `fake.rs` for tests), `injector/` (clipboard save → `Ctrl+V` → restore, ADR-0002), `storage/` (history + audio buffer).
- `crates/desktop`: `lib.rs::run()` is the real entrypoint (engine + tray + global shortcut + window wiring); `service.rs::DesktopService` owns activation + engine + state listeners; `activation.rs` is the tap/hold state machine (350 ms threshold); `commands.rs` holds IPC commands; `settings.rs` reads/writes `~/.config/voice-to-text/settings.json` (0600).
- Audio buffers live in `std::env::temp_dir()/voice_to_text_buffer`; retention constants are 24 h max age / 6 h interval.
- With no API key (settings or `GROQ_API_KEY`), the daemon silently falls back to `FakeSpeechRecognizer` with canned Vietnamese text — handy for manual UI checks, confusing if you expect real transcription.
- Known gaps: `spawn_retention_worker` is called only from tests, so the 24 h auto-purge never runs in the daemon (only manual `purge_cache`); `tauri-plugin-autostart` is registered but not exposed through IPC/UI; a second daemon instance panics during setup with `HotKey already registered` instead of degrading, so kill the running instance before launching another.

## Change checklist

- New Tauri command: implement in `commands.rs`, register in `invoke_handler` (`lib.rs`), add to the `safeInvoke` mock switch in `frontend/src/utils/ipc.ts` (browser dev preview), mirror the DTO in `frontend/src/types.ts`, and extend the Vitest contract tests.
- Any **core/plugin API called from JS** (`event.listen`, `window.startDragging`, …) needs an explicit grant in `crates/desktop/capabilities/default.json`, otherwise Tauri v2 denies it at runtime and the webview silently stops reacting. Rebuild to regenerate the tracked `gen/schemas/capabilities.json`.
- Frontend is a Vite MPA: `index.html` → `src/main.tsx` (dashboard), `indicator.html` → `src/indicator.tsx` (overlay). New pages must be added to `rollupOptions.input` in `vite.config.ts`. `withGlobalTauri` is `false` — import from `@tauri-apps/api`.
- The indicator window is transparent, always-on-top, `focusable: false`; the global `Escape` shortcut is registered only while a dictation session is active (`lib.rs`). Don't register it unconditionally.
- UI copy and test fixtures are in **Vietnamese** — keep new strings Vietnamese. Styling must follow the vendored `minimalist-ui` skill (`.agents/skills/minimalist-ui`, symlinked into `.claude/` and `.hermes/`): off-black `#111111`, warm bone `#F7F6F3`, muted pastels, no gradients/heavy shadows, no generic icon libraries. `prototype/*.html` + `prototype/screenshots/` are the visual references.
- Product vocabulary is fixed by `CONTEXT.md` (use "Dictation Session", "Audio Buffer", "Text Injection", …) and decisions live in `docs/adr/`. Surface ADR conflicts instead of silently overriding.
- No CI, no pre-commit hooks, no task runner: nothing enforces fmt/clippy/tests, so run `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, and `bun run test` yourself. Commits use conventional prefixes (`feat:`, `fix:`, `docs:`, `build:`, `style:`, `refactor:`); PRs target `master`. Linux system deps and toolchains (Rust 1.75+, bun 1.1+) are listed in `README.md`.

## Agent skills

### Issue tracker

Issues are tracked as local markdown files under `.scratch/`. See `docs/agents/issue-tracker.md`.

### Triage labels

Using canonical triage labels (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`). See `docs/agents/triage-labels.md`.

### Domain docs

Single-context layout (`CONTEXT.md` + `docs/adr/` at repo root). See `docs/agents/domain.md`.
