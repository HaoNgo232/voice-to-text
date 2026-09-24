# Feature: Fail-Fast Opus Audio Transport & Informative Error Reporting

## Overview
Eliminate silent fallback to heavy audio formats (FLAC/WAV) when Opus compression encounters an error, preventing the 30-second latency trap on mobile networks. Expose clear, actionable error diagnostics directly on the Android Voice IME and Desktop Floating Pill UI so failures are instantly identifiable without adb logcat.

## Issues
- `01-fail-fast-opus-audio-transport.md`: Remove silent fallback, implement fail-fast audio serialization, and simplify transport logic.
- `02-informative-encoding-error-reporting.md`: Propagate specific audio encoding and recognition errors to Android and Desktop UIs with actionable retry toasts.
