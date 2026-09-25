# 04: Tauri Integration, Build Configuration & End-to-End Verification

**What to build:** Integrate the built React frontend into `crates/desktop/tauri.conf.json`, updating build commands, dev URLs, and distribution directories; verify frontend build and Rust desktop binary compilation (`cargo check -p voice-to-text-desktop` and `cargo test --workspace`).

**Blocked by:** 02: React Floating Dictation Pill & Retry Toast Component, 03: React Settings & Transcription History Dashboard

**Status:** completed

- [x] Update `crates/desktop/tauri.conf.json` `build` configuration to use Vite frontend commands and output (`beforeDevCommand`, `beforeBuildCommand`, `devUrl`, `frontendDist`).
- [x] Ensure CSP policies in `tauri.conf.json` accommodate Vite React scripts and assets without console errors.
- [x] Run `pnpm build` in `crates/desktop/frontend` and confirm both `index.html` and `indicator.html` bundles exist in `dist/`.
- [x] Run `cargo check -p voice-to-text-desktop` and `cargo test --workspace` ensuring zero errors.
- [x] Verify runtime packaging or dev server functionality.
