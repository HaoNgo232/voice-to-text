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
import android.view.inputmethod.InputMethodManager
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
 * Directs users through 3 onboarding steps adhering to minimalist-ui:
 * 1. Grant RECORD_AUDIO microphone permission.
 * 2. Enable Voice IME in Android Language & Input settings, with quick switcher test.
 * 3. Configure Groq Cloud API Key for high-accuracy Vietnamese Whisper STT.
 */
class MainActivity : AppCompatActivity() {

    private lateinit var statusLabel: TextView
    private lateinit var imeStatusLabel: TextView
    private lateinit var apiKeyStatusLabel: TextView
    private lateinit var permissionBtn: Button
    private lateinit var enableImeBtn: Button
    private lateinit var switchImeBtn: Button
    private lateinit var testInputEdit: EditText
    private lateinit var apiKeyInput: EditText
    private lateinit var saveKeyBtn: Button
    private lateinit var autoSwitchBackSwitch: androidx.appcompat.widget.SwitchCompat

    companion object {
        const val PREFS_NAME = "voice_to_text_prefs"
        const val KEY_GROQ_API_KEY = "groq_api_key"
        const val KEY_AUTO_SWITCH_BACK = "auto_switch_back"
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

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val density = resources.displayMetrics.density
        val dp12 = (12 * density).toInt()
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

        // Step 1: Microphone Permission Card
        val step1Card = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = createRoundedDrawable(COLOR_SURFACE, 16f, COLOR_BORDER, 1)
            setPadding(dp16, dp16, dp16, dp16)
        }

        val step1Title = TextView(this).apply {
            text = "Bước 1: Quyền ghi âm Micro"
            textSize = 16f
            setTextColor(COLOR_TEXT_PRIMARY)
            setPadding(0, 0, 0, (8 * density).toInt())
        }
        step1Card.addView(step1Title)

        statusLabel = TextView(this).apply {
            text = "Kiểm tra quyền micro..."
            textSize = 13f
            setTextColor(COLOR_TEXT_MUTED)
            setPadding(0, 0, 0, dp12)
        }
        step1Card.addView(statusLabel)

        permissionBtn = Button(this).apply {
            text = "Cấp quyền Micro (RECORD_AUDIO)"
            background = createRoundedDrawable(COLOR_BUTTON_BG, 8f)
            setTextColor(COLOR_BUTTON_TEXT)
            setOnClickListener {
                ActivityCompat.requestPermissions(
                    this@MainActivity,
                    arrayOf(Manifest.permission.RECORD_AUDIO),
                    REQUEST_RECORD_AUDIO
                )
            }
        }
        step1Card.addView(permissionBtn)
        layout.addView(step1Card)

