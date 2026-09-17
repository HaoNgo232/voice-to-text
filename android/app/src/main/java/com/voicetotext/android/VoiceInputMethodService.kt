package com.voicetotext.android

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.inputmethodservice.InputMethodService
import android.os.Build
import android.os.IBinder
import android.util.Log
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import android.view.inputmethod.InputMethodManager
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.content.ContextCompat
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import java.io.File

/**
 * Android Voice IME (InputMethodService) Text Injection Service.
 *
 * Implements the architecture defined in ADR-0003:
 * 1. Registered as an official Voice IME in AndroidManifest.xml.
 * 2. Injects UTF-8 text directly via InputConnection.commitText(text, 1) and requestCursorUpdates.
 * 3. Requires zero Accessibility or Overlay permissions, allowing banking apps to run unimpeded.
 * 4. Enables quick one-tap switching back to the user's primary keyboard via switchInputMethod / showInputMethodPicker.
 * 5. Uses minimalist-ui warm bone palette (#F7F6F3, #FFFFFF, #111111, #787774, #FDEBEC, #9F2F2D).
 * 6. Dual-Activation: Tap-to-toggle vs Press-and-Hold (Push-to-Talk, 350ms threshold).
 * 7. Live Waveform View and Session Timer (00:00).
 * 8. Live Audio capture via AudioRecord (16kHz mono PCM) streamed to Rust DictationEngine with real-time RMS amplitude.
 * 9. Auto-switch back to primary keyboard upon successful text injection (configurable via KEY_AUTO_SWITCH_BACK).
 * 10. Zero re-speaking retry resilience on transcription / network error via engine.retryLast().
 */
class VoiceInputMethodService : InputMethodService() {
    private val scope = CoroutineScope(Dispatchers.Main + SupervisorJob())
    
    // Injected or defaulted components to support hermetic unit testing
    var engine: VoiceToTextEngine = VoiceToTextEngine()
    var audioRecorder: AudioCaptureRecorder = LiveAudioRecorder()
    val activationStateMachine = ImeActivationStateMachine()

    private var rootView: View? = null
    private var statusTextView: TextView? = null
    private var timerTextView: TextView? = null
    private var waveformView: WaveformView? = null
    private var micButton: Button? = null
    private var switchButton: Button? = null
    private var openSettingsButton: Button? = null

    private var timerJob: Job? = null
    private var sessionDurationSeconds: Long = 0L
    private var isErrorState: Boolean = false
    private var isProcessing: Boolean = false

    private var activeApiKey: String = ""

    companion object {
        private const val TAG = "VoiceIME"
        const val PREFS_NAME = "voice_to_text_prefs"
        const val KEY_GROQ_API_KEY = "groq_api_key"
        const val KEY_AUTO_SWITCH_BACK = "auto_switch_back"

        // Minimalist-ui warm monochrome palette
        private const val COLOR_BACKGROUND = 0xFFF7F6F3.toInt()
        private const val COLOR_SURFACE = 0xFFFFFFFF.toInt()
        private const val COLOR_BORDER = 0xFFEAEAEA.toInt()
        private const val COLOR_TEXT_PRIMARY = 0xFF111111.toInt()
        private const val COLOR_TEXT_MUTED = 0xFF787774.toInt()

        // Mic Button states adhering to minimalist-ui
        private const val COLOR_MIC_IDLE_BG = 0xFF111111.toInt()
        private const val COLOR_MIC_IDLE_TEXT = 0xFFFFFFFF.toInt()
        private const val COLOR_MIC_ACTIVE_BG = 0xFFFDEBEC.toInt()
        private const val COLOR_MIC_ACTIVE_TEXT = 0xFF9F2F2D.toInt()
    }

