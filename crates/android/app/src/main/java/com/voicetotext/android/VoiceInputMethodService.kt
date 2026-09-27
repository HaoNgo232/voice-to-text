package com.voicetotext.android

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Typeface
import android.inputmethodservice.InputMethodService
import android.os.Build
import android.os.IBinder
import android.util.Log
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.Window
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import android.view.inputmethod.InputMethodManager
import android.widget.Button
import android.widget.ImageButton
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import android.widget.Toast
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.updatePadding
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
 * 10. Zero re-speaking retry resilience on transcription / network error via independent inline retry prompt.
 */
open class VoiceInputMethodService : InputMethodService() {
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
    internal var inlineRetryButton: Button? = null
    internal var deleteButton: ImageButton? = null
    internal var deleteRepeatJob: Job? = null
    private var switchButton: ImageButton? = null
    internal var historyButton: ImageButton? = null
    private var openSettingsButton: Button? = null

    private var mainControlsContainer: LinearLayout? = null
    private var modelPickerContainer: LinearLayout? = null
    internal var isModelPickerVisible: Boolean = false
        private set

    data class QuickModelOption(
        val provider: SttProvider,
        val geminiModel: GeminiModel?,
        val title: String,
        val subtitle: String
    )

    internal val quickModelOptions = listOf(
        QuickModelOption(
            provider = SttProvider.GEMINI,
            geminiModel = GeminiModel.FLASH_LITE,
            title = "Gemini Flash-Lite",
            subtitle = "gemini-3.5-flash-lite · Phản hồi nhanh, chính xác"
        ),
        QuickModelOption(
            provider = SttProvider.GEMINI,
            geminiModel = GeminiModel.FLASH,
            title = "Gemini Flash",
            subtitle = "gemini-3.8-flash · Phân tích sâu, chất lượng cao"
        ),
        QuickModelOption(
            provider = SttProvider.GROQ,
            geminiModel = null,
            title = "Groq Whisper",
            subtitle = "whisper-large-v3-turbo · Tốc độ cao qua Groq Cloud"
        )
    )

    private var timerJob: Job? = null
    internal var transcriptionJob: Job? = null
    private var sessionDurationSeconds: Long = 0L
    internal var isErrorState: Boolean = false
    internal var isProcessing: Boolean = false
    internal var providerIndicatorView: TextView? = null
    internal var activeProviderConfig: ActiveProviderConfig? = null
    var customPreferences: ImePreferences? = null
    private var prefsListener: android.content.SharedPreferences.OnSharedPreferenceChangeListener? = null

    internal var currentStatus: String = "Sẵn sàng"
        private set
    internal var currentMicButtonText: String = "Bắt đầu nói"
        private set

    internal fun updateStatusText(text: String) {
        currentStatus = text
        statusTextView?.text = text
    }

    companion object {
        private const val TAG = "VoiceIME"
    }

    open fun getPreferences(): ImePreferences = customPreferences ?: ImeSettings.preferences(this)

    open fun isAutoSwitchBackEnabled(): Boolean = getPreferences().isAutoSwitchBack

    override fun onCreate() {
        super.onCreate()
        Log.i(TAG, "VoiceInputMethodService created")

        val cacheDir = try {
            File(cacheDir, "audio_buffer")
        } catch (_: Exception) {
            File(System.getProperty("java.io.tmpdir"), "audio_buffer")
        }
        val config = getPreferences().activeConfig()
        activeProviderConfig = config
        scope.launch {
            engine.initialize(config, cacheDir)
        }

        runCatching {
            val prefs = ImeSettings.getPrefs(this)
            prefsListener = android.content.SharedPreferences.OnSharedPreferenceChangeListener { _, _ ->
                checkAndApplySettingsChange()
            }
            prefs.registerOnSharedPreferenceChangeListener(prefsListener)
        }
    }

    internal fun checkAndApplySettingsChange() {
        val currentConfig = getPreferences().activeConfig()
        updateProviderIndicator(currentConfig)
        if (currentConfig != activeProviderConfig) {
            activeProviderConfig = currentConfig
            val cacheDir = try {
                File(cacheDir, "audio_buffer")
            } catch (_: Exception) {
                File(System.getProperty("java.io.tmpdir"), "audio_buffer")
            }
            scope.launch {
                engine.initialize(currentConfig, cacheDir)
            }
        }
    }

    internal fun updateProviderIndicator(config: ActiveProviderConfig) {
        providerIndicatorView?.text = "${config.indicatorLabel} ▾"
    }

    internal fun showModelPicker() {
        if (audioRecorder.isCapturing() || isProcessing) return
        isModelPickerVisible = true
        populateModelOptions()
        mainControlsContainer?.visibility = View.GONE
        modelPickerContainer?.visibility = View.VISIBLE
    }

    internal fun hideModelPicker() {
        isModelPickerVisible = false
        modelPickerContainer?.visibility = View.GONE
        mainControlsContainer?.visibility = View.VISIBLE
    }

