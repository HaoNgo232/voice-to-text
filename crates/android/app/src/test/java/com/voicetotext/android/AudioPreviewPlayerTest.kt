package com.voicetotext.android

import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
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
 * track switching, error resilience, and resource release.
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
        tempFile1 = File.createTempFile("test_audio_1", ".wav")
        tempFile2 = File.createTempFile("test_audio_2", ".wav")
        tempFile1.writeBytes(ByteArray(100))
        tempFile2.writeBytes(ByteArray(100))
    }

    @After
    fun tearDown() {
        player.release()
        if (tempFile1.exists()) tempFile1.delete()
        if (tempFile2.exists()) tempFile2.delete()
    }

    @Test
    fun testInitialStateIsIdle() {
        assertEquals(PlaybackState.Idle, player.currentState)
        assertEquals(PlaybackState.Idle, player.state)
        assertFalse(player.isPlaying)
        assertFalse(player.isPaused)
    }

    @Test
    fun testPlaybackValidFileAndCompletion() {
        val stateTransitions = mutableListOf<PlaybackState>()
        player.setOnStateChangedListener { stateTransitions.add(it) }

        val success = player.play(tempFile1.absolutePath)
        assertTrue(success)
        assertTrue(player.isPlaying)
        assertFalse(player.isPaused)
        assertEquals(PlaybackState.Playing(tempFile1.absolutePath), player.currentState)
        assertEquals(tempFile1.absolutePath, fakeAdapter.currentDataSource)
        assertTrue(fakeAdapter.isPrepared)
        assertTrue(fakeAdapter.isPlaying())

        // Trigger track completion
        fakeAdapter.triggerCompletion()
        assertEquals(PlaybackState.Idle, player.currentState)
        assertFalse(player.isPlaying)
        assertFalse(player.isPaused)

        assertEquals(2, stateTransitions.size)
        assertEquals(PlaybackState.Playing(tempFile1.absolutePath), stateTransitions[0])
        assertEquals(PlaybackState.Idle, stateTransitions[1])
    }

    @Test
    fun testTogglePlayPauseOnSameFile() {
        // 1. Initial play -> Playing
        val success1 = player.play(tempFile1.absolutePath)
        assertTrue(success1)
        assertTrue(player.isPlaying)
        assertFalse(player.isPaused)
        assertEquals(PlaybackState.Playing(tempFile1.absolutePath), player.currentState)

        // 2. Play same file again -> Toggles to Paused
        val success2 = player.play(tempFile1.absolutePath)
        assertTrue(success2)
        assertFalse(player.isPlaying)
        assertTrue(player.isPaused)
        assertEquals(PlaybackState.Paused(tempFile1.absolutePath), player.currentState)
        assertFalse(fakeAdapter.isPlaying())

        // 3. Play same file while paused -> Resumes to Playing
        val success3 = player.play(tempFile1.absolutePath)
        assertTrue(success3)
        assertTrue(player.isPlaying)
        assertFalse(player.isPaused)
        assertEquals(PlaybackState.Playing(tempFile1.absolutePath), player.currentState)
        assertTrue(fakeAdapter.isPlaying())
    }

    @Test
    fun testExplicitPauseAndResume() {
        player.play(tempFile1.absolutePath)
        assertTrue(player.isPlaying)

        player.pause()
        assertFalse(player.isPlaying)
        assertTrue(player.isPaused)
        assertEquals(PlaybackState.Paused(tempFile1.absolutePath), player.currentState)

        player.resume()
        assertTrue(player.isPlaying)
        assertFalse(player.isPaused)
        assertEquals(PlaybackState.Playing(tempFile1.absolutePath), player.currentState)
    }

    @Test
    fun testSwitchingTracksStopsPreviousAndStartsNew() {
        // Start track 1
        player.play(tempFile1.absolutePath)
        assertEquals(PlaybackState.Playing(tempFile1.absolutePath), player.currentState)
        assertEquals(tempFile1.absolutePath, fakeAdapter.currentDataSource)

        // Switch to track 2
        val success = player.play(tempFile2.absolutePath)
        assertTrue(success)
        assertEquals(PlaybackState.Playing(tempFile2.absolutePath), player.currentState)
        assertEquals(tempFile2.absolutePath, fakeAdapter.currentDataSource)
        assertTrue(player.isPlaying)
    }

    @Test
    fun testMissingFileReturnsFalseAndEmitsErrorState() {
        val nonExistentPath = File(tempFile1.parentFile, "non_existent_${System.currentTimeMillis()}.wav").absolutePath
        val stateTransitions = mutableListOf<PlaybackState>()
        player.setOnStateChangedListener { stateTransitions.add(it) }

        val success = player.play(nonExistentPath)
        assertFalse(success)
        assertFalse(player.isPlaying)
        assertTrue(player.currentState is PlaybackState.Error)
        val error = player.currentState as PlaybackState.Error
        assertTrue(error.message.contains("không tồn tại"))

        assertEquals(1, stateTransitions.size)
        assertEquals(error, stateTransitions[0])
    }

    @Test
    fun testMediaPlayerErrorCallbackTransitionsToErrorCleanly() {
        player.play(tempFile1.absolutePath)
        assertTrue(player.isPlaying)

        val handled = fakeAdapter.triggerError(what = 1, extra = -1004)
        assertTrue(handled)
        assertFalse(player.isPlaying)
        assertTrue(player.currentState is PlaybackState.Error)
        val error = player.currentState as PlaybackState.Error
        assertTrue(error.message.contains("Lỗi phát âm thanh"))
        assertTrue(fakeAdapter.isReset)
    }

    @Test
    fun testReleaseReleasesResources() {
        player.play(tempFile1.absolutePath)
        assertTrue(player.isPlaying)

        player.release()
        assertTrue(fakeAdapter.isReleased)
        assertEquals(PlaybackState.Idle, player.currentState)
        assertFalse(player.isPlaying)

        // Subsequent play call returns false safely
        val success = player.play(tempFile1.absolutePath)
        assertFalse(success)
    }

    @Test
    fun testStopResetsPlayerToIdle() {
        player.play(tempFile1.absolutePath)
        assertTrue(player.isPlaying)

        player.stop()
        assertEquals(PlaybackState.Idle, player.currentState)
        assertFalse(player.isPlaying)
        assertFalse(player.isPaused)
        assertTrue(fakeAdapter.isReset)
    }

    @Test
    fun testPrepareExceptionHandledGracefully() {
        fakeAdapter.throwOnPrepare = IOException("I/O error during prepare")

        val success = player.play(tempFile1.absolutePath)
        assertFalse(success)
        assertFalse(player.isPlaying)
        assertTrue(player.currentState is PlaybackState.Error)
        val error = player.currentState as PlaybackState.Error
        assertTrue(error.message.contains("I/O error during prepare"))
    }
}
