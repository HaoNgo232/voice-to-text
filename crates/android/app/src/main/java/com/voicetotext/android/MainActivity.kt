package com.voicetotext.android

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.provider.Settings
import android.text.InputType
import android.text.method.HideReturnsTransformationMethod
import android.text.method.PasswordTransformationMethod
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.InputMethodManager
import android.widget.AdapterView
import android.widget.ArrayAdapter
import android.widget.Button
import android.widget.EditText
import android.widget.ImageButton
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.Spinner
import android.widget.TextView
import android.widget.Toast
import androidx.appcompat.app.AppCompatActivity
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.updatePadding
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import java.io.File

/**
 * Onboarding and Settings Activity for Voice To Text Android IME.
 *
 * Directs users through onboarding steps adhering to minimalist-ui:
 * 1. Grant RECORD_AUDIO microphone permission.
 * 2. Enable Voice IME in Android Language & Input settings, with quick switcher test.
 * 3. Choose the active STT Provider and configure its credentials (Groq Whisper or Google
 *    Gemini, including Gemini model selection and connection verification).
 * 4. Keyboard behaviour after text injection.
 */
class MainActivity : AppCompatActivity() {

    internal var engine: VoiceToTextEngine = VoiceToTextEngine()
    private val activityScope = CoroutineScope(Dispatchers.Main + SupervisorJob())

    private lateinit var statusLabel: TextView
    private lateinit var imeStatusLabel: TextView
    private lateinit var permissionBtn: Button
    private lateinit var enableImeBtn: Button
    private lateinit var switchImeBtn: Button
    private lateinit var testInputEdit: EditText
    private lateinit var autoSwitchBackSwitch: androidx.appcompat.widget.SwitchCompat

    // STT Provider selection & configuration cards
    private lateinit var activeProviderLabel: TextView
    private lateinit var providerGroqBtn: Button
    private lateinit var providerGeminiBtn: Button
    private lateinit var geminiModelSpinner: Spinner
    private val providerCards = mutableMapOf<SttProvider, ProviderCardViews>()

    /**
     * Interactive views belonging to one provider's configuration card, so provider-specific
     * actions resolve their views without branching on the provider.
     */
    private class ProviderCardViews(
        val keyStatusLabel: TextView,
        val keyInput: EditText,
        val testButton: Button,
        val testStatusLabel: TextView
    )

    companion object {
        private const val REQUEST_RECORD_AUDIO = 101
    }

    @Suppress("DEPRECATION")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        // Android 15 Edge-to-Edge window insets & bar styling
        WindowCompat.setDecorFitsSystemWindows(window, false)
        window.statusBarColor = ImeUiHelper.COLOR_BACKGROUND
        window.navigationBarColor = ImeUiHelper.COLOR_BACKGROUND
        val insetsController = WindowCompat.getInsetsController(window, window.decorView)
        insetsController.isAppearanceLightStatusBars = true
        insetsController.isAppearanceLightNavigationBars = true

        val density = resources.displayMetrics.density
        val dp12 = (12 * density).toInt()
        val dp16 = (16 * density).toInt()
        val dp24 = (24 * density).toInt()

        val scrollView = ScrollView(this).apply {
            setBackgroundColor(ImeUiHelper.COLOR_BACKGROUND)
            clipToPadding = false
        }

