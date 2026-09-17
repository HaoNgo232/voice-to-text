Status: ready-for-agent

# Specification: Low-Latency Cross-Platform Voice-to-Text Dictation System

## Problem Statement

Typing out text manually across desktop (Linux, Windows) and mobile (Android) applications is slow, fatiguing, and disrupts high-speed thought workflows. Existing voice-to-text solutions suffer from high latency, intrusive modal interfaces that steal window focus, unreliable Vietnamese diacritics insertion, and most frustratingly: when a network glitch or API error occurs, users are forced to repeat themselves from scratch because their spoken audio is completely lost. On mobile devices, users are typically locked into proprietary keyboard dictation tools and cannot access voice input seamlessly across their preferred third-party keyboards.

## Solution

A high-performance, cross-platform voice-to-text dictation system that operates invisibly in the background across Linux, Windows, and Android. 

On Desktop, the app runs as a lightweight system tray daemon with auto-start on boot. When the user focuses any text input in any application and triggers the global hotkey (`Ctrl + Space`), a compact status pill appears, audio is recorded and streamed to Groq Whisper Cloud API (`whisper-large-v3-turbo`), and transcribed Vietnamese/English text is instantaneously injected directly into the active cursor position via native clipboard paste simulation without stealing focus.

On Android, a floating dictation bar automatically docks directly above whichever soft keyboard is presented (Gboard, Laban Key, etc.) using Accessibility Services, allowing one-tap or hold-to-speak dictation into any input field.

Crucially, every dictation session automatically caches its raw audio locally in an audio buffer. If network connectivity drops or transcription fails, the user is never required to re-speak: an interactive retry toast appears, allowing a one-click or hotkey retry of the exact audio buffer once connectivity is restored. Audio recordings are automatically purged after 24 hours to conserve storage, while lightweight text transcripts are retained with manual cache purging options.

## User Stories

### Core Dictation & Workflow
1. As a desktop user, I want the application to run quietly in the system tray and auto-start on system boot, so that voice dictation is always immediately available without having to manually launch a window.
2. As a desktop user, I want to press `Ctrl + Space` from within any active application (browser, code editor, terminal, office suite), so that I can dictate text without switching away from my current work.
3. As a desktop user, I want to use Push-to-Talk (holding `Ctrl + Space` while speaking and releasing when done), so that I can quickly dictate short sentences with zero extra keystrokes.
4. As a desktop user, I want to use Toggle Mode (tapping `Ctrl + Space` to start and tapping again or relying on silence detection to stop), so that I can comfortably dictate long paragraphs without holding down keys.
5. As a desktop user, I want to see a minimal, non-intrusive floating status indicator (Floating Dictation Pill) at the screen edge while dictating, so that I have clear visual feedback of listening, transcribing, and success states without losing focus of my input cursor.
6. As a user dictating mixed Vietnamese and English sentences, I want the speech recognizer to accurately recognize Vietnamese diacritics alongside English technical terms, so that my transcripts require no manual spelling correction.
7. As a desktop user, I want text injection to preserve full Unicode and Vietnamese accent marks across both X11 and Wayland display servers on Linux as well as on Windows, so that characters never get mangled by operating system IME hooks.
8. As a desktop user, I want text injection to temporarily preserve and subsequently restore my existing clipboard contents, so that dictating text does not overwrite text I had previously copied.

### Mobile Experience (Android)
9. As an Android user, I want a floating dictation toolbar to automatically appear above my keyboard whenever any soft keyboard (such as Gboard or Laban Key) is opened, so that voice input is accessible across every keyboard without switching input methods.
10. As an Android user, I want to tap the microphone button on the floating toolbar to dictate and have the transcribed text injected directly into the focused input field, so that I can reply to messages and fill forms effortlessly.
11. As an Android user, I want the floating toolbar to automatically tuck away or dismiss when the soft keyboard is closed, so that screen space is fully preserved for reading.
12. As an Android user, I want a clear onboarding screen to grant necessary Android Accessibility Service, Overlay (Display over other apps), and Microphone permissions, so that the floating toolbar functions reliably.

### Zero Re-speaking Resilience & Fault Tolerance
13. As a user, I want my spoken audio to be saved immediately into a local audio buffer before being dispatched over the network, so that my voice data is completely safe if an error occurs.
14. As a user experiencing a network disconnection or API timeout, I want an interactive Retry Toast to appear informing me that my audio has been saved safely and offering a one-click "Retry" button, so that I never have to repeat what I just said.
15. As a user, I want the Retry Toast to offer a "Copy Log / Copy Last Result" action, so that I can inspect or retrieve any partial text without re-dictating.
16. As a user whose internet drops while dictating, I want the system to alert me immediately rather than silently failing or queueing unexpected text injections for later, so that text is never typed unexpectedly into the wrong application.

