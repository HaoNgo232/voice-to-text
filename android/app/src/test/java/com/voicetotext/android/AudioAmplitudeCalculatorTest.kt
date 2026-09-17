package com.voicetotext.android

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.sqrt

/**
 * Hermetic unit test for AudioAmplitudeCalculator.
 * Asserts RMS computation and normalized range [0.0f, 1.0f] on 16-bit PCM audio.
 */
class AudioAmplitudeCalculatorTest {

    @Test
    fun testSilenceProducesZeroAmplitude() {
        val silentBytes = ByteArray(1024) { 0 }
        val amp = AudioAmplitudeCalculator.calculateNormalizedRms(silentBytes)
        assertEquals(0.0f, amp, 0.0001f)
    }

    @Test
    fun testEmptyOrShortBufferProducesZeroAmplitude() {
        val emptyBytes = ByteArray(0)
        assertEquals(0.0f, AudioAmplitudeCalculator.calculateNormalizedRms(emptyBytes), 0.0001f)

        val singleByte = byteArrayOf(0x7F)
        assertEquals(0.0f, AudioAmplitudeCalculator.calculateNormalizedRms(singleByte), 0.0001f)
    }

    @Test
    fun testFullScaleSineProducesCappedAmplitude() {
        // Full-scale values (32767) in little-endian: 0xFF, 0x7F
        val fullScale = ByteArray(100)
        for (i in 0 until 50) {
            fullScale[i * 2] = 0xFF.toByte()
            fullScale[i * 2 + 1] = 0x7F.toByte()
        }
        val amp = AudioAmplitudeCalculator.calculateNormalizedRms(fullScale)
        // With 3.0f boost, full-scale clamps cleanly to 1.0f
        assertEquals(1.0f, amp, 0.0001f)
    }

    @Test
    fun testModerateSpeechProducesProportionalAmplitude() {
        // Moderate amplitude around ~3276 (normalized ~0.1, RMS ~0.1, boosted x3 ~0.3)
        // 3276 in hex = 0x0CCC -> little endian: 0xCC, 0x0C
        val moderate = ByteArray(200)
        for (i in 0 until 100) {
            moderate[i * 2] = 0xCC.toByte()
            moderate[i * 2 + 1] = 0x0C.toByte()
        }
        val amp = AudioAmplitudeCalculator.calculateNormalizedRms(moderate)
        assertTrue("Amplitude should be positive and moderate: $amp", amp in 0.25f..0.35f)
    }

    @Test
    fun testPartialBufferCalculationRespectsLength() {
        // 200 bytes total, but only first 4 bytes have audio
        val buffer = ByteArray(200)
        buffer[0] = 0xFF.toByte()
        buffer[1] = 0x7F.toByte()
        buffer[2] = 0xFF.toByte()
        buffer[3] = 0x7F.toByte()

        val ampFull = AudioAmplitudeCalculator.calculateNormalizedRms(buffer, 200)
        val ampPartial = AudioAmplitudeCalculator.calculateNormalizedRms(buffer, 4)

        assertTrue(ampPartial > ampFull)
        assertEquals(1.0f, ampPartial, 0.0001f)
    }
}