    internal fun populateModelOptions() {
        val container = modelPickerContainer ?: return
        container.removeAllViews()

        val density = resources.displayMetrics.density
        val titleView = TextView(this).apply {
            text = "CHỌN MÔ HÌNH PHIÊN ÂM"
            textSize = 11f
            typeface = Typeface.DEFAULT_BOLD
            setTextColor(ImeUiHelper.COLOR_TEXT_MUTED)
            setPadding((4 * density).toInt(), 0, (4 * density).toInt(), (8 * density).toInt())
        }
        container.addView(titleView)

        val currentConfig = activeProviderConfig ?: getPreferences().activeConfig()
        val prefs = getPreferences()

        quickModelOptions.forEach { option ->
            val isSelected = currentConfig.provider == option.provider &&
                    (option.provider != SttProvider.GEMINI || currentConfig.geminiModel == option.geminiModel)
            val isConfigured = prefs.isConfigured(option.provider)

            val row = LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                background = ImeUiHelper.createRoundedDrawable(
                    context = this@VoiceInputMethodService,
                    bgColor = if (isSelected) ImeUiHelper.COLOR_BACKGROUND else ImeUiHelper.COLOR_SURFACE,
                    cornerRadiusDp = 8f,
                    strokeColor = if (isSelected) ImeUiHelper.COLOR_BORDER else null,
                    strokeWidthDp = if (isSelected) 1 else 0
                )
                val padH = (12 * density).toInt()
                val padV = (8 * density).toInt()
                setPadding(padH, padV, padH, padV)
                layoutParams = LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT
                ).apply {
                    bottomMargin = (4 * density).toInt()
                }
                setOnClickListener {
                    selectQuickModel(option)
                }
            }

