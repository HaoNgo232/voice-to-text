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
 * Hermetic unit tests asserting Android VoiceToTextEngine state machine,
 * audio feeding, retry loop, and delegate bridge interaction.
 */
@OptIn(ExperimentalCoroutinesApi::class)
class VoiceToTextEngineTest {

    private val testDispatcher = StandardTestDispatcher()
    private lateinit var mockBridge: FakeNativeBridgeDelegate
    private lateinit var engine: VoiceToTextEngine
    private lateinit var tempDir: File

    class FakeNativeBridgeDelegate(
        var strictMode: Boolean = false
    ) : NativeBridgeDelegate {
        var initialized = false
        var listening = false
        var writtenBytes = mutableListOf<ByteArray>()
        var mockTranscript = "Xin chào Việt Nam!"
        var shouldFailTranscribe = false
        var shouldFailRetry = false
        var cachePurged = false

        override fun initEngine(apiKey: String, cacheDir: String): Boolean {
            initialized = true
            return true
        }

        override fun startListening(): Boolean {
            if (!initialized) return false
            if (strictMode && listening) {
                // Replicates Rust DictationEngine start_session() -> Err(DictationError::AlreadyRecording)
                throw IllegalStateException("Dictation session is already recording")
            }
            listening = true
            return true
        }

        override fun writeAudioChunk(pcmBytes: ByteArray): Boolean {
            if (!listening) return false
            writtenBytes.add(pcmBytes)
            return true
        }

        override fun stopAndTranscribe(): String? {
            if (!listening) return null
            listening = false
            if (shouldFailTranscribe) return null
            return mockTranscript
        }

        override fun retryLast(): String? {
            if (shouldFailRetry) return null
            return mockTranscript
        }

        override fun purgeCache(): Long {
            cachePurged = true
            return 1024L
        }

        override fun isListening(): Boolean = listening

        override fun cancelListening(): Boolean {
            listening = false
            writtenBytes.clear()
            return true
        }

        override fun destroyEngine() {
            initialized = false
            listening = false
            writtenBytes.clear()
        }
    }

    @Before
    fun setUp() {
        mockBridge = FakeNativeBridgeDelegate()
        engine = VoiceToTextEngine(bridge = mockBridge, ioDispatcher = testDispatcher)
        tempDir = File(System.getProperty("java.io.tmpdir"), "test_audio_buffer")
        tempDir.mkdirs()
    }

    @Test
    fun testInitializationSuccess() = runTest(testDispatcher) {
        val result = engine.initialize("test_key", tempDir)
        assertTrue(result.isSuccess)
        assertTrue(mockBridge.initialized)
        assertEquals(EngineState.Idle, engine.state.value)
    }

    @Test
    fun testStartListeningAndFeedAudio() = runTest(testDispatcher) {
        engine.initialize("test_key", tempDir)

        val startResult = engine.startListening()
        assertTrue(startResult.isSuccess)
        assertTrue(engine.isListening())
        assertEquals(EngineState.Listening, engine.state.value)

        // Feed audio samples
        val chunk = byteArrayOf(0, 1, 2, 3)
        val written = engine.feedPcmChunk(chunk)
        assertTrue(written)
        assertEquals(1, mockBridge.writtenBytes.size)
    }

    @Test
    fun testStopAndTranscribeSuccess() = runTest(testDispatcher) {
        engine.initialize("test_key", tempDir)
        engine.startListening()

        val transcribeResult = engine.stopAndTranscribe()
        assertTrue(transcribeResult.isSuccess)
        assertEquals("Xin chào Việt Nam!", transcribeResult.getOrNull())
        assertFalse(engine.isListening())
        assertTrue(engine.state.value is EngineState.Success)
    }

    @Test
    fun testZeroRespeakingRetryFlowOnFailure() = runTest(testDispatcher) {
        engine.initialize("test_key", tempDir)
        engine.startListening()

        // Simulate cloud STT failure
        mockBridge.shouldFailTranscribe = true
        val transcribeResult = engine.stopAndTranscribe()
        assertTrue(transcribeResult.isFailure)

        val errorState = engine.state.value as EngineState.Error
        assertTrue(errorState.canRetry)

        // Retry without re-speaking (now cloud succeeds)
        mockBridge.shouldFailTranscribe = false
        val retryResult = engine.retryLast()
        assertTrue(retryResult.isSuccess)
        assertEquals("Xin chào Việt Nam!", retryResult.getOrNull())
        assertTrue(engine.state.value is EngineState.Success)
    }

    @Test
    fun testPurgeCache() = runTest(testDispatcher) {
        engine.initialize("test_key", tempDir)
        val purgeResult = engine.purgeCache()
        assertTrue(purgeResult.isSuccess)
        assertEquals(1024L, purgeResult.getOrNull())
        assertTrue(mockBridge.cachePurged)
    }

    @Test
    fun testUninitializedEngineThrows() = runTest(testDispatcher) {
        val startResult = engine.startListening()
        assertTrue(startResult.isFailure)

        val transcribeResult = engine.stopAndTranscribe()
        assertTrue(transcribeResult.isFailure)
    }

    @Test
    fun testCancelListeningResetsStateToIdle() = runTest(testDispatcher) {
        engine.initialize("test_key", tempDir)
        val startResult = engine.startListening()
        assertTrue(startResult.isSuccess)
        assertTrue(engine.isListening())
        assertEquals(EngineState.Listening, engine.state.value)

        val cancelResult = engine.cancelListening()
        assertTrue(cancelResult.isSuccess)
        assertFalse(engine.isListening())
        assertEquals(EngineState.Idle, engine.state.value)
    }

    @Test
    fun testStrictModeThrowsWhenAlreadyListening() = runTest(testDispatcher) {
        val strictBridge = FakeNativeBridgeDelegate(strictMode = true)
        val strictEngine = VoiceToTextEngine(bridge = strictBridge, ioDispatcher = testDispatcher)
        strictEngine.initialize("test_key", tempDir)

        val firstStart = strictEngine.startListening()
        assertTrue(firstStart.isSuccess)

        val secondStart = strictEngine.startListening()
        assertTrue(secondStart.isFailure)
        assertTrue(secondStart.exceptionOrNull() is IllegalStateException)
        assertEquals("Dictation session is already recording", secondStart.exceptionOrNull()?.message)
    }
}
