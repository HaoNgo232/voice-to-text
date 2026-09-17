package com.voicetotext.android

/**
 * Utility helper for formatting voice dictation session durations in `MM:SS` format.
 */
object SessionTimerHelper {
    /**
     * Formats elapsed seconds into a standardized `MM:SS` string.
     * Negative inputs are clamped to `00:00`.
     */
    fun formatDuration(seconds: Long): String {
        val s = if (seconds < 0) 0 else seconds
        val minutes = s / 60
        val remainingSeconds = s % 60
        return String.format("%02d:%02d", minutes, remainingSeconds)
    }
}