            val textCol = LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
            }

            val titleText = TextView(this).apply {
                text = option.title
                textSize = 13f
                typeface = Typeface.DEFAULT_BOLD
                setTextColor(ImeUiHelper.COLOR_TEXT_PRIMARY)
            }
            textCol.addView(titleText)

            val subtitleText = TextView(this).apply {
                text = if (isConfigured) {
                    option.subtitle
                } else {
                    "${option.subtitle}\n(Chưa cấu hình API key - chạm để nhập)"
                }
                textSize = 11f
                setTextColor(if (isConfigured) ImeUiHelper.COLOR_TEXT_MUTED else ImeUiHelper.COLOR_MIC_ACTIVE_TEXT)
            }
            textCol.addView(subtitleText)
            row.addView(textCol)

            if (isSelected) {
                val checkView = ImageView(this).apply {
                    setImageResource(R.drawable.ic_check)
                    setColorFilter(ImeUiHelper.COLOR_TEXT_PRIMARY)
                    layoutParams = LinearLayout.LayoutParams((18 * density).toInt(), (18 * density).toInt()).apply {
                        leftMargin = (8 * density).toInt()
                    }
                }
                row.addView(checkView)
            }

            container.addView(row)
        }
    }

    internal fun selectQuickModel(option: QuickModelOption) {
        val prefs = getPreferences()
        if (!prefs.isConfigured(option.provider)) {
            runCatching {
                Toast.makeText(this, "Vui lòng nhập API key cho ${option.title} trong Cài đặt", Toast.LENGTH_SHORT).show()
            }
            openSettingsActivity()
            return
        }

        prefs.sttProvider = option.provider
        if (option.geminiModel != null) {
            prefs.geminiModel = option.geminiModel
        }
        checkAndApplySettingsChange()
        isErrorState = false
        inlineRetryButton?.visibility = View.GONE
        hideModelPicker()
        updateStatusText("Đã chuyển sang ${option.title}")
    }

    override fun onConfigureWindow(win: Window, isFullscreen: Boolean, isCandidatesOnly: Boolean) {
        super.onConfigureWindow(win, isFullscreen, isCandidatesOnly)
        applyNavigationBarTheme(win)
        ViewCompat.setOnApplyWindowInsetsListener(win.decorView) { _, insets ->
            val navBottom = insets.getInsets(
                WindowInsetsCompat.Type.navigationBars() or WindowInsetsCompat.Type.systemBars()
            ).bottom
            applyBottomPadding(navBottom)
            insets
        }
    }

    @Suppress("DEPRECATION")
    private fun applyNavigationBarTheme(win: Window?) {
        if (win == null) return
        try {
            win.navigationBarColor = ImeUiHelper.COLOR_BACKGROUND
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                win.isNavigationBarContrastEnforced = false
            }
            val controller = WindowCompat.getInsetsController(win, win.decorView)
            controller.isAppearanceLightNavigationBars = true
        } catch (e: Exception) {
            Log.w(TAG, "Failed to apply navigation bar theme", e)
        }
    }

    /**
     * Robust navigation bar height calculation:
     * 1. Window insets from rootView or decorView (navigationBars or systemBars).
     * 2. Static fallback: 48dp * density.
     */
    open fun getNavigationBarHeight(): Int {
        val insets = (rootView?.let { ViewCompat.getRootWindowInsets(it) }
            ?: window?.window?.decorView?.let { ViewCompat.getRootWindowInsets(it) })
        val insetsBottom = insets?.getInsets(
            WindowInsetsCompat.Type.navigationBars() or WindowInsetsCompat.Type.systemBars()
        )?.bottom ?: 0
        if (insetsBottom > 0) return insetsBottom

        val density = try {
            resources?.displayMetrics?.density ?: 1f
        } catch (_: Exception) {
            1f
        }
        return (48 * density).toInt()
    }

    /**
     * Applies robust bottom padding to the root layout so that the entire IME UI
     * floats completely above the system navigation bar (3-button mode or gesture bar).
     */
    fun applyBottomPadding(navBottom: Int = 0) {
        val view = rootView ?: return
        val res = try {
            resources
        } catch (_: Exception) {
            null
        }
        val density = try {
            res?.displayMetrics?.density ?: 1f
        } catch (_: Exception) {
            1f
        }
        val dp8 = (8 * density).toInt()
        val dp16 = (16 * density).toInt()

        val bottomNav = if (navBottom > 0) navBottom else getNavigationBarHeight()
        val totalBottom = bottomNav + dp16

        val insets = (rootView?.let { ViewCompat.getRootWindowInsets(it) }
            ?: window?.window?.decorView?.let { ViewCompat.getRootWindowInsets(it) })
        val navBars = insets?.getInsets(
            WindowInsetsCompat.Type.navigationBars() or WindowInsetsCompat.Type.systemBars()
        )
        val leftInset = navBars?.left ?: 0
        val rightInset = navBars?.right ?: 0

        view.updatePadding(
            left = dp16 + leftInset,
            top = dp8,
            right = dp16 + rightInset,
            bottom = totalBottom
        )
    }

    override fun onCreateInputView(): View {
        val density = resources.displayMetrics.density
        val dp4 = (4 * density).toInt()
        val dp8 = (8 * density).toInt()
        val dp12 = (12 * density).toInt()
        val dp16 = (16 * density).toInt()
        val dp20 = (20 * density).toInt()

        val initialBottomPadding = getNavigationBarHeight() + dp16

        // Root container with warm bone background (#F7F6F3)
        val layout = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp16, dp8, dp16, initialBottomPadding)
            setBackgroundColor(ImeUiHelper.COLOR_BACKGROUND)
            layoutParams = ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            )
        }
        rootView = layout

        ViewCompat.setOnApplyWindowInsetsListener(layout) { _, insets ->
            val navBottom = insets.getInsets(
                WindowInsetsCompat.Type.navigationBars() or WindowInsetsCompat.Type.systemBars()
            ).bottom
            applyBottomPadding(navBottom)
            insets
        }

        layout.addOnAttachStateChangeListener(object : View.OnAttachStateChangeListener {
            override fun onViewAttachedToWindow(v: View) {
                applyNavigationBarTheme(window?.window)
                applyBottomPadding()
                ViewCompat.requestApplyInsets(v)
            }
            override fun onViewDetachedFromWindow(v: View) {}
        })

        // Minimalist Surface Card (White #FFFFFF with #EAEAEA 1px border, corner radius 12dp max per minimalist-ui)
        val surfaceCard = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            setPadding(dp16, dp12, dp16, dp16)
            background = ImeUiHelper.createRoundedDrawable(
                context = this@VoiceInputMethodService,
                bgColor = ImeUiHelper.COLOR_SURFACE,
                cornerRadiusDp = 12f,
                strokeColor = ImeUiHelper.COLOR_BORDER,
                strokeWidthDp = 1
            )
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            )
        }

        // Top Row: Minimalist icon buttons (left & right) with centered model & timer pill
        val topRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            )
        }

        val btnSize = (38 * density).toInt()
        val btnPadding = (9 * density).toInt()

        // Quick Switcher Button: Clean Back Arrow Icon (Bàn phím chính)
        switchButton = ImageButton(this).apply {
            setImageResource(R.drawable.ic_arrow_back)
            setColorFilter(ImeUiHelper.COLOR_TEXT_PRIMARY)
            scaleType = ImageView.ScaleType.CENTER_INSIDE
            background = ImeUiHelper.createRoundedDrawable(
                context = this@VoiceInputMethodService,
                bgColor = ImeUiHelper.COLOR_SURFACE,
                cornerRadiusDp = 8f,
                strokeColor = ImeUiHelper.COLOR_BORDER,
                strokeWidthDp = 1
            )
            setPadding(btnPadding, btnPadding, btnPadding, btnPadding)
            contentDescription = "Quay lại bàn phím chính"
            layoutParams = LinearLayout.LayoutParams(btnSize, btnSize)
            setOnClickListener {
                if (isModelPickerVisible) {
                    hideModelPicker()
                } else {
                    switchToPreviousKeyboard(fallbackToPicker = true)
                }
            }
        }
        topRow.addView(switchButton)

        // Spacer to push center pill to middle
        val flexSpacer1 = View(this).apply {
            layoutParams = LinearLayout.LayoutParams(0, 1, 1f)
        }
        topRow.addView(flexSpacer1)

        // Center Model & Live Timer cohesive pill (height matches icon buttons)
        val centerPill = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER
            background = ImeUiHelper.createRoundedDrawable(
                context = this@VoiceInputMethodService,
                bgColor = ImeUiHelper.COLOR_BACKGROUND,
                cornerRadiusDp = 19f,
                strokeColor = ImeUiHelper.COLOR_BORDER,
                strokeWidthDp = 1
            )
            setPadding((12 * density).toInt(), 0, (12 * density).toInt(), 0)
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                btnSize
            )
            setOnClickListener {
                if (audioRecorder.isCapturing() || isProcessing) {
                    return@setOnClickListener
                }
                if (isModelPickerVisible) {
                    hideModelPicker()
                } else {
                    showModelPicker()
                }
            }
            setOnLongClickListener {
                openSettingsActivity()
                true
            }
        }

        val initialProviderLabel = (activeProviderConfig ?: getPreferences().activeConfig()).indicatorLabel
        providerIndicatorView = TextView(this).apply {
            text = "$initialProviderLabel ▾"
            textSize = 12f
            setTextColor(ImeUiHelper.COLOR_TEXT_PRIMARY)
            gravity = Gravity.CENTER_VERTICAL
            background = null
            setPadding(0, 0, 0, 0)
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            )
        }
        centerPill.addView(providerIndicatorView)

        // Session Timer display (00:00) embedded cleanly in the center pill
        timerTextView = TextView(this).apply {
            text = "00:00"
            textSize = 12f
            typeface = Typeface.MONOSPACE
            setTextColor(ImeUiHelper.COLOR_MIC_ACTIVE_TEXT)
            gravity = Gravity.CENTER_VERTICAL
            visibility = View.GONE
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            ).apply {
                leftMargin = (6 * density).toInt()
            }
        }
        centerPill.addView(timerTextView)
        topRow.addView(centerPill)

        // Spacer to push history button to the right
        val flexSpacer2 = View(this).apply {
            layoutParams = LinearLayout.LayoutParams(0, 1, 1f)
        }
        topRow.addView(flexSpacer2)

        // History shortcut button: Clock with counter-clockwise arrow icon (Lịch sử)
        historyButton = ImageButton(this).apply {
            setImageResource(R.drawable.ic_history)
            setColorFilter(ImeUiHelper.COLOR_TEXT_PRIMARY)
            scaleType = ImageView.ScaleType.CENTER_INSIDE
            background = ImeUiHelper.createRoundedDrawable(
                context = this@VoiceInputMethodService,
                bgColor = ImeUiHelper.COLOR_SURFACE,
                cornerRadiusDp = 8f,
                strokeColor = ImeUiHelper.COLOR_BORDER,
                strokeWidthDp = 1
            )
            setPadding(btnPadding, btnPadding, btnPadding, btnPadding)
            contentDescription = "Lịch sử phiên âm"
            layoutParams = LinearLayout.LayoutParams(btnSize, btnSize)
            setOnClickListener {
                openHistoryActivity()
            }
        }
        topRow.addView(historyButton)

        surfaceCard.addView(topRow)

        // Main Dictation Controls (Status, Waveform, Mic Button, Retry)
        val mainControls = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            )
        }
        mainControlsContainer = mainControls

        // Status text display
        statusTextView = TextView(this).apply {
            text = "Sẵn sàng"
            setTextColor(ImeUiHelper.COLOR_TEXT_MUTED)
            textSize = 14f
            gravity = Gravity.CENTER
            setPadding(0, dp8, 0, dp8)
        }
        mainControls.addView(statusTextView)

        // Open settings / permission button (hidden by default, shown if permission missing)
        openSettingsButton = Button(this).apply {
            text = "Mở ứng dụng để cấp quyền Micro"
            textSize = 13f
            setTextColor(ImeUiHelper.COLOR_MIC_ACTIVE_TEXT)
            background = ImeUiHelper.createRoundedDrawable(
                context = this@VoiceInputMethodService,
                bgColor = ImeUiHelper.COLOR_MIC_ACTIVE_BG,
                cornerRadiusDp = 8f,
                strokeColor = ImeUiHelper.COLOR_MIC_ACTIVE_TEXT,
                strokeWidthDp = 1
            )
            setPadding(dp12, dp8, dp12, dp8)
            visibility = View.GONE
            setOnClickListener {
                openMainActivityForPermission()
            }
        }
        mainControls.addView(openSettingsButton)

        // Live Waveform visualization canvas
        waveformView = WaveformView(this).apply {
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                (36 * density).toInt()
            ).apply {
                bottomMargin = dp12
            }
        }
        mainControls.addView(waveformView)

        // Action row containing centered micButton and right-aligned deleteButton
        val bottomActionRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            )
        }

        val delBtnWidth = (52 * density).toInt()
        val delBtnHeight = (44 * density).toInt()

        // Left invisible balancer matching deleteButton width to ensure micButton is dead-center
        val leftBalanceSpacer = View(this).apply {
            visibility = View.INVISIBLE
            layoutParams = LinearLayout.LayoutParams(delBtnWidth, delBtnHeight)
        }
        bottomActionRow.addView(leftBalanceSpacer)

        val flexSpacerAction1 = View(this).apply {
            layoutParams = LinearLayout.LayoutParams(0, 1, 1f)
        }
        bottomActionRow.addView(flexSpacerAction1)

        // Center Microphone Dictation Button with Dual-Activation
        micButton = Button(this).apply {
            textSize = 15f
            setPadding(dp20, dp12, dp20, dp12)
            setOnTouchListener { _, event ->
                handleMicTouchEvent(event)
            }
        }
        updateMicButtonStyle(isSessionActive = false)
        bottomActionRow.addView(micButton)

        val flexSpacerAction2 = View(this).apply {
            layoutParams = LinearLayout.LayoutParams(0, 1, 1f)
        }
        bottomActionRow.addView(flexSpacerAction2)

        // Right Delete / Backspace Button
        deleteButton = ImageButton(this).apply {
            setImageResource(R.drawable.ic_backspace)
            setColorFilter(ImeUiHelper.COLOR_TEXT_PRIMARY)
            scaleType = ImageView.ScaleType.CENTER_INSIDE
            background = ImeUiHelper.createRoundedDrawable(
                context = this@VoiceInputMethodService,
                bgColor = ImeUiHelper.COLOR_SURFACE,
                cornerRadiusDp = 8f,
                strokeColor = ImeUiHelper.COLOR_BORDER,
                strokeWidthDp = 1
            )
            contentDescription = "Xoá ký tự"
            layoutParams = LinearLayout.LayoutParams(delBtnWidth, delBtnHeight)
            setOnTouchListener { v, event ->
                if (!v.isEnabled) return@setOnTouchListener false
                when (event.actionMasked) {
                    MotionEvent.ACTION_DOWN -> {
                        v.isPressed = true
                        v.background = ImeUiHelper.createRoundedDrawable(
                            context = this@VoiceInputMethodService,
                            bgColor = ImeUiHelper.COLOR_BACKGROUND,
                            cornerRadiusDp = 8f,
                            strokeColor = ImeUiHelper.COLOR_BORDER,
                            strokeWidthDp = 1
                        )
                        handleDeleteDown()
                        true
                    }
                    MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                        v.isPressed = false
                        v.background = ImeUiHelper.createRoundedDrawable(
                            context = this@VoiceInputMethodService,
                            bgColor = ImeUiHelper.COLOR_SURFACE,
                            cornerRadiusDp = 8f,
                            strokeColor = ImeUiHelper.COLOR_BORDER,
                            strokeWidthDp = 1
                        )
                        handleDeleteUp()
                        true
                    }
                    else -> false
                }
            }
        }
        bottomActionRow.addView(deleteButton)
        mainControls.addView(bottomActionRow)

        // Independent inline retry button displayed on transcription error
        inlineRetryButton = Button(this).apply {
            text = "Thử lại"
            textSize = 14f
            setTextColor(ImeUiHelper.COLOR_MIC_ACTIVE_TEXT)
            background = ImeUiHelper.createRoundedDrawable(
                context = this@VoiceInputMethodService,
                bgColor = ImeUiHelper.COLOR_MIC_ACTIVE_BG,
                cornerRadiusDp = 8f,
                strokeColor = ImeUiHelper.COLOR_MIC_ACTIVE_TEXT,
                strokeWidthDp = 1
            )
            setPadding(dp16, dp8, dp16, dp8)
            visibility = View.GONE
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            ).apply {
                topMargin = dp8
            }
            setOnClickListener {
                retryLastTranscription()
            }
        }
        mainControls.addView(inlineRetryButton)

        surfaceCard.addView(mainControls)

        // Inline Quick Model Picker Container (hidden by default)
        val pickerContainer = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            visibility = View.GONE
            setPadding(0, dp8, 0, 0)
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            )
        }
        modelPickerContainer = pickerContainer
        surfaceCard.addView(pickerContainer)

        layout.addView(surfaceCard)

        rootView = layout
        return layout
    }

    /**
     * Always evaluate input view shown as true to guarantee that the Voice IME
     * UI card is consistently drawn whenever the IME is selected or switched to.
     */
    override fun onEvaluateInputViewShown(): Boolean = true

    /**
     * Always return false for fullscreen extract mode to prevent Android from
     * switching into a fullscreen extract editor that obscures the custom Voice IME UI card.
     */
    override fun onEvaluateFullscreenMode(): Boolean = false

    /**
     * Guarantee that the Voice IME UI is presented whenever requested, even without
     * the SHOW_EXPLICIT flag (e.g. when switched to from another input method).
     */
    override fun onShowInputRequested(flags: Int, configChange: Boolean): Boolean = true

    override fun onStartInputView(info: EditorInfo?, restarting: Boolean) {
        super.onStartInputView(info, restarting)

        // Defensive cleanup: abort any dangling capture or processing from previous sessions
        cancelDictationSession()

        applyNavigationBarTheme(window?.window)
        applyBottomPadding()
        rootView?.let { ViewCompat.requestApplyInsets(it) }
        try {
            currentInputConnection?.requestCursorUpdates(InputConnection.CURSOR_UPDATE_IMMEDIATE)
        } catch (e: Exception) {
            Log.w(TAG, "Failed to request cursor updates in onStartInputView", e)
        }
        timerTextView?.text = "00:00"
        timerTextView?.visibility = View.GONE
        openSettingsButton?.visibility = View.GONE
        inlineRetryButton?.visibility = View.GONE
        isErrorState = false

        // Re-read dynamic provider configuration in case user updated in MainActivity
        checkAndApplySettingsChange()
    }

    override fun onFinishInputView(finishingInput: Boolean) {
        super.onFinishInputView(finishingInput)
        cancelDictationSession()
    }

    override fun onWindowHidden() {
        super.onWindowHidden()
        cancelDictationSession()
    }

    /**
     * Immediately aborts any in-flight dictation, transcription, or audio capture session,
     * resetting recorder, engine, waveform, and timer to idle.
     */
    open fun cancelDictationSession() {
        hideModelPicker()
        transcriptionJob?.cancel()
        transcriptionJob = null
        isProcessing = false
        if (audioRecorder.isCapturing() || engine.isListening()) {
            try {
                audioRecorder.cancelCapture()
            } catch (e: Exception) {
                Log.w(TAG, "Failed to cancel audio capture", e)
            }
            try {
                engine.cancelListening()
            } catch (e: Exception) {
                Log.w(TAG, "Failed to cancel engine listening", e)
            }
        }
        stopTimer()
        waveformView?.setDictating(false)
        activationStateMachine.reset()
        handleDeleteUp()
        updateMicButtonStyle(isSessionActive = false)
        if (!isErrorState) {
            updateStatusText("Sẵn sàng")
        }
    }

    /**
     * Handles touch interactions on the mic button:
     * - Tap-to-toggle vs Press-and-Hold (350ms threshold) via [ImeActivationStateMachine].
     * - Never blocks or hijacks the mic button into retry mode.
     */
    open fun handleMicTouchEvent(event: MotionEvent): Boolean {
        val now = try {
            if (event.eventTime > 0) event.eventTime else System.currentTimeMillis()
        } catch (_: Throwable) {
            System.currentTimeMillis()
        }
        val action = try { event.actionMasked } catch (_: Throwable) { event.action }
        return handleMicTouchAction(action, now)
    }

    internal fun handleMicTouchAction(actionMasked: Int, now: Long): Boolean {
        when (actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                if (isProcessing) {
                    return true
                }
                val action = activationStateMachine.onDown(now)
                executeActivationAction(action)
                return true
            }
            MotionEvent.ACTION_UP -> {
                val action = activationStateMachine.onUp(now)
                if (!isProcessing) {
                    executeActivationAction(action)
                }
                return true
            }
            MotionEvent.ACTION_CANCEL -> {
                val action = activationStateMachine.onCancel()
                if (!isProcessing) {
                    executeActivationAction(action)
                }
                return true
            }
            else -> return false
        }
    }

    internal fun executeActivationAction(action: TouchAction) {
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
    open fun hasRecordAudioPermission(): Boolean {
        return ContextCompat.checkSelfPermission(
            this,
            Manifest.permission.RECORD_AUDIO
        ) == PackageManager.PERMISSION_GRANTED
    }

    internal fun startDictationSession() {
        if (!hasRecordAudioPermission()) {
            updateStatusText("Chưa cấp quyền Micro. Vui lòng mở ứng dụng để cấp quyền.")
            openSettingsButton?.visibility = View.VISIBLE
            inlineRetryButton?.visibility = View.GONE
            activationStateMachine.reset()
            updateMicButtonStyle(isSessionActive = false)
            openMainActivityForPermission()
            return
        }

        openSettingsButton?.visibility = View.GONE
        inlineRetryButton?.visibility = View.GONE
        isErrorState = false

        // Defensive cleanup: abort any dangling capture from previous sessions without resetting the activation state machine
        if (audioRecorder.isCapturing() || engine.isListening()) {
            try {
                audioRecorder.cancelCapture()
            } catch (e: Exception) {
                Log.w(TAG, "Failed to cancel audio capture", e)
            }
            try {
                engine.cancelListening()
            } catch (e: Exception) {
                Log.w(TAG, "Failed to cancel engine listening", e)
            }
        }
        stopTimer()
        waveformView?.setDictating(false)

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
                            updateStatusText("Lỗi thu âm: $errorMessage")
                            isErrorState = true
                            stopTimer()
                            waveformView?.setDictating(false)
                            updateMicButtonStyle(isSessionActive = false)
                            activationStateMachine.reset()
                        }
                    }
                })

                if (!captureStarted) {
                    engine.cancelListening()
                    updateStatusText("Lỗi: Không thể khởi động thiết bị thu âm")
                    isErrorState = true
                    updateMicButtonStyle(isSessionActive = false)
                    activationStateMachine.reset()
                    return@launch
                }

                isErrorState = false
                updateStatusText("Đang nghe...")
                updateMicButtonStyle(isSessionActive = true)
                waveformView?.setDictating(true)
                startTimer()
            } else {
                val errorMsg = started.exceptionOrNull()?.message ?: "Không thể bật ghi âm"
                updateStatusText("Lỗi: $errorMsg")
                isErrorState = true
                updateMicButtonStyle(isSessionActive = false)
                activationStateMachine.reset()
            }
        }
    }

    internal fun stopAndTranscribeSession() {
        stopTimer()
        waveformView?.setDictating(false)
        executeTranscriptionPipeline(
            processingStatus = "Đang xử lý...",
            action = {
                audioRecorder.stopCapture()
                engine.stopAndTranscribe()
            },
            fallbackError = "Chưa thu được âm thanh",
            resetOnSuccess = false
        )
    }

    internal fun retryLastTranscription() {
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
    internal fun executeTranscriptionPipeline(
        processingStatus: String,
        action: suspend () -> Result<String>,
        fallbackError: String,
        resetOnSuccess: Boolean
    ) {
        transcriptionJob?.cancel()
        isProcessing = true
        updateStatusText(processingStatus)
        inlineRetryButton?.visibility = View.GONE
        updateMicButtonStyle(isSessionActive = false)
        transcriptionJob = scope.launch {
            try {
                val result = action()
                if (!isActive) return@launch
                isProcessing = false
                result.onSuccess { transcript ->
                    if (!isActive) return@onSuccess
                    commitTextToInput(transcript)
                    updateStatusText("Đã chèn văn bản")
                    isErrorState = false
                    inlineRetryButton?.visibility = View.GONE
                    if (resetOnSuccess) {
                        activationStateMachine.reset()
                    }
                    updateMicButtonStyle(isSessionActive = false)

                    // Auto-switch back to previous keyboard if enabled in settings
                    if (isAutoSwitchBackEnabled()) {
                        switchToPreviousKeyboard(fallbackToPicker = false)
                    }
                }.onFailure { err ->
                    if (!isActive) return@onFailure
                    val friendlyMsg = formatUserFriendlyError(err.message, fallbackError)
                    updateStatusText(friendlyMsg)
                    isErrorState = true
                    inlineRetryButton?.visibility = View.VISIBLE
                    updateMicButtonStyle(isSessionActive = false)
                    if (friendlyMsg.contains("Lỗi nén âm thanh", ignoreCase = true)) {
                        runCatching {
                            Toast.makeText(this@VoiceInputMethodService, friendlyMsg, Toast.LENGTH_SHORT).show()
                        }
                    }
                }
            } finally {
                if (!isActive) {
                    isProcessing = false
                }
            }
        }
    }

    internal fun formatUserFriendlyError(rawMessage: String?, fallbackError: String): String {
        val errorMsg = rawMessage?.takeIf { it.isNotBlank() } ?: fallbackError
        val currentProvider = activeProviderConfig?.provider ?: SttProvider.DEFAULT
        return formatUserFriendlyError(errorMsg, currentProvider)
    }

    internal fun formatUserFriendlyError(errorMsg: String, provider: SttProvider): String {
        return when {
            // Audio encoding & Opus errors
            errorMsg.contains("Audio encoding error", ignoreCase = true) ||
            errorMsg.contains("Opus encoding failed", ignoreCase = true) ||
            errorMsg.contains("Opus", ignoreCase = true) -> {
                val reason = errorMsg.substringAfter("Opus encoding failed:", "").trim()
                if (reason.isNotEmpty()) {
                    "Lỗi nén âm thanh: Không thể nén Opus ($reason)"
                } else {
                    "Lỗi nén âm thanh: Không thể nén Opus"
                }
            }

            // Rate limit (HTTP 429)
            errorMsg.contains("429") || errorMsg.contains("rate limit", ignoreCase = true) -> {
                if (errorMsg.contains("Gemini", ignoreCase = true) || provider == SttProvider.GEMINI) {
                    "Lỗi Gemini (429): Quá hạn mức request"
                } else {
                    "Lỗi Groq (429): Quá hạn mức request"
                }
            }

            // Invalid API key / Authentication error
            errorMsg.contains("invalid key", ignoreCase = true) ||
            errorMsg.contains("authentication error", ignoreCase = true) ||
            errorMsg.contains("API_KEY_INVALID", ignoreCase = true) ||
            errorMsg.contains("Khóa API không hợp lệ", ignoreCase = true) ||
            errorMsg.contains("HTTP 401", ignoreCase = true) ||
            errorMsg.contains("HTTP 403", ignoreCase = true) -> {
                "Khóa API không hợp lệ"
            }

            // API key is missing
            errorMsg.contains("API key is missing", ignoreCase = true) ||
            errorMsg.contains("chưa cấu hình api key", ignoreCase = true) -> {
                "Chưa cấu hình API Key. Vui lòng mở Cài đặt."
            }

            // Network / timeout / connection failure
            errorMsg.contains("HTTP client error", ignoreCase = true) ||
            errorMsg.contains("timeout", ignoreCase = true) ||
            errorMsg.contains("connect error", ignoreCase = true) ||
            errorMsg.contains("Gateway Timeout", ignoreCase = true) ||
            errorMsg.contains("timed out", ignoreCase = true) -> {
                if (errorMsg.contains("Gemini", ignoreCase = true) || provider == SttProvider.GEMINI) {
                    "Lỗi mạng: Không thể kết nối tới Google Gemini. Vui lòng thử lại."
                } else {
                    "Lỗi mạng: Không thể kết nối tới máy chủ Groq. Vui lòng thử lại."
                }
            }

            // Gemini Safety / Prompt blocks
            errorMsg.contains("prompt blocked", ignoreCase = true) -> {
                val reason = errorMsg.substringAfter("prompt blocked:", "").trim()
                if (reason.isNotEmpty()) "Nội dung âm thanh bị Gemini chặn: $reason" else "Nội dung âm thanh bị Gemini chặn"
            }
            errorMsg.contains("candidate blocked", ignoreCase = true) -> {
                val reason = errorMsg.substringAfter("finish reason:", "").trim()
                if (reason.isNotEmpty()) "Phản hồi Gemini bị chặn: $reason" else "Phản hồi Gemini bị chặn"
            }

            // Generic error message sanitization
            else -> {
                var clean = errorMsg.trim()
                while (clean.startsWith("Transcription failed:", ignoreCase = true) ||
                       clean.startsWith("Speech recognition error:", ignoreCase = true) ||
                       clean.startsWith("Speech recognition API error:", ignoreCase = true) ||
                       clean.startsWith("Speech recognition API error", ignoreCase = true)) {
                    clean = clean.substringAfter(':').trim()
                }
                if (clean.startsWith("Lỗi")) {
                    clean
                } else {
                    "Lỗi phiên âm: $clean"
                }
            }
        }
    }

    private fun startTimer() {
        stopTimer()
        sessionDurationSeconds = 0L
        timerTextView?.text = "%02d:%02d".format(0, 0)
        timerTextView?.visibility = View.VISIBLE
        timerJob = scope.launch {
            while (isActive) {
                delay(1000L)
                sessionDurationSeconds++
                timerTextView?.text = "%02d:%02d".format(sessionDurationSeconds / 60, sessionDurationSeconds % 60)
            }
        }
    }

    private fun stopTimer() {
        timerJob?.cancel()
        timerJob = null
        timerTextView?.visibility = View.GONE
    }

    private fun updateMicButtonStyle(isSessionActive: Boolean) {
        val text: String
        val bgColor: Int
        val textColor: Int
        val strokeColor: Int?
        when {
            isProcessing -> {
                text = "Đang xử lý..."
                bgColor = ImeUiHelper.COLOR_BUTTON_BG
                textColor = ImeUiHelper.COLOR_BUTTON_TEXT
                strokeColor = null
            }
            isSessionActive -> {
                text = "Dừng lại"
                bgColor = ImeUiHelper.COLOR_MIC_ACTIVE_BG
                textColor = ImeUiHelper.COLOR_MIC_ACTIVE_TEXT
                strokeColor = ImeUiHelper.COLOR_MIC_ACTIVE_TEXT
            }
            else -> {
                text = "Bắt đầu nói"
                bgColor = ImeUiHelper.COLOR_BUTTON_BG
                textColor = ImeUiHelper.COLOR_BUTTON_TEXT
                strokeColor = null
            }
        }
        currentMicButtonText = text
        micButton?.apply {
            background = ImeUiHelper.createRoundedDrawable(
                context = this@VoiceInputMethodService,
                bgColor = bgColor,
                cornerRadiusDp = 8f,
                strokeColor = strokeColor,
                strokeWidthDp = 1
            )
            setTextColor(textColor)
            this.text = text
        }
        val isBusy = isSessionActive || isProcessing
        deleteButton?.apply {
            isEnabled = !isBusy
            alpha = if (isBusy) 0.4f else 1.0f
        }
    }

    /**
     * Commits transcribed text directly into the active target input field via InputConnection
     * in a single atomic batch edit, positioning the cursor cleanly at the end of the newly
     * committed text without oscillation or screen flicker (ADR-0003 §3).
     */
    fun commitTextToInput(text: String, inputConnection: InputConnection? = currentInputConnection): Boolean {
        val ic: InputConnection? = inputConnection
        return if (ic != null) {
            ic.beginBatchEdit()
            try {
                ic.finishComposingText()
                ic.commitText(text, 1)
            } finally {
                ic.endBatchEdit()
            }
            try {
                ic.requestCursorUpdates(InputConnection.CURSOR_UPDATE_IMMEDIATE)
            } catch (e: Exception) {
                Log.w(TAG, "Failed to request cursor updates after commit", e)
            }
            Log.i(TAG, "Committed text atomically into InputConnection: $text")
            true
        } else {
            Log.w(TAG, "No active InputConnection available to commit text")
            false
        }
    }

    internal fun handleDeleteDown() {
        if (isProcessing || audioRecorder.isCapturing() || engine.isListening()) {
            return
        }
        deleteRepeatJob?.cancel()
        deleteOneCharacter()
        try {
            deleteButton?.performHapticFeedback(android.view.HapticFeedbackConstants.KEYBOARD_TAP)
        } catch (_: Throwable) {}

        deleteRepeatJob = scope.launch {
            delay(400L)
            while (isActive) {
                deleteOneCharacter()
                try {
                    deleteButton?.performHapticFeedback(android.view.HapticFeedbackConstants.KEYBOARD_TAP)
                } catch (_: Throwable) {}
                delay(50L)
            }
        }
    }

    internal fun handleDeleteUp() {
        deleteRepeatJob?.cancel()
        deleteRepeatJob = null
    }

    /**
     * Deletes a single character (code point) or the current selection via InputConnection.
     * Falls back to DEL key events if deleteSurroundingText is unhandled.
     */
    open fun deleteOneCharacter(inputConnection: InputConnection? = currentInputConnection): Boolean {
        val ic = inputConnection ?: return false
        ic.beginBatchEdit()
        try {
            val selected = try { ic.getSelectedText(0) } catch (_: Throwable) { null }
            if (!selected.isNullOrEmpty()) {
                ic.commitText("", 1)
            } else {
                val deleted = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N) {
                    try {
                        ic.deleteSurroundingTextInCodePoints(1, 0)
                    } catch (_: Throwable) {
                        ic.deleteSurroundingText(1, 0)
                    }
                } else {
                    ic.deleteSurroundingText(1, 0)
                }
                if (!deleted) {
                    sendDelKeyEvent(ic)
                }
            }
        } catch (_: Throwable) {
            sendDelKeyEvent(ic)
        } finally {
            ic.endBatchEdit()
        }
        return true
    }

    open fun sendDelKeyEvent(ic: InputConnection) {
        try {
            val now = System.currentTimeMillis()
            ic.sendKeyEvent(android.view.KeyEvent(now, now, android.view.KeyEvent.ACTION_DOWN, android.view.KeyEvent.KEYCODE_DEL, 0))
            ic.sendKeyEvent(android.view.KeyEvent(now, now, android.view.KeyEvent.ACTION_UP, android.view.KeyEvent.KEYCODE_DEL, 0))
        } catch (_: Throwable) {
            try {
                sendDownUpKeyEvents(android.view.KeyEvent.KEYCODE_DEL)
            } catch (_: Throwable) {
                // Ignore if key events cannot be dispatched
            }
        }
    }

    open fun openSettingsActivity() {
        try {
            requestHideSelf(0)
            val intent = Intent(this, MainActivity::class.java).apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            startActivity(intent)
        } catch (e: Exception) {
            Log.e(TAG, "Không thể mở MainActivity", e)
        }
    }

    private fun openMainActivityForPermission() = openSettingsActivity()

    internal fun openHistoryActivity() {
        try {
            requestHideSelf(0)
            val intent = Intent(this, HistoryActivity::class.java).apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            startActivity(intent)
        } catch (e: Exception) {
            Log.e(TAG, "Không thể mở HistoryActivity", e)
        }
    }

    /**
     * Obtains the window token cleanly, simplifying the window token hierarchy.
     */
    private fun getImeWindowToken(): IBinder? {
        return rootView?.windowToken
    }

    /**
     * Instantly switches back to the user's primary keyboard (e.g. Gboard, Laban Key)
     * adhering to ADR-0003 §4. When called automatically after injection, [fallbackToPicker]
     * is set to false to prevent disruptive popups.
     */
    @Suppress("DEPRECATION")
    open fun switchToPreviousKeyboard(fallbackToPicker: Boolean = true): Boolean {
        cancelDictationSession()
        val imm = getSystemService(INPUT_METHOD_SERVICE) as? InputMethodManager
        val switched = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            try {
                if (shouldOfferSwitchingToNextInputMethod()) {
                    switchToPreviousInputMethod()
                } else {
                    false
                }
            } catch (e: Exception) {
                Log.w(TAG, "Failed to switch to previous input method via API 28+ API", e)
                false
            }
        } else {
            val token = getImeWindowToken()
            try {
                if (token != null && imm != null) {
                    imm.switchToLastInputMethod(token)
                } else {
                    false
                }
            } catch (e: Exception) {
                Log.w(TAG, "Failed to switch to last input method via pre-P API", e)
                false
            }
        }
        if (!switched && fallbackToPicker) {
            imm?.showInputMethodPicker()
        }
        return switched
    }

    override fun onDestroy() {
        super.onDestroy()
        prefsListener?.let {
            runCatching {
                ImeSettings.getPrefs(this).unregisterOnSharedPreferenceChangeListener(it)
            }
        }
        cancelDictationSession()
        engine.destroy()
        scope.cancel()
        Log.i(TAG, "VoiceInputMethodService destroyed")
    }
}
