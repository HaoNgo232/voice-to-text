# Multi-Provider STT Architecture and Google Gemini Integration

**Status:** Accepted  
**Deciders:** Team & Engineering Agent  
**Date:** September 2026  
**Related ADRs:** [ADR-0001: Groq Whisper Cloud STT](0001-groq-whisper-cloud-stt.md), [ADR-0003: Android Voice IME Client](0003-android-voice-ime.md)  

## Context

Initially, the system solely relied on Groq Cloud STT (`whisper-large-v3-turbo`) as documented in ADR-0001. While Groq delivers sub-500ms latency, users require a robust alternative with a generous free tier, particularly for mixed-language utterances (Vietnamese technical speech with English developer terminology like *pull request, git rebase, docker, refactor*).

Google Gemini (via Google AI Studio) provides a generous daily free tier (1,500 RPD, 15 RPM, 1M TPM) without requiring a credit card, tokenizing audio at 32 tokens/second (~12 hours of audio per day). Its multimodal LLM architecture exhibits superior semantic comprehension for technical code-switching compared to acoustic-only ASR models.

## Decision

1. **Unified Trait Seam:** Retain `SpeechRecognizer` (`crates/core/src/recognizer/traits.rs`) as the single abstraction seam. Neither the `DictationEngine` nor the platform shells (Desktop/Android) will couple directly to a specific provider.
2. **`GeminiFlashAdapter` in Core:** Implement `GeminiFlashAdapter` in `crates/core/src/recognizer/gemini.rs`. It communicates via Google AI Studio REST API (`generateContent`) using inline base64-encoded pure-Rust Ogg Opus audio (`audio/ogg; codecs=opus`).
3. **Deterministic Verbatim STT Mode:** To prevent Gemini from acting conversationally:
   - System instruction strictly enforces verbatim transcription in Vietnamese while preserving English technical terms, explicitly forbidding commentary, greetings, or markdown formatting.
   - `temperature` is fixed at `0.0`.
   - `safetySettings` are set to `BLOCK_NONE` across all categories to prevent dropped speech on colloquial or emotional user utterances.
4. **Manual Provider Selection (No Automatic Fallback):** Users explicitly configure their active STT Provider (`Groq` or `Gemini`) and model (`gemini-3.8-flash` or `gemini-3.5-flash-lite`). Failures immediately terminate with explicit errors conforming to the project's **Fail-Fast Transport** principle.
5. **Cross-Platform Consistency:** Configuration is persisted locally:
   - **Android:** `SharedPreferences` (`stt_provider`, `groq_api_key`, `gemini_api_key`, `gemini_model`) passed down through JNI.
   - **Desktop:** `settings.json` (`DesktopSettings`) passed into `build_production_engine`.

## Consequences

- **Linguistic Quality:** Near-zero phonetic hallucinations for technical software terms.
- **Payload Efficiency:** Leverages our existing pure-Rust Ogg Opus encoder (~45 KB for 15s audio), keeping Gemini inline payloads well below the 20MB limit.
- **Portability:** Zero duplicated network or parsing code in Android Kotlin or React Desktop. All provider logic lives hermetically inside `crates/core`.
