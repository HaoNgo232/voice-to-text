package com.voicetotext.android

import android.media.MediaPlayer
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
    fun setOnCompletionListener(listener: () -> Unit)
    fun setOnErrorListener(listener: (what: Int, extra: Int) -> Boolean)
}

/**
 * Default implementation of [MediaPlayerAdapter] delegating directly to [android.media.MediaPlayer].
 */
open class DefaultMediaPlayerAdapter(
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

    override fun setOnCompletionListener(listener: () -> Unit) {
        player.setOnCompletionListener { listener() }
    }

    override fun setOnErrorListener(listener: (what: Int, extra: Int) -> Boolean) {
        player.setOnErrorListener { _, what, extra -> listener(what, extra) }
    }
}

/**
 * Represents the observable state of [AudioPreviewPlayer].
 */
sealed class PlaybackState {
    data object Idle : PlaybackState()
    data class Playing(val filePath: String) : PlaybackState()
    data class Paused(val filePath: String) : PlaybackState()
    data class Error(val message: String) : PlaybackState()
}

/**
 * Safe, lifecycle-aware audio playback controller encapsulating Android's [MediaPlayer].
 *
 * Handles playing 16kHz WAV audio buffers from dictation history, manages playback state
 * transitions, provides toggle play/pause behavior, and safely releases resources.
 */
class AudioPreviewPlayer(
    private val playerAdapter: MediaPlayerAdapter = DefaultMediaPlayerAdapter()
) {
    var currentState: PlaybackState = PlaybackState.Idle
        private set

    val state: PlaybackState
        get() = currentState

    val isPlaying: Boolean
        get() = currentState is PlaybackState.Playing

    val isPaused: Boolean
        get() = currentState is PlaybackState.Paused

    private var stateChangedListener: ((PlaybackState) -> Unit)? = null
    private var isReleased: Boolean = false

    init {
        playerAdapter.setOnCompletionListener {
            try {
                playerAdapter.reset()
            } catch (_: Exception) {}
            transitionTo(PlaybackState.Idle)
        }

        playerAdapter.setOnErrorListener { what, extra ->
            try {
                playerAdapter.reset()
            } catch (_: Exception) {}
            transitionTo(PlaybackState.Error("Lỗi phát âm thanh (mã: $what, $extra)"))
            true
        }
    }

    /**
     * Registers a listener to observe playback state transitions.
     */
    fun setOnStateChangedListener(listener: ((PlaybackState) -> Unit)?) {
        this.stateChangedListener = listener
    }

    /**
     * Plays the audio buffer at [filePath].
     *
     * - Verifies that the file exists on disk. If missing, transitions to [PlaybackState.Error] and returns false.
     * - If currently playing the SAME file, toggles to paused state.
     * - If currently paused on the SAME file, resumes playback.
     * - If playing a different file, cleanly stops previous playback first.
     * - Prepares and starts playback, transitioning to [PlaybackState.Playing].
     */
    @Synchronized
    fun play(filePath: String): Boolean {
        if (isReleased) {
            return false
        }

        if (!File(filePath).exists()) {
            transitionTo(PlaybackState.Error("Tệp âm thanh không tồn tại"))
            return false
        }

        val current = currentState
        if (current is PlaybackState.Playing && current.filePath == filePath) {
            pause()
            return true
        }

        if (current is PlaybackState.Paused && current.filePath == filePath) {
            resume()
            return true
        }

        if (current is PlaybackState.Playing || current is PlaybackState.Paused) {
            try {
                if (playerAdapter.isPlaying()) {
                    playerAdapter.stop()
                }
            } catch (_: Exception) {}
        }

        return try {
            playerAdapter.reset()
            playerAdapter.setDataSource(filePath)
            playerAdapter.prepare()
            playerAdapter.start()
            transitionTo(PlaybackState.Playing(filePath))
            true
        } catch (e: Exception) {
            try {
                playerAdapter.reset()
            } catch (_: Exception) {}
            transitionTo(PlaybackState.Error(e.message ?: "Không thể phát tệp âm thanh"))
            false
        }
    }

    /**
     * Pauses playback if currently playing, transitioning to [PlaybackState.Paused].
     */
    @Synchronized
    fun pause() {
        if (isReleased) return

        val current = currentState
        if (current is PlaybackState.Playing) {
            try {
                playerAdapter.pause()
                transitionTo(PlaybackState.Paused(current.filePath))
            } catch (e: Exception) {
                transitionTo(PlaybackState.Error(e.message ?: "Lỗi tạm dừng phát âm thanh"))
            }
        }
    }

    /**
     * Resumes playback if currently paused, transitioning to [PlaybackState.Playing].
     */
    @Synchronized
    fun resume() {
        if (isReleased) return

        val current = currentState
        if (current is PlaybackState.Paused) {
            try {
                playerAdapter.start()
                transitionTo(PlaybackState.Playing(current.filePath))
            } catch (e: Exception) {
                transitionTo(PlaybackState.Error(e.message ?: "Lỗi tiếp tục phát âm thanh"))
            }
        }
    }

    /**
     * Stops playback cleanly, resets player adapter, and transitions to [PlaybackState.Idle].
     */
    @Synchronized
    fun stop() {
        if (isReleased) return

        try {
            if (playerAdapter.isPlaying()) {
                playerAdapter.stop()
            }
        } catch (_: Exception) {}

        try {
            playerAdapter.reset()
        } catch (_: Exception) {}

        transitionTo(PlaybackState.Idle)
    }

    /**
     * Releases underlying player resources cleanly and resets listeners.
     */
    @Synchronized
    fun release() {
        if (isReleased) return
        isReleased = true

        try {
            if (playerAdapter.isPlaying()) {
                playerAdapter.stop()
            }
        } catch (_: Exception) {}

        try {
            playerAdapter.reset()
        } catch (_: Exception) {}

        try {
            playerAdapter.release()
        } catch (_: Exception) {}

        stateChangedListener = null
        currentState = PlaybackState.Idle
    }

    private fun transitionTo(newState: PlaybackState) {
        currentState = newState
        stateChangedListener?.invoke(newState)
    }
}
