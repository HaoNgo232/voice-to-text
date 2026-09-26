package com.voicetotext.android

import android.media.MediaPlayer
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import java.io.File

/**
 * Abstraction seam around Android's [MediaPlayer] enabling hermetic unit testing
 * on JVM without native media dependencies.
 */
interface MediaPlayerAdapter {
    fun setDataSource(path: String)
    fun prepare()
    fun start()
    fun pause()
    fun stop()
    fun reset()
    fun release()
    fun isPlaying(): Boolean
    fun getCurrentPosition(): Int
    fun getDuration(): Int
    fun setOnCompletionListener(listener: () -> Unit)
    fun setOnErrorListener(listener: (what: Int, extra: Int) -> Boolean)
}

/**
 * Default implementation of [MediaPlayerAdapter] delegating directly to [android.media.MediaPlayer].
 */
class DefaultMediaPlayerAdapter(
    private val player: MediaPlayer = MediaPlayer()
) : MediaPlayerAdapter {
    override fun setDataSource(path: String) {
        player.setDataSource(path)
    }

    override fun prepare() {
        player.prepare()
    }

    override fun start() {
        player.start()
    }

    override fun pause() {
        player.pause()
    }

    override fun stop() {
        player.stop()
    }

    override fun reset() {
        player.reset()
    }

    override fun release() {
        player.release()
    }

    override fun isPlaying(): Boolean {
        return try {
            player.isPlaying
        } catch (_: Exception) {
            false
        }
    }

    override fun getCurrentPosition(): Int {
        return try {
            player.currentPosition
        } catch (_: Exception) {
            0
        }
    }

    override fun getDuration(): Int {
        return try {
            player.duration
        } catch (_: Exception) {
            0
        }
    }

    override fun setOnCompletionListener(listener: () -> Unit) {
        player.setOnCompletionListener { listener() }
    }

    override fun setOnErrorListener(listener: (what: Int, extra: Int) -> Boolean) {
        player.setOnErrorListener { _, what, extra -> listener(what, extra) }
    }
}

/**
 * Observable terminal and intermediate states of [AudioPreviewPlayer].
 */
sealed class PlaybackState {
    data object Idle : PlaybackState()
    data class Playing(val audioBufferPath: String, val positionMs: Int = 0, val durationMs: Int = 0) : PlaybackState()
    data class Paused(val audioBufferPath: String, val positionMs: Int = 0, val durationMs: Int = 0) : PlaybackState()
    data class Completed(val audioBufferPath: String) : PlaybackState()
    data class Error(val message: String) : PlaybackState()
}

/**
 * Safe, lifecycle-aware audio playback controller encapsulating Android's [MediaPlayer].
 *
 * Handles playing 16kHz WAV audio buffers from dictation history, manages playback state
 * transitions (idle, playing, paused, completed, error), and cleans up resources via
 * [DefaultLifecycleObserver] or explicit [release].
 */
