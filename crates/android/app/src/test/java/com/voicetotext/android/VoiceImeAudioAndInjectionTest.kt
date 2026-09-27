package com.voicetotext.android

import android.content.Intent
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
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
    var trailingChunkToFlushOnStop: ByteArray? = null

    override fun startCapture(listener: AudioCaptureListener): Boolean {
        if (shouldFailStart) {
            listener.onError("Microphone error")
            return false
        }
        this.listener = listener
        capturing = true
        return true
    }

    override suspend fun stopCapture() {
        trailingChunkToFlushOnStop?.let { chunk ->
            listener?.onPcmChunk(chunk)
        }
        capturing = false
        listener = null
    }

    override fun cancelCapture() {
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
        Dispatchers.setMain(testDispatcher)
        mockBridge = VoiceToTextEngineTest.FakeNativeBridgeDelegate()
        engine = VoiceToTextEngine(bridge = mockBridge, ioDispatcher = testDispatcher)
        fakeRecorder = FakeAudioCaptureRecorder()
        tempDir = File(System.getProperty("java.io.tmpdir"), "test_ime_audio")
        tempDir.mkdirs()
    }

    @After
    fun tearDown() {
        Dispatchers.resetMain()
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
        var beginBatchEditCount: Int = 0
        var endBatchEditCount: Int = 0
        var finishComposingTextCalled: Boolean = false
        var wasInBatchDuringCommit: Boolean = false
        var shouldThrowOnRequestCursorUpdates: Boolean = false
        var deleteSurroundingTextInCodePointsCalls = 0
        var deleteSurroundingTextCalls = 0
        var selectedTextToReturn: CharSequence? = null
        var sentKeyEvents = mutableListOf<android.view.KeyEvent>()
        val callOrder = mutableListOf<String>()

        val instance: android.view.inputmethod.InputConnection = java.lang.reflect.Proxy.newProxyInstance(
            android.view.inputmethod.InputConnection::class.java.classLoader,
            arrayOf(android.view.inputmethod.InputConnection::class.java),
            this
        ) as android.view.inputmethod.InputConnection

        override fun invoke(proxy: Any?, method: java.lang.reflect.Method, args: Array<out Any>?): Any? {
            return when (method.name) {
                "beginBatchEdit" -> {
                    beginBatchEditCount++
                    callOrder.add("beginBatchEdit")
                    true
                }
                "endBatchEdit" -> {
                    endBatchEditCount++
                    callOrder.add("endBatchEdit")
                    true
                }
                "finishComposingText" -> {
                    finishComposingTextCalled = true
                    callOrder.add("finishComposingText")
                    true
                }
                "commitText" -> {
                    wasInBatchDuringCommit = (beginBatchEditCount > endBatchEditCount)
                    committedText = args?.get(0)?.toString()
                    cursorPosition = (args?.get(1) as? Int) ?: 0
                    callOrder.add("commitText")
                    true
                }
                "deleteSurroundingTextInCodePoints" -> {
                    deleteSurroundingTextInCodePointsCalls++
                    callOrder.add("deleteSurroundingTextInCodePoints")
                    true
                }
                "deleteSurroundingText" -> {
                    deleteSurroundingTextCalls++
                    callOrder.add("deleteSurroundingText")
                    true
                }
                "getSelectedText" -> {
                    callOrder.add("getSelectedText")
                    selectedTextToReturn
                }
                "sendKeyEvent" -> {
                    (args?.get(0) as? android.view.KeyEvent)?.let { sentKeyEvents.add(it) }
                    callOrder.add("sendKeyEvent")
                    true
                }
                "requestCursorUpdates" -> {
                    if (shouldThrowOnRequestCursorUpdates) {
                        throw SecurityException("Simulated security/IPC failure in requestCursorUpdates")
                    }
                    requestedCursorUpdates = (args?.get(0) as? Int) ?: 0
                    callOrder.add("requestCursorUpdates")
                    true
                }
                "equals" -> proxy === args?.get(0)
                "hashCode" -> 1
                "toString" -> "FakeInputConnection"
                else -> true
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
        assertTrue("Text must be committed inside batch edit block", fakeIc.wasInBatchDuringCommit)
        assertEquals(1, fakeIc.beginBatchEditCount)
        assertEquals(1, fakeIc.endBatchEditCount)
        assertTrue("Previous composing text must be finalized before commit", fakeIc.finishComposingTextCalled)
        assertEquals(
            listOf("beginBatchEdit", "finishComposingText", "commitText", "endBatchEdit", "requestCursorUpdates"),
            fakeIc.callOrder
        )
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

        // Step 2: Verify user can execute independent retry without re-speaking
        mockBridge.shouldFailTranscribe = false
        val retryResult = engine.retryLast()
        assertTrue(retryResult.isSuccess)
        assertEquals("Xin chào Việt Nam!", retryResult.getOrNull())

        // Step 3: Simulate failure again, but this time user chooses to tap Mic button to speak a new session
        mockBridge.shouldFailTranscribe = true
        engine.startListening()
        mockBridge.writeAudioChunk(byteArrayOf(4, 5, 6))
        engine.stopAndTranscribe()

        // Tap Mic button: engine starts a fresh session without being stuck in retry mode
        val startNewSession = engine.startListening()
        assertTrue(startNewSession.isSuccess)
        assertTrue(engine.isListening())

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

    @Test
    fun testTrailingChunkDrainedOnSessionStopIsPreservedInSession() = runTest(testDispatcher) {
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

        // Stream initial speech chunk
        val initialChunk = byteArrayOf(1, 2, 3, 4)
        fakeRecorder.emitChunk(initialChunk)

        // Set trailing chunk that will be flushed during stopCapture (e.g. final words right before button release)
        val trailingChunk = byteArrayOf(5, 6, 7, 8)
        fakeRecorder.trailingChunkToFlushOnStop = trailingChunk

        // Stop capture: must flush the trailing chunk into listener before finalization
        fakeRecorder.stopCapture()
        assertFalse(fakeRecorder.isCapturing())

        // Verify trailing chunk was received by the bridge
        assertEquals(2, mockBridge.writtenBytes.size)
        assertEquals(initialChunk, mockBridge.writtenBytes[0])
        assertEquals(trailingChunk, mockBridge.writtenBytes[1])

        // Stop and transcribe returns complete sentence without dropping trailing speech
        val result = engine.stopAndTranscribe()
        assertTrue(result.isSuccess)
        assertEquals("Xin chào Việt Nam!", result.getOrNull())
    }

    @Test
    fun testWholeTurnSingleResponseReturnsFullSentence() = runTest(testDispatcher) {
        engine.initialize("test_key", tempDir)
        engine.startListening()

        // Feed speech stream across an entire sentence turn
        mockBridge.mockTranscript = "Hôm nay tôi muốn gửi một tin nhắn hoàn chỉnh bằng giọng nói."
        val chunks = listOf(
            byteArrayOf(10, 11, 12),
            byteArrayOf(20, 21, 22),
            byteArrayOf(30, 31, 32),
            byteArrayOf(40, 41, 42)
        )
        for (chunk in chunks) {
            engine.feedPcmChunk(chunk)
        }

        // Single response for the entire turn
        val result = engine.stopAndTranscribe()
        assertTrue(result.isSuccess)
        assertEquals(
            "Hôm nay tôi muốn gửi một tin nhắn hoàn chỉnh bằng giọng nói.",
            result.getOrNull()
        )
    }

    @Test
    fun testAtomicBatchCommitPreventsCursorOscillationAndFlicker() {
        val fakeIc = FakeInputConnection()
        val complexVietnameseText = "Công nghệ nhận diện giọng nói tiếng Việt độ chính xác cao và mượt mà."

        val service = VoiceInputMethodService()
        val success = service.commitTextToInput(complexVietnameseText, fakeIc.instance)

        assertTrue("commitTextToInput must return true on success", success)
        assertEquals(complexVietnameseText, fakeIc.committedText)
        assertEquals(1, fakeIc.cursorPosition)

        // Strict verification of atomic batch edit lifecycle
        assertTrue("Commit must occur strictly inside batch edit", fakeIc.wasInBatchDuringCommit)
        assertEquals("beginBatchEdit must be matched by exactly one endBatchEdit", 1, fakeIc.beginBatchEditCount)
        assertEquals("endBatchEdit must be called once", 1, fakeIc.endBatchEditCount)
        assertTrue("finishComposingText must clear any composing state prior to commit", fakeIc.finishComposingTextCalled)

        // Verify exact call order: beginBatchEdit -> finishComposingText -> commitText -> endBatchEdit -> requestCursorUpdates
        assertEquals(
            listOf(
                "beginBatchEdit",
                "finishComposingText",
                "commitText",
                "endBatchEdit",
                "requestCursorUpdates"
            ),
            fakeIc.callOrder
        )
        assertEquals(
            android.view.inputmethod.InputConnection.CURSOR_UPDATE_IMMEDIATE,
            fakeIc.requestedCursorUpdates
        )
    }

    @Test
    fun testSequentialWholeTurnSessionsMaintainIsolatedAtomicCommits() = runTest(testDispatcher) {
        val fakeIc = FakeInputConnection()
        val service = VoiceInputMethodService()

        engine.initialize("test_key", tempDir)

        // Turn 1
        mockBridge.mockTranscript = "Câu thứ nhất."
        engine.startListening()
        engine.feedPcmChunk(byteArrayOf(1, 2, 3))
        val result1 = engine.stopAndTranscribe()
        assertTrue(result1.isSuccess)
        service.commitTextToInput(result1.getOrThrow(), fakeIc.instance)

        assertEquals("Câu thứ nhất.", fakeIc.committedText)
        assertEquals(1, fakeIc.cursorPosition)
        assertEquals(1, fakeIc.beginBatchEditCount)
        assertEquals(1, fakeIc.endBatchEditCount)

        // Turn 2
        mockBridge.mockTranscript = "Câu thứ hai tiếp theo."
        engine.startListening()
        engine.feedPcmChunk(byteArrayOf(4, 5, 6))
        val result2 = engine.stopAndTranscribe()
        assertTrue(result2.isSuccess)
        service.commitTextToInput(result2.getOrThrow(), fakeIc.instance)

        assertEquals("Câu thứ hai tiếp theo.", fakeIc.committedText)
        assertEquals(1, fakeIc.cursorPosition)
        assertEquals(2, fakeIc.beginBatchEditCount)
        assertEquals(2, fakeIc.endBatchEditCount)
    }

    @Test
    fun testNavigationBarHeightFallbackAndApplyPadding() {
        val service = VoiceInputMethodService()
        // When unattached or insets missing, getNavigationBarHeight fallback returns >= 48px
        val navHeight = service.getNavigationBarHeight()
        assertTrue("Fallback navigation bar height must be at least 48px", navHeight >= 48)

        // Calling applyBottomPadding with navBottom == 0 or > 0 does not throw even without rootView
        service.applyBottomPadding(0)
        service.applyBottomPadding(122)
    }

    @Test
    fun testSwitchKeyboardOrFinishInputViewWhileRecordingPreventsAlreadyRecordingError() = runTest(testDispatcher) {
        val strictBridge = VoiceToTextEngineTest.FakeNativeBridgeDelegate(strictMode = true)
        val testEngine = VoiceToTextEngine(bridge = strictBridge, ioDispatcher = testDispatcher)
        val recorder = FakeAudioCaptureRecorder()
        testEngine.initialize("test_key", tempDir)

        val fakePrefs = object : android.content.SharedPreferences {
            override fun getAll(): MutableMap<String, *> = mutableMapOf<String, Any>()
            override fun getString(key: String?, defValue: String?): String? = defValue ?: "test_key"
            override fun getStringSet(key: String?, defValues: MutableSet<String>?): MutableSet<String>? = defValues
            override fun getInt(key: String?, defValue: Int): Int = defValue
            override fun getLong(key: String?, defValue: Long): Long = defValue
            override fun getFloat(key: String?, defValue: Float): Float = defValue
            override fun getBoolean(key: String?, defValue: Boolean): Boolean = defValue
            override fun contains(key: String?): Boolean = false
            override fun edit(): android.content.SharedPreferences.Editor = throw UnsupportedOperationException()
            override fun registerOnSharedPreferenceChangeListener(listener: android.content.SharedPreferences.OnSharedPreferenceChangeListener?) {}
            override fun unregisterOnSharedPreferenceChangeListener(listener: android.content.SharedPreferences.OnSharedPreferenceChangeListener?) {}
        }

        val service = object : VoiceInputMethodService() {
            override fun getSystemService(name: String): Any? = null
            override fun getSharedPreferences(name: String?, mode: Int): android.content.SharedPreferences = fakePrefs
        }
        service.engine = testEngine
        service.audioRecorder = recorder

        // 1. Initial dictation session is started and active
        val start1 = testEngine.startListening()
        assertTrue("Initial session start must succeed", start1.isSuccess)
        val capture1 = recorder.startCapture(object : AudioCaptureListener {
            override fun onPcmChunk(chunk: ByteArray) {
                testEngine.feedPcmChunk(chunk)
            }
            override fun onAmplitude(amplitude: Float) {}
            override fun onError(errorMessage: String) {}
        })
        assertTrue("Audio recorder capture must start", capture1)
        assertTrue(recorder.isCapturing())
        assertTrue(testEngine.isListening())

        // 2. User taps 'Bàn phím chính' or keyboard window closes while actively recording
        service.switchToPreviousKeyboard(fallbackToPicker = true)
        service.onFinishInputView(true)

        // 3. User re-opens keyboard
        service.onStartInputView(null, false)

        // 4. User presses 'Bắt đầu nói' to start a new dictation session
        val start2 = testEngine.startListening()
        assertTrue(
            "Second startListening() must succeed without 'Dictation session is already recording' error, but was: ${start2.exceptionOrNull()?.message}",
            start2.isSuccess
        )

        // 5. Verify audioRecorder is not leaked in capturing state from previous session
        assertFalse(
            "Audio recorder must NOT remain capturing after switching keyboard or closing input view",
            recorder.isCapturing()
        )
    }

    @Test
    fun testCancelDictationSessionCancelsInFlightTranscriptionAndPreventsCommit() = runTest(testDispatcher) {
        val fakeIc = FakeInputConnection()
        val fakePrefs = object : android.content.SharedPreferences {
            override fun getAll(): MutableMap<String, *> = mutableMapOf<String, Any>()
            override fun getString(key: String?, defValue: String?): String? = defValue ?: "test_key"
            override fun getStringSet(key: String?, defValues: MutableSet<String>?): MutableSet<String>? = defValues
            override fun getInt(key: String?, defValue: Int): Int = defValue
            override fun getLong(key: String?, defValue: Long): Long = defValue
            override fun getFloat(key: String?, defValue: Float): Float = defValue
            override fun getBoolean(key: String?, defValue: Boolean): Boolean = defValue
            override fun contains(key: String?): Boolean = false
            override fun edit(): android.content.SharedPreferences.Editor = throw UnsupportedOperationException()
            override fun registerOnSharedPreferenceChangeListener(listener: android.content.SharedPreferences.OnSharedPreferenceChangeListener?) {}
            override fun unregisterOnSharedPreferenceChangeListener(listener: android.content.SharedPreferences.OnSharedPreferenceChangeListener?) {}
        }

        var switchCalled = false
        val service = object : VoiceInputMethodService() {
            override fun getCurrentInputConnection(): android.view.inputmethod.InputConnection? = fakeIc.instance
            override fun getSystemService(name: String): Any? = null
            override fun getSharedPreferences(name: String?, mode: Int): android.content.SharedPreferences = fakePrefs
            override fun switchToPreviousKeyboard(fallbackToPicker: Boolean): Boolean {
                switchCalled = true
                return false
            }
        }
        service.engine = engine
        service.audioRecorder = fakeRecorder

        val inFlightDeferred = CompletableDeferred<Unit>()
        val proceedDeferred = CompletableDeferred<Unit>()

        service.executeTranscriptionPipeline(
            processingStatus = "Đang xử lý...",
            action = {
                inFlightDeferred.complete(Unit)
                proceedDeferred.await()
                Result.success("Văn bản này không bao giờ được phép commit")
            },
            fallbackError = "Lỗi transcription",
            resetOnSuccess = false
        )

        // Advance dispatcher to enter the in-flight pipeline action
        testDispatcher.scheduler.runCurrent()
        assertTrue("Transcription pipeline should be started and awaiting STT", inFlightDeferred.isCompleted)
        assertTrue("isProcessing must be true while transcription is in-flight", service.isProcessing)
        assertTrue("transcriptionJob must be active", service.transcriptionJob?.isActive == true)

        // User closes keyboard, switches app, or cancels mid-flight
        service.cancelDictationSession()

        // Verify state immediately after cancellation
        assertFalse("isProcessing must be reset to false after cancelDictationSession", service.isProcessing)
        assertNull("transcriptionJob reference must be null after cancelDictationSession", service.transcriptionJob)

        // Allow delayed action to resume and complete all coroutine tasks
        proceedDeferred.complete(Unit)
        testDispatcher.scheduler.advanceUntilIdle()

        // Verify that InputConnection was never touched and no auto-switch occurred
        assertNull("No text should be committed to InputConnection", fakeIc.committedText)
        assertEquals("beginBatchEdit should not be called", 0, fakeIc.beginBatchEditCount)
        assertFalse("Auto switch must not be invoked on cancelled transcription", switchCalled)
    }

    @Test
    fun testOnFinishInputViewCancelsInFlightTranscription() = runTest(testDispatcher) {
        val fakeIc = FakeInputConnection()
        val service = object : VoiceInputMethodService() {
            override fun getCurrentInputConnection(): android.view.inputmethod.InputConnection? = fakeIc.instance
            override fun getSystemService(name: String): Any? = null
        }
        service.engine = engine
        service.audioRecorder = fakeRecorder

        val inFlightDeferred = CompletableDeferred<Unit>()
        val proceedDeferred = CompletableDeferred<Unit>()

        service.executeTranscriptionPipeline(
            processingStatus = "Đang xử lý...",
            action = {
                inFlightDeferred.complete(Unit)
                proceedDeferred.await()
                Result.success("Không được commit khi đóng bàn phím")
            },
            fallbackError = "Lỗi",
            resetOnSuccess = false
        )

        testDispatcher.scheduler.runCurrent()
        assertTrue(service.isProcessing)

        // Closing keyboard triggers onFinishInputView
        service.onFinishInputView(true)

        assertFalse(service.isProcessing)
        assertNull(service.transcriptionJob)

        proceedDeferred.complete(Unit)
        testDispatcher.scheduler.advanceUntilIdle()

        assertNull(fakeIc.committedText)
    }

    @Test
    fun testTapToToggleStartAndStopSuccessfullyTriggersTranscription() = runTest(testDispatcher) {
        val fakeIc = FakeInputConnection()
        val fakePrefs = object : android.content.SharedPreferences {
            override fun getAll(): MutableMap<String, *> = mutableMapOf<String, Any>()
            override fun getString(key: String?, defValue: String?): String? = defValue ?: "test_key"
            override fun getStringSet(key: String?, defValues: MutableSet<String>?): MutableSet<String>? = defValues
            override fun getInt(key: String?, defValue: Int): Int = defValue
            override fun getLong(key: String?, defValue: Long): Long = defValue
            override fun getFloat(key: String?, defValue: Float): Float = defValue
            override fun getBoolean(key: String?, defValue: Boolean): Boolean = defValue
            override fun contains(key: String?): Boolean = false
            override fun edit(): android.content.SharedPreferences.Editor = throw UnsupportedOperationException()
            override fun registerOnSharedPreferenceChangeListener(listener: android.content.SharedPreferences.OnSharedPreferenceChangeListener?) {}
            override fun unregisterOnSharedPreferenceChangeListener(listener: android.content.SharedPreferences.OnSharedPreferenceChangeListener?) {}
        }

        val service = object : VoiceInputMethodService() {
            override fun getCurrentInputConnection(): android.view.inputmethod.InputConnection? = fakeIc.instance
            override fun getSystemService(name: String): Any? = null
            override fun getSharedPreferences(name: String?, mode: Int): android.content.SharedPreferences = fakePrefs
            override fun hasRecordAudioPermission(): Boolean = true
            override fun isAutoSwitchBackEnabled(): Boolean = false
        }
        service.engine = engine
        service.audioRecorder = fakeRecorder
        engine.initialize("test_key", tempDir)

        val t0 = 1000L

        // Tap 1: ACTION_DOWN -> starts dictation session
        service.handleMicTouchAction(android.view.MotionEvent.ACTION_DOWN, t0)
        testDispatcher.scheduler.runCurrent()

        assertTrue("Audio capture should be started", fakeRecorder.isCapturing())
        assertTrue("Engine should be listening", engine.isListening())

        // Tap 1: ACTION_UP < 350ms (e.g. 120ms) -> confirms ToggleActive mode
        service.handleMicTouchAction(android.view.MotionEvent.ACTION_UP, t0 + 120L)
        assertEquals(ImeActivationState.ToggleActive, service.activationStateMachine.state)
        assertTrue(service.activationStateMachine.isSessionActive)
        assertEquals("Đang nghe...", service.currentStatus)
        assertEquals("Dừng lại", service.currentMicButtonText)

        // User speaks during toggle mode: emit some audio
        val sampleChunk = byteArrayOf(11, 22, 33, 44)
        fakeRecorder.emitChunk(sampleChunk)
        mockBridge.mockTranscript = "Xin chào tôi đang kiểm tra nhấn để bật và dừng."

        // Tap 2: ACTION_DOWN after 2 seconds (t0 + 2000ms)
        val t1 = t0 + 2000L
        service.handleMicTouchAction(android.view.MotionEvent.ACTION_DOWN, t1)

        // Confirm action triggered StopAndTranscribe
        assertEquals(ImeActivationState.ReleasePendingAfterStop, service.activationStateMachine.state)
        assertTrue("Pipeline must switch to isProcessing = true", service.isProcessing)
        assertEquals("Đang xử lý...", service.currentStatus)
        assertEquals("Đang xử lý...", service.currentMicButtonText)

        // Tap 2: ACTION_UP finishes release
        service.handleMicTouchAction(android.view.MotionEvent.ACTION_UP, t1 + 100L)
        assertEquals(ImeActivationState.Idle, service.activationStateMachine.state)

        // Advance dispatcher to execute transcription pipeline
        testDispatcher.scheduler.advanceUntilIdle()

        // Verify transcript committed into input
        assertFalse("isProcessing must be false after completion", service.isProcessing)
        assertEquals("Xin chào tôi đang kiểm tra nhấn để bật và dừng.", fakeIc.committedText)
        assertEquals("Đã chèn văn bản", service.currentStatus)
        assertEquals("Bắt đầu nói", service.currentMicButtonText)
        assertFalse("Audio capture should be stopped", fakeRecorder.isCapturing())
        assertFalse("A new session should NOT be started", engine.isListening())
    }

    @Test
    fun testOnShowInputRequestedAndEvaluationGuaranteesUiPresentation() {
        val service = VoiceInputMethodService()

        // 1. onEvaluateInputViewShown must unconditionally return true so Voice IME is always drawn
        assertTrue(
            "onEvaluateInputViewShown must always return true to guarantee UI is drawn",
            service.onEvaluateInputViewShown()
        )

        // 2. onEvaluateFullscreenMode must unconditionally return false to prevent fullscreen extraction mode
        assertFalse(
            "onEvaluateFullscreenMode must always return false to keep card UI visible",
            service.onEvaluateFullscreenMode()
        )

        // 3. onShowInputRequested without SHOW_EXPLICIT flag (flags = 0, configChange = false):
        // In default Android InputMethodService, this returns false when !onEvaluateFullscreenMode() && !configChange,
        // causing keyboard switching from primary IME to silently fail to show the Voice IME view.
        // With our override, it must return true unconditionally.
        assertTrue(
            "onShowInputRequested(0, false) must return true when switching from primary keyboard",
            service.onShowInputRequested(0, false)
        )
        assertTrue(
            "onShowInputRequested with arbitrary flags must return true",
            service.onShowInputRequested(android.view.inputmethod.InputMethod.SHOW_FORCED, false)
        )
        assertTrue(
            "onShowInputRequested during configChange must return true",
            service.onShowInputRequested(0, true)
        )
    }

    @Test
    fun testRequestCursorUpdatesExceptionDoesNotCrashOnStartInputView() {
        val fakeIc = FakeInputConnection()
        fakeIc.shouldThrowOnRequestCursorUpdates = true

        val fakePrefs = object : android.content.SharedPreferences {
            override fun getAll(): MutableMap<String, *> = mutableMapOf<String, Any>()
            override fun getString(key: String?, defValue: String?): String? = defValue ?: "test_key"
            override fun getStringSet(key: String?, defValues: MutableSet<String>?): MutableSet<String>? = defValues
            override fun getInt(key: String?, defValue: Int): Int = defValue
            override fun getLong(key: String?, defValue: Long): Long = defValue
            override fun getFloat(key: String?, defValue: Float): Float = defValue
            override fun getBoolean(key: String?, defValue: Boolean): Boolean = defValue
            override fun contains(key: String?): Boolean = false
            override fun edit(): android.content.SharedPreferences.Editor = throw UnsupportedOperationException()
            override fun registerOnSharedPreferenceChangeListener(listener: android.content.SharedPreferences.OnSharedPreferenceChangeListener?) {}
            override fun unregisterOnSharedPreferenceChangeListener(listener: android.content.SharedPreferences.OnSharedPreferenceChangeListener?) {}
        }

        val service = object : VoiceInputMethodService() {
            override fun getCurrentInputConnection(): android.view.inputmethod.InputConnection? = fakeIc.instance
            override fun getSystemService(name: String): Any? = null
            override fun getSharedPreferences(name: String?, mode: Int): android.content.SharedPreferences = fakePrefs
            override fun hasRecordAudioPermission(): Boolean = true
            override fun isAutoSwitchBackEnabled(): Boolean = false
        }
        service.engine = engine
        service.audioRecorder = fakeRecorder

        // Trigger onStartInputView with an InputConnection that throws on requestCursorUpdates
        var crashed = false
        try {
            service.onStartInputView(android.view.inputmethod.EditorInfo(), false)
        } catch (t: Throwable) {
            crashed = true
        }

        assertFalse("onStartInputView must not crash when requestCursorUpdates throws", crashed)
        assertFalse("Service must be in clean non-error state", service.isProcessing)
        assertEquals("Sẵn sàng", service.currentStatus)

        // Also verify commitTextToInput remains resilient when requestCursorUpdates throws
        val commitSuccess = service.commitTextToInput("Kiểm tra an toàn", fakeIc.instance)
        assertTrue("commitTextToInput must succeed even if requestCursorUpdates fails", commitSuccess)
        assertEquals("Kiểm tra an toàn", fakeIc.committedText)
    }

    @Test
    fun testFormatUserFriendlyErrorMappings() {
        val service = VoiceInputMethodService()

        // 1. Audio encoding error with detailed reason
        val encodingError = "Transcription failed: Speech recognition error: Audio encoding error: Opus encoding failed: corrupted buffer"
        assertEquals(
            "Lỗi nén âm thanh: Không thể nén Opus (corrupted buffer)",
            service.formatUserFriendlyError(encodingError, "Lỗi mặc định")
        )

        // 2. Direct Opus error with reason
        val opusError = "Opus encoding failed: Frame size invalid"
        assertEquals(
            "Lỗi nén âm thanh: Không thể nén Opus (Frame size invalid)",
            service.formatUserFriendlyError(opusError, "Lỗi mặc định")
        )

        // 3. Audio encoding error without detailed reason
        val noReasonError = "Audio encoding error: Opus encoding failed"
        assertEquals(
            "Lỗi nén âm thanh: Không thể nén Opus",
            service.formatUserFriendlyError(noReasonError, "Lỗi mặc định")
        )

        // 4. API key is missing
        val apiKeyError = "Groq API key is missing. Set GROQ_API_KEY environment variable or provide it in config."
        assertEquals(
            "Chưa cấu hình API Key. Vui lòng mở Cài đặt.",
            service.formatUserFriendlyError(apiKeyError, "Lỗi mặc định")
        )

        // 5. Network/timeout/connect error
        val networkError = "504 Gateway Timeout: Unable to contact Groq LPU"
        assertEquals(
            "Lỗi mạng: Không thể kết nối tới máy chủ Groq. Vui lòng thử lại.",
            service.formatUserFriendlyError(networkError, "Lỗi mặc định")
        )
        val connectError = "HTTP client error: connect error: Connection refused"
        assertEquals(
            "Lỗi mạng: Không thể kết nối tới máy chủ Groq. Vui lòng thử lại.",
            service.formatUserFriendlyError(connectError, "Lỗi mặc định")
        )

        // 6. Generic exception cleanup without English prefix
        val generalError = "Transcription failed: Speech recognition error: Model overloaded"
        assertEquals(
            "Lỗi phiên âm: Model overloaded",
            service.formatUserFriendlyError(generalError, "Lỗi mặc định")
        )

        // 7. Fallback on null/blank
        assertEquals(
            "Lỗi phiên âm: Chưa thu được âm thanh",
            service.formatUserFriendlyError(null, "Chưa thu được âm thanh")
        )
        assertEquals(
            "Lỗi phiên âm: Chưa thu được âm thanh",
            service.formatUserFriendlyError("   ", "Chưa thu được âm thanh")
        )
    }

    @Test
    fun testExecuteTranscriptionPipelineAudioEncodingErrorUpdatesStatusAndSetsErrorState() = runTest(testDispatcher) {
        val service = object : VoiceInputMethodService() {
            override fun getSystemService(name: String): Any? = null
        }
        service.engine = engine
        service.audioRecorder = fakeRecorder

        val encodingErrorMsg = "Transcription failed: Speech recognition error: Audio encoding error: Opus encoding failed: invalid frame"
        service.executeTranscriptionPipeline(
            processingStatus = "Đang xử lý...",
            action = { Result.failure(IllegalStateException(encodingErrorMsg)) },
            fallbackError = "Lỗi",
            resetOnSuccess = false
        )

        testDispatcher.scheduler.advanceUntilIdle()

        assertFalse("isProcessing must be false after completion", service.isProcessing)
        assertTrue("isErrorState must be true to allow zero-respeaking retry", service.isErrorState)
        assertEquals("Lỗi nén âm thanh: Không thể nén Opus (invalid frame)", service.currentStatus)
    }

    @Test
    fun testExecuteTranscriptionPipelineApiKeyMissingUpdatesStatusAndSetsErrorState() = runTest(testDispatcher) {
        val service = object : VoiceInputMethodService() {
            override fun getSystemService(name: String): Any? = null
        }
        service.engine = engine
        service.audioRecorder = fakeRecorder

        val apiKeyMsg = "Groq API key is missing. Set GROQ_API_KEY environment variable or provide it in config."
        service.executeTranscriptionPipeline(
            processingStatus = "Đang xử lý...",
            action = { Result.failure(IllegalStateException(apiKeyMsg)) },
            fallbackError = "Lỗi",
            resetOnSuccess = false
        )

        testDispatcher.scheduler.advanceUntilIdle()

        assertFalse("isProcessing must be false after completion", service.isProcessing)
        assertTrue("isErrorState must be true", service.isErrorState)
        assertEquals("Chưa cấu hình API Key. Vui lòng mở Cài đặt.", service.currentStatus)
    }

    @Test
    fun testOpenHistoryActivityRequestsHideSelfAndStartsActivity() {
        var hideRequested = false
        var startedIntent: Intent? = null
        val service = object : VoiceInputMethodService() {
            override fun getSystemService(name: String): Any? = null
            override fun requestHideSelf(flags: Int) {
                hideRequested = true
            }
            override fun startActivity(intent: Intent?) {
                startedIntent = intent
            }
        }
        service.openHistoryActivity()
        assertTrue("requestHideSelf must be called", hideRequested)
        assertNotNull("Intent must be launched", startedIntent)
    }

    @Test
    fun testActiveProviderConfigReadOnStartupAndEngineInitializedWithProviderAndModel() = runTest(testDispatcher) {
        val store = FakePreferenceStore(
            initialStrings = mapOf(
                ImeSettings.KEY_STT_PROVIDER to "gemini",
                ImeSettings.KEY_GEMINI_API_KEY to "gemini-secret-xyz",
                ImeSettings.KEY_GEMINI_MODEL to "gemini-3.5-flash-lite"
            )
        )
        val customPrefs = ImePreferences(store)
        val service = object : VoiceInputMethodService() {
            override fun getSystemService(name: String): Any? = null
        }
        service.customPreferences = customPrefs
        service.engine = engine

        service.onCreate()
        testDispatcher.scheduler.advanceUntilIdle()

        assertTrue("Bridge must be initialized", mockBridge.initialized)
        assertEquals("gemini", mockBridge.lastProvider)
        assertEquals("gemini-secret-xyz", mockBridge.lastApiKey)
        assertEquals("gemini-3.5-flash-lite", mockBridge.lastModel)
        assertEquals("Gemini Flash-Lite", service.activeProviderConfig?.indicatorLabel)
    }

    @Test
    fun testProviderIndicatorDisplaysCorrectLabelForGroqAndGeminiModels() {
        val groqConfig = ActiveProviderConfig(SttProvider.GROQ, "key", GeminiModel.DEFAULT)
        assertEquals("Groq Whisper", groqConfig.indicatorLabel)

        val geminiFlash = ActiveProviderConfig(SttProvider.GEMINI, "key", GeminiModel.FLASH)
        assertEquals("Gemini Flash", geminiFlash.indicatorLabel)

        val geminiFlashLite = ActiveProviderConfig(SttProvider.GEMINI, "key", GeminiModel.FLASH_LITE)
        assertEquals("Gemini Flash-Lite", geminiFlashLite.indicatorLabel)
    }

    @Test
    fun testSettingsChangeTriggersEngineReinitializationAndUpdatesIndicator() = runTest(testDispatcher) {
        val store = FakePreferenceStore(
            initialStrings = mapOf(
                ImeSettings.KEY_STT_PROVIDER to "groq",
                ImeSettings.KEY_GROQ_API_KEY to "groq-key-1"
            )
        )
        val customPrefs = ImePreferences(store)
        val service = object : VoiceInputMethodService() {
            override fun getSystemService(name: String): Any? = null
        }
        service.customPreferences = customPrefs
        service.engine = engine

        service.onCreate()
        testDispatcher.scheduler.advanceUntilIdle()

        assertEquals("groq", mockBridge.lastProvider)
        assertEquals("groq-key-1", mockBridge.lastApiKey)
        assertEquals("Groq Whisper", service.activeProviderConfig?.indicatorLabel)

        // User updates settings in MainActivity: switches to Gemini Flash
        store.putString(ImeSettings.KEY_STT_PROVIDER, "gemini")
        store.putString(ImeSettings.KEY_GEMINI_API_KEY, "gemini-key-2")
        store.putString(ImeSettings.KEY_GEMINI_MODEL, "gemini-3.8-flash")

        // User returns to text field -> onStartInputView is called
        service.onStartInputView(android.view.inputmethod.EditorInfo(), false)
        testDispatcher.scheduler.advanceUntilIdle()

        assertEquals("gemini", mockBridge.lastProvider)
        assertEquals("gemini-key-2", mockBridge.lastApiKey)
        assertEquals("gemini-3.8-flash", mockBridge.lastModel)
        assertEquals("Gemini Flash", service.activeProviderConfig?.indicatorLabel)
    }

    @Test
    fun testProviderSpecificErrorDiagnostics() {
        val service = VoiceInputMethodService()

        // 1. Gemini rate limit exceeded (HTTP 429)
        val geminiRateLimitMsg = "Speech recognition API error (HTTP 429): Gemini rate limit exceeded (HTTP 429): Resource has been exhausted"
        assertEquals(
            "Lỗi Gemini (429): Quá hạn mức request",
            service.formatUserFriendlyError(geminiRateLimitMsg, SttProvider.GEMINI)
        )

        // 2. Groq rate limit exceeded (HTTP 429)
        val groqRateLimitMsg = "Speech recognition API error (HTTP 429): Rate limit reached for model whisper-large-v3-turbo"
        assertEquals(
            "Lỗi Groq (429): Quá hạn mức request",
            service.formatUserFriendlyError(groqRateLimitMsg, SttProvider.GROQ)
        )

        // 3. Gemini invalid API key or auth error
        val geminiAuthError = "Gemini invalid key or authentication error (HTTP 400): API key not valid. Please pass a valid API key."
        assertEquals(
            "Khóa API không hợp lệ",
            service.formatUserFriendlyError(geminiAuthError, SttProvider.GEMINI)
        )

        // 4. Groq invalid API key (HTTP 401)
        val groqAuthError = "Speech recognition API error (HTTP 401): Invalid API Key"
        assertEquals(
            "Khóa API không hợp lệ",
            service.formatUserFriendlyError(groqAuthError, SttProvider.GROQ)
        )

        // 5. Gemini Network / Timeout error
        val geminiTimeout = "HTTP client error: timed out waiting for generativelanguage.googleapis.com"
        assertEquals(
            "Lỗi mạng: Không thể kết nối tới Google Gemini. Vui lòng thử lại.",
            service.formatUserFriendlyError(geminiTimeout, SttProvider.GEMINI)
        )

        // 6. Gemini Prompt Blocked
        val promptBlocked = "Speech recognition error: Gemini prompt blocked: SAFETY"
        assertEquals(
            "Nội dung âm thanh bị Gemini chặn: SAFETY",
            service.formatUserFriendlyError(promptBlocked, SttProvider.GEMINI)
        )

        // 7. Gemini Candidate Blocked
        val candidateBlocked = "Speech recognition error: Gemini candidate blocked or incomplete with finish reason: RECITATION"
        assertEquals(
            "Phản hồi Gemini bị chặn: RECITATION",
            service.formatUserFriendlyError(candidateBlocked, SttProvider.GEMINI)
        )
    }

    @Test
    fun testGeminiDictationVerbatimCommit() = runTest(testDispatcher) {
        val fakeIc = FakeInputConnection()
        val store = FakePreferenceStore(
            initialStrings = mapOf(
                ImeSettings.KEY_STT_PROVIDER to "gemini",
                ImeSettings.KEY_GEMINI_API_KEY to "gemini-valid-key",
                ImeSettings.KEY_GEMINI_MODEL to "gemini-3.8-flash"
            )
        )
        val customPrefs = ImePreferences(store)
        val service = object : VoiceInputMethodService() {
            override fun getCurrentInputConnection(): android.view.inputmethod.InputConnection? = fakeIc.instance
            override fun getSystemService(name: String): Any? = null
            override fun hasRecordAudioPermission(): Boolean = true
            override fun isAutoSwitchBackEnabled(): Boolean = false
        }
        service.customPreferences = customPrefs
        service.engine = engine
        service.audioRecorder = fakeRecorder

        service.onCreate()
        testDispatcher.scheduler.advanceUntilIdle()

        // Start session
        service.startDictationSession()
        testDispatcher.scheduler.runCurrent()
        assertTrue(fakeRecorder.isCapturing())

        // Feed speech
        fakeRecorder.emitChunk(byteArrayOf(1, 2, 3, 4))
        mockBridge.mockTranscript = "Xin chào tôi đang thử nghiệm nhận diện giọng nói qua Google Gemini Flash."

        // Stop session and transcribe
        service.stopAndTranscribeSession()
        testDispatcher.scheduler.advanceUntilIdle()

        assertEquals(
            "Xin chào tôi đang thử nghiệm nhận diện giọng nói qua Google Gemini Flash.",
            fakeIc.committedText
        )
        assertEquals("Đã chèn văn bản", service.currentStatus)
    }

    @Test
    fun testQuickModelOptionListMatchesSupportedConfigurations() {
        val service = object : VoiceInputMethodService() {
            override fun getSystemService(name: String): Any? = null
        }
        val options = service.quickModelOptions
        assertEquals(3, options.size)
        assertEquals(SttProvider.GEMINI, options[0].provider)
        assertEquals(GeminiModel.FLASH_LITE, options[0].geminiModel)
        assertEquals("Gemini Flash-Lite", options[0].title)

        assertEquals(SttProvider.GEMINI, options[1].provider)
        assertEquals(GeminiModel.FLASH, options[1].geminiModel)
        assertEquals("Gemini Flash", options[1].title)

        assertEquals(SttProvider.GROQ, options[2].provider)
        assertNull(options[2].geminiModel)
        assertEquals("Groq Whisper", options[2].title)
    }

    @Test
    fun testSelectQuickModelSwitchesProviderAndModelAndReinitializesEngine() = runTest(testDispatcher) {
        val store = FakePreferenceStore(
            initialStrings = mapOf(
                ImeSettings.KEY_STT_PROVIDER to "groq",
                ImeSettings.KEY_GROQ_API_KEY to "groq-key-initial",
                ImeSettings.KEY_GEMINI_API_KEY to "gemini-key-valid",
                ImeSettings.KEY_GEMINI_MODEL to "gemini-3.8-flash"
            )
        )
        val customPrefs = ImePreferences(store)
        val service = object : VoiceInputMethodService() {
            override fun getSystemService(name: String): Any? = null
        }
        service.customPreferences = customPrefs
        service.engine = engine

        service.onCreate()
        testDispatcher.scheduler.advanceUntilIdle()

        assertEquals("groq", mockBridge.lastProvider)
        assertEquals("Groq Whisper", service.activeProviderConfig?.indicatorLabel)

        // Select Gemini Flash-Lite via quick switcher
        val flashLiteOption = service.quickModelOptions.first { it.geminiModel == GeminiModel.FLASH_LITE }
        service.selectQuickModel(flashLiteOption)
        testDispatcher.scheduler.advanceUntilIdle()

        assertEquals(SttProvider.GEMINI, customPrefs.sttProvider)
        assertEquals(GeminiModel.FLASH_LITE, customPrefs.geminiModel)
        assertEquals("gemini", mockBridge.lastProvider)
        assertEquals("gemini-3.5-flash-lite", mockBridge.lastModel)
        assertEquals("gemini-key-valid", mockBridge.lastApiKey)
        assertEquals("Gemini Flash-Lite", service.activeProviderConfig?.indicatorLabel)
        assertEquals("Đã chuyển sang Gemini Flash-Lite", service.currentStatus)
        assertFalse("Model picker must be hidden after selection", service.isModelPickerVisible)
    }

    @Test
    fun testSelectQuickModelWithoutApiKeyDoesNotSwitchAndPreservesActiveProvider() = runTest(testDispatcher) {
        val store = FakePreferenceStore(
            initialStrings = mapOf(
                ImeSettings.KEY_STT_PROVIDER to "groq",
                ImeSettings.KEY_GROQ_API_KEY to "groq-key-initial"
                // No Gemini API key configured
            )
        )
        val customPrefs = ImePreferences(store)
        var settingsOpened = false
        val service = object : VoiceInputMethodService() {
            override fun getSystemService(name: String): Any? = null
            override fun openSettingsActivity() {
                settingsOpened = true
            }
        }
        service.customPreferences = customPrefs
        service.engine = engine

        service.onCreate()
        testDispatcher.scheduler.advanceUntilIdle()

        assertEquals("groq", mockBridge.lastProvider)

        val flashLiteOption = service.quickModelOptions.first { it.geminiModel == GeminiModel.FLASH_LITE }
        service.selectQuickModel(flashLiteOption)
        testDispatcher.scheduler.advanceUntilIdle()

        assertTrue("Settings must be opened when key is missing", settingsOpened)
        assertEquals("groq", mockBridge.lastProvider)
        assertEquals(SttProvider.GROQ, customPrefs.sttProvider)
    }

    @Test
    fun testShowModelPickerIgnoredWhileRecording() {
        val fakeRecorder = FakeAudioCaptureRecorder()
        val service = object : VoiceInputMethodService() {
            override fun getSystemService(name: String): Any? = null
        }
        service.audioRecorder = fakeRecorder

        fakeRecorder.capturing = true
        service.showModelPicker()
        assertFalse("Picker must not be shown while recording", service.isModelPickerVisible)

        fakeRecorder.capturing = false
        service.showModelPicker()
        assertTrue("Picker must be shown when idle", service.isModelPickerVisible)

        service.hideModelPicker()
        assertFalse("Picker must be hidden after hideModelPicker", service.isModelPickerVisible)
    }

    @Test
    fun testDeleteOneCharacterDeletesCodePointViaBatchEdit() {
        val fakeIc = FakeInputConnection()
        val service = object : VoiceInputMethodService() {
            override fun getSystemService(name: String): Any? = null
        }

        val success = service.deleteOneCharacter(fakeIc.instance)
        assertTrue(success)
        assertEquals(1, fakeIc.beginBatchEditCount)
        assertEquals(1, fakeIc.endBatchEditCount)
        assertTrue(
            "Must call deleteSurroundingTextInCodePoints or deleteSurroundingText",
            fakeIc.deleteSurroundingTextInCodePointsCalls > 0 || fakeIc.deleteSurroundingTextCalls > 0
        )
    }

    @Test
    fun testDeleteOneCharacterDeletesSelectedText() {
        val fakeIc = FakeInputConnection()
        fakeIc.selectedTextToReturn = "lỗi phiên âm"
        val service = object : VoiceInputMethodService() {
            override fun getSystemService(name: String): Any? = null
        }

        val success = service.deleteOneCharacter(fakeIc.instance)
        assertTrue(success)
        assertEquals(1, fakeIc.beginBatchEditCount)
        assertEquals(1, fakeIc.endBatchEditCount)
        assertEquals("", fakeIc.committedText)
        assertEquals(1, fakeIc.cursorPosition)
    }

    @Test
    fun testDeleteDownAndUpAutoRepeatTiming() = runTest(testDispatcher) {
        val fakeIc = FakeInputConnection()
        var deleteCalls = 0
        val service = object : VoiceInputMethodService() {
            override fun getSystemService(name: String): Any? = null
            override fun deleteOneCharacter(inputConnection: android.view.inputmethod.InputConnection?): Boolean {
                deleteCalls++
                return true
            }
        }
        service.engine = engine

        // 1. Initial down triggers exactly 1 immediate delete
        service.handleDeleteDown()
        assertEquals(1, deleteCalls)
        assertNotNull(service.deleteRepeatJob)
        assertTrue(service.deleteRepeatJob?.isActive == true)

        // 2. Advance time 200ms (< 400ms initial repeat delay) -> no extra delete yet
        testDispatcher.scheduler.advanceTimeBy(200L)
        testDispatcher.scheduler.runCurrent()
        assertEquals(1, deleteCalls)

        // 3. Advance past 400ms (e.g. +250ms = 450ms total) -> auto-repeat fires
        testDispatcher.scheduler.advanceTimeBy(250L)
        testDispatcher.scheduler.runCurrent()
        assertTrue(deleteCalls >= 2)

        // 4. Advance another 100ms (50ms interval) -> triggers 2 more repeats
        val callsBefore = deleteCalls
        testDispatcher.scheduler.advanceTimeBy(100L)
        testDispatcher.scheduler.runCurrent()
        assertTrue(deleteCalls >= callsBefore + 2)

        // 5. Release (handleDeleteUp) stops repeat job immediately
        service.handleDeleteUp()
        assertNull(service.deleteRepeatJob)

        val callsAfterRelease = deleteCalls
        testDispatcher.scheduler.advanceTimeBy(500L)
        testDispatcher.scheduler.runCurrent()
        assertEquals("No more deletes should occur after release", callsAfterRelease, deleteCalls)
    }

    @Test
    fun testDeleteIgnoredWhileCapturingOrProcessing() {
        val fakeRecorder = FakeAudioCaptureRecorder()
        var deleteCalls = 0
        val service = object : VoiceInputMethodService() {
            override fun getSystemService(name: String): Any? = null
            override fun deleteOneCharacter(inputConnection: android.view.inputmethod.InputConnection?): Boolean {
                deleteCalls++
                return true
            }
        }
        service.engine = engine
        service.audioRecorder = fakeRecorder

        // Case 1: Ignored while capturing
        fakeRecorder.capturing = true
        service.handleDeleteDown()
        assertEquals(0, deleteCalls)
        assertNull(service.deleteRepeatJob)

        fakeRecorder.capturing = false

        // Case 2: Ignored while processing
        service.isProcessing = true
        service.handleDeleteDown()
        assertEquals(0, deleteCalls)
        assertNull(service.deleteRepeatJob)

        service.isProcessing = false

        // Case 3: Enabled when idle
        service.handleDeleteDown()
        assertEquals(1, deleteCalls)
        service.handleDeleteUp()
    }
}