    private fun createRoundedDrawable(
        bgColor: Int,
        cornerRadiusDp: Float = 8f,
        strokeColor: Int? = null,
        strokeWidthDp: Int = 1
    ): GradientDrawable {
        val density = resources.displayMetrics.density
        return GradientDrawable().apply {
            shape = GradientDrawable.RECTANGLE
            cornerRadius = cornerRadiusDp * density
            setColor(bgColor)
            if (strokeColor != null) {
                setStroke((strokeWidthDp * density).toInt(), strokeColor)
            }
        }
    }

    private fun getApiKey(): String {
        val prefs = getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        return prefs.getString(KEY_GROQ_API_KEY, null)?.takeIf { it.isNotBlank() }
            ?: System.getenv("GROQ_API_KEY")?.takeIf { it.isNotBlank() }
            ?: "mock"
    }

    fun isAutoSwitchBackEnabled(): Boolean {
        val prefs = getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        return prefs.getBoolean(KEY_AUTO_SWITCH_BACK, true)
    }

    override fun onCreate() {
        super.onCreate()
        Log.i(TAG, "VoiceInputMethodService created")

        val cacheDir = File(cacheDir, "audio_buffer")
        val key = getApiKey()
        activeApiKey = key
        scope.launch {
            engine.initialize(apiKey = key, cacheDir = cacheDir)
        }
    }

