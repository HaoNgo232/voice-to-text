# 09: Android Project Scaffold & Rust Core JNI Bindings

**What to build:** An Android project scaffold (Kotlin + Gradle) under `android/` with NDK / JNI integration linking the shared Rust `crates/core` library, enabling the Android application to initialize `DictationEngine`, trigger voice sessions, and retrieve transcripts on device and emulator.

**Blocked by:** 01: Core Dictation Loop Tracer Bullet, 02: Zero Re-speaking Resilience & 24h Audio Buffer

**Status:** completed

- [x] Initialize Android application scaffold under `android/` with Gradle wrapper and Kotlin support.
- [x] Configure Cargo NDK / JNI crate (`crates/android_bridge` or JNI export in `crates/core`) compiling `.so` binaries for `aarch64-linux-android` and `x86_64-linux-android`.
- [x] Expose JNI bridge functions for `DictationEngine` lifecycle (`initEngine`, `startListening`, `stopAndTranscribe`, `retryLast`).
- [x] Expose `AndroidImeInjector` seam in `crates/core` supporting `commit_text` contract.
- [x] Add hermetic unit tests asserting JNI data structures, injector seam, and engine interaction.
- [x] Verify build via `./gradlew test` or Gradle assemble task.

## Implementation Details

1. **Rust Core JNI Layer (`crates/core/src/android/jni_bridge.rs`)**:
   - Implemented `AndroidAudioSource` streaming 16kHz mono PCM buffers directly from Android `AudioRecord`.
   - Built `AndroidBridgeCore` thread-safe singleton managing the `DictationEngine` lifecycle with Tokio runtime integration.
   - Exported C-ABI JNI functions (`initEngine`, `startListening`, `writeAudioChunk`, `stopAndTranscribe`, `retryLast`, `purgeCache`, `isListening`, `destroyEngine`) under package `com.voicetotext.android.VoiceToTextBridge` and `VoiceToTextEngine`.
   - Configured `.cargo/config.toml` target compilers and linkers for `aarch64-linux-android` and `x86_64-linux-android`.
   - Isolated desktop clipboard (`arboard`, `enigo`) to `cfg(not(target_os = "android"))`, providing fallback stubs so `crates/core` cleanly builds as an Android `cdylib` `.so` shared library.

2. **InputConnection Injection Seam (`crates/core/src/injector/android.rs`)**:
   - Implemented `AndroidImeInjector` implementing `TextInjector` trait.
   - Built `InputConnectionBridge` and `MockInputConnectionBridge` seams mapping to Android's `commitText(text, 1)` contract.
   - Added unit and integration tests verifying Vietnamese diacritic preservation and zero re-speaking resilience.

3. **Android Project Scaffold (`android/`)**:
   - Setup Gradle 8.14.3 wrapper and multi-project structure (`settings.gradle.kts`, `build.gradle.kts`, `gradle.properties`).
   - App module (`android/app/build.gradle.kts`) configured with Kotlin 2.0.21, AGP 8.8.0, compileSdk 35, and NDK abiFilters (`arm64-v8a`, `x86_64`).
   - `AndroidManifest.xml` registering `VoiceInputMethodService` as an official Voice IME with `BIND_INPUT_METHOD` and minimal permissions (`RECORD_AUDIO`, `INTERNET`).
   - `VoiceToTextBridge.kt` loading `libvoice_to_text_core.so` with external native methods.
   - `VoiceToTextEngine.kt` exposing coroutines, StateFlow (`Idle`, `Listening`, `Transcribing`, `Success`, `Error`), and `NativeBridgeDelegate` test seam.
   - `VoiceInputMethodService.kt` and `MainActivity.kt` providing Voice IME UI and onboarding flow.
   - `VoiceToTextEngineTest.kt` passing 100% of unit tests in both Debug and Release.
   - Verified via `./gradlew test` (12 tests passed) and `./gradlew assembleDebug` (debug APK generated).

4. **Code Review Findings Resolution (Commit 5f582a1)**:
   - **Minimalist-ui Palette**: Replaced dark hardcoded styling with warm monochrome design system: Warm Bone `#F7F6F3` background, White `#FFFFFF` surface card with `#EAEAEA` border, Off-black `#111111` primary text, Muted Gray `#787774` secondary text, and stateful mic button (idle `#111111`, recording `#FDEBEC` / `#9F2F2D`).
   - **Vietnamese Localization**: Replaced all English fallback and status messages with Vietnamese across `VoiceToTextEngine.kt` ("Phiên âm thất bại", "Thử lại thất bại", "Engine chưa được khởi tạo", "Chưa thu được âm thanh") and `VoiceInputMethodService.kt` ("Sẵn sàng", "Đang nghe...", "Đang xử lý...", "Đã chèn văn bản", "Lỗi: ...").
   - **JNI Refactoring**: Extracted shared `return_jstring_result` helper function in `crates/core/src/android/jni_bridge.rs`, de-duplicating `stopAndTranscribe` and `retryLast`. Removed redundant `Java_com_voicetotext_android_VoiceToTextEngine_*` mirror bindings.
   - **Dynamic API Key**: Replaced hardcoded `"mock"` key with dynamic resolution from `SharedPreferences` (`"voice_to_text_prefs"`, key `"groq_api_key"`), `GROQ_API_KEY` system environment, and added configuration UI in `MainActivity.kt`.
   - **ADR 0003 Contract Conformance**: Implemented `shouldOfferSwitchingToNextInputMethod()` with fallback to `showInputMethodPicker()`, added `requestCursorUpdates(CURSOR_UPDATE_IMMEDIATE)` to `onStartInputView` and `commitTextToInput`, and simplified window token access.
   - **Gradle Cargo NDK Integration**: Added `cargoBuild` Gradle task leveraging Gradle's `ExecOperations` to cross-compile `.so` binaries for `aarch64-linux-android` and `x86_64-linux-android` and deploy to `src/main/jniLibs`.
