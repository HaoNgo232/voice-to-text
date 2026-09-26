package com.voicetotext.android

import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.io.File
import java.io.IOException

/**
 * Fake implementation of [MediaPlayerAdapter] for JVM unit testing.
 */
class FakeMediaPlayerAdapter : MediaPlayerAdapter {
    var currentDataSource: String? = null
    var isPrepared: Boolean = false
    var isPlayingState: Boolean = false
    var isStopped: Boolean = false
    var isReset: Boolean = false
    var isReleased: Boolean = false

    var fakePosition: Int = 1500
    var fakeDuration: Int = 5000

    var completionListener: (() -> Unit)? = null
    var errorListener: ((Int, Int) -> Boolean)? = null

    var throwOnPrepare: Exception? = null
    var throwOnSetDataSource: Exception? = null

    override fun setDataSource(path: String) {
        throwOnSetDataSource?.let { throw it }
        currentDataSource = path
    }

    override fun prepare() {
        throwOnPrepare?.let { throw it }
        isPrepared = true
    }

    override fun start() {
        isPlayingState = true
        isStopped = false
    }

    override fun pause() {
        isPlayingState = false
    }

    override fun stop() {
        isPlayingState = false
        isStopped = true
    }

    override fun reset() {
        isPlayingState = false
        isPrepared = false
        currentDataSource = null
        isReset = true
    }

    override fun release() {
        isReleased = true
    }

    override fun isPlaying(): Boolean = isPlayingState

    override fun getCurrentPosition(): Int = fakePosition

    override fun getDuration(): Int = fakeDuration

    override fun setOnCompletionListener(listener: () -> Unit) {
        completionListener = listener
    }

    override fun setOnErrorListener(listener: (what: Int, extra: Int) -> Boolean) {
        errorListener = listener
    }

    fun triggerCompletion() {
        isPlayingState = false
        completionListener?.invoke()
    }

    fun triggerError(what: Int = 1, extra: Int = -1004): Boolean {
        isPlayingState = false
        return errorListener?.invoke(what, extra) ?: false
    }
}

/**
 * Unit tests for [AudioPreviewPlayer] verifying state transitions, toggle behavior,
 * track switching, error resilience, lifecycle integration, and resource release.
 */
class AudioPreviewPlayerTest {

    private lateinit var fakeAdapter: FakeMediaPlayerAdapter
    private lateinit var player: AudioPreviewPlayer
    private lateinit var tempFile1: File
    private lateinit var tempFile2: File

    @Before
    fun setUp() {
        fakeAdapter = FakeMediaPlayerAdapter()
        player = AudioPreviewPlayer(fakeAdapter)
        tempFile1 = File.createTempFile("test_audio_1", ".wav").apply {
            writeBytes(ByteArray(1024))
        }
        tempFile2 = File.createTempFile("test_audio_2", ".wav").apply {
            writeBytes(ByteArray(1024))
        }
    }

    @After
    fun tearDown() {
        player.release()
        tempFile1.delete()
        tempFile2.delete()
    }

    @Test
    fun testInitialStateIsIdle() {
        assertEquals(PlaybackState.Idle, player.currentState)
        assertFalse(player.isPlaying)
        assertNull(player.currentAudioBufferPath)
    }

    @Test
    fun testSuccessfulPlayTransitionsToPlaying() {
        var observedState: PlaybackState? = null
        player.setOnStateChangedListener { observedState = it }

        val success = player.play(tempFile1.absolutePath)
        assertTrue(success)
        assertTrue(player.isPlaying)

        val playingState = player.currentState as PlaybackState.Playing
        assertEquals(tempFile1.absolutePath, playingState.audioBufferPath)
        assertEquals(fakeAdapter.getCurrentPosition(), playingState.positionMs)
        assertEquals(fakeAdapter.getDuration(), playingState.durationMs)
        assertEquals(playingState, observedState)
        assertEquals(tempFile1.absolutePath, player.currentAudioBufferPath)
    }

