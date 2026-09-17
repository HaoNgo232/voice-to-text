# 02: Zero Re-speaking Resilience & 24h Audio Buffer

**What to build:** An automated audio caching and retry subsystem where every dictation session saves its raw audio locally before network transmission. If an error or timeout occurs, the user can invoke `retry_last()` to re-send the exact audio buffer without speaking again. Audio files older than 24 hours are automatically purged.

**Blocked by:** 01: Core Dictation Loop Tracer Bullet

**Status:** ready-for-agent

- [ ] Save raw audio for each dictation session to `<cache_dir>/audio_buffer/<timestamp>_<uuid>.wav` prior to calling STT.
- [ ] Intercept network errors/timeouts and preserve the failed session's audio buffer in state.
- [ ] Calling `retry_last()` successfully dispatches the preserved audio buffer without prompting the user for new audio.
- [ ] Run a background retention worker that deletes audio files older than 24 hours while keeping transcript history records intact.
- [ ] Calling `purge_audio_cache()` immediately deletes all cached audio files and returns the reclaimed byte count.
- [ ] Integration tests verify the failure -> retry loop and 24-hour expiration filter.