        val spacer1 = View(this).apply {
            layoutParams = LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp16)
        }
        layout.addView(spacer1)

        // Step 2: System IME Activation Card
        val step2Card = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = createRoundedDrawable(COLOR_SURFACE, 16f, COLOR_BORDER, 1)
            setPadding(dp16, dp16, dp16, dp16)
        }

        val step2Title = TextView(this).apply {
            text = "Bước 2: Kích hoạt Bàn phím hệ thống"
            textSize = 16f
            setTextColor(COLOR_TEXT_PRIMARY)
            setPadding(0, 0, 0, (8 * density).toInt())
        }
        step2Card.addView(step2Title)

        imeStatusLabel = TextView(this).apply {
            text = "Kiểm tra trạng thái bàn phím..."
            textSize = 13f
            setTextColor(COLOR_TEXT_MUTED)
            setPadding(0, 0, 0, dp12)
        }
        step2Card.addView(imeStatusLabel)

        enableImeBtn = Button(this).apply {
            text = "Mở Cài đặt Bàn phím hệ thống"
            background = createRoundedDrawable(COLOR_BUTTON_BG, 8f)
            setTextColor(COLOR_BUTTON_TEXT)
            setOnClickListener {
                val intent = Intent(Settings.ACTION_INPUT_METHOD_SETTINGS)
                startActivity(intent)
            }
        }
        step2Card.addView(enableImeBtn)

        val spacerIme = View(this).apply {
            layoutParams = LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, (10 * density).toInt())
        }
        step2Card.addView(spacerIme)

        switchImeBtn = Button(this).apply {
            text = "Chọn Bàn phím / Thử nhanh"
            background = createRoundedDrawable(COLOR_SURFACE, 8f, COLOR_BORDER, 1)
            setTextColor(COLOR_TEXT_PRIMARY)
            setOnClickListener {
                val imm = getSystemService(INPUT_METHOD_SERVICE) as? InputMethodManager
                imm?.showInputMethodPicker()
            }
        }
        step2Card.addView(switchImeBtn)

        val spacerTest = View(this).apply {
            layoutParams = LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, (10 * density).toInt())
        }
        step2Card.addView(spacerTest)

        testInputEdit = EditText(this).apply {
            hint = "Chạm vào đây để thử gõ bàn phím..."
            background = createRoundedDrawable(COLOR_BACKGROUND, 8f, COLOR_BORDER, 1)
            setTextColor(COLOR_TEXT_PRIMARY)
            setHintTextColor(COLOR_TEXT_MUTED)
            setPadding(dp16, dp12, dp16, dp12)
            textSize = 14f
        }
        step2Card.addView(testInputEdit)

        layout.addView(step2Card)

        val spacer2 = View(this).apply {
            layoutParams = LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp16)
        }
        layout.addView(spacer2)

        // Step 3: Groq API Key Configuration Card
        val step3Card = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = createRoundedDrawable(COLOR_SURFACE, 16f, COLOR_BORDER, 1)
            setPadding(dp16, dp16, dp16, dp16)
        }

        val apiTitle = TextView(this).apply {
            text = "Bước 3: Cấu hình Groq API Key"
            textSize = 16f
            setTextColor(COLOR_TEXT_PRIMARY)
            setPadding(0, 0, 0, (8 * density).toInt())
        }
        step3Card.addView(apiTitle)

        apiKeyStatusLabel = TextView(this).apply {
            text = "Chưa cấu hình API Key (sử dụng chế độ mô phỏng)"
            textSize = 13f
            setTextColor(COLOR_TEXT_MUTED)
            setPadding(0, 0, 0, dp12)
        }
        step3Card.addView(apiKeyStatusLabel)

        val prefs = getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        val savedKey = prefs.getString(KEY_GROQ_API_KEY, "") ?: ""

        apiKeyInput = EditText(this).apply {
            hint = "gsk_..."
            setText(savedKey)
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
            background = createRoundedDrawable(COLOR_BACKGROUND, 8f, COLOR_BORDER, 1)
            setTextColor(COLOR_TEXT_PRIMARY)
            setHintTextColor(COLOR_TEXT_MUTED)
            setPadding(dp16, dp12, dp16, dp12)
        }
        step3Card.addView(apiKeyInput)

        val spacer3 = View(this).apply {
            layoutParams = LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp12)
        }
        step3Card.addView(spacer3)

        saveKeyBtn = Button(this).apply {
            text = "Lưu Khóa API Groq"
            background = createRoundedDrawable(COLOR_BUTTON_BG, 8f)
            setTextColor(COLOR_BUTTON_TEXT)
            setOnClickListener {
                val key = apiKeyInput.text.toString().trim()
                prefs.edit().putString(KEY_GROQ_API_KEY, key).apply()
                Toast.makeText(this@MainActivity, "Đã lưu Groq API Key", Toast.LENGTH_SHORT).show()
                updateApiKeyStatus()
            }
        }
        step3Card.addView(saveKeyBtn)

        layout.addView(step3Card)

        val spacer4 = View(this).apply {
            layoutParams = LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp16)
        }
        layout.addView(spacer4)

        // Step 4: Keyboard Behavior Settings Card
        val step4Card = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = createRoundedDrawable(COLOR_SURFACE, 16f, COLOR_BORDER, 1)
            setPadding(dp16, dp16, dp16, dp16)
        }

        val behaviorTitle = TextView(this).apply {
            text = "Bước 4: Cài đặt hành vi bàn phím"
            textSize = 16f
            setTextColor(COLOR_TEXT_PRIMARY)
            setPadding(0, 0, 0, (8 * density).toInt())
        }
        step4Card.addView(behaviorTitle)

        val behaviorDesc = TextView(this).apply {
            text = "Tùy chỉnh hành động sau khi chèn văn bản hoàn tất."
            textSize = 13f
            setTextColor(COLOR_TEXT_MUTED)
            setPadding(0, 0, 0, dp12)
        }
        step4Card.addView(behaviorDesc)

        val autoSwitchRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = android.view.Gravity.CENTER_VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            )
        }

        val autoSwitchLabel = TextView(this).apply {
            text = "Tự động chuyển về bàn phím chính"
            textSize = 14f
            setTextColor(COLOR_TEXT_PRIMARY)
            layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
        }
        autoSwitchRow.addView(autoSwitchLabel)

        val isAutoSwitch = prefs.getBoolean(KEY_AUTO_SWITCH_BACK, true)
        autoSwitchBackSwitch = androidx.appcompat.widget.SwitchCompat(this).apply {
            isChecked = isAutoSwitch
            setOnCheckedChangeListener { _, isChecked ->
                prefs.edit().putBoolean(KEY_AUTO_SWITCH_BACK, isChecked).apply()
                val msg = if (isChecked) {
                    "Đã bật tự động chuyển về bàn phím chính"
                } else {
                    "Đã tắt tự động chuyển về bàn phím chính"
                }
                Toast.makeText(this@MainActivity, msg, Toast.LENGTH_SHORT).show()
            }
        }
        autoSwitchRow.addView(autoSwitchBackSwitch)
        step4Card.addView(autoSwitchRow)

        layout.addView(step4Card)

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
        // Step 1: Microphone check
        val hasMic = ContextCompat.checkSelfPermission(
            this,
            Manifest.permission.RECORD_AUDIO
        ) == PackageManager.PERMISSION_GRANTED

        if (hasMic) {
            statusLabel.text = "Quyền Micro: [Đã cấp]"
            permissionBtn.isEnabled = false
            permissionBtn.text = "Quyền Micro: [Đã cấp]"
        } else {
            statusLabel.text = "Quyền Micro: [Chưa cấp]\nVui lòng cấp quyền micro để nhận diện giọng nói."
            permissionBtn.isEnabled = true
            permissionBtn.text = "Cấp quyền Micro (RECORD_AUDIO)"
        }

        // Step 2: Input Method enabled check
        val imm = getSystemService(INPUT_METHOD_SERVICE) as? InputMethodManager
        val enabledList = imm?.enabledInputMethodList
        val isImeActive = ImeStatusChecker.isImeEnabled(enabledList, packageName)

        if (isImeActive) {
            imeStatusLabel.text = "Trạng thái: [Đã bật] Bàn phím trong Cài đặt"
            enableImeBtn.text = "Bàn phím đã bật (Nhấn để xem Cài đặt)"
        } else {
            imeStatusLabel.text = "Trạng thái: [Chưa bật] Bàn phím\nVui lòng bấm nút bên dưới để bật Bàn phím Giọng nói."
            enableImeBtn.text = "Bật Bàn phím trong Cài đặt"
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
            apiKeyStatusLabel.text = "API Key: [Đã lưu] ($masked)"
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
