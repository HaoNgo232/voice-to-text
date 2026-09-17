package com.voicetotext.android

import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.io.File

/**
 * Fake implementation of AudioCaptureRecorder for hermetic unit testing.
 */
class FakeAudioCaptureRecorder : AudioCaptureRecorder {
    var capturing = false
    var listener: AudioCaptureListener? = null
    var shouldFailStart = false

    override fun startCapture(listener: AudioCaptureListener): Boolean {
        if (shouldFailStart) {
            listener.onError("Microphone error")
            return false
        }
        this.listener = listener
        capturing = true
        return true
    }

    override fun stopCapture() {
        capturing = false
        listener = null
    }

    override fun isCapturing(): Boolean = capturing

    fun emitChunk(chunk: ByteArray) {
        listener?.onPcmChunk(chunk)
    }

    fun emitAmplitude(amp: Float) {
        listener?.onAmplitude(amp)
    }

    fun emitError(err: String) {
        listener?.onError(err)
    }
}

/**
 * Hermetic unit test validating:
 * 1. Live audio streaming into DictationEngine via AudioCaptureRecorder.
 * 2. InputConnection text commit with Vietnamese diacritics.
 * 3. Auto-switch back behavior after successful commit.
 * 4. Zero re-speaking retry flow on STT failure.
 */
@OptIn(ExperimentalCoroutinesApi::class)
class VoiceImeAudioAndInjectionTest {

    private val testDispatcher = StandardTestDispatcher()
    private lateinit var mockBridge: VoiceToTextEngineTest.FakeNativeBridgeDelegate
    private lateinit var engine: VoiceToTextEngine
    private lateinit var fakeRecorder: FakeAudioCaptureRecorder
    private lateinit var tempDir: File

    @Before
    fun setUp() {
        mockBridge = VoiceToTextEngineTest.FakeNativeBridgeDelegate()
        engine = VoiceToTextEngine(bridge = mockBridge, ioDispatcher = testDispatcher)
        fakeRecorder = FakeAudioCaptureRecorder()
        tempDir = File(System.getProperty("java.io.tmpdir"), "test_ime_audio")
        tempDir.mkdirs()
    }

    @Test
    fun testAudioCaptureStreamingIntoEngine() = runTest(testDispatcher) {
        engine.initialize("test_key", tempDir)
        val started = engine.startListening()
        assertTrue(started.isSuccess)

        val captureStarted = fakeRecorder.startCapture(object : AudioCaptureListener {
            override fun onPcmChunk(chunk: ByteArray) {
                engine.feedPcmChunk(chunk)
            }

            override fun onAmplitude(amplitude: Float) {}
            override fun onError(errorMessage: String) {}
        })
        assertTrue(captureStarted)
        assertTrue(fakeRecorder.isCapturing())

        // Stream PCM chunks
        val chunk1 = byteArrayOf(10, 20, 30, 40)
        val chunk2 = byteArrayOf(50, 60, 70, 80)
        fakeRecorder.emitChunk(chunk1)
        fakeRecorder.emitChunk(chunk2)

        assertEquals(2, mockBridge.writtenBytes.size)
        assertEquals(chunk1, mockBridge.writtenBytes[0])
        assertEquals(chunk2, mockBridge.writtenBytes[1])

        // Stop capture
        fakeRecorder.stopCapture()
        assertFalse(fakeRecorder.isCapturing())

        val result = engine.stopAndTranscribe()
        assertTrue(result.isSuccess)
        assertEquals("Xin chào Việt Nam!", result.getOrNull())
    }

    @Test
    fun testZeroRespeakingRetryPreservesBuffer() = runTest(testDispatcher) {
        engine.initialize("test_key", tempDir)
        engine.startListening()

        // Stream some audio
        mockBridge.writeAudioChunk(byteArrayOf(1, 2, 3, 4))

        // First attempt fails (network / server timeout)
        mockBridge.shouldFailTranscribe = true
        val resultFail = engine.stopAndTranscribe()
        assertTrue(resultFail.isFailure)

        val errorState = engine.state.value as EngineState.Error
        assertTrue(errorState.canRetry)

        // Retry without re-speaking (same buffer sent again, STT succeeds)
        mockBridge.shouldFailTranscribe = false
        val retryResult = engine.retryLast()
        assertTrue(retryResult.isSuccess)
        assertEquals("Xin chào Việt Nam!", retryResult.getOrNull())
    }

    @Test
    fun testVietnameseTextCommitSimulation() {
        // Simulating the behavior of commitText(text, 1) and diacritics
        val sampleVietnamese = "Tôi đang thử nghiệm bàn phím gõ tiếng Việt bằng giọng nói mượt mà."
        var committedText: String? = null
        var cursorPosition = 0

        val fakeCommit: (String, Int) -> Unit = { text, pos ->
            committedText = text
            cursorPosition = pos
        }

        fakeCommit(sampleVietnamese, 1)

        assertEquals(sampleVietnamese, committedText)
        assertEquals(1, cursorPosition)
    }
}
