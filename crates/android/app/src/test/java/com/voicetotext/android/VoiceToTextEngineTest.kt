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
 * Hermetic unit tests asserting Android VoiceToTextEngine audio feeding,
 * retry loop, and delegate bridge interaction.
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
        var mockHistoryJson: String? = """[{"id":"s1","timestamp":"2026-09-26T10:00:00Z","duration_sec":1.0,"transcript_text":"A","audio_file_path":null,"status":"success"}]"""
        var retriedSessionId: String? = null
        var deletedSessionId: String? = null
        var historyCleared = false
        var lastProvider: String = "groq"
        var lastModel: String? = null
        var lastApiKey: String? = null
        var shouldFailTestConnection: Boolean = false

        override fun initEngine(apiKey: String, cacheDir: String): Boolean {
            initialized = true
            lastProvider = "groq"
            lastApiKey = apiKey
            return true
        }

        override fun initEngineWithProvider(provider: String, apiKey: String, model: String?, cacheDir: String): Boolean {
            if (provider != "groq" && provider != "gemini") {
                throw IllegalStateException("Nhà cung cấp STT không được hỗ trợ: '$provider'")
            }
            initialized = true
            lastProvider = provider
            lastApiKey = apiKey
            lastModel = model
            return true
        }

        override fun testConnection(provider: String, apiKey: String): Boolean {
            if (apiKey.isBlank()) {
                throw IllegalStateException("Khóa API không được để trống")
            }
            if (provider != "groq" && provider != "gemini") {
                throw IllegalStateException("Nhà cung cấp STT không được hỗ trợ: '$provider'")
            }
            if (shouldFailTestConnection) {
                throw IllegalStateException("Lỗi xác thực khóa API hoặc kết nối mạng")
            }
            return true
        }

        override fun testGroqConnection(apiKey: String): Boolean {
            return testConnection("groq", apiKey)
        }

        override fun testGeminiConnection(apiKey: String): Boolean {
            return testConnection("gemini", apiKey)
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

        override fun getHistoryJson(): String? = mockHistoryJson

        override fun retrySession(sessionId: String): String? {
            retriedSessionId = sessionId
            if (shouldFailRetry) return null
            return mockTranscript
        }

        override fun deleteHistoryRecord(sessionId: String): Boolean {
            deletedSessionId = sessionId
            return true
        }

        override fun clearAllHistory(): Boolean {
            historyCleared = true
            return true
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
    }

    @Test
    fun testStartListeningAndFeedAudio() = runTest(testDispatcher) {
        engine.initialize("test_key", tempDir)

        val startResult = engine.startListening()
        assertTrue(startResult.isSuccess)
        assertTrue(engine.isListening())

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
    }

    @Test
    fun testZeroRespeakingRetryFlowOnFailure() = runTest(testDispatcher) {
        engine.initialize("test_key", tempDir)
        engine.startListening()

        // Simulate cloud STT failure
        mockBridge.shouldFailTranscribe = true
        val transcribeResult = engine.stopAndTranscribe()
        assertTrue(transcribeResult.isFailure)

        // Retry without re-speaking (now cloud succeeds)
        mockBridge.shouldFailTranscribe = false
        val retryResult = engine.retryLast()
        assertTrue(retryResult.isSuccess)
        assertEquals("Xin chào Việt Nam!", retryResult.getOrNull())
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
    fun testCancelListeningResetsListeningState() = runTest(testDispatcher) {
        engine.initialize("test_key", tempDir)
        val startResult = engine.startListening()
        assertTrue(startResult.isSuccess)
        assertTrue(engine.isListening())

        val cancelResult = engine.cancelListening()
        assertTrue(cancelResult.isSuccess)
        assertFalse(engine.isListening())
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

    @Test
    fun testGetHistory() = runTest(testDispatcher) {
        engine.initialize("test_key", tempDir)
        val historyResult = engine.getHistory()
        assertTrue(historyResult.isSuccess)
        val items = historyResult.getOrNull()
        assertEquals(1, items?.size)
        assertEquals("s1", items?.get(0)?.id)
    }

    @Test
    fun testRetrySession() = runTest(testDispatcher) {
        engine.initialize("test_key", tempDir)
        val retryResult = engine.retrySession("s1")
        assertTrue(retryResult.isSuccess)
        assertEquals("Xin chào Việt Nam!", retryResult.getOrNull())
        assertEquals("s1", mockBridge.retriedSessionId)
    }

    @Test
    fun testDeleteHistoryRecord() = runTest(testDispatcher) {
        engine.initialize("test_key", tempDir)
        val deleteResult = engine.deleteHistoryRecord("s1")
        assertTrue(deleteResult.isSuccess)
        assertEquals(true, deleteResult.getOrNull())
        assertEquals("s1", mockBridge.deletedSessionId)
    }

    @Test
    fun testClearAllHistory() = runTest(testDispatcher) {
        engine.initialize("test_key", tempDir)
        val clearResult = engine.clearAllHistory()
        assertTrue(clearResult.isSuccess)
        assertEquals(true, clearResult.getOrNull())
        assertTrue(mockBridge.historyCleared)
    }

    @Test
    fun testInitializationWithGeminiProviderAndModel() = runTest(testDispatcher) {
        val result = engine.initialize(
            apiKey = "gemini_secret_key",
            cacheDir = tempDir,
            provider = "gemini",
            model = "gemini-3.5-flash-lite"
        )
        assertTrue(result.isSuccess)
        assertTrue(mockBridge.initialized)
        assertEquals("gemini", mockBridge.lastProvider)
        assertEquals("gemini_secret_key", mockBridge.lastApiKey)
        assertEquals("gemini-3.5-flash-lite", mockBridge.lastModel)
    }

    @Test
    fun testInitializationWithUnsupportedProviderFails() = runTest(testDispatcher) {
        val result = engine.initialize(
            apiKey = "key",
            cacheDir = tempDir,
            provider = "unsupported_provider"
        )
        assertTrue(result.isFailure)
        assertTrue(result.exceptionOrNull()?.message?.contains("không được hỗ trợ") == true)
    }

    @Test
    fun testConnectionSuccessForGroqAndGemini() = runTest(testDispatcher) {
        val groqRes = engine.testGroqConnection("groq_key")
        assertTrue(groqRes.isSuccess)
        assertTrue(groqRes.getOrThrow())

        val geminiRes = engine.testGeminiConnection("gemini_key")
        assertTrue(geminiRes.isSuccess)
        assertTrue(geminiRes.getOrThrow())
    }

    @Test
    fun testConnectionFailureReporting() = runTest(testDispatcher) {
        val emptyRes = engine.testConnection("groq", "   ")
        assertTrue(emptyRes.isFailure)
        assertTrue(emptyRes.exceptionOrNull()?.message?.contains("Khóa API không được để trống") == true)

        mockBridge.shouldFailTestConnection = true
        val failedRes = engine.testConnection("gemini", "invalid_key")
        assertTrue(failedRes.isFailure)
        assertTrue(failedRes.exceptionOrNull()?.message?.contains("Lỗi xác thực") == true)
    }
}