### History, Privacy & Storage Management
17. As a privacy-conscious user, I want raw audio recordings in the audio buffer to automatically expire and be deleted from local disk after 24 hours, so that storage is not needlessly consumed by voice files.
18. As a user, I want my past dictation text transcripts to remain safely archived in transcription history even after audio files expire, so that I can search and reference what I previously dictated.
19. As a user managing disk space, I want to view current audio cache usage in megabytes and trigger an immediate "Clean Cache Now" action from the settings window, so that I have complete control over local storage.
20. As a user, I want to review my transcription history with audio playback, timestamp, and a one-click copy button, so that I can re-use previously dictated content.

### Configuration & Settings
21. As a user, I want to enter and validate my Groq Cloud API key in the settings window with masked input and connection testing, so that my credentials remain private and functional.
22. As a desktop user, I want to customize the global hotkey combinations (or keep the default `Ctrl + Space`), so that it never clashes with existing shortcut bindings in my development environment.
23. As a user, I want to switch my default activation mode between Push-to-Talk, Toggle, or Auto-hybrid in settings, so that the dictation mechanics suit my physical typing habits.

## Implementation Decisions

### 1. Deep Module Architecture: `DictationEngine`
All orchestration, audio capture pipelines, cloud communication, buffer caching, retry logic, and clipboard restoration are encapsulated inside a single deep Rust core module: `DictationEngine`.

The public interface presented to desktop Tauri wrappers, Android bindings, and test suites is strictly minimal:
- `trigger_press(&self) -> SessionState`: Initiates or toggles recording.
- `trigger_release(&self) -> Result<InjectedText, DictationError>`: Finalizes audio, persists audio buffer, executes cloud transcription, injects text, and returns result.
- `retry_last(&self) -> Result<InjectedText, DictationError>`: Re-submits the most recent audio buffer without audio hardware interaction.
- `history(&self) -> Vec<TranscriptRecord>`: Retrieves transcription records.
- `purge_audio_cache(&self) -> CacheStats`: Executes immediate audio buffer cleanup.

### 2. Seams and Adapters
In accordance with codebase design principles, seams are created only where multiple concrete adapters exist:
- **`TextInjector` Seam**:
  - `DesktopClipboardInjector`: Implements save clipboard -> copy text -> emit `Ctrl+V` (or `Shift+Insert`) -> restore clipboard across Linux (X11 & Wayland via uinput/portal) and Windows (`SendInput`).
  - `AndroidAccessibilityInjector`: Injects text directly into `AccessibilityNodeInfo` with `ACTION_SET_TEXT` / `ACTION_PASTE`.
  - `InMemoryRecordingInjector`: Records text injection calls in memory for fast, deterministic unit and integration testing.
- **`SpeechRecognizer` Seam**:
  - `GroqWhisperAdapter`: Production HTTPS client communicating with Groq's `whisper-large-v3-turbo` endpoint (~200ms latency).
  - `FakeSpeechRecognizer`: Test adapter returning canned transcripts or simulating network timeouts and 5xx errors.
- **`AudioSource` Seam**:
  - `CpalAudioSource`: Live microphone PCM stream capture using `cpal`.
  - `WavFileAudioSource`: Deterministic audio reader for automated testing with pre-recorded audio fixtures.

### 3. Desktop Application Lifecycle & System Tray
- The desktop app is implemented as a background service via Tauri v2.
- On launch and system startup (`tauri-plugin-autostart`), the application initializes in the system tray without presenting a main window.
- The main window (`desktop.html`) is loaded lazily and displayed only when explicitly invoked via the system tray context menu or tray icon click.
- Closing the settings window hides it to the tray rather than terminating the process.
- The global hotkey listener (`tauri-plugin-global-shortcut`) registers `Ctrl + Space` system-wide.

### 4. Floating Dictation Pill & Retry Toast State Machine
Derived from the validated UI prototype:
- **`Idle`**: Minimal collapsed pill or tray state.
- **`Recording`**: Active state displaying real-time audio waveform activity and duration counter.
- **`Transcribing`**: Visual indicator reflecting Groq Cloud request processing.
- **`Success`**: Transient success flash (~1.5s) confirming text insertion.
- **`Error`**: System emits a non-blocking `Retry Toast` presenting the error cause, confirming audio buffer preservation, and exposing a `[Retry]` action.

