package com.voicetotext.android

import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File

/**
 * Interface abstracting the native bridge calls to enable 100% hermetic unit testing
 * without requiring the compiled C-ABI .so file in local JUnit tests.
 * Provides default implementation delegating directly to [VoiceToTextBridge].
 */
interface NativeBridgeDelegate {
    fun initEngine(apiKey: String, cacheDir: String): Boolean = VoiceToTextBridge.initEngine(apiKey, cacheDir)
    fun startListening(): Boolean = VoiceToTextBridge.startListening()
    fun writeAudioChunk(pcmBytes: ByteArray): Boolean = VoiceToTextBridge.writeAudioChunk(pcmBytes)
    fun stopAndTranscribe(): String? = VoiceToTextBridge.stopAndTranscribe()
    fun retryLast(): String? = VoiceToTextBridge.retryLast()
    fun purgeCache(): Long = VoiceToTextBridge.purgeCache()
    fun isListening(): Boolean = VoiceToTextBridge.isListening()
    fun cancelListening(): Boolean = VoiceToTextBridge.cancelListening()
    fun destroyEngine() {
        VoiceToTextBridge.destroyEngine()
    }
    fun getHistoryJson(): String? = VoiceToTextBridge.getHistoryJson()
    fun retrySession(sessionId: String): String? = VoiceToTextBridge.retrySession(sessionId)
    fun deleteHistoryRecord(sessionId: String): Boolean = VoiceToTextBridge.deleteHistoryRecord(sessionId)
    fun clearAllHistory(): Boolean = VoiceToTextBridge.clearAllHistory()
}

/**
 * Kotlin controller managing the DictationEngine lifecycle, audio feeding,
 * and transcription for the Voice IME and MainActivity.
 */
class VoiceToTextEngine(
    private val bridge: NativeBridgeDelegate = object : NativeBridgeDelegate {},
    private val ioDispatcher: CoroutineDispatcher = Dispatchers.IO
) {
    private var isInitialized: Boolean = false

    /**
     * Initializes the Rust core engine with the provided API key and storage directory.
     */
    suspend fun initialize(apiKey: String, cacheDir: File): Result<Unit> = withContext(ioDispatcher) {
        runCatching {
            if (!cacheDir.exists()) {
                cacheDir.mkdirs()
            }
            val ok = bridge.initEngine(apiKey, cacheDir.absolutePath)
            if (!ok) {
                error("Không thể khởi tạo native engine")
            }
            isInitialized = true
        }
    }

    /**
     * Starts listening and capturing microphone audio.
     */
    suspend fun startListening(): Result<Unit> = withContext(ioDispatcher) {
        runCatching {
            check(isInitialized) { "Engine chưa được khởi tạo" }
            val ok = bridge.startListening()
            if (!ok) {
                error("Không thể bật lắng nghe")
            }
        }
    }

    /**
     * Feeds raw PCM 16-bit audio chunk from AudioRecord.
     */
    fun feedPcmChunk(chunk: ByteArray): Boolean {
        if (!bridge.isListening()) return false
        return bridge.writeAudioChunk(chunk)
    }

    /**
     * Stops listening, preserves audio in 24h buffer, and transcribes.
     */
    suspend fun stopAndTranscribe(): Result<String> = withContext(ioDispatcher) {
        runCatching {
            check(isInitialized) { "Engine chưa được khởi tạo" }
            bridge.stopAndTranscribe() ?: error("Chưa thu được âm thanh")
        }
    }

    /**
     * Re-submits the last audio session's buffer without requiring the user to re-speak.
     */
    suspend fun retryLast(): Result<String> = withContext(ioDispatcher) {
        runCatching {
            check(isInitialized) { "Engine chưa được khởi tạo" }
            bridge.retryLast() ?: error("Chưa thu được âm thanh")
        }
    }

    /**
     * Purges all cached audio buffer files.
     */
    suspend fun purgeCache(): Result<Long> = withContext(ioDispatcher) {
        runCatching {
            check(isInitialized) { "Engine chưa được khởi tạo" }
            bridge.purgeCache()
        }
    }

    /**
     * Checks if engine is actively recording.
     */
    fun isListening(): Boolean = bridge.isListening()

    /**
     * Cancels active audio recording session and resets state.
     */
    fun cancelListening(): Result<Unit> = runCatching {
        bridge.cancelListening()
    }

    /**
     * Retrieves all past transcription history records parsed into domain models.
     */
    suspend fun getHistory(): Result<List<TranscriptionHistoryItem>> = withContext(ioDispatcher) {
        runCatching {
            check(isInitialized) { "Engine chưa được khởi tạo" }
            val json = bridge.getHistoryJson()
                ?: error("Không thể đọc lịch sử phiên âm từ native engine")
            TranscriptionHistoryItem.parseHistoryJson(json)
        }
    }

    /**
     * Retries transcribing a specific past session by ID using preserved audio buffer.
     */
    suspend fun retrySession(sessionId: String): Result<String> = withContext(ioDispatcher) {
        runCatching {
            check(isInitialized) { "Engine chưa được khởi tạo" }
            bridge.retrySession(sessionId) ?: error("Không thể nhận diện lại phiên $sessionId")
        }
    }

    /**
     * Deletes a specific history record and its associated audio file.
     */
    suspend fun deleteHistoryRecord(sessionId: String): Result<Boolean> = withContext(ioDispatcher) {
        runCatching {
            check(isInitialized) { "Engine chưa được khởi tạo" }
            bridge.deleteHistoryRecord(sessionId)
        }
    }

    /**
     * Alias matching Ticket 02 spec for deleteHistoryRecord.
     */
    suspend fun deleteRecord(sessionId: String): Result<Boolean> = deleteHistoryRecord(sessionId)

    /**
     * Clears all transcription history records and deletes associated cached audio files.
     */
    suspend fun clearAllHistory(): Result<Boolean> = withContext(ioDispatcher) {
        runCatching {
            check(isInitialized) { "Engine chưa được khởi tạo" }
            bridge.clearAllHistory()
        }
    }

    /**
     * Shuts down and releases the native engine resources.
     */
    fun destroy() {
        if (isInitialized) {
            runCatching { bridge.destroyEngine() }
        }
        isInitialized = false
    }
}

