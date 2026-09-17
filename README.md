# Voice-to-Text

> High-speed, low-latency cross-platform voice dictation system that automatically injects transcribed speech directly into focused input fields without stealing window focus.

[![Rust Tests](https://img.shields.io/badge/Rust%20Tests-54%2F54%20passed-brightgreen.svg)](#development--testing)
[![Frontend Tests](https://img.shields.io/badge/Vitest-33%2F33%20passed-brightgreen.svg)](#development--testing)
[![Tauri v2](https://img.shields.io/badge/Desktop-Tauri%20v2-blue.svg)](https://v2.tauri.app/)
[![React 19](https://img.shields.io/badge/Frontend-React%2019%20%2B%20Vite%20MPA-61dafb.svg)](https://react.dev/)
[![STT Provider](https://img.shields.io/badge/STT%20Provider-Groq%20Cloud%20Whisper-orange.svg)](https://groq.com/)
[![License](https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-lightgrey.svg)](#license)

---

## Overview

**Voice-to-Text** operates invisibly in the background as a lightweight system tray daemon. With a single global shortcut (`Ctrl + Space`), you can dictate speech from within any active window—browsers, code editors, terminal emulators, or office suites. The application records audio, streams it to Groq Whisper Cloud (`whisper-large-v3-turbo`) for sub-300ms speech recognition, and immediately injects formatted text into the active cursor position via native clipboard paste simulation.

Unlike conventional voice-to-text tools, **Voice-to-Text** is engineered with **Zero Re-speaking Resilience**: your audio is automatically preserved in a local **Audio Buffer** before network dispatch. If internet connectivity drops or an API error occurs, an interactive **Retry Toast** allows you to retry transcription with one click without repeating a single word.

---

## Key Features

- **Sub-300ms Low Latency:** Powered by Groq Cloud Whisper STT (`whisper-large-v3-turbo`) with native 16kHz mono audio resampling.
- **Zero Re-speaking Resilience:** Spoken audio is buffered locally before transmission. On failure, the **Retry Toast** enables immediate one-click re-submission from the cached **Audio Buffer**.
- **Non-Intrusive Floating Dictation Pill:** Frameless, transparent, focusless desktop overlay (`focusable: false`) displaying real-time audio waveform animations, elapsed time, processing spinners, and latency badges.
- **Dual Activation Modes:**
  - **Push-to-Talk:** Hold the hotkey while speaking; release to finish and inject text.
  - **Toggle Mode:** Tap the hotkey once to start listening; tap again (or silence) to transcribe.
- **Non-Destructive Text Injection:** Pastes transcribed text into the active field while preserving and restoring preexisting clipboard contents (both text and images).
- **Automated Retention Policy:** Audio recordings are automatically purged from disk after 24 hours to conserve space, while lightweight text transcripts are retained indefinitely in **Transcription History**.
- **Modern Desktop UI:** Built with React 19, TypeScript, and Vite Multi-Page Application (MPA) inside Tauri v2, styled using the warm minimalist aesthetic (`minimalist-ui`).

---

## Architecture

```
voice-to-text/
├── crates/
│   ├── core/                  # Core Rust business logic
│   │   ├── src/audio/         # Audio capture (CPAL), 16kHz resampling, WAV encoder
│   │   ├── src/recognizer/    # Groq Whisper Cloud STT client adapter
│   │   ├── src/storage/       # SQLite history store & 24h Audio Buffer manager
│   │   ├── src/injector/      # Native clipboard paste & keyboard simulation
│   │   └── src/engine/        # Central DictationEngine state machine
│   │
│   └── desktop/               # Desktop application daemon (Tauri v2)
│       ├── src/               # System tray, global hotkey listener, Tauri IPC commands
│       ├── tauri.conf.json    # Multi-window configuration (main + indicator)
│       └── frontend/          # React 19 + TypeScript + Vite MPA
│           ├── index.html     # Settings & Transcription History Dashboard
│           ├── indicator.html # Floating Dictation Pill & Retry Toast overlay
│           └── src/           # UI components, Vitest contract tests, styles
```

---

## Prerequisites

### 1. Toolchains
- **Rust:** 1.75+ (install via [rustup](https://rustup.rs/))
- **Bun:** v1.1+ (install via `curl -fsSL https://bun.sh/install | bash`)

### 2. Linux System Dependencies
On Debian/Ubuntu-based distributions:
```bash
sudo apt-get update
sudo apt-get install -y \
  libasound2-dev \
  libgtk-3-dev \
  libwebkit2gtk-4.1-dev \
  libayatana-appindicator3-dev \
  librsvg2-dev \
  libxdo-dev \
  build-essential \
  curl \
  wget
```

---

## 🚀 One-Click Commands (Copy & Paste Chạy Luôn)

Dành cho người dùng mới từ máy trắng: chỉ cần copy **toàn bộ một khối lệnh** bên dưới, paste vào terminal và nhấn Enter — mỗi khối tự động clone repo, cài dependencies và chạy từ A đến Z.

Mỗi khối là các lệnh nối tiếp nhau, viết mỗi lệnh trên một dòng để dễ đọc và dễ copy-paste.

### 📦 Clone và Đóng Gói Bộ Cài Đặt Phát Hành Ngay (.deb & .AppImage)

```bash
# 1. Clone repository
git clone https://github.com/HaoNgo232/voice-to-text.git
cd voice-to-text

# 2. Cài dependencies frontend (Bun)
bun install --cwd crates/desktop/frontend

# 3. Build release bundles (.deb + .AppImage)
bun run build
```

> **File thành phẩm sau khi chạy xong:**
> - `target/release/bundle/deb/VoiceToText_0.1.0_amd64.deb`
> - `target/release/bundle/appimage/VoiceToText_0.1.0_amd64.AppImage`

---

### 💻 Clone và Chạy Ngay Ở Chế Độ Dev (Hot Reload + Rust App)

```bash
# 1. Clone repository
git clone https://github.com/HaoNgo232/voice-to-text.git
cd voice-to-text

# 2. Cài dependencies frontend (Bun)
bun install --cwd crates/desktop/frontend

# 3. Chạy app ở chế độ dev (Vite hot reload + Tauri desktop)
bun run dev
```

---

### ⚡ Nếu máy mới tinh chưa cài thư viện Linux (Ubuntu / Debian / Mint)

Cài toàn bộ thư viện GTK, WebKit, ALSA cần thiết, sau đó clone và build release:

```bash
# 1. Cài system dependencies
sudo apt-get update
sudo apt-get install -y \
  libasound2-dev \
  libgtk-3-dev \
  libwebkit2gtk-4.1-dev \
  libayatana-appindicator3-dev \
  librsvg2-dev \
  libxdo-dev \
  build-essential \
  curl \
  wget

# 2. Clone repository
git clone https://github.com/HaoNgo232/voice-to-text.git
cd voice-to-text

# 3. Cài dependencies frontend (Bun)
bun install --cwd crates/desktop/frontend

# 4. Build release bundles
bun run build
```

> **Lưu ý:** khối trên giả định máy bạn đã có **Rust (rustup)** và **Bun** — xem mục [Prerequisites](#prerequisites) để cài trước.

---

## 📋 Khi Đã Ở Trong Thư Mục Project (`voice-to-text/`)

Mọi lệnh bên dưới chạy từ **thư mục gốc repo** (nơi có `package.json`).

| Mục đích | Lệnh |
| :--- | :--- |
| **Chạy DEV (Hot Reload)** | `bun run dev` |
| **Đóng gói phát hành (.deb, .AppImage)** | `bun run build` |
| **Build file nhị phân độc lập** | `bun run build:binary` |
| **Chạy toàn bộ 87 bài test (54 Rust + 33 Frontend)** | `bun run test` |

Các quy trình nhiều bước được viết thành khối `bash` nhiều dòng thay vì nối bằng `&&`, để copy-paste và đọc đều rõ ràng:

**Build file nhị phân rồi chạy ngay:**
```bash
bun run build:binary
./target/release/voice-to-text-desktop
```

**Format & Lint kiểm tra code:**
```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

**Dọn dẹp sạch sẽ build cache:**
```bash
cargo clean
rm -rf crates/desktop/frontend/dist target/release/bundle
```

---

## Quickstart Guide

1. Chạy ứng dụng bằng `bun run dev` (hoặc mở file binary `./target/release/voice-to-text-desktop`).
2. Biểu tượng micro sẽ xuất hiện trên khay hệ thống (System Tray).
3. Nhấp chuột trái vào khay hệ thống để mở **Cài đặt & Lịch sử** (Settings & History).
4. Nhập **Groq Cloud API Key** của bạn và bấm **Kiểm tra kết nối** (Test Connection).
5. Đặt con trỏ chuột vào bất kỳ ô nhập liệu nào (Browser, Terminal, VSCode, Slack...) và bấm phím tắt:
   - **`Ctrl + Space`** để kích hoạt nhận diện giọng nói và tự động dán văn bản!
   - Bấm **`Escape`** (hoặc nút Cancel trên indicator/tray) để hủy tức thì.

---

## Configuration

Settings are saved in `~/.config/voice-to-text/settings.json` with secure Unix file permissions (`0600`):

| Setting | Default | Description |
| :--- | :--- | :--- |
| `api_key` | *None* | Groq Cloud API key (can also be read from `GROQ_API_KEY` environment variable). |
| `hotkey` | `Ctrl+Space` | Global shortcut string parsed by Tauri's global shortcut plugin. |
| `activation_mode` | `auto_hybrid` | Dictation trigger style: `push_to_talk`, `toggle`, or `auto_hybrid`. |

---

## Development & Testing

Run the whole suite (Rust + frontend) from the repository root:

```bash
bun run test
```

### Running Tests

#### 1. Rust Core & Desktop Test Suite (54 tests)
```bash
# Run all unit and integration tests across the workspace
cargo test --workspace

# Run Clippy linter with strict warning enforcement
cargo clippy --all-targets -- -D warnings
```

#### 2. Frontend Vitest & TypeScript Verification (33 tests)
```bash
cd crates/desktop/frontend

# Run component and Tauri IPC contract unit tests
bun run test

# Run TypeScript type check and Vite production build
bun run build
```

### Frontend Development Mode
To develop the frontend with Vite hot reload:
```bash
cd crates/desktop/frontend
bun run dev
```
Navigate to:
- `http://localhost:5173/` (Dashboard: Settings & History)
- `http://localhost:5173/indicator.html` (Floating Dictation Pill & Retry Toast)

---

## Domain Glossary

To ensure cross-module architectural consistency, this project enforces standard domain vocabulary:

| Domain Term | Definition | Avoid Using |
| :--- | :--- | :--- |
| **Dictation Session** | Continuous voice input cycle: trigger, audio capture, STT recognition, and text injection. | *Recording, voice command, task* |
| **Audio Buffer** | Raw WAV audio saved locally before network dispatch, retained for zero-respeaking retries. | *Audio file, voice memo, temp file* |
| **Text Injection** | Inserting transcribed Unicode text into the focused cursor position via clipboard paste simulation. | *Auto-typing, text inputting* |
| **Transcription History** | Local store of past transcripts and audio references with manual and automatic cleanup. | *Chat history, logs, voice log* |
| **Floating Dictation Pill** | Non-focus-stealing transparent status pill showing speech waveforms and recognition states. | *Floating bubble, popup widget* |
| **Activation Mode** | User interaction mechanism: Push-to-Talk, Toggle, or Auto-Hybrid. | *Trigger style, listen mode* |
| **Retention Policy** | Automated rule that purges raw audio buffers after 24 hours while keeping text transcripts. | *Cache expiry, garbage collection* |
| **STT Provider** | Low-latency cloud speech recognition service (Groq Whisper Cloud API). | *AI model, voice engine* |
| **Retry Toast** | Interactive error notification providing one-click retry from the cached Audio Buffer. | *Error alert, error popup* |

---

## Contributing

Contributions are welcome! Please follow these steps:

1. Fork the repository and create a feature branch (`git checkout -b feature/amazing-feature`).
2. Adhere to the code standards:
   - Rust code must format cleanly (`cargo fmt --check`) and pass `cargo clippy --all-targets -- -D warnings`.
   - Frontend components must follow the `minimalist-ui` guidelines (off-black `#111111`, Warm Bone `#F7F6F3`, muted pastels, no generic thin-line icon libraries).
3. Ensure all tests pass by running `bun run test` from the repository root (54 Rust tests + 33 frontend tests).
4. Commit your changes with conventional commit messages (`feat: ...`, `fix: ...`).
5. Open a Pull Request against `master`.

---

## License

This project is licensed under either of:

- [MIT License](https://opensource.org/licenses/MIT)
- [Apache License, Version 2.0](https://www.apache.org/licenses/LICENSE-2.0)

at your option.
