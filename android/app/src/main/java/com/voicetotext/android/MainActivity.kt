package com.voicetotext.android

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.provider.Settings
import android.text.InputType
import android.view.View
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast
import androidx.appcompat.app.AppCompatActivity
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat

/**
 * Onboarding and Settings Activity for Voice To Text Android IME.
 *
 * Directs users to:
 * 1. Grant RECORD_AUDIO microphone permission.
 * 2. Enable Voice IME in Android Language & Input settings.
 * 3. Configure Groq Cloud API Key for high-accuracy Vietnamese Whisper STT.
 */
class MainActivity : AppCompatActivity() {

    private lateinit var statusLabel: TextView
    private lateinit var apiKeyStatusLabel: TextView
    private lateinit var permissionBtn: Button
    private lateinit var enableImeBtn: Button
    private lateinit var apiKeyInput: EditText
    private lateinit var saveKeyBtn: Button

    companion object {
        const val PREFS_NAME = "voice_to_text_prefs"
        const val KEY_GROQ_API_KEY = "groq_api_key"
        private const val REQUEST_RECORD_AUDIO = 101

        private const val COLOR_BACKGROUND = 0xFFF7F6F3.toInt()
        private const val COLOR_SURFACE = 0xFFFFFFFF.toInt()
        private const val COLOR_BORDER = 0xFFEAEAEA.toInt()
        private const val COLOR_TEXT_PRIMARY = 0xFF111111.toInt()
        private const val COLOR_TEXT_MUTED = 0xFF787774.toInt()
        private const val COLOR_BUTTON_BG = 0xFF111111.toInt()
        private const val COLOR_BUTTON_TEXT = 0xFFFFFFFF.toInt()
    }

