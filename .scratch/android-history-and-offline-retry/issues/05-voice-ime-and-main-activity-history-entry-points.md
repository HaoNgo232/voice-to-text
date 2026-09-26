# 05: Voice IME and Main Activity History Entry Points

**What to build:**
Integrate entry points into `HistoryActivity`:
1. On `VoiceInputMethodService`, add a history icon button in the top-right header adjacent to the settings gear. When tapped, dismiss the keyboard (`requestHideSelf(0)`) and launch `HistoryActivity`.
2. On `MainActivity`, add a dedicated "Lịch sử nhận diện giọng nói" management card navigating to `HistoryActivity`.
3. Register `HistoryActivity` in `AndroidManifest.xml`.
4. Run full workspace and Android verification to ensure clean compilation, linting, and tests.

**Blocked by:** 04-history-activity-management-screen

**Status:** ready-for-agent

- [ ] History shortcut button added to `VoiceInputMethodService` top bar.
- [ ] History management card added to `MainActivity`.
- [ ] `HistoryActivity` declared in `AndroidManifest.xml`.
- [ ] `bun run test` (or cargo test) and Android unit tests pass cleanly with 0 warnings.
