# 05: Desktop Configuration Schema Parity & Forward Compatibility

**What to build:**
Ensure the desktop daemon and configuration schema in `crates/desktop` support multi-provider STT without regressions. When Desktop settings are loaded or saved, optional fields for `stt_provider`, `gemini_api_key`, and `gemini_model` are preserved. The desktop engine builder respects the configured provider, and the entire workspace builds and tests cleanly.

**Blocked by:** 01: Core Gemini Speech Recognition Engine & Connection Test

**Status:** ready-for-agent

- [ ] `DesktopSettings` in `crates/desktop/src/settings.rs` updated with optional `gemini_api_key`, `stt_provider`, and `gemini_model`
- [ ] Serialization and deserialization maintain backwards compatibility with existing `settings.json` files
- [ ] `build_production_engine` in `crates/desktop/src/lib.rs` constructs `GeminiFlashAdapter` if `stt_provider == "gemini"` and API key is present
- [ ] Existing desktop unit tests, IPC tests, and integration tests pass cleanly (`cargo test -p voice-to-text-desktop`)
- [ ] Whole workspace lint and formatting checks pass with 0 warnings (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`)