### 5. Android Architecture & Accessibility Anchoring
- An Android foreground/accessibility service tracks soft keyboard window states via `AccessibilityEvent.TYPE_WINDOWS_CHANGED` and `WindowInsets`.
- When the keyboard window becomes active, an overlay view (`Floating Dictation Bar`) is dynamically anchored along the keyboard's top boundary.
- Tap and press-and-hold gestures on the toolbar mic trigger the underlying `DictationEngine`.
- On completion, `AccessibilityNodeInfo` receives the text payload and the bar resets to its idle anchor.

### 6. Retention & Cache Cleanup Policy
- Audio buffer files are stored in an app-isolated cache directory (`<cache_dir>/audio_buffer/`) named with ISO 8601 timestamps and session UUIDs.
- A background maintenance routine runs on startup and every 6 hours, deleting all audio buffer files older than 24 hours.
- Text transcripts in the SQLite/JSON local store are preserved independently of audio expiration.
- Manual cache purge wipes all audio files immediately while retaining text history.

### 7. UI Theme & Editorial Style
- The user interface adheres to the warm light monochrome editorial style specified in `minimalist-ui`:
  - Canvas background: Warm Bone (`#F7F6F3` / `#FBFBFA`).
  - Card surfaces: Crisp `#FFFFFF` with `1px solid #EAEAEA` borders.
  - Text typography: Charcoal `#111111` with muted secondary `#787774`.
  - Accent pastels: Pale Green (`#EDF3EC`), Pale Blue (`#E1F3FE`), Pale Red (`#FDEBEC`).
  - Physical key representation: `<kbd>` with `#FFFFFF` background, monospace font.

## Testing Decisions

### What Makes a Good Test
Tests must verify observable external behavior through the module's public interface, never internal implementation details or private state. A good test asserts that given a specific input trigger and environment, the correct text is injected, the audio buffer is preserved, or the appropriate retry is executed.

### Tested Modules & Test Cases
1. **`DictationEngine` Core Behavioral Suite**:
   - *End-to-End Success*: Trigger press -> feed audio stream -> trigger release -> assert `TextInjector` receives expected transcript -> assert audio buffer file exists -> assert session recorded in history.
   - *Zero Re-speaking Network Failure*: Trigger press -> feed audio stream -> trigger release -> simulate STT network timeout -> assert error returned -> assert audio buffer file remains intact on disk -> invoke `retry_last()` -> assert `TextInjector` successfully receives text on retry without feeding new audio.
   - *Push-to-Talk vs Toggle Mechanics*: Assert rapid press/release within threshold triggers toggle listening; assert prolonged hold triggers Push-to-Talk auto-finalization on release.
   - *Clipboard Preservation*: Populate mock clipboard with sentinel data -> execute injection -> assert target receives transcribed text -> assert clipboard restored to sentinel data.
   - *24-Hour Retention Enforcement*: Write simulated audio buffers with timestamps older than 24 hours -> execute maintenance pass -> assert expired audio files are deleted while text records persist -> assert audio buffers under 24 hours are untouched.
   - *Immediate Cache Purge*: Assert calling `purge_audio_cache()` deletes all audio buffers and returns correct reclaimed byte count.

2. **Integration Test Suite**:
   - Tests execute against `DictationEngine` initialized with `FakeSpeechRecognizer`, `WavFileAudioSource`, and `InMemoryRecordingInjector`.

### Prior Art
Standard Rust integration testing pattern (`tests/` directory) exercising the engine facade as an external crate consumer.

## Out of Scope

- Offline local Whisper model inference on mobile/desktop (cloud-first architecture using Groq Whisper).
- Audio streaming speech-to-text during continuous speaking (chunked batch audio upon release is used to guarantee sub-300ms final latency).
- Direct screen reader / synthetic speech readout (TTS).
- Third-party cloud sync of user history (all transcription history and audio buffers remain strictly local to the device).
- Custom virtual keyboard development for Android (the app utilizes an accessibility overlay bar over existing keyboards rather than replacing the IME).

## Further Notes

- Groq Whisper API requires an API key obtainable for free with high rate limits from console.groq.com.
- On Linux Wayland sessions, clipboard paste simulation will leverage `ydotool` / `/dev/uinput` or XDG Desktop Portal clipboard protocols when X11 compatibility mode (`xdotool`) is unavailable.
- Prototype reference assets and validated visual layouts are preserved under `prototype/` and `prototype/screenshots/`.
