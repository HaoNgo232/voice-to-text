package com.voicetotext.android

import android.inputmethodservice.InputMethodService
import android.os.Build
import android.util.Log
import android.view.View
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
 * 2. Injects UTF-8 text directly via InputConnection.commitText(text, 1).
 * 3. Requires zero Accessibility or Overlay permissions, allowing banking apps to run unimpeded.
 * 4. Enables quick one-tap switching back to the user's primary keyboard.
 */
class VoiceInputMethodService : InputMethodService() {
    private val scope = CoroutineScope(Dispatchers.Main + SupervisorJob())
    private val engine = VoiceToTextEngine()

    private var statusTextView: TextView? = null
    private var micButton: Button? = null
    private var switchButton: Button? = null

    companion object {
        private const val TAG = "VoiceIME"
    }

    override fun onCreate() {
        super.onCreate()
        Log.i(TAG, "VoiceInputMethodService created")

        val cacheDir = File(cacheDir, "audio_buffer")
        scope.launch {
            engine.initialize(apiKey = "mock", cacheDir = cacheDir)
        }
    }

    override fun onCreateInputView(): View {
        // Minimal programmatic layout for Voice IME keyboard view
        val layout = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(32, 24, 32, 32)
            setBackgroundColor(0xFF1E1E1E.toInt())
        }

        statusTextView = TextView(this).apply {
            text = "Voice IME sẵn sàng"
            setTextColor(0xFFE0E0E0.toInt())
            textSize = 14f
            textAlignment = View.TEXT_ALIGNMENT_CENTER
        }
        layout.addView(statusTextView)

        val buttonBar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            setPadding(0, 16, 0, 0)
        }

        // Quick Switcher Button (🌐 / Switch to previous keyboard)
        switchButton = Button(this).apply {
            text = "🌐 Phím chính"
            setOnClickListener {
                switchToPreviousKeyboard()
            }
        }
        buttonBar.addView(switchButton)

        // Center Microphone Dictation Toggle Button
        micButton = Button(this).apply {
            text = "🎤 Bắt đầu nói"
            setOnClickListener {
                toggleRecording()
            }
        }
        buttonBar.addView(micButton)

        layout.addView(buttonBar)
        return layout
    }

    override fun onStartInputView(info: EditorInfo?, restarting: Boolean) {
        super.onStartInputView(info, restarting)
        statusTextView?.text = "Nhấn 🎤 để nhập tiếng Việt"
    }

    private fun toggleRecording() {
        scope.launch {
            if (engine.isListening()) {
                statusTextView?.text = "Đang phiên âm..."
                val result = engine.stopAndTranscribe()
                result.onSuccess { transcript ->
                    commitTextToInput(transcript)
                    statusTextView?.text = "Đã chèn: $transcript"
                    micButton?.text = "🎤 Bắt đầu nói"
                }.onFailure { err ->
                    statusTextView?.text = "Lỗi: ${err.message}"
                    micButton?.text = "🔄 Thử lại"
                }
            } else {
                val started = engine.startListening()
                if (started.isSuccess) {
                    statusTextView?.text = "Đang lắng nghe..."
                    micButton?.text = "⏹ Dừng lại"
                } else {
                    statusTextView?.text = "Không thể bật ghi âm"
                }
            }
        }
    }

    /**
     * Commits transcribed text directly into the active target input field via InputConnection.
     */
    fun commitTextToInput(text: String) {
        val ic: InputConnection? = currentInputConnection
        if (ic != null) {
            ic.commitText(text, 1)
            Log.i(TAG, "Committed text into InputConnection: $text")
        } else {
            Log.w(TAG, "No active InputConnection available to commit text")
        }
    }

    /**
     * Instantly switches back to the user's primary keyboard (e.g. Gboard, Laban Key).
     */
    fun switchToPreviousKeyboard() {
        val imm = getSystemService(INPUT_METHOD_SERVICE) as? InputMethodManager ?: return
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            switchToPreviousInputMethod()
        } else {
            val token = window?.window?.attributes?.token
            if (token != null) {
                imm.switchToLastInputMethod(token)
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