    private fun createRoundedDrawable(
        bgColor: Int,
        cornerRadiusDp: Float = 12f,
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

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val density = resources.displayMetrics.density
        val dp16 = (16 * density).toInt()
        val dp24 = (24 * density).toInt()

        val scrollView = ScrollView(this).apply {
            setBackgroundColor(COLOR_BACKGROUND)
        }

        val layout = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp24, dp24, dp24, dp24)
        }

        val title = TextView(this).apply {
            text = "Voice To Text - Bàn phím giọng nói"
            textSize = 20f
            setTextColor(COLOR_TEXT_PRIMARY)
            setPadding(0, 0, 0, (8 * density).toInt())
        }
        layout.addView(title)

        val subtitle = TextView(this).apply {
            text = "Thiết lập bàn phím nhận diện giọng nói tiếng Việt mượt mà."
            textSize = 14f
            setTextColor(COLOR_TEXT_MUTED)
            setPadding(0, 0, 0, dp24)
        }
        layout.addView(subtitle)

        // Step 1 & 2 Card: Permissions & IME Setup
        val setupCard = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = createRoundedDrawable(COLOR_SURFACE, 16f, COLOR_BORDER, 1)
            setPadding(dp16, dp16, dp16, dp16)
        }

        statusLabel = TextView(this).apply {
            text = "Kiểm tra quyền và cài đặt..."
            textSize = 14f
            setTextColor(COLOR_TEXT_PRIMARY)
            setPadding(0, 0, 0, (12 * density).toInt())
        }
        setupCard.addView(statusLabel)

        permissionBtn = Button(this).apply {
            text = "1. Cấp quyền Micro (RECORD_AUDIO)"
            background = createRoundedDrawable(COLOR_BUTTON_BG, 10f)
            setTextColor(COLOR_BUTTON_TEXT)
            setOnClickListener {
                ActivityCompat.requestPermissions(
                    this@MainActivity,
                    arrayOf(Manifest.permission.RECORD_AUDIO),
                    REQUEST_RECORD_AUDIO
                )
            }
        }
        setupCard.addView(permissionBtn)

        val spacer1 = View(this).apply {
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                (12 * density).toInt()
            )
        }
        setupCard.addView(spacer1)

        enableImeBtn = Button(this).apply {
            text = "2. Bật Bàn phím trong Cài đặt"
            background = createRoundedDrawable(COLOR_SURFACE, 10f, COLOR_BORDER, 1)
            setTextColor(COLOR_TEXT_PRIMARY)
            setOnClickListener {
                val intent = Intent(Settings.ACTION_INPUT_METHOD_SETTINGS)
                startActivity(intent)
            }
        }
        setupCard.addView(enableImeBtn)

        layout.addView(setupCard)

        val spacerCard = View(this).apply {
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                dp24
            )
        }
        layout.addView(spacerCard)

        // Step 3 Card: API Key Configuration
        val apiCard = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = createRoundedDrawable(COLOR_SURFACE, 16f, COLOR_BORDER, 1)
            setPadding(dp16, dp16, dp16, dp16)
        }

        val apiTitle = TextView(this).apply {
            text = "3. Cấu hình Groq API Key"
            textSize = 16f
            setTextColor(COLOR_TEXT_PRIMARY)
            setPadding(0, 0, 0, (8 * density).toInt())
        }
        apiCard.addView(apiTitle)

        apiKeyStatusLabel = TextView(this).apply {
            text = "Chưa cấu hình API Key (sử dụng chế độ mô phỏng)"
            textSize = 13f
            setTextColor(COLOR_TEXT_MUTED)
            setPadding(0, 0, 0, (12 * density).toInt())
        }
        apiCard.addView(apiKeyStatusLabel)

        val prefs = getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        val savedKey = prefs.getString(KEY_GROQ_API_KEY, "") ?: ""

        apiKeyInput = EditText(this).apply {
            hint = "gsk_..."
            setText(savedKey)
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
            background = createRoundedDrawable(COLOR_SURFACE, 8f, COLOR_BORDER, 1)
            setTextColor(COLOR_TEXT_PRIMARY)
            setHintTextColor(COLOR_TEXT_MUTED)
            setPadding(dp16, (12 * density).toInt(), dp16, (12 * density).toInt())
        }
        apiCard.addView(apiKeyInput)

        val spacer2 = View(this).apply {
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                (12 * density).toInt()
            )
        }
        apiCard.addView(spacer2)

        saveKeyBtn = Button(this).apply {
            text = "Lưu Khóa API Groq"
            background = createRoundedDrawable(COLOR_BUTTON_BG, 10f)
            setTextColor(COLOR_BUTTON_TEXT)
            setOnClickListener {
                val key = apiKeyInput.text.toString().trim()
                prefs.edit().putString(KEY_GROQ_API_KEY, key).apply()
                Toast.makeText(this@MainActivity, "Đã lưu Groq API Key", Toast.LENGTH_SHORT).show()
                updateApiKeyStatus()
            }
        }
        apiCard.addView(saveKeyBtn)

        layout.addView(apiCard)

        scrollView.addView(layout)
        setContentView(scrollView)

        updateStatus()
        updateApiKeyStatus()
    }

    override fun onResume() {
        super.onResume()
        updateStatus()
        updateApiKeyStatus()
    }

    private fun updateStatus() {
        val hasMic = ContextCompat.checkSelfPermission(
            this,
            Manifest.permission.RECORD_AUDIO
        ) == PackageManager.PERMISSION_GRANTED

        if (hasMic) {
            statusLabel.text = "Quyền Micro: Đã cấp ✅\nBấm bước 2 để kích hoạt Bàn phím Giọng nói."
            permissionBtn.isEnabled = false
        } else {
            statusLabel.text = "Quyền Micro: Chưa cấp ⚠️\nVui lòng cấp quyền micro để nhận diện giọng nói."
            permissionBtn.isEnabled = true
        }
    }

    private fun updateApiKeyStatus() {
        val prefs = getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        val key = prefs.getString(KEY_GROQ_API_KEY, "") ?: ""
        if (key.isNotBlank()) {
            val masked = if (key.length > 8) {
                "${key.take(4)}...${key.takeLast(4)}"
            } else {
                "********"
            }
            apiKeyStatusLabel.text = "API Key: Đã lưu ($masked) ✅"
        } else {
            apiKeyStatusLabel.text = "Chưa cấu hình API Key (sử dụng chế độ mô phỏng)"
        }
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode == REQUEST_RECORD_AUDIO) {
            updateStatus()
        }
    }
}
