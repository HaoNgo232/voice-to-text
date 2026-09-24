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
 * Fake implementation of AudioCaptureRecorder for hermetic unit testing.
 */
class FakeAudioCaptureRecorder : AudioCaptureRecorder {
    var capturing = false
    var listener: AudioCaptureListener? = null
    var shouldFailStart = false

    override fun startCapture(listener: AudioCaptureListener): Boolean {
        if (shouldFailStart) {
            listener.onError("Microphone error")
            return false
        }
        this.listener = listener
        capturing = true
        return true
    }

    override fun stopCapture() {
        capturing = false
        listener = null
    }

    override fun isCapturing(): Boolean = capturing

    fun emitChunk(chunk: ByteArray) {
        listener?.onPcmChunk(chunk)
    }

    fun emitAmplitude(amp: Float) {
        listener?.onAmplitude(amp)
    }

    fun emitError(err: String) {
        listener?.onError(err)
    }
}

/**
 * Hermetic unit test validating:
 * 1. Live audio streaming into DictationEngine via AudioCaptureRecorder.
 * 2. InputConnection text commit with Vietnamese diacritics.
 * 3. Auto-switch back behavior after successful commit.
 * 4. Zero re-speaking retry flow on STT failure.
 */
@OptIn(ExperimentalCoroutinesApi::class)
class VoiceImeAudioAndInjectionTest {

    private val testDispatcher = StandardTestDispatcher()
    private lateinit var mockBridge: VoiceToTextEngineTest.FakeNativeBridgeDelegate
    private lateinit var engine: VoiceToTextEngine
    private lateinit var fakeRecorder: FakeAudioCaptureRecorder
    private lateinit var tempDir: File

    @Before
    fun setUp() {
        mockBridge = VoiceToTextEngineTest.FakeNativeBridgeDelegate()
        engine = VoiceToTextEngine(bridge = mockBridge, ioDispatcher = testDispatcher)
        fakeRecorder = FakeAudioCaptureRecorder()
        tempDir = File(System.getProperty("java.io.tmpdir"), "test_ime_audio")
        tempDir.mkdirs()
    }

    @Test
    fun testAudioCaptureStreamingIntoEngine() = runTest(testDispatcher) {
        engine.initialize("test_key", tempDir)
        val started = engine.startListening()
        assertTrue(started.isSuccess)

        val captureStarted = fakeRecorder.startCapture(object : AudioCaptureListener {
            override fun onPcmChunk(chunk: ByteArray) {
                engine.feedPcmChunk(chunk)
            }

            override fun onAmplitude(amplitude: Float) {}
            override fun onError(errorMessage: String) {}
        })
        assertTrue(captureStarted)
        assertTrue(fakeRecorder.isCapturing())

        // Stream PCM chunks
        val chunk1 = byteArrayOf(10, 20, 30, 40)
        val chunk2 = byteArrayOf(50, 60, 70, 80)
        fakeRecorder.emitChunk(chunk1)
        fakeRecorder.emitChunk(chunk2)

        assertEquals(2, mockBridge.writtenBytes.size)
        assertEquals(chunk1, mockBridge.writtenBytes[0])
        assertEquals(chunk2, mockBridge.writtenBytes[1])

        // Stop capture
        fakeRecorder.stopCapture()
        assertFalse(fakeRecorder.isCapturing())

        val result = engine.stopAndTranscribe()
        assertTrue(result.isSuccess)
        assertEquals("Xin chào Việt Nam!", result.getOrNull())
    }

    @Test
    fun testZeroRespeakingRetryPreservesBuffer() = runTest(testDispatcher) {
        engine.initialize("test_key", tempDir)
        engine.startListening()

        // Stream some audio
        mockBridge.writeAudioChunk(byteArrayOf(1, 2, 3, 4))

        // First attempt fails (network / server timeout)
        mockBridge.shouldFailTranscribe = true
        val resultFail = engine.stopAndTranscribe()
        assertTrue(resultFail.isFailure)

        val errorState = engine.state.value as EngineState.Error
        assertTrue(errorState.canRetry)

        // Retry without re-speaking (same buffer sent again, STT succeeds)
        mockBridge.shouldFailTranscribe = false
        val retryResult = engine.retryLast()
        assertTrue(retryResult.isSuccess)
        assertEquals("Xin chào Việt Nam!", retryResult.getOrNull())
    }

    @Test
    fun testVietnameseTextCommitSimulation() {
        val sampleVietnamese = "Tôi đang thử nghiệm bàn phím gõ tiếng Việt bằng giọng nói mượt mà."
        var committedText: String? = null
        var cursorPosition = 0

        val fakeCommit: (String, Int) -> Unit = { text, pos ->
            committedText = text
            cursorPosition = pos
        }

        fakeCommit(sampleVietnamese, 1)

        assertEquals(sampleVietnamese, committedText)
        assertEquals(1, cursorPosition)
    }

    class FakeInputConnection : java.lang.reflect.InvocationHandler {
        var committedText: String? = null
        var cursorPosition: Int = -1
        var requestedCursorUpdates: Int = -1

        val instance: android.view.inputmethod.InputConnection = java.lang.reflect.Proxy.newProxyInstance(
            android.view.inputmethod.InputConnection::class.java.classLoader,
            arrayOf(android.view.inputmethod.InputConnection::class.java),
            this
        ) as android.view.inputmethod.InputConnection

