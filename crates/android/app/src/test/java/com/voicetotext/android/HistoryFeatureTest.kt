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
 * Unit tests validating history management operations, filtering,
 * retry flows, and audio preview player state changes.
 */
@OptIn(ExperimentalCoroutinesApi::class)
class HistoryFeatureTest {

    private val testDispatcher = StandardTestDispatcher()
    private lateinit var mockBridge: MockBridgeDelegate
    private lateinit var engine: VoiceToTextEngine
    private lateinit var fakePlayerAdapter: FakeMediaPlayerAdapter
    private lateinit var audioPlayer: AudioPreviewPlayer

    class MockBridgeDelegate : NativeBridgeDelegate {
        var initialized = false
        var mockHistoryPayload: String = """
            [
                {
                    "id": "rec-1",
                    "timestamp": "2026-09-26T12:00:00Z",
                    "duration_sec": 4.5,
                    "transcript_text": "Xin chào thế giới",
                    "audio_file_path": "/cache/rec-1.wav",
                    "status": "success"
                },
                {
                    "id": "rec-2",
                    "timestamp": "2026-09-26T12:05:00Z",
                    "duration_sec": 2.0,
                    "transcript_text": "",
                    "audio_file_path": "/cache/rec-2.wav",
                    "status": {
                        "failed": {
                            "error_message": "Lỗi kết nối mạng Groq STT"
                        }
                    }
                },
                {
                    "id": "rec-3",
                    "timestamp": "2026-09-26T12:10:00Z",
                    "duration_sec": 8.0,
                    "transcript_text": "Hôm nay thời tiết đẹp lắm",
                    "audio_file_path": null,
                    "status": "success"
                }
            ]
        """.trimIndent()

        var retriedId: String? = null
        var deletedId: String? = null
        var allCleared: Boolean = false
        var lastProvider: String? = null
        var lastApiKey: String? = null
        var lastModel: String? = null

        override fun initEngine(apiKey: String, cacheDir: String): Boolean {
            initialized = true
            lastProvider = "groq"
            lastApiKey = apiKey
            return true
        }

        override fun initEngineWithProvider(provider: String, apiKey: String, model: String?, cacheDir: String): Boolean {
            initialized = true
            lastProvider = provider
            lastApiKey = apiKey
            lastModel = model
            return true
        }

        override fun getHistoryJson(): String = mockHistoryPayload

        override fun retrySession(sessionId: String): String? {
            retriedId = sessionId
            return "Văn bản đã nhận diện lại"
        }

        override fun deleteHistoryRecord(sessionId: String): Boolean {
            deletedId = sessionId
            return true
        }

        override fun clearAllHistory(): Boolean {
            allCleared = true
            return true
        }
    }

    @Before
    fun setUp() {
        mockBridge = MockBridgeDelegate()
        engine = VoiceToTextEngine(mockBridge, testDispatcher)
        fakePlayerAdapter = FakeMediaPlayerAdapter()
        audioPlayer = AudioPreviewPlayer(fakePlayerAdapter)
    }

    @Test
    fun testGetHistoryAndFilter() = runTest(testDispatcher) {
        val initRes = engine.initialize("test-key", File("/tmp/cache"))
        assertTrue(initRes.isSuccess)

        val historyRes = engine.getHistory()
        assertTrue(historyRes.isSuccess)
        val items = historyRes.getOrThrow()
        assertEquals(3, items.size)

        // Filter ALL
        val allItems = items.filterHistory(query = null, filter = TranscriptionFilter.ALL)
        assertEquals(3, allItems.size)

        // Filter SUCCESS
        val successItems = items.filterHistory(query = null, filter = TranscriptionFilter.SUCCESS)
        assertEquals(2, successItems.size)
        assertTrue(successItems.all { it.isSuccess })

        // Filter FAILED
        val failedItems = items.filterHistory(query = null, filter = TranscriptionFilter.FAILED)
        assertEquals(1, failedItems.size)
        assertTrue(failedItems.first().isFailed)
        assertEquals("rec-2", failedItems.first().id)

        // Search Query
        val searchedItems = items.filterHistory(query = "thời tiết", filter = TranscriptionFilter.ALL)
        assertEquals(1, searchedItems.size)
        assertEquals("rec-3", searchedItems.first().id)
    }

    @Test
    fun testRetrySessionDispatchesToNativeBridge() = runTest(testDispatcher) {
        engine.initialize("test-key", File("/tmp/cache"))

        val result = engine.retrySession("rec-2")
        assertTrue(result.isSuccess)
        assertEquals("Văn bản đã nhận diện lại", result.getOrThrow())
        assertEquals("rec-2", mockBridge.retriedId)
    }

    @Test
    fun testDeleteRecordDispatchesToNativeBridge() = runTest(testDispatcher) {
        engine.initialize("test-key", File("/tmp/cache"))

        val result = engine.deleteRecord("rec-1")
        assertTrue(result.isSuccess)
        assertTrue(result.getOrThrow())
        assertEquals("rec-1", mockBridge.deletedId)
    }

    @Test
    fun testClearAllHistoryDispatchesToNativeBridge() = runTest(testDispatcher) {
        engine.initialize("test-key", File("/tmp/cache"))

        val result = engine.clearAllHistory()
        assertTrue(result.isSuccess)
        assertTrue(result.getOrThrow())
        assertTrue(mockBridge.allCleared)
    }

    @Test
    fun testAudioPreviewPlayerStateTransitions() {
        var observedState: PlaybackState = PlaybackState.Idle
        audioPlayer.setOnStateChangedListener { observedState = it }

        // Create temporary real file to pass AudioPreviewPlayer exists check
        val tempAudio = File.createTempFile("preview-test", ".wav")
        tempAudio.writeBytes(ByteArray(100))

        try {
            val played = audioPlayer.play(tempAudio.absolutePath)
            assertTrue(played)
            assertTrue(audioPlayer.isPlaying)
            assertTrue(observedState is PlaybackState.Playing)

            audioPlayer.pause()
            assertFalse(audioPlayer.isPlaying)
            assertTrue(observedState is PlaybackState.Paused)

            audioPlayer.resume()
            assertTrue(audioPlayer.isPlaying)
            assertTrue(observedState is PlaybackState.Playing)

            audioPlayer.stop()
            assertFalse(audioPlayer.isPlaying)
            assertTrue(observedState is PlaybackState.Idle)
        } finally {
            audioPlayer.release()
            tempAudio.delete()
        }
    }

    @Test
    fun testHistoryInitWithActiveProviderConfigAndRetryDispatchesToActiveProvider() = runTest(testDispatcher) {
        val config = ActiveProviderConfig(
            provider = SttProvider.GEMINI,
            apiKey = "gemini-history-key",
            geminiModel = GeminiModel.FLASH
        )
        val tempDir = File(System.getProperty("java.io.tmpdir"), "history_cache")
        tempDir.mkdirs()
        val initRes = engine.initialize(config = config, cacheDir = tempDir)
        assertTrue(initRes.isSuccess)

        assertEquals("gemini", mockBridge.lastProvider)
        assertEquals("gemini-history-key", mockBridge.lastApiKey)
        assertEquals("gemini-3.8-flash", mockBridge.lastModel)

        val retryRes = engine.retrySession("rec-2")
        assertTrue(retryRes.isSuccess)
        assertEquals("Văn bản đã nhận diện lại", retryRes.getOrThrow())
        assertEquals("rec-2", mockBridge.retriedId)
    }
}
