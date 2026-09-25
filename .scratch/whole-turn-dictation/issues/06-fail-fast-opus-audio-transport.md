# 06: Fail-Fast Opus Audio Transport & Removal of Silent Fallbacks

**What to build:**
Eliminate silent fallback from Ogg Opus to uncompressed or heavy audio formats (FLAC/WAV) in the speech recognizer transport pipeline, so that any failure to compress audio into an Ogg Opus stream immediately surfaces an explicit error under 1ms instead of transmitting a heavy payload that stalls mobile networks for 30 seconds.

**Blocked by:** 05: Comprehensive Autonomous Verification Harness & Real Audio Fixtures

**Status:** ready-for-agent

- [x] Audio payload preparation in the speech recognition client exclusively targets the lightweight Ogg Opus format.
- [x] If audio encoding fails (e.g. invalid sample rate or unencodable buffer), the client fails fast by returning an explicit `RecognizerError::SerializationError` detailing the encoding failure.
- [x] Silent fallback to FLAC or WAV is completely removed from the production recognizer pipeline.
- [x] Hermetic unit and integration tests assert immediate failure propagation when Opus encoding encounters corrupt or simulated error conditions.
- [x] Existing E2E verification suites pass without reliance on fallback payload serialization.