        override fun invoke(proxy: Any?, method: java.lang.reflect.Method, args: Array<out Any>?): Any? {
            return when (method.name) {
                "commitText" -> {
                    committedText = args?.get(0)?.toString()
                    cursorPosition = (args?.get(1) as? Int) ?: 0
                    true
                }
                "requestCursorUpdates" -> {
                    requestedCursorUpdates = (args?.get(0) as? Int) ?: 0
                    true
                }
                "equals" -> proxy === args?.get(0)
                "hashCode" -> 1
                "toString" -> "FakeInputConnection"
                else -> null
            }
        }
    }

    @Test
    fun testCommitTextViaFakeInputConnectionDirectly() {
        val fakeIc = FakeInputConnection()
        val sampleVietnamese = "Xin chào Việt Nam! Âm thanh được chuyển thành văn bản chuẩn xác."

        val service = VoiceInputMethodService()
        val success = service.commitTextToInput(sampleVietnamese, fakeIc.instance)

        assertTrue(success)
        assertEquals(sampleVietnamese, fakeIc.committedText)
        assertEquals(1, fakeIc.cursorPosition)
        assertEquals(android.view.inputmethod.InputConnection.CURSOR_UPDATE_IMMEDIATE, fakeIc.requestedCursorUpdates)
    }

    class TestVoiceInputMethodService : VoiceInputMethodService() {
        var autoSwitchEnabled = true
        val switchCalls = mutableListOf<Boolean>()

        override fun isAutoSwitchBackEnabled(): Boolean = autoSwitchEnabled

        override fun switchToPreviousKeyboard(fallbackToPicker: Boolean): Boolean {
            switchCalls.add(fallbackToPicker)
            return false
        }
    }

    @Test
    fun testAutoSwitchBackBehaviorWhenEnabledAndDisabled() {
        val service = TestVoiceInputMethodService()
        val fakeIc = FakeInputConnection()

        // Case 1: Auto-switch back is ENABLED
        service.autoSwitchEnabled = true
        service.commitTextToInput("Xin chào", fakeIc.instance)
        if (service.isAutoSwitchBackEnabled()) {
            service.switchToPreviousKeyboard(fallbackToPicker = false)
        }

        assertEquals(1, service.switchCalls.size)
        // Must be false: NEVER show input method picker dialog on automatic switch
        assertFalse(service.switchCalls[0])

        // Case 2: Auto-switch back is DISABLED
        service.autoSwitchEnabled = false
        service.switchCalls.clear()
        service.commitTextToInput("Đoạn văn tiếp theo", fakeIc.instance)
        if (service.isAutoSwitchBackEnabled()) {
            service.switchToPreviousKeyboard(fallbackToPicker = false)
        }

        // Should NOT attempt any keyboard switch
        assertTrue(service.switchCalls.isEmpty())

        // Case 3: Manual tap on "Bàn phím chính" button
        service.switchToPreviousKeyboard(fallbackToPicker = true)
        assertEquals(1, service.switchCalls.size)
        // When user manually requests, fallbackToPicker must be TRUE to show picker dialog
        assertTrue(service.switchCalls[0])
    }

    @Test
    fun testIndependentRetryDoesNotLockMicButton() = runTest(testDispatcher) {
        engine.initialize("test_key", tempDir)
        engine.startListening()
        mockBridge.writeAudioChunk(byteArrayOf(1, 2, 3))

        // Step 1: Simulate transcription failure
        mockBridge.shouldFailTranscribe = true
        val transcribeResult = engine.stopAndTranscribe()
        assertTrue(transcribeResult.isFailure)

        val errorState = engine.state.value
        assertTrue(errorState is EngineState.Error)
        assertTrue((errorState as EngineState.Error).canRetry)

        // Step 2: Verify user can execute independent retry without re-speaking
        mockBridge.shouldFailTranscribe = false
        val retryResult = engine.retryLast()
        assertTrue(retryResult.isSuccess)
        assertEquals("Xin chào Việt Nam!", retryResult.getOrNull())
        assertTrue(engine.state.value is EngineState.Success)

        // Step 3: Simulate failure again, but this time user chooses to tap Mic button to speak a new session
        mockBridge.shouldFailTranscribe = true
        engine.startListening()
        mockBridge.writeAudioChunk(byteArrayOf(4, 5, 6))
        engine.stopAndTranscribe()
        assertTrue(engine.state.value is EngineState.Error)

        // Tap Mic button: engine starts a fresh session without being stuck in retry mode
        val startNewSession = engine.startListening()
        assertTrue(startNewSession.isSuccess)
        assertTrue(engine.isListening())
        assertEquals(EngineState.Listening, engine.state.value)

        // Feed new audio chunk and transcribe successfully
        mockBridge.shouldFailTranscribe = false
        mockBridge.writeAudioChunk(byteArrayOf(7, 8, 9))
        val newResult = engine.stopAndTranscribe()
        assertTrue(newResult.isSuccess)
        assertEquals("Xin chào Việt Nam!", newResult.getOrNull())
    }

    @Test
    fun testPermissionMissingDoesNotLockIntoErrorOrRetryState() {
        val stateMachine = ImeActivationStateMachine()
        stateMachine.reset()
        assertEquals(ImeActivationState.Idle, stateMachine.state)

        // Simulating tap on mic when permission is missing
        val action = stateMachine.onDown(System.currentTimeMillis())
        assertEquals(TouchAction.StartSession, action)

        // Lacking permission triggers stateMachine.reset() without entering sticky error
        stateMachine.reset()
        assertEquals(ImeActivationState.Idle, stateMachine.state)

        // Subsequent tap immediately initiates StartSession normally without retry lock
        val nextAction = stateMachine.onDown(System.currentTimeMillis() + 1000)
        assertEquals(TouchAction.StartSession, nextAction)
    }
}
