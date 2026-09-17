package com.voicetotext.android

import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * Unit tests for session timer formatting.
 */
class SessionTimerHelperTest {

    @Test
    fun testZeroSeconds() {
        assertEquals("00:00", SessionTimerHelper.formatDuration(0L))
    }

    @Test
    fun testSingleDigitSeconds() {
        assertEquals("00:05", SessionTimerHelper.formatDuration(5L))
    }

    @Test
    fun testDoubleDigitSeconds() {
        assertEquals("00:59", SessionTimerHelper.formatDuration(59L))
    }

    @Test
    fun testExactlyOneMinute() {
        assertEquals("01:00", SessionTimerHelper.formatDuration(60L))
    }

    @Test
    fun testMinutesAndSeconds() {
        assertEquals("01:15", SessionTimerHelper.formatDuration(75L))
        assertEquals("10:32", SessionTimerHelper.formatDuration(632L))
    }

    @Test
    fun testLargeDuration() {
        assertEquals("60:00", SessionTimerHelper.formatDuration(3600L))
    }

    @Test
    fun testNegativeDurationClampedToZero() {
        assertEquals("00:00", SessionTimerHelper.formatDuration(-10L))
    }
}