class AudioPreviewPlayer(
    private val playerAdapter: MediaPlayerAdapter = DefaultMediaPlayerAdapter()
) : DefaultLifecycleObserver, AutoCloseable {

    var currentState: PlaybackState = PlaybackState.Idle
        private set

    val isPlaying: Boolean
        get() = currentState is PlaybackState.Playing

    val currentAudioBufferPath: String?
        get() = when (val s = currentState) {
            is PlaybackState.Playing -> s.audioBufferPath
            is PlaybackState.Paused -> s.audioBufferPath
            is PlaybackState.Completed -> s.audioBufferPath
            else -> null
        }

    val currentPositionMs: Int
        get() = playerAdapter.getCurrentPosition()

    val durationMs: Int
        get() = playerAdapter.getDuration()

    private var onStateChangedListener: ((PlaybackState) -> Unit)? = null
    private var onCompletionListener: ((String) -> Unit)? = null

    init {
        playerAdapter.setOnCompletionListener {
            val finishedPath = currentAudioBufferPath ?: ""
            safelyReset()
            transitionTo(PlaybackState.Completed(finishedPath))
            onCompletionListener?.invoke(finishedPath)
        }

        playerAdapter.setOnErrorListener { what, extra ->
            safelyReset()
            val errorMsg = "Lỗi phát âm thanh (mã: $what, chi tiết: $extra)"
            transitionTo(PlaybackState.Error(errorMsg))
            true
        }
    }

    /**
     * Sets a reactive listener for playback state changes.
     */
    fun setOnStateChangedListener(listener: ((PlaybackState) -> Unit)?) {
        this.onStateChangedListener = listener
    }

    /**
     * Sets a callback invoked specifically when an audio buffer finishes playing to the end.
     */
    fun setOnCompletionListener(listener: ((String) -> Unit)?) {
        this.onCompletionListener = listener
    }

    /**
     * Plays the specified audio buffer from the start.
     * If another audio buffer is active, stops it first.
     *
     * @param audioBufferPath absolute file path to the audio buffer WAV file.
     * @return true if playback started successfully, false otherwise.
     */
    fun play(audioBufferPath: String): Boolean {
        if (audioBufferPath.isBlank()) {
            safelyReset()
            transitionTo(PlaybackState.Error("Đường dẫn audio buffer không hợp lệ"))
            return false
        }

        val file = File(audioBufferPath)
        if (!file.exists() || file.length() == 0L) {
            safelyReset()
            transitionTo(PlaybackState.Error("Tệp âm thanh không tồn tại hoặc rỗng"))
            return false
        }

        return try {
            safelyReset()
            playerAdapter.setDataSource(audioBufferPath)
            playerAdapter.prepare()
            playerAdapter.start()
            val duration = playerAdapter.getDuration()
            val position = playerAdapter.getCurrentPosition()
            transitionTo(PlaybackState.Playing(audioBufferPath, position, duration))
            true
        } catch (e: Exception) {
            safelyReset()
            transitionTo(PlaybackState.Error("Không thể phát âm thanh: ${e.message ?: "lỗi hệ thống"}"))
            false
        }
    }

    /**
     * Toggles between play and pause for the given audio buffer:
     * - If currently playing the same buffer -> pauses.
     * - If currently paused on the same buffer -> resumes.
     * - If completed or different buffer -> plays from the start.
     */
    fun toggle(audioBufferPath: String): Boolean {
        return when (val state = currentState) {
            is PlaybackState.Playing -> {
                if (state.audioBufferPath == audioBufferPath) {
                    pause()
                    true
                } else {
                    play(audioBufferPath)
                }
            }
            is PlaybackState.Paused -> {
                if (state.audioBufferPath == audioBufferPath) {
                    resume()
                    true
                } else {
                    play(audioBufferPath)
                }
            }
            else -> play(audioBufferPath)
        }
    }

    /**
     * Pauses currently active audio playback.
     */
    fun pause() {
        val playingState = currentState as? PlaybackState.Playing ?: return
        try {
            if (playerAdapter.isPlaying()) {
                playerAdapter.pause()
            }
            val pos = playerAdapter.getCurrentPosition()
            val dur = playerAdapter.getDuration()
            transitionTo(PlaybackState.Paused(playingState.audioBufferPath, pos, dur))
        } catch (e: Exception) {
            safelyReset()
            transitionTo(PlaybackState.Error("Không thể tạm dừng: ${e.message}"))
        }
    }

    /**
     * Resumes playback if currently paused.
     */
    fun resume() {
        val pausedState = currentState as? PlaybackState.Paused ?: return
        try {
            playerAdapter.start()
            val pos = playerAdapter.getCurrentPosition()
            val dur = playerAdapter.getDuration()
            transitionTo(PlaybackState.Playing(pausedState.audioBufferPath, pos, dur))
        } catch (e: Exception) {
            safelyReset()
            transitionTo(PlaybackState.Error("Không thể tiếp tục phát: ${e.message}"))
        }
    }

    /**
     * Stops audio playback and resets the player to Idle.
     */
    fun stop() {
        safelyReset()
        transitionTo(PlaybackState.Idle)
    }

    /**
     * Releases underlying media resources and detaches listeners.
     */
    fun release() {
        stop()
        try {
            playerAdapter.release()
        } catch (_: Exception) {}
        onStateChangedListener = null
        onCompletionListener = null
    }

    override fun close() {
        release()
    }

    // --- Android Lifecycle Integration ---

    override fun onStop(owner: LifecycleOwner) {
        if (isPlaying) {
            pause()
        }
    }

    override fun onDestroy(owner: LifecycleOwner) {
        release()
    }

    private fun safelyReset() {
        try {
            if (playerAdapter.isPlaying()) {
                playerAdapter.stop()
            }
        } catch (_: Exception) {}
        try {
            playerAdapter.reset()
        } catch (_: Exception) {}
    }

    private fun transitionTo(newState: PlaybackState) {
        currentState = newState
        onStateChangedListener?.invoke(newState)
    }
}
