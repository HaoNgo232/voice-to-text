package com.voicetotext.android

import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.withContext
import java.io.File

/**
 * High-level state representing the Dictation Session lifecycle on Android.
 */
sealed class EngineState {
    object Idle : EngineState()
    object Listening : EngineState()
    object Transcribing : EngineState()
    data class Success(val transcript: String) : EngineState()
    data class Error(val message: String, val canRetry: Boolean) : EngineState()
}

/**
 * Interface abstracting the native bridge calls to enable 100% hermetic unit testing
 * without requiring the compiled C-ABI .so file in local JUnit tests.
 */
interface NativeBridgeDelegate {
    fun initEngine(apiKey: String, cacheDir: String): Boolean
    fun startListening(): Boolean
    fun writeAudioChunk(pcmBytes: ByteArray): Boolean
    fun stopAndTranscribe(): String?
    fun retryLast(): String?
    fun purgeCache(): Long
    fun isListening(): Boolean
    fun destroyEngine()
}

/**
 * Default implementation forwarding directly to `VoiceToTextBridge` JNI methods.
 */
class DefaultNativeBridgeDelegate : NativeBridgeDelegate {
    override fun initEngine(apiKey: String, cacheDir: String) = VoiceToTextBridge.initEngine(apiKey, cacheDir)
    override fun startListening() = VoiceToTextBridge.startListening()
    override fun writeAudioChunk(pcmBytes: ByteArray) = VoiceToTextBridge.writeAudioChunk(pcmBytes)
    override fun stopAndTranscribe() = VoiceToTextBridge.stopAndTranscribe()
    override fun retryLast() = VoiceToTextBridge.retryLast()
    override fun purgeCache() = VoiceToTextBridge.purgeCache()
    override fun isListening() = VoiceToTextBridge.isListening()
    override fun destroyEngine() = VoiceToTextBridge.destroyEngine()
}

/**
 * Kotlin controller managing the DictationEngine lifecycle, audio feeding,
 * and state transitions for the Voice IME and MainActivity.
 */
class VoiceToTextEngine(
    private val bridge: NativeBridgeDelegate = DefaultNativeBridgeDelegate(),
    private val ioDispatcher: CoroutineDispatcher = Dispatchers.IO
) {
    private val _state = MutableStateFlow<EngineState>(EngineState.Idle)
    val state: StateFlow<EngineState> = _state.asStateFlow()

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
                error("Native initEngine returned false")
            }
            isInitialized = true
            _state.value = EngineState.Idle
        }
    }

    /**
     * Starts listening and capturing microphone audio.
     */
    suspend fun startListening(): Result<Unit> = withContext(ioDispatcher) {
        runCatching {
            check(isInitialized) { "Engine not initialized. Call initialize() first." }
            val ok = bridge.startListening()
            if (!ok) {
                error("Failed to start listening in native engine")
            }
            _state.value = EngineState.Listening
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
            check(isInitialized) { "Engine not initialized" }
            _state.value = EngineState.Transcribing
            val transcript = bridge.stopAndTranscribe()
                ?: error("Native stopAndTranscribe returned null or threw an error")
            _state.value = EngineState.Success(transcript)
            transcript
        }.onFailure { ex ->
            _state.value = EngineState.Error(ex.message ?: "Transcription failed", canRetry = true)
        }
    }

    /**
     * Re-submits the last audio session's buffer without requiring the user to re-speak.
     */
    suspend fun retryLast(): Result<String> = withContext(ioDispatcher) {
        runCatching {
            check(isInitialized) { "Engine not initialized" }
            _state.value = EngineState.Transcribing
            val transcript = bridge.retryLast()
                ?: error("Native retryLast returned null or threw an error")
            _state.value = EngineState.Success(transcript)
            transcript
        }.onFailure { ex ->
            _state.value = EngineState.Error(ex.message ?: "Retry failed", canRetry = true)
        }
    }

    /**
     * Purges all cached audio buffer files.
     */
    suspend fun purgeCache(): Result<Long> = withContext(ioDispatcher) {
        runCatching {
            check(isInitialized) { "Engine not initialized" }
            bridge.purgeCache()
        }
    }

    /**
     * Checks if engine is actively recording.
     */
    fun isListening(): Boolean = bridge.isListening()

    /**
     * Shuts down and releases the native engine resources.
     */
    fun destroy() {
        bridge.destroyEngine()
        isInitialized = false
        _state.value = EngineState.Idle
    }
}