    override fun onCreateInputView(): View {
        val density = resources.displayMetrics.density
        val dp8 = (8 * density).toInt()
        val dp12 = (12 * density).toInt()
        val dp16 = (16 * density).toInt()
        val dp20 = (20 * density).toInt()

        // Root container with warm bone background (#F7F6F3)
        val layout = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp16, dp8, dp16, dp16)
            setBackgroundColor(COLOR_BACKGROUND)
            layoutParams = ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            )
        }

        // Minimalist Surface Card (White #FFFFFF with #EAEAEA 1px border)
        val surfaceCard = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            setPadding(dp16, dp12, dp16, dp16)
            background = createRoundedDrawable(COLOR_SURFACE, cornerRadiusDp = 16f, strokeColor = COLOR_BORDER, strokeWidthDp = 1)
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            )
        }

        // Top Row: Quick Switcher (left) & Session Timer (right)
        val topRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            )
        }

        // Quick Switcher Button (Bàn phím chính)
        switchButton = Button(this).apply {
            text = "Bàn phím chính"
            textSize = 13f
            setTextColor(COLOR_TEXT_PRIMARY)
            background = createRoundedDrawable(COLOR_SURFACE, cornerRadiusDp = 8f, strokeColor = COLOR_BORDER, strokeWidthDp = 1)
            setPadding(dp12, dp8, dp12, dp8)
            setOnClickListener {
                switchToPreviousKeyboard()
            }
        }
        topRow.addView(switchButton)

        // Spacer to push timer to the right
        val flexSpacer = View(this).apply {
            layoutParams = LinearLayout.LayoutParams(0, 1, 1f)
        }
        topRow.addView(flexSpacer)

        // Session Timer display (00:00)
        timerTextView = TextView(this).apply {
            text = "00:00"
            textSize = 13f
            typeface = Typeface.MONOSPACE
            setTextColor(COLOR_TEXT_MUTED)
            gravity = Gravity.CENTER_VERTICAL
            visibility = View.INVISIBLE
        }
        topRow.addView(timerTextView)

        surfaceCard.addView(topRow)

        // Status text display
        statusTextView = TextView(this).apply {
            text = "Sẵn sàng"
            setTextColor(COLOR_TEXT_MUTED)
            textSize = 14f
            gravity = Gravity.CENTER
            setPadding(0, dp8, 0, dp8)
        }
        surfaceCard.addView(statusTextView)

        // Open settings / permission button (hidden by default, shown if permission missing)
        openSettingsButton = Button(this).apply {
            text = "Mở ứng dụng để cấp quyền Micro"
            textSize = 13f
            setTextColor(COLOR_MIC_ACTIVE_TEXT)
            background = createRoundedDrawable(COLOR_MIC_ACTIVE_BG, cornerRadiusDp = 8f, strokeColor = COLOR_MIC_ACTIVE_TEXT, strokeWidthDp = 1)
            setPadding(dp12, dp8, dp12, dp8)
            visibility = View.GONE
            setOnClickListener {
                openMainActivityForPermission()
            }
        }
        surfaceCard.addView(openSettingsButton)

        // Live Waveform visualization canvas
        waveformView = WaveformView(this).apply {
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                (36 * density).toInt()
            ).apply {
                bottomMargin = dp12
            }
        }
        surfaceCard.addView(waveformView)

        // Center Microphone Dictation Button with Dual-Activation
        micButton = Button(this).apply {
            textSize = 15f
            setPadding(dp20, dp12, dp20, dp12)
            setOnTouchListener { _, event ->
                handleMicTouchEvent(event)
            }
        }
        updateMicButtonStyle(isSessionActive = false)
        surfaceCard.addView(micButton)

        layout.addView(surfaceCard)

        rootView = layout
        return layout
    }

    override fun onStartInputView(info: EditorInfo?, restarting: Boolean) {
        super.onStartInputView(info, restarting)
        currentInputConnection?.requestCursorUpdates(InputConnection.CURSOR_UPDATE_IMMEDIATE)
        statusTextView?.text = "Sẵn sàng"
        timerTextView?.text = "00:00"
        timerTextView?.visibility = View.INVISIBLE
        openSettingsButton?.visibility = View.GONE
        waveformView?.setDictating(false)
        isErrorState = false
        isProcessing = false
        activationStateMachine.reset()
        updateMicButtonStyle(isSessionActive = false)

        // Re-read dynamic API key configuration in case user updated in MainActivity
        val currentKey = getApiKey()
        if (currentKey != activeApiKey) {
            activeApiKey = currentKey
            val cacheDir = File(cacheDir, "audio_buffer")
            scope.launch {
                engine.initialize(apiKey = currentKey, cacheDir = cacheDir)
            }
        }
    }

    /**
     * Handles touch interactions on the mic button:
     * - Tap to retry if in error state.
     * - Tap-to-toggle vs Press-and-Hold (350ms threshold) via [ImeActivationStateMachine].
     */
    private fun handleMicTouchEvent(event: MotionEvent): Boolean {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                if (isProcessing) {
                    return true
                }
                if (isErrorState) {
                    retryLastTranscription()
                    return true
                }
                val now = System.currentTimeMillis()
                val action = activationStateMachine.onDown(now)
                executeActivationAction(action)
                return true
            }
            MotionEvent.ACTION_UP -> {
                val now = System.currentTimeMillis()
                val action = activationStateMachine.onUp(now)
                if (!isProcessing && !isErrorState) {
                    executeActivationAction(action)
                }
                return true
            }
            MotionEvent.ACTION_CANCEL -> {
                val action = activationStateMachine.onCancel()
                if (!isProcessing && !isErrorState) {
                    executeActivationAction(action)
                }
                return true
            }
            else -> return false
        }
    }

    private fun executeActivationAction(action: TouchAction) {
        when (action) {
            TouchAction.StartSession -> {
                startDictationSession()
            }
            TouchAction.StopAndTranscribe -> {
                stopAndTranscribeSession()
            }
            TouchAction.None -> {
                // Keep current state
            }
        }
    }

    /**
     * Checks if RECORD_AUDIO runtime permission is granted.
     */
    fun hasRecordAudioPermission(): Boolean {
        return ContextCompat.checkSelfPermission(
            this,
            Manifest.permission.RECORD_AUDIO
        ) == PackageManager.PERMISSION_GRANTED
    }

    private fun startDictationSession() {
        if (!hasRecordAudioPermission()) {
            statusTextView?.text = "Chưa cấp quyền Micro. Vui lòng mở ứng dụng để cấp quyền."
            openSettingsButton?.visibility = View.VISIBLE
            isErrorState = true
            updateMicButtonStyle(isSessionActive = false, isError = true)
            activationStateMachine.reset()
            return
        }

        openSettingsButton?.visibility = View.GONE
        scope.launch {
            val started = engine.startListening()
            if (started.isSuccess) {
                // Start live audio capture streaming into engine
                val captureStarted = audioRecorder.startCapture(object : AudioCaptureListener {
                    override fun onPcmChunk(chunk: ByteArray) {
                        engine.feedPcmChunk(chunk)
                    }

                    override fun onAmplitude(amplitude: Float) {
                        waveformView?.updateAmplitude(amplitude)
                    }

                    override fun onError(errorMessage: String) {
                        scope.launch {
                            statusTextView?.text = "Lỗi thu âm: $errorMessage"
                            isErrorState = true
                            stopTimer()
                            waveformView?.setDictating(false)
                            updateMicButtonStyle(isSessionActive = false, isError = true)
                            activationStateMachine.reset()
                        }
                    }
                })

                if (!captureStarted) {
                    engine.destroy() // reset state
                    statusTextView?.text = "Lỗi: Không thể khởi động thiết bị thu âm"
                    isErrorState = true
                    updateMicButtonStyle(isSessionActive = false, isError = true)
                    activationStateMachine.reset()
                    return@launch
                }

                isErrorState = false
                statusTextView?.text = "Đang nghe..."
                updateMicButtonStyle(isSessionActive = true)
                waveformView?.setDictating(true)
                startTimer()
            } else {
                val errorMsg = started.exceptionOrNull()?.message ?: "Không thể bật ghi âm"
                statusTextView?.text = "Lỗi: $errorMsg"
                isErrorState = true
                updateMicButtonStyle(isSessionActive = false, isError = true)
                activationStateMachine.reset()
            }
        }
    }

    private fun stopAndTranscribeSession() {
        audioRecorder.stopCapture()
        stopTimer()
        waveformView?.setDictating(false)
        executeTranscriptionPipeline(
            processingStatus = "Đang xử lý...",
            action = { engine.stopAndTranscribe() },
            fallbackError = "Chưa thu được âm thanh",
            resetOnSuccess = false
        )
    }

    private fun retryLastTranscription() {
        executeTranscriptionPipeline(
            processingStatus = "Đang xử lý lại...",
            action = { engine.retryLast() },
            fallbackError = "Thử lại không thành công",
            resetOnSuccess = true
        )
    }

    /**
     * Unified transcription execution pipeline for both initial dictation stop and retry attempts.
     *
     * Critical for Touch gesture reliability:
     * We deliberately do NOT set micButton.isEnabled = false during processing. Disabling the
     * button mid-gesture causes Android's ViewGroup to cancel or consume MotionEvent.ACTION_UP,
     * which leaves [ImeActivationStateMachine] stranded in ReleasePendingAfterStop state.
     * Instead, [isProcessing] flag safely absorbs any redundant taps without breaking touch streams.
     */
    private fun executeTranscriptionPipeline(
        processingStatus: String,
        action: suspend () -> Result<String>,
        fallbackError: String,
        resetOnSuccess: Boolean
    ) {
        isProcessing = true
        statusTextView?.text = processingStatus
        micButton?.text = "Đang xử lý..."
        scope.launch {
            val result = action()
            isProcessing = false
            result.onSuccess { transcript ->
                commitTextToInput(transcript)
                statusTextView?.text = "Đã chèn văn bản"
                isErrorState = false
                if (resetOnSuccess) {
                    activationStateMachine.reset()
                }
                updateMicButtonStyle(isSessionActive = false)

                // Auto-switch back to previous keyboard if enabled in settings
                if (isAutoSwitchBackEnabled()) {
                    switchToPreviousKeyboard()
                }
            }.onFailure { err ->
                val errorMsg = err.message?.takeIf { it.isNotBlank() } ?: fallbackError
                statusTextView?.text = "Lỗi: $errorMsg"
                isErrorState = true
                updateMicButtonStyle(isSessionActive = false, isError = true)
            }
        }
    }

    private fun startTimer() {
        stopTimer()
        sessionDurationSeconds = 0L
        timerTextView?.text = SessionTimerHelper.formatDuration(0L)
        timerTextView?.visibility = View.VISIBLE
        timerJob = scope.launch {
            while (isActive) {
                delay(1000L)
                sessionDurationSeconds++
                timerTextView?.text = SessionTimerHelper.formatDuration(sessionDurationSeconds)
            }
        }
    }

    private fun stopTimer() {
        timerJob?.cancel()
        timerJob = null
    }

    private fun updateMicButtonStyle(isSessionActive: Boolean, isError: Boolean = false) {
        val bgColor = when {
            isSessionActive || isError -> COLOR_MIC_ACTIVE_BG
            else -> COLOR_MIC_IDLE_BG
        }
        val textColor = when {
            isSessionActive || isError -> COLOR_MIC_ACTIVE_TEXT
            else -> COLOR_MIC_IDLE_TEXT
        }
        val strokeColor = if (isSessionActive || isError) COLOR_MIC_ACTIVE_TEXT else null
        val label = when {
            isSessionActive -> "Dừng lại"
            isError -> "Thử lại"
            else -> "Bắt đầu nói"
        }

        micButton?.apply {
            background = createRoundedDrawable(
                bgColor = bgColor,
                cornerRadiusDp = 8f,
                strokeColor = strokeColor,
                strokeWidthDp = 1
            )
            setTextColor(textColor)
            text = label
        }
    }

    /**
     * Commits transcribed text directly into the active target input field via InputConnection,
     * and updates the cursor position per ADR-0003 §3.
     */
    fun commitTextToInput(text: String) {
        val ic: InputConnection? = currentInputConnection
        if (ic != null) {
            ic.commitText(text, 1)
            ic.requestCursorUpdates(InputConnection.CURSOR_UPDATE_IMMEDIATE)
            Log.i(TAG, "Committed text into InputConnection: $text")
        } else {
            Log.w(TAG, "No active InputConnection available to commit text")
        }
    }

    private fun openMainActivityForPermission() {
        try {
            val intent = Intent(this, MainActivity::class.java).apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            startActivity(intent)
        } catch (e: Exception) {
            Log.e(TAG, "Không thể mở MainActivity", e)
        }
    }

    /**
     * Obtains the window token cleanly, simplifying the window token hierarchy.
     */
    private fun getImeWindowToken(): IBinder? {
        return rootView?.windowToken ?: window?.window?.attributes?.token
    }

    /**
     * Instantly switches back to the user's primary keyboard (e.g. Gboard, Laban Key)
     * adhering to ADR-0003 §4 with graceful fallback to showInputMethodPicker.
     */
    @Suppress("DEPRECATION")
    fun switchToPreviousKeyboard() {
        val imm = getSystemService(INPUT_METHOD_SERVICE) as? InputMethodManager
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            val switched = try {
                if (shouldOfferSwitchingToNextInputMethod()) {
                    switchToPreviousInputMethod()
                } else {
                    false
                }
            } catch (e: Exception) {
                Log.w(TAG, "Failed to switch to previous input method via API 28+ API", e)
                false
            }
            if (!switched) {
                imm?.showInputMethodPicker()
            }
        } else {
            val token = getImeWindowToken()
            val switched = try {
                if (token != null && imm != null) {
                    imm.switchToLastInputMethod(token)
                } else {
                    false
                }
            } catch (e: Exception) {
                Log.w(TAG, "Failed to switch to last input method via pre-P API", e)
                false
            }
            if (!switched) {
                imm?.showInputMethodPicker()
            }
        }
    }

    override fun onDestroy() {
        super.onDestroy()
        audioRecorder.stopCapture()
        stopTimer()
        waveformView?.setDictating(false)
        engine.destroy()
        scope.cancel()
        Log.i(TAG, "VoiceInputMethodService destroyed")
    }
}