    @Test
    fun testTrackCompletionTransitionsToCompletedAndFiresCallback() {
        var completedPath: String? = null
        player.setOnCompletionListener { completedPath = it }

        player.play(tempFile1.absolutePath)
        assertTrue(player.isPlaying)

        fakeAdapter.triggerCompletion()

        assertFalse(player.isPlaying)
        val completedState = player.currentState as PlaybackState.Completed
        assertEquals(tempFile1.absolutePath, completedState.audioBufferPath)
        assertEquals(tempFile1.absolutePath, completedPath)
    }

    @Test
    fun testTogglePlayPauseAndResumeOnSameBuffer() {
        // First toggle: starts playing
        val started = player.toggle(tempFile1.absolutePath)
        assertTrue(started)
        assertTrue(player.isPlaying)

        // Second toggle on same buffer: pauses
        val paused = player.toggle(tempFile1.absolutePath)
        assertTrue(paused)
        assertFalse(player.isPlaying)
        assertTrue(player.currentState is PlaybackState.Paused)

        // Third toggle on same buffer: resumes
        val resumed = player.toggle(tempFile1.absolutePath)
        assertTrue(resumed)
        assertTrue(player.isPlaying)
        assertTrue(player.currentState is PlaybackState.Playing)
    }

    @Test
    fun testExplicitPauseAndResume() {
        player.play(tempFile1.absolutePath)
        assertTrue(player.isPlaying)

        player.pause()
        assertFalse(player.isPlaying)
        assertTrue(player.currentState is PlaybackState.Paused)

        player.resume()
        assertTrue(player.isPlaying)
        assertTrue(player.currentState is PlaybackState.Playing)
    }

    @Test
    fun testSwitchingTracksStopsPreviousAndStartsNew() {
        player.play(tempFile1.absolutePath)
        assertEquals(tempFile1.absolutePath, player.currentAudioBufferPath)

        player.play(tempFile2.absolutePath)
        assertTrue(player.isPlaying)
        assertEquals(tempFile2.absolutePath, player.currentAudioBufferPath)
        assertEquals(tempFile2.absolutePath, fakeAdapter.currentDataSource)
    }

    @Test
    fun testMissingFileFailsGracefullyWithStateError() {
        val nonExistentPath = "/path/to/missing_audio_buffer.wav"
        val success = player.play(nonExistentPath)

        assertFalse(success)
        assertFalse(player.isPlaying)
        val errorState = player.currentState as PlaybackState.Error
        assertTrue(errorState.message.contains("không tồn tại"))
    }

    @Test
    fun testMediaPlayerErrorTransitionsToErrorState() {
        player.play(tempFile1.absolutePath)
        assertTrue(player.isPlaying)

        val handled = fakeAdapter.triggerError(what = 1, extra = -1004)
        assertTrue(handled)
        assertFalse(player.isPlaying)
        val errorState = player.currentState as PlaybackState.Error
        assertTrue(errorState.message.contains("Lỗi phát âm thanh"))
    }

    @Test
    fun testLifecycleStopPausesPlayback() {
        player.play(tempFile1.absolutePath)
        assertTrue(player.isPlaying)

        val dummyOwner = object : LifecycleOwner {
            override val lifecycle: Lifecycle get() = throw UnsupportedOperationException()
        }

        player.onStop(dummyOwner)
        assertFalse(player.isPlaying)
        assertTrue(player.currentState is PlaybackState.Paused)
    }

    @Test
    fun testLifecycleDestroyReleasesResources() {
        player.play(tempFile1.absolutePath)
        assertTrue(player.isPlaying)

        val dummyOwner = object : LifecycleOwner {
            override val lifecycle: Lifecycle get() = throw UnsupportedOperationException()
        }

        player.onDestroy(dummyOwner)
        assertTrue(fakeAdapter.isReleased)
        assertEquals(PlaybackState.Idle, player.currentState)
    }

    @Test
    fun testExplicitReleaseAndClose() {
        player.play(tempFile1.absolutePath)
        player.close()

        assertTrue(fakeAdapter.isReleased)
        assertEquals(PlaybackState.Idle, player.currentState)
    }
}
