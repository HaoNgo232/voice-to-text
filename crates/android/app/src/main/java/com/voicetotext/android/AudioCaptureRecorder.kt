package com.voicetotext.android

import kotlin.math.sqrt

/**
 * Interface abstracting audio capture recording logic so that it can be
 * 100% hermetically unit tested without requiring physical hardware microphones
 * or Android framework AudioRecord in local JUnit tests.
 */
interface AudioCaptureRecorder {
    fun startCapture(listener: AudioCaptureListener): Boolean
    suspend fun stopCapture()
    fun cancelCapture() = Unit
    fun isCapturing(): Boolean
}

/**
 * Listener receiving raw PCM chunks and calculated normalized audio amplitudes (0.0f - 1.0f).
 */
interface AudioCaptureListener {
    fun onPcmChunk(chunk: ByteArray)
    fun onAmplitude(amplitude: Float)
    fun onError(errorMessage: String)
}

/**
 * Helper utility to calculate RMS (Root Mean Square) amplitude normalized from 0.0f to 1.0f
 * from raw 16-bit Little-Endian PCM audio bytes.
 */
object AudioAmplitudeCalculator {
    /**
     * Calculates normalized RMS amplitude in the range [0.0f, 1.0f].
     *
     * @param pcmBytes raw 16-bit signed PCM audio bytes in little-endian format.
     * @param length number of valid bytes in the buffer to process.
     * @return normalized amplitude between 0.0f and 1.0f.
     */
    fun calculateNormalizedRms(pcmBytes: ByteArray, length: Int = pcmBytes.size): Float {
        val validLength = length.coerceAtMost(pcmBytes.size)
        if (validLength < 2) return 0.0f

        val sampleCount = validLength / 2
        var sumSquares = 0.0

        for (i in 0 until sampleCount) {
            val idx = i * 2
            // Little-endian 16-bit signed integer
            val bLow = pcmBytes[idx].toInt() and 0xFF
            val bHigh = pcmBytes[idx + 1].toInt()
            val sample = (bHigh shl 8) or bLow // Sign-extended 16-bit int

            val normalized = sample / 32768.0
            sumSquares += normalized * normalized
        }

        val rms = sqrt(sumSquares / sampleCount).toFloat()
        // Typical speech RMS rarely exceeds 0.3 - 0.4 without scaling;
        // apply dynamic boost (x 3.0f) for crisp visual waveform responsiveness
        return (rms * 3.0f).coerceIn(0.0f, 1.0f)
    }
}
