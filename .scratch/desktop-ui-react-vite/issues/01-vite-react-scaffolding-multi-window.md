# 01: Vite + React Scaffolding & Multi-Page Window Setup

**What to build:** Scaffold a Vite + React + TypeScript application inside `crates/desktop/frontend` configured for multi-page builds (`index.html` for Main Dashboard and `indicator.html` for Floating Dictation Pill), with `lucide-react`, Tailwind/CSS variables matching `minimalist-ui`, and TypeScript type definitions for all Tauri v2 IPC commands and events.

**Blocked by:** None

**Status:** completed

- [x] Initialize `crates/desktop/frontend` with Vite, React 19, TypeScript, and `lucide-react`.
- [x] Configure `vite.config.ts` with `rollupOptions.input` pointing to `index.html` and `indicator.html`.
- [x] Set up global styling with `minimalist-ui` color variables (Warm Bone `#F7F6F3`, off-black `#111111`, muted pastels).
- [x] Create TypeScript types for all Tauri IPC payloads: `ConnectionTestResult`, `HistoryItemDto`, `CacheStatsDto`, `PurgeStatsDto`, `DictationEventPayload`.
- [x] Verify `pnpm build` produces both `dist/index.html` and `dist/indicator.html`.