        val layout = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp24, dp24, dp24, dp24)
        }

        ViewCompat.setOnApplyWindowInsetsListener(scrollView) { view, insets ->
            val systemBars = insets.getInsets(
                WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()
            )
            val imeInsets = insets.getInsets(WindowInsetsCompat.Type.ime())
            val effectiveBottom = if (imeInsets.bottom > 0) {
                imeInsets.bottom + dp16
            } else {
                systemBars.bottom + dp16
            }
            view.updatePadding(
                left = systemBars.left,
                top = systemBars.top,
                right = systemBars.right,
                bottom = effectiveBottom
            )
            insets
        }

        val title = TextView(this).apply {
            text = "Voice To Text - Bàn phím giọng nói"
            textSize = 20f
            setTextColor(ImeUiHelper.COLOR_TEXT_PRIMARY)
            setPadding(0, 0, 0, (8 * density).toInt())
        }
        layout.addView(title)

        val subtitle = TextView(this).apply {
            text = "Thiết lập bàn phím nhận diện giọng nói tiếng Việt mượt mà."
            textSize = 14f
            setTextColor(ImeUiHelper.COLOR_TEXT_MUTED)
            setPadding(0, 0, 0, dp16)
        }
        layout.addView(subtitle)

        // History & Offline Retry Management Card (minimalist-ui)
        val historyCard = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = ImeUiHelper.createRoundedDrawable(this@MainActivity, ImeUiHelper.COLOR_SURFACE, 12f, ImeUiHelper.COLOR_BORDER, 1)
            setPadding(dp16, dp16, dp16, dp16)
        }

        val historyTitle = TextView(this).apply {
            text = "Lịch sử phiên âm & Thử lại"
            textSize = 16f
            setTextColor(ImeUiHelper.COLOR_TEXT_PRIMARY)
            setPadding(0, 0, 0, (8 * density).toInt())
        }
        historyCard.addView(historyTitle)

        val historySubtitle = TextView(this).apply {
            text = "Xem lại các đoạn đã nói, sao chép hoặc thử lại khi gặp lỗi mạng."
            textSize = 13f
            setTextColor(ImeUiHelper.COLOR_TEXT_MUTED)
            setPadding(0, 0, 0, dp12)
        }
        historyCard.addView(historySubtitle)

        val openHistoryBtn = Button(this).apply {
            text = "Mở danh sách Lịch sử"
            background = ImeUiHelper.createRoundedDrawable(this@MainActivity, ImeUiHelper.COLOR_SURFACE, 8f, ImeUiHelper.COLOR_BORDER, 1)
            setTextColor(ImeUiHelper.COLOR_TEXT_PRIMARY)
            setOnClickListener {
                startActivity(Intent(this@MainActivity, HistoryActivity::class.java))
            }
        }
        historyCard.addView(openHistoryBtn)
        layout.addView(historyCard)

        val spacerHistory = View(this).apply {
            layoutParams = LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp16)
        }
        layout.addView(spacerHistory)

        // Step 1: Microphone Permission Card (12dp corner radius per minimalist-ui)
        val step1Card = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = ImeUiHelper.createRoundedDrawable(this@MainActivity, ImeUiHelper.COLOR_SURFACE, 12f, ImeUiHelper.COLOR_BORDER, 1)
            setPadding(dp16, dp16, dp16, dp16)
        }

        val step1Title = TextView(this).apply {
            text = "Bước 1: Quyền ghi âm Micro"
            textSize = 16f
            setTextColor(ImeUiHelper.COLOR_TEXT_PRIMARY)
            setPadding(0, 0, 0, (8 * density).toInt())
        }
        step1Card.addView(step1Title)

        statusLabel = TextView(this).apply {
            text = "Kiểm tra quyền micro..."
            textSize = 13f
            setTextColor(ImeUiHelper.COLOR_TEXT_MUTED)
            setPadding(0, 0, 0, dp12)
        }
        step1Card.addView(statusLabel)

        permissionBtn = Button(this).apply {
            text = "Cấp quyền Micro (RECORD_AUDIO)"
            background = ImeUiHelper.createRoundedDrawable(this@MainActivity, ImeUiHelper.COLOR_BUTTON_BG, 8f)
            setTextColor(ImeUiHelper.COLOR_BUTTON_TEXT)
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

        // Step 2: System IME Activation Card (12dp corner radius per minimalist-ui)
        val step2Card = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = ImeUiHelper.createRoundedDrawable(this@MainActivity, ImeUiHelper.COLOR_SURFACE, 12f, ImeUiHelper.COLOR_BORDER, 1)
            setPadding(dp16, dp16, dp16, dp16)
        }

        val step2Title = TextView(this).apply {
            text = "Bước 2: Kích hoạt Bàn phím hệ thống"
            textSize = 16f
            setTextColor(ImeUiHelper.COLOR_TEXT_PRIMARY)
            setPadding(0, 0, 0, (8 * density).toInt())
        }
        step2Card.addView(step2Title)

        imeStatusLabel = TextView(this).apply {
            text = "Kiểm tra trạng thái bàn phím..."
            textSize = 13f
            setTextColor(ImeUiHelper.COLOR_TEXT_MUTED)
            setPadding(0, 0, 0, dp12)
        }
        step2Card.addView(imeStatusLabel)

        enableImeBtn = Button(this).apply {
            text = "Mở Cài đặt Bàn phím hệ thống"
            background = ImeUiHelper.createRoundedDrawable(this@MainActivity, ImeUiHelper.COLOR_BUTTON_BG, 8f)
            setTextColor(ImeUiHelper.COLOR_BUTTON_TEXT)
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
            background = ImeUiHelper.createRoundedDrawable(this@MainActivity, ImeUiHelper.COLOR_SURFACE, 8f, ImeUiHelper.COLOR_BORDER, 1)
            setTextColor(ImeUiHelper.COLOR_TEXT_PRIMARY)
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
            background = ImeUiHelper.createRoundedDrawable(this@MainActivity, ImeUiHelper.COLOR_BACKGROUND, 8f, ImeUiHelper.COLOR_BORDER, 1)
            setTextColor(ImeUiHelper.COLOR_TEXT_PRIMARY)
            setHintTextColor(ImeUiHelper.COLOR_TEXT_MUTED)
            setPadding(dp16, dp12, dp16, dp12)
            textSize = 14f
        }
        step2Card.addView(testInputEdit)

        layout.addView(step2Card)

        val spacer2 = View(this).apply {
            layoutParams = LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp16)
        }
        layout.addView(spacer2)

        // Step 3: STT Provider selection & per-provider configuration cards (minimalist-ui)
        layout.addView(buildProviderConfigurationSection())

        val spacer4 = View(this).apply {
            layoutParams = LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp16)
        }
        layout.addView(spacer4)

        // Step 4: Keyboard Behavior Settings Card (12dp corner radius per minimalist-ui)
        val step4Card = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = ImeUiHelper.createRoundedDrawable(this@MainActivity, ImeUiHelper.COLOR_SURFACE, 12f, ImeUiHelper.COLOR_BORDER, 1)
            setPadding(dp16, dp16, dp16, dp16)
        }

        val behaviorTitle = TextView(this).apply {
            text = "Bước 4: Cài đặt hành vi bàn phím"
            textSize = 16f
            setTextColor(ImeUiHelper.COLOR_TEXT_PRIMARY)
            setPadding(0, 0, 0, (8 * density).toInt())
        }
        step4Card.addView(behaviorTitle)

        val behaviorDesc = TextView(this).apply {
            text = "Tùy chỉnh hành động sau khi chèn văn bản hoàn tất."
            textSize = 13f
            setTextColor(ImeUiHelper.COLOR_TEXT_MUTED)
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
            setTextColor(ImeUiHelper.COLOR_TEXT_PRIMARY)
            layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
        }
        autoSwitchRow.addView(autoSwitchLabel)

        val isAutoSwitch = ImeSettings.isAutoSwitchBackEnabled(this)
        autoSwitchBackSwitch = androidx.appcompat.widget.SwitchCompat(this).apply {
            isChecked = isAutoSwitch
            setOnCheckedChangeListener { _, isChecked ->
                ImeSettings.setAutoSwitchBackEnabled(this@MainActivity, isChecked)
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

        val spacer5 = View(this).apply {
            layoutParams = LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp16)
        }
        layout.addView(spacer5)

        // Tip Card: Integration with Laban Key / Gboard (minimalist-ui)
        val tipCard = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = ImeUiHelper.createRoundedDrawable(this@MainActivity, ImeUiHelper.COLOR_SURFACE, 12f, ImeUiHelper.COLOR_BORDER, 1)
            setPadding(dp16, dp16, dp16, dp16)
        }

        val tipTitle = TextView(this).apply {
            text = "Mẹo tích hợp Laban Key & Gboard"
            textSize = 16f
            setTextColor(ImeUiHelper.COLOR_TEXT_PRIMARY)
            setPadding(0, 0, 0, (8 * density).toInt())
        }
        tipCard.addView(tipTitle)

        val tipContent = TextView(this).apply {
            text = "Để nút Micro trên thanh công cụ Laban Key tự động kích hoạt bàn phím giọng nói này: Vào Cài đặt hệ thống > Bàn phím trên màn hình và tắt \"Nhập liệu bằng giọng nói của Google\". Khi đó, bấm phím Micro trên Laban Key sẽ mở thẳng bộ nhập giọng nói này mà không cần bấm đổi bàn phím thủ công."
            textSize = 13f
            setTextColor(ImeUiHelper.COLOR_TEXT_MUTED)
            setLineSpacing(0f, 1.25f)
        }
        tipCard.addView(tipContent)

        layout.addView(tipCard)

        scrollView.addView(layout)
        setContentView(scrollView)

        updateStatus()
        updateProviderStatus()
        applyActiveSettings()
    }

    override fun onResume() {
        super.onResume()
        updateStatus()
        updateProviderStatus()
    }

    override fun onDestroy() {
        super.onDestroy()
        // Only cancel this Activity's own work: the native engine is a shared global owned by
        // the Voice IME lifecycle, so destroying it here would break an active dictation session.
        activityScope.cancel()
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
        val isImeActive = enabledList?.any { it.packageName == packageName } == true

        if (isImeActive) {
            imeStatusLabel.text = "Trạng thái: [Đã bật] Bàn phím trong Cài đặt"
            enableImeBtn.text = "Bàn phím đã bật (Nhấn để xem Cài đặt)"
        } else {
            imeStatusLabel.text = "Trạng thái: [Chưa bật] Bàn phím\nVui lòng bấm nút bên dưới để bật Bàn phím Giọng nói."
            enableImeBtn.text = "Bật Bàn phím trong Cài đặt"
        }
    }

    /**
     * Builds the Step 3 STT Provider section: a segmented Groq/Google Gemini selector plus a
     * dedicated configuration card per provider, adhering to minimalist-ui (warm bone surfaces,
     * off-black text, 1px borders, 12dp card radius, zero gradients).
     */
    private fun buildProviderConfigurationSection(): LinearLayout {
        val density = resources.displayMetrics.density
        val dp8 = (8 * density).toInt()
        val dp16 = (16 * density).toInt()

        val section = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
        }

        val selectorCard = configurationCard(dp16)
        selectorCard.addView(cardTitle("Bước 3: Chọn nhà cung cấp STT"))
        selectorCard.addView(
            cardDescription(
                "Chọn dịch vụ nhận diện giọng nói đang hoạt động. Bạn có thể đổi bất cứ lúc nào."
            )
        )

        activeProviderLabel = statusLine()
        selectorCard.addView(activeProviderLabel)

        val selectorRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
        }
        providerGroqBtn = secondaryButton(SttProvider.GROQ.displayLabel) {
            selectProvider(SttProvider.GROQ)
        }.apply {
            layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
        }
        selectorRow.addView(providerGroqBtn)
        selectorRow.addView(View(this).apply {
            layoutParams = LinearLayout.LayoutParams(dp8, dp8)
        })
        providerGeminiBtn = secondaryButton(SttProvider.GEMINI.displayLabel) {
            selectProvider(SttProvider.GEMINI)
        }.apply {
            layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
        }
        selectorRow.addView(providerGeminiBtn)
        selectorCard.addView(selectorRow)

        section.addView(selectorCard)
        section.addView(spacer(dp16))
        section.addView(buildGroqConfigurationCard(dp16))
        section.addView(spacer(dp16))
        section.addView(buildGeminiConfigurationCard(dp16))
        return section
    }

    /** Groq Whisper configuration card. */
    private fun buildGroqConfigurationCard(paddingPx: Int): LinearLayout =
        buildProviderConfigurationCard(
            provider = SttProvider.GROQ,
            credentialName = "Groq",
            title = "Groq Whisper (whisper-large-v3-turbo)",
            description = "Độ trễ thấp dưới 500ms, độ chính xác cao cho tiếng Việt. " +
                "Cần khóa API từ console.groq.com.",
            keyHint = "gsk_...",
            paddingPx = paddingPx
        )

    /**
     * Builds the configuration card for one STT Provider: credential status, API key input,
     * Save button, connection verification button, and the inline verification result.
     *
     * [insertExtraContent] appends provider-specific controls (e.g. the Gemini model dropdown)
     * between the API key input and the action buttons.
     */
    private fun buildProviderConfigurationCard(
        provider: SttProvider,
        credentialName: String,
        title: String,
        description: String,
        keyHint: String,
        paddingPx: Int,
        insertExtraContent: LinearLayout.() -> Unit = {}
    ): LinearLayout {
        val density = resources.displayMetrics.density
        val card = configurationCard(paddingPx)

        card.addView(cardTitle(title))
        card.addView(cardDescription(description))

        val keyStatusLabel = statusLine()
        card.addView(keyStatusLabel)

        val keyInput = providerKeyInput(provider, keyHint)
        val keyRow = buildKeyInputRow(keyInput)
        card.addView(keyRow)
        card.addView(spacer((12 * density).toInt()))

        card.insertExtraContent()

        card.addView(primaryButton("Lưu khóa $credentialName") { saveProviderCredentials(provider) })
        card.addView(spacer((8 * density).toInt()))

        val testButton = secondaryButton("Kiểm tra kết nối $credentialName") {
            runConnectionTest(provider)
        }
        card.addView(testButton)

        val testStatusLabel = testStatusLine()
        card.addView(testStatusLabel)

        providerCards[provider] = ProviderCardViews(keyStatusLabel, keyInput, testButton, testStatusLabel)
        return card
    }

    /** Empty LinearLayout container styled as a minimalist-ui configuration card. */
    private fun configurationCard(paddingPx: Int): LinearLayout = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        background = ImeUiHelper.createRoundedDrawable(this@MainActivity, ImeUiHelper.COLOR_SURFACE, 12f, ImeUiHelper.COLOR_BORDER, 1)
        setPadding(paddingPx, paddingPx, paddingPx, paddingPx)
    }

    private fun spacer(heightPx: Int): View = View(this).apply {
        layoutParams = LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, heightPx)
    }

    private fun cardTitle(label: String): TextView = TextView(this).apply {
        text = label
        textSize = 16f
        setTextColor(ImeUiHelper.COLOR_TEXT_PRIMARY)
        setPadding(0, 0, 0, (8 * resources.displayMetrics.density).toInt())
    }

    private fun cardDescription(label: String): TextView = TextView(this).apply {
        text = label
        textSize = 13f
        setTextColor(ImeUiHelper.COLOR_TEXT_MUTED)
        setLineSpacing(0f, 1.25f)
        setPadding(0, 0, 0, (12 * resources.displayMetrics.density).toInt())
    }

    /** Muted status line describing the stored credential state of a provider card. */
    private fun statusLine(): TextView = TextView(this).apply {
        textSize = 13f
        setTextColor(ImeUiHelper.COLOR_TEXT_MUTED)
        setPadding(0, 0, 0, (12 * resources.displayMetrics.density).toInt())
    }

    /** Inline result line for connection verification, populated after each test run. */
    private fun testStatusLine(): TextView = TextView(this).apply {
        text = ""
        textSize = 13f
        setTextColor(ImeUiHelper.COLOR_TEXT_MUTED)
        setLineSpacing(0f, 1.25f)
        setPadding(0, (12 * resources.displayMetrics.density).toInt(), 0, 0)
    }

    private fun buildKeyInputRow(keyInput: EditText): LinearLayout {
        val density = resources.displayMetrics.density
        val row = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            background = ImeUiHelper.createRoundedDrawable(this@MainActivity, ImeUiHelper.COLOR_BACKGROUND, 8f, ImeUiHelper.COLOR_BORDER, 1)
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            )
        }

        keyInput.background = null
        keyInput.layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
        row.addView(keyInput)

        val eyeButton = ImageButton(this).apply {
            setImageResource(R.drawable.ic_visibility)
            background = null
            contentDescription = "Hiện hoặc ẩn khóa API"
            setColorFilter(ImeUiHelper.COLOR_TEXT_MUTED)
            scaleType = ImageView.ScaleType.CENTER_INSIDE
            val pad = (10 * density).toInt()
            setPadding(pad, pad, pad, pad)
            val btnSize = (44 * density).toInt()
            layoutParams = LinearLayout.LayoutParams(btnSize, btnSize)

            var isVisible = false
            setOnClickListener {
                isVisible = !isVisible
                if (isVisible) {
                    keyInput.transformationMethod = HideReturnsTransformationMethod.getInstance()
                    setImageResource(R.drawable.ic_visibility_off)
                } else {
                    keyInput.transformationMethod = PasswordTransformationMethod.getInstance()
                    setImageResource(R.drawable.ic_visibility)
                }
                keyInput.setSelection(keyInput.text.length)
            }
        }
        row.addView(eyeButton)
        return row
    }

    private fun providerKeyInput(provider: SttProvider, hintText: String): EditText {
        val density = resources.displayMetrics.density
        val storedKey = ImeSettings.preferences(this)
            .apiKeyFor(provider)
            .takeIf { it != ImePreferences.MOCK_API_KEY }
            ?: ""

        return EditText(this).apply {
            hint = hintText
            setText(storedKey)
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
            background = ImeUiHelper.createRoundedDrawable(this@MainActivity, ImeUiHelper.COLOR_BACKGROUND, 8f, ImeUiHelper.COLOR_BORDER, 1)
            setTextColor(ImeUiHelper.COLOR_TEXT_PRIMARY)
            setHintTextColor(ImeUiHelper.COLOR_TEXT_MUTED)
            setPadding((16 * density).toInt(), (12 * density).toInt(), (16 * density).toInt(), (12 * density).toInt())
        }
    }

    private fun primaryButton(label: String, onClick: () -> Unit): Button = Button(this).apply {
        text = label
        background = ImeUiHelper.createRoundedDrawable(this@MainActivity, ImeUiHelper.COLOR_BUTTON_BG, 8f)
        setTextColor(ImeUiHelper.COLOR_BUTTON_TEXT)
        setOnClickListener { onClick() }
    }

    private fun secondaryButton(label: String, onClick: () -> Unit): Button = Button(this).apply {
        text = label
        background = ImeUiHelper.createRoundedDrawable(this@MainActivity, ImeUiHelper.COLOR_SURFACE, 8f, ImeUiHelper.COLOR_BORDER, 1)
        setTextColor(ImeUiHelper.COLOR_TEXT_PRIMARY)
        setOnClickListener { onClick() }
    }

    /** Google Gemini configuration card, including the Gemini model selector dropdown. */
    private fun buildGeminiConfigurationCard(paddingPx: Int): LinearLayout =
        buildProviderConfigurationCard(
            provider = SttProvider.GEMINI,
            credentialName = "Gemini",
            title = "Google Gemini (AI Studio)",
            description = "Chính xác hơn với thuật ngữ kỹ thuật tiếng Việt và hạn mức miễn phí rộng. " +
                "Cần khóa API từ aistudio.google.com.",
            keyHint = "AIza...",
            paddingPx = paddingPx
        ) {
            addView(buildGeminiModelSelector())
        }

    /**
     * Gemini model dropdown: labels the supported models, persists the selection immediately,
     * and re-dispatches the configuration to the native engine.
     */
    private fun buildGeminiModelSelector(): LinearLayout {
        val density = resources.displayMetrics.density
        val container = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            addView(TextView(this@MainActivity).apply {
                text = "Mô hình Gemini"
                textSize = 14f
                setTextColor(ImeUiHelper.COLOR_TEXT_PRIMARY)
                setPadding(0, 0, 0, (6 * density).toInt())
            })
        }

        geminiModelSpinner = Spinner(this).apply {
            adapter = buildGeminiModelAdapter()
            background = ImeUiHelper.createRoundedDrawable(this@MainActivity, ImeUiHelper.COLOR_BACKGROUND, 8f, ImeUiHelper.COLOR_BORDER, 1)
            setPadding((12 * density).toInt(), 0, (12 * density).toInt(), 0)
            setSelection(GeminiModel.entries.indexOf(ImeSettings.preferences(this@MainActivity).geminiModel))
            onItemSelectedListener = object : AdapterView.OnItemSelectedListener {
                override fun onItemSelected(parent: AdapterView<*>?, view: View?, position: Int, id: Long) {
                    val selected = GeminiModel.entries.getOrNull(position) ?: return
                    val prefs = ImeSettings.preferences(this@MainActivity)
                    if (selected == prefs.geminiModel) return
                    prefs.geminiModel = selected
                    applyActiveSettings()
                    Toast.makeText(
                        this@MainActivity,
                        "Đã chọn mô hình ${selected.modelId}",
                        Toast.LENGTH_SHORT
                    ).show()
                }

                override fun onNothingSelected(parent: AdapterView<*>?) = Unit
            }
        }
        container.addView(geminiModelSpinner)
        container.addView(spacer((12 * density).toInt()))
        return container
    }

    /** Dropdown adapter rendering minimalist-ui styled Gemini model labels. */
    private fun buildGeminiModelAdapter(): ArrayAdapter<String> {
        val density = resources.displayMetrics.density
        val dp12 = (12 * density).toInt()
        val dp16 = (16 * density).toInt()

        return object : ArrayAdapter<String>(
            this,
            android.R.layout.simple_spinner_item,
            GeminiModel.entries.map { it.displayLabel }
        ) {
            override fun getView(position: Int, convertView: View?, parent: ViewGroup): View {
                val view = super.getView(position, convertView, parent) as TextView
                view.textSize = 14f
                view.setTextColor(ImeUiHelper.COLOR_TEXT_PRIMARY)
                view.setPadding(dp12, dp12, dp12, dp12)
                return view
            }

            override fun getDropDownView(position: Int, convertView: View?, parent: ViewGroup): View {
                val view = super.getDropDownView(position, convertView, parent) as TextView
                view.textSize = 14f
                view.setTextColor(ImeUiHelper.COLOR_TEXT_PRIMARY)
                view.setBackgroundColor(ImeUiHelper.COLOR_SURFACE)
                view.setPadding(dp16, dp12, dp16, dp12)
                return view
            }
        }.apply {
            setDropDownViewResource(android.R.layout.simple_spinner_dropdown_item)
        }
    }

    /**
     * Refreshes the STT Provider section: active provider highlight, credential status
     * lines, and the Gemini model dropdown selection.
     */
    private fun updateProviderStatus() {
        val prefs = ImeSettings.preferences(this)
        val activeProvider = prefs.sttProvider

        activeProviderLabel.text = ImeUiHelper.activeProviderText(activeProvider)
        applyProviderButtonStyle(providerGroqBtn, activeProvider == SttProvider.GROQ)
        applyProviderButtonStyle(providerGeminiBtn, activeProvider == SttProvider.GEMINI)

        for (provider in SttProvider.entries) {
            val card = providerCards[provider] ?: continue
            card.keyStatusLabel.text = ImeUiHelper.apiKeyStatusText(
                provider,
                prefs.apiKeyFor(provider),
                prefs.isConfigured(provider)
            )
        }

        val modelIndex = GeminiModel.entries.indexOf(prefs.geminiModel)
        if (modelIndex >= 0 && geminiModelSpinner.selectedItemPosition != modelIndex) {
            geminiModelSpinner.setSelection(modelIndex)
        }
    }

    /** Highlights the segmented provider selector button matching the active provider. */
    private fun applyProviderButtonStyle(button: Button, isActive: Boolean) {
        if (isActive) {
            button.background = ImeUiHelper.createRoundedDrawable(this, ImeUiHelper.COLOR_BUTTON_BG, 8f)
            button.setTextColor(ImeUiHelper.COLOR_BUTTON_TEXT)
        } else {
            button.background = ImeUiHelper.createRoundedDrawable(this, ImeUiHelper.COLOR_SURFACE, 8f, ImeUiHelper.COLOR_BORDER, 1)
            button.setTextColor(ImeUiHelper.COLOR_TEXT_PRIMARY)
        }
    }

    /** Persists the active STT Provider, re-dispatches it to the native engine, and notifies. */
    private fun selectProvider(provider: SttProvider) {
        ImeSettings.preferences(this).sttProvider = provider
        updateProviderStatus()
        applyActiveSettings()
        Toast.makeText(this, "Đang dùng nhà cung cấp: ${provider.displayLabel}", Toast.LENGTH_SHORT).show()
    }

    /**
     * Pushes the persisted STT Provider configuration (provider, API key, Gemini model)
     * into the native engine so subsequent dictation uses the selected provider.
     */
    private fun applyActiveSettings() {
        val config = ImeSettings.preferences(this).activeConfig()
        val bufferDir = File(cacheDir, "audio_buffer")
        activityScope.launch {
            engine.initialize(
                apiKey = config.apiKey,
                cacheDir = bufferDir,
                provider = config.provider.preferenceValue,
                model = config.engineModel
            )
        }
    }

    /**
     * Verifies the provider credential in the background via the native engine and reports
     * the outcome inline plus as a Toast (Fail-Fast Transport: no bogus request when the
     * field is empty and no credential is stored).
     */
    private fun runConnectionTest(provider: SttProvider) {
        val prefs = ImeSettings.preferences(this)
        val card = providerCards.getValue(provider)

        val key = prefs.resolveVerificationKey(provider, card.keyInput.text.toString())
        if (!prefs.isVerifiableKey(key)) {
            showTestStatus(card.testStatusLabel, ImeUiHelper.missingApiKeyMessage(provider), isError = true)
            return
        }

        card.testButton.isEnabled = false
        showTestStatus(
            card.testStatusLabel,
            "Đang kiểm tra kết nối ${provider.displayLabel}...",
            isError = false
        )

        activityScope.launch {
            val result = engine.testConnection(provider.preferenceValue, key)
            card.testButton.isEnabled = true
            val message = result.fold(
                onSuccess = { ImeUiHelper.connectionSuccessMessage(provider) },
                onFailure = { ImeUiHelper.connectionFailureMessage(provider, it.message) }
            )
            showTestStatus(card.testStatusLabel, message, isError = result.isFailure)
            Toast.makeText(this@MainActivity, message, Toast.LENGTH_LONG).show()
        }
    }

    private fun showTestStatus(label: TextView, message: String, isError: Boolean) {
        label.text = message
        label.setTextColor(
            if (isError) ImeUiHelper.COLOR_MIC_ACTIVE_TEXT else ImeUiHelper.COLOR_TEXT_PRIMARY
        )
    }

    /** Persists the credential typed into a provider card and re-dispatches engine settings. */
    private fun saveProviderCredentials(provider: SttProvider) {
        val prefs = ImeSettings.preferences(this)
        val card = providerCards.getValue(provider)

        prefs.setApiKeyFor(provider, card.keyInput.text.toString())
        if (provider == SttProvider.GEMINI) {
            val selectedModel = GeminiModel.entries.getOrNull(geminiModelSpinner.selectedItemPosition)
            if (selectedModel != null) {
                prefs.geminiModel = selectedModel
            }
        }

        updateProviderStatus()
        applyActiveSettings()
        Toast.makeText(this, "Đã lưu khóa API ${provider.displayLabel}", Toast.LENGTH_SHORT).show()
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
