package com.voicetotext.android

import android.content.Context
import android.graphics.drawable.GradientDrawable
import android.inputmethodservice.InputMethodService
import android.os.Build
import android.os.IBinder
import android.util.Log
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import android.view.inputmethod.InputMethodManager
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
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
 * 5. Uses minimalist-ui warm bone palette (#F7F6F3, #FFFFFF, #111111, #787774).
 */
class VoiceInputMethodService : InputMethodService() {
    private val scope = CoroutineScope(Dispatchers.Main + SupervisorJob())
    private val engine = VoiceToTextEngine()

    private var rootView: View? = null
    private var statusTextView: TextView? = null
    private var micButton: Button? = null
    private var switchButton: Button? = null

    private var activeApiKey: String = ""

    companion object {
        private const val TAG = "VoiceIME"
        private const val PREFS_NAME = "voice_to_text_prefs"
        private const val KEY_GROQ_API_KEY = "groq_api_key"

        // Minimalist-ui warm monochrome palette
        private const val COLOR_BACKGROUND = 0xFFF7F6F3.toInt()
        private const val COLOR_SURFACE = 0xFFFFFFFF.toInt()
        private const val COLOR_BORDER = 0xFFEAEAEA.toInt()
        private const val COLOR_TEXT_PRIMARY = 0xFF111111.toInt()
        private const val COLOR_TEXT_MUTED = 0xFF787774.toInt()

        // Mic Button states
        private const val COLOR_MIC_IDLE_BG = 0xFF111111.toInt()
        private const val COLOR_MIC_IDLE_TEXT = 0xFFFFFFFF.toInt()
        private const val COLOR_MIC_RECORDING_BG = 0xFFFDEBEC.toInt()
        private const val COLOR_MIC_RECORDING_TEXT = 0xFF9F2F2D.toInt()
    }

    private fun createRoundedDrawable(
        bgColor: Int,
        cornerRadiusDp: Float = 20f,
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

        // Root container with warm bone background
        val layout = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp16, dp8, dp16, dp16)
            setBackgroundColor(COLOR_BACKGROUND)
            layoutParams = ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            )
        }

        // Minimalist Surface Card (White with #EAEAEA border)
        val surfaceCard = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            setPadding(dp16, dp12, dp16, dp12)
            background = createRoundedDrawable(COLOR_SURFACE, cornerRadiusDp = 16f, strokeColor = COLOR_BORDER, strokeWidthDp = 1)
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            )
        }

        // Status text display
        statusTextView = TextView(this).apply {
            text = "Sẵn sàng"
            setTextColor(COLOR_TEXT_MUTED)
            textSize = 14f
            gravity = Gravity.CENTER
            setPadding(0, 0, 0, dp12)
        }
        surfaceCard.addView(statusTextView)

        // Action button bar
        val buttonBar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            )
        }

        // Quick Switcher Button (🌐 / Switch to previous keyboard)
        switchButton = Button(this).apply {
            text = "🌐 Phím chính"
            textSize = 13f
            setTextColor(COLOR_TEXT_PRIMARY)
            background = createRoundedDrawable(COLOR_SURFACE, cornerRadiusDp = 20f, strokeColor = COLOR_BORDER, strokeWidthDp = 1)
            setPadding(dp16, dp8, dp16, dp8)
            setOnClickListener {
                switchToPreviousKeyboard()
            }
        }
        buttonBar.addView(switchButton)

        val spacer = View(this).apply {
            layoutParams = LinearLayout.LayoutParams(dp16, 1)
        }
        buttonBar.addView(spacer)

        // Center Microphone Dictation Toggle Button
        micButton = Button(this).apply {
            textSize = 14f
            setPadding(dp16, dp8, dp16, dp8)
            setOnClickListener {
                toggleRecording()
            }
        }
        updateMicButtonStyle(isRecording = false)
        buttonBar.addView(micButton)

        surfaceCard.addView(buttonBar)
        layout.addView(surfaceCard)

        rootView = layout
        return layout
    }

    override fun onStartInputView(info: EditorInfo?, restarting: Boolean) {
        super.onStartInputView(info, restarting)
        currentInputConnection?.requestCursorUpdates(InputConnection.CURSOR_UPDATE_IMMEDIATE)
        statusTextView?.text = "Sẵn sàng"
        updateMicButtonStyle(isRecording = false)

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

    private fun updateMicButtonStyle(isRecording: Boolean, isError: Boolean = false) {
        if (isRecording) {
            micButton?.background = createRoundedDrawable(
                COLOR_MIC_RECORDING_BG,
                cornerRadiusDp = 20f,
                strokeColor = COLOR_MIC_RECORDING_TEXT,
                strokeWidthDp = 1
            )
            micButton?.setTextColor(COLOR_MIC_RECORDING_TEXT)
            micButton?.text = "⏹ Dừng lại"
        } else if (isError) {
            micButton?.background = createRoundedDrawable(
                COLOR_MIC_RECORDING_BG,
                cornerRadiusDp = 20f,
                strokeColor = COLOR_MIC_RECORDING_TEXT,
                strokeWidthDp = 1
            )
            micButton?.setTextColor(COLOR_MIC_RECORDING_TEXT)
            micButton?.text = "🔄 Thử lại"
        } else {
            micButton?.background = createRoundedDrawable(
                COLOR_MIC_IDLE_BG,
                cornerRadiusDp = 20f
            )
            micButton?.setTextColor(COLOR_MIC_IDLE_TEXT)
            micButton?.text = "🎤 Bắt đầu nói"
        }
    }

    private fun toggleRecording() {
        scope.launch {
            if (engine.isListening()) {
                statusTextView?.text = "Đang xử lý..."
                micButton?.text = "⏳ Đang xử lý..."
                micButton?.isEnabled = false
                val result = engine.stopAndTranscribe()
                micButton?.isEnabled = true
                result.onSuccess { transcript ->
                    commitTextToInput(transcript)
                    statusTextView?.text = "Đã chèn văn bản"
                    updateMicButtonStyle(isRecording = false)
                }.onFailure { err ->
                    val errorMsg = err.message?.takeIf { it.isNotBlank() } ?: "Chưa thu được âm thanh"
                    statusTextView?.text = "Lỗi: $errorMsg"
                    updateMicButtonStyle(isRecording = false, isError = true)
                }
            } else {
                val started = engine.startListening()
                if (started.isSuccess) {
                    statusTextView?.text = "Đang nghe..."
                    updateMicButtonStyle(isRecording = true)
                } else {
                    val errorMsg = started.exceptionOrNull()?.message ?: "Không thể bật ghi âm"
                    statusTextView?.text = "Lỗi: $errorMsg"
                    updateMicButtonStyle(isRecording = false, isError = true)
                }
            }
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

    /**
     * Obtains the window token cleanly, simplifying the 4-hop window chain.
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
            if (shouldOfferSwitchingToNextInputMethod()) {
                val switched = switchToPreviousInputMethod()
                if (!switched) {
                    imm?.showInputMethodPicker()
                }
            } else {
                imm?.showInputMethodPicker()
            }
        } else {
            val token = getImeWindowToken()
            val switched = if (token != null && imm != null) {
                imm.switchToLastInputMethod(token)
            } else {
                false
            }
            if (!switched) {
                imm?.showInputMethodPicker()
            }
        }
    }

    override fun onDestroy() {
        super.onDestroy()
        engine.destroy()
        scope.cancel()
        Log.i(TAG, "VoiceInputMethodService destroyed")
    }
}
