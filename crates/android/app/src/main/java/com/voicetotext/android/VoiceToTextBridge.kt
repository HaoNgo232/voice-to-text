package com.voicetotext.android

import android.util.Log

/**
 * Low-level JNI bridge connecting Android Kotlin to the Rust `voice_to_text_core` shared library.
 *
 * Exposes core dictation engine lifecycle:
 * - initEngine: configures API key and persistent cache storage.
 * - startListening: begins audio recording session.
 * - writeAudioChunk: streams raw 16kHz mono PCM bytes from AudioRecord.
 * - stopAndTranscribe: stops capture, saves to 24h disk buffer, and invokes Groq Whisper cloud STT.
 * - retryLast: re-submits preserved session buffer with zero re-speaking.
 * - purgeCache: cleans up all cached audio buffers.
 */
object VoiceToTextBridge {
    private const val TAG = "VoiceToTextBridge"
    private const val LIB_NAME = "voice_to_text_core"

    @Volatile
    var isLibraryLoaded: Boolean = false
        private set

    init {
        try {
            try {
                System.loadLibrary("c++_shared")
            } catch (e: Throwable) {
                Log.d(TAG, "libc++_shared pre-load notice: ${e.message}")
            }
            System.loadLibrary(LIB_NAME)
            isLibraryLoaded = true
            Log.i(TAG, "Successfully loaded native library $LIB_NAME")
        } catch (e: UnsatisfiedLinkError) {
            Log.w(TAG, "Could not load native library $LIB_NAME (expected in host JVM tests): ${e.message}")
            isLibraryLoaded = false
        }
    }

    /**
     * Initializes the Rust DictationEngine rooted at the specified cache directory.
     *
     * @param apiKey Groq API key or "mock"/"test" for hermetic testing.
     * @param cacheDir Absolute path to the local disk buffer directory.
     * @return true if successfully initialized.
     */
    @JvmStatic
    external fun initEngine(apiKey: String, cacheDir: String): Boolean

    /**
     * Initializes the Rust DictationEngine with specified STT provider and optional model.
     *
     * @param provider "groq" or "gemini".
     * @param apiKey API key for the chosen provider.
     * @param model Model identifier (e.g. "gemini-3.8-flash" or "gemini-3.5-flash-lite"), or null for default.
     * @param cacheDir Absolute path to the local disk buffer directory.
     * @return true if successfully initialized.
     */
    @JvmStatic
    external fun initEngineWithProvider(
        provider: String,
        apiKey: String,
        model: String?,
        cacheDir: String
    ): Boolean

    /**
     * Verifies API credentials and connectivity for the specified provider ("groq" or "gemini")
     * without starting an audio recording session.
     *
     * @param provider "groq" or "gemini".
     * @param apiKey API key to verify.
     * @return true if valid and reachable; throws IllegalStateException on failure.
     */
    @JvmStatic
    external fun testConnection(provider: String, apiKey: String): Boolean

    /**
     * Verifies API credentials and connectivity for Groq Whisper without starting an audio session.
     *
     * @param apiKey Groq API key to verify.
     * @return true if valid and reachable; throws IllegalStateException on failure.
     */
    @JvmStatic
    external fun testGroqConnection(apiKey: String): Boolean

    /**
     * Verifies API credentials and connectivity for Google Gemini without starting an audio session.
     *
     * @param apiKey Gemini API key to verify.
     * @return true if valid and reachable; throws IllegalStateException on failure.
     */
    @JvmStatic
    external fun testGeminiConnection(apiKey: String): Boolean

    /**
     * Starts listening and preparing the audio stream buffer.
     * @return true if listening started successfully.
     */
    @JvmStatic
    external fun startListening(): Boolean

    /**
     * Feeds raw PCM 16-bit audio bytes (from AudioRecord) into the active session buffer.
     * @param pcmBytes raw 16-bit little-endian mono PCM samples.
     * @return true if written successfully.
     */
    @JvmStatic
    external fun writeAudioChunk(pcmBytes: ByteArray): Boolean

    /**
     * Finalizes audio capture, commits to disk buffer, and requests speech recognition.
     * @return Transcribed text or throws/returns null on error.
     */
    @JvmStatic
    external fun stopAndTranscribe(): String?

    /**
     * Re-sends the last audio session's buffer without requiring the user to re-speak.
     * @return Transcribed text or throws/returns null on error.
     */
    @JvmStatic
    external fun retryLast(): String?

    /**
     * Immediately purges cached audio buffer files while preserving text transcript history.
     * @return Total number of bytes reclaimed.
     */
    @JvmStatic
    external fun purgeCache(): Long

    /**
     * Returns true if audio recording is currently active.
     */
    @JvmStatic
    external fun isListening(): Boolean

    /**
     * Cancels active audio recording session immediately and discards any buffered audio.
     * @return true if cancelled or was already idle.
     */
    @JvmStatic
    external fun cancelListening(): Boolean

    /**
     * Cleans up the active engine and frees resources.
     */
    @JvmStatic
    external fun destroyEngine()

    /**
     * Returns all past transcription history records formatted as a JSON string.
     * @return JSON string of history records, or null on error.
     */
    @JvmStatic
    external fun getHistoryJson(): String?

    /**
     * Retries transcribing a specific past session by ID without re-speaking.
     * @param sessionId Session ID to re-transcribe.
     * @return Transcribed text or throws/returns null on error.
     */
    @JvmStatic
    external fun retrySession(sessionId: String): String?

    /**
     * Deletes a specific history record and its associated cached audio file.
     * @param sessionId Session ID to delete.
     * @return true if deleted, false if not found.
     */
    @JvmStatic
    external fun deleteHistoryRecord(sessionId: String): Boolean

    /**
     * Clears all transcription history records and deletes associated cached audio files.
     * @return true if cleared successfully.
     */
    @JvmStatic
    external fun clearAllHistory(): Boolean
}
