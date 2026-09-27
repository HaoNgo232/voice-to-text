package com.voicetotext.android

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.graphics.Typeface
import android.os.Bundle
import android.text.Editable
import android.text.TextWatcher
import android.view.Gravity
import android.view.View
import android.widget.Button
import android.widget.EditText
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast
import androidx.appcompat.app.AlertDialog
import androidx.appcompat.app.AppCompatActivity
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
 * Activity for managing transcription history, playing back cached audio buffers,
 * retrying failed transcriptions, and managing stored records.
 *
 * Implements minimalist-ui styling matching ADR-0003 and MainActivity.
 */
class HistoryActivity : AppCompatActivity() {

    internal var engine: VoiceToTextEngine = VoiceToTextEngine()
    internal var audioPlayer: AudioPreviewPlayer = AudioPreviewPlayer()

    private val activityScope = CoroutineScope(Dispatchers.Main + SupervisorJob())

    private var allItems: List<TranscriptionHistoryItem> = emptyList()
    private var currentQuery: String = ""
    private var currentFilter: TranscriptionFilter = TranscriptionFilter.ALL
    private var isLoading: Boolean = true

    private val audioButtonMap = mutableMapOf<String, Button>()

    private lateinit var searchInput: EditText
    private lateinit var chipAll: TextView
    private lateinit var chipFailed: TextView
    private lateinit var chipSuccess: TextView
    private lateinit var cardsContainer: LinearLayout
    private lateinit var emptyStateView: TextView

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

        // Lifecycle observer for safe audio playback cleanup
        lifecycle.addObserver(audioPlayer)
        audioPlayer.setOnStateChangedListener {
            runOnUiThread {
                updateAudioButtons()
            }
        }

        buildUi()

        // Initialize engine with active provider and load history
        val cacheDir = File(cacheDir, "audio_buffer")
        val config = ImeSettings.preferences(this).activeConfig()
        activityScope.launch {
            engine.initialize(config = config, cacheDir = cacheDir)
            loadHistory()
        }
    }

    override fun onResume() {
        super.onResume()
        val cacheDir = File(cacheDir, "audio_buffer")
        val config = ImeSettings.preferences(this).activeConfig()
        activityScope.launch {
            engine.initialize(config = config, cacheDir = cacheDir)
        }
    }

    override fun onDestroy() {
        super.onDestroy()
        activityScope.cancel()
        engine.destroy()
    }

    private fun buildUi() {
        val density = resources.displayMetrics.density
        val dp8 = (8 * density).toInt()
        val dp12 = (12 * density).toInt()
        val dp16 = (16 * density).toInt()
        val dp24 = (24 * density).toInt()

        val rootScrollView = ScrollView(this).apply {
            setBackgroundColor(ImeUiHelper.COLOR_BACKGROUND)
            clipToPadding = false
        }

        val mainLayout = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp24, dp24, dp24, dp24)
        }

        // Apply system bars, cutout, and IME window insets
        ViewCompat.setOnApplyWindowInsetsListener(rootScrollView) { view, insets ->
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

        // Top Header: Back button + Title + Clear All button
        val topHeaderRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            ).apply {
                setMargins(0, 0, 0, dp16)
            }
        }

        val backBtn = Button(this).apply {
            text = "← Quay lại"
            textSize = 13f
            setTextColor(ImeUiHelper.COLOR_TEXT_PRIMARY)
            background = ImeUiHelper.createRoundedDrawable(this@HistoryActivity, ImeUiHelper.COLOR_SURFACE, 8f, ImeUiHelper.COLOR_BORDER, 1)
            setPadding(dp12, dp8, dp12, dp8)
            minHeight = 0
            minimumHeight = 0
            minWidth = 0
            minimumWidth = 0
            setOnClickListener { finish() }
        }
        topHeaderRow.addView(backBtn)

        val headerSpacer = View(this).apply {
            layoutParams = LinearLayout.LayoutParams(0, 1, 1f)
        }
        topHeaderRow.addView(headerSpacer)

        val clearAllBtn = Button(this).apply {
            text = "Xóa tất cả"
            textSize = 13f
            setTextColor(ImeUiHelper.COLOR_MIC_ACTIVE_TEXT)
            background = ImeUiHelper.createRoundedDrawable(this@HistoryActivity, ImeUiHelper.COLOR_SURFACE, 8f, ImeUiHelper.COLOR_BORDER, 1)
            setPadding(dp12, dp8, dp12, dp8)
            minHeight = 0
            minimumHeight = 0
            minWidth = 0
            minimumWidth = 0
            setOnClickListener { showClearAllConfirmation() }
        }
        topHeaderRow.addView(clearAllBtn)
        mainLayout.addView(topHeaderRow)

        // Screen Title
        val titleView = TextView(this).apply {
            text = "Lịch sử nhận diện giọng nói"
            textSize = 20f
            setTypeface(typeface, Typeface.BOLD)
            setTextColor(ImeUiHelper.COLOR_TEXT_PRIMARY)
            setPadding(0, 0, 0, dp8)
        }
        mainLayout.addView(titleView)

        val subtitleView = TextView(this).apply {
            text = "Xem lại, nghe thử, thử lại hoặc sao chép các đoạn nói đã thu âm."
            textSize = 13f
            setTextColor(ImeUiHelper.COLOR_TEXT_MUTED)
            setPadding(0, 0, 0, dp16)
        }
        mainLayout.addView(subtitleView)

        // Search Bar
        searchInput = EditText(this).apply {
            hint = "Tìm kiếm đoạn nói..."
            textSize = 14f
            setTextColor(ImeUiHelper.COLOR_TEXT_PRIMARY)
            setHintTextColor(ImeUiHelper.COLOR_TEXT_MUTED)
            background = ImeUiHelper.createRoundedDrawable(this@HistoryActivity, ImeUiHelper.COLOR_SURFACE, 8f, ImeUiHelper.COLOR_BORDER, 1)
            setPadding(dp16, dp12, dp16, dp12)
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            ).apply {
                setMargins(0, 0, 0, dp12)
            }
            addTextChangedListener(object : TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
                override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {
                    currentQuery = s?.toString() ?: ""
                    renderHistoryList()
                }
                override fun afterTextChanged(s: Editable?) {}
            })
        }
        mainLayout.addView(searchInput)

        // Status Filter Chips Row
        val chipsRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            ).apply {
                setMargins(0, 0, 0, dp16)
            }
        }

        chipAll = createChipView("Tất cả", isSelected = true) {
            currentFilter = TranscriptionFilter.ALL
            updateFilterChips()
            renderHistoryList()
        }
        chipFailed = createChipView("Chờ thử lại", isSelected = false) {
            currentFilter = TranscriptionFilter.FAILED
            updateFilterChips()
            renderHistoryList()
        }
        chipSuccess = createChipView("Thành công", isSelected = false) {
            currentFilter = TranscriptionFilter.SUCCESS
            updateFilterChips()
            renderHistoryList()
        }

        chipsRow.addView(chipAll)
        chipsRow.addView(chipFailed)
        chipsRow.addView(chipSuccess)
        mainLayout.addView(chipsRow)

        // Empty state view
        emptyStateView = TextView(this).apply {
            text = "Đang tải lịch sử phiên âm..."
            textSize = 14f
            setTextColor(ImeUiHelper.COLOR_TEXT_MUTED)
            gravity = Gravity.CENTER
            setPadding(0, (48 * density).toInt(), 0, (48 * density).toInt())
        }
        mainLayout.addView(emptyStateView)

        // Cards vertical container
        cardsContainer = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            )
        }
        mainLayout.addView(cardsContainer)

        rootScrollView.addView(mainLayout)
        setContentView(rootScrollView)
    }

    private fun createChipView(label: String, isSelected: Boolean, onClick: () -> Unit): TextView {
        val density = resources.displayMetrics.density
        val dp8 = (8 * density).toInt()
        val dp14 = (14 * density).toInt()

        return TextView(this).apply {
            text = label
            textSize = 13f
            setPadding(dp14, dp8, dp14, dp8)
            applyChipStyle(this, isSelected)
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            ).apply {
                setMargins(0, 0, dp8, 0)
            }
            setOnClickListener { onClick() }
        }
    }

    private fun applyChipStyle(chip: TextView, isSelected: Boolean) {
        if (isSelected) {
            chip.background = ImeUiHelper.createRoundedDrawable(this, ImeUiHelper.COLOR_BUTTON_BG, 8f)
            chip.setTextColor(ImeUiHelper.COLOR_BUTTON_TEXT)
        } else {
            chip.background = ImeUiHelper.createRoundedDrawable(this, ImeUiHelper.COLOR_SURFACE, 8f, ImeUiHelper.COLOR_BORDER, 1)
            chip.setTextColor(ImeUiHelper.COLOR_TEXT_MUTED)
        }
    }

    private fun updateFilterChips() {
        applyChipStyle(chipAll, currentFilter == TranscriptionFilter.ALL)
        applyChipStyle(chipFailed, currentFilter == TranscriptionFilter.FAILED)
        applyChipStyle(chipSuccess, currentFilter == TranscriptionFilter.SUCCESS)
    }

    internal fun loadHistory() {
        activityScope.launch {
            val result = engine.getHistory()
            allItems = result.getOrDefault(emptyList())
            isLoading = false
            renderHistoryList()
        }
    }

    internal fun renderHistoryList() {
        cardsContainer.removeAllViews()
        audioButtonMap.clear()

        val filteredItems = allItems.filterHistory(query = currentQuery, filter = currentFilter)

        if (filteredItems.isEmpty()) {
            emptyStateView.visibility = View.VISIBLE
            emptyStateView.text = when {
                isLoading -> "Đang tải lịch sử phiên âm..."
                allItems.isEmpty() -> "Chưa có bản ghi phiên âm nào."
                else -> "Không tìm thấy kết quả phù hợp."
            }
            return
        }

        emptyStateView.visibility = View.GONE

        for (item in filteredItems) {
            val card = createHistoryCard(item)
            cardsContainer.addView(card)
        }

        updateAudioButtons()
    }

    private fun createHistoryCard(item: TranscriptionHistoryItem): View {
        val density = resources.displayMetrics.density
        val dp8 = (8 * density).toInt()
        val dp12 = (12 * density).toInt()
        val dp16 = (16 * density).toInt()

        val card = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = ImeUiHelper.createRoundedDrawable(this@HistoryActivity, ImeUiHelper.COLOR_SURFACE, 12f, ImeUiHelper.COLOR_BORDER, 1)
            setPadding(dp16, dp16, dp16, dp16)
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            ).apply {
                setMargins(0, 0, 0, dp12)
            }
        }

        // Card Header: Badge + Metadata (Timestamp, Duration)
        val headerRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            )
        }

        val badgeView = TextView(this).apply {
            textSize = 11f
            setTypeface(typeface, Typeface.BOLD)
            setPadding((8 * density).toInt(), (3 * density).toInt(), (8 * density).toInt(), (3 * density).toInt())
            if (item.isSuccess) {
                text = "Thành công"
                setTextColor(ImeUiHelper.COLOR_TEXT_PRIMARY)
                background = ImeUiHelper.createRoundedDrawable(this@HistoryActivity, ImeUiHelper.COLOR_BACKGROUND, 4f, ImeUiHelper.COLOR_BORDER, 1)
            } else {
                text = "Chờ thử lại"
                setTextColor(ImeUiHelper.COLOR_MIC_ACTIVE_TEXT)
                background = ImeUiHelper.createRoundedDrawable(this@HistoryActivity, ImeUiHelper.COLOR_MIC_ACTIVE_BG, 4f)
            }
        }
        headerRow.addView(badgeView)

        val spacer = View(this).apply {
            layoutParams = LinearLayout.LayoutParams(0, 1, 1f)
        }
        headerRow.addView(spacer)

        val metaView = TextView(this).apply {
            text = "${item.formattedDuration} • ${item.formattedTimestamp}"
            textSize = 12f
            setTextColor(ImeUiHelper.COLOR_TEXT_MUTED)
        }
        headerRow.addView(metaView)
        card.addView(headerRow)

        // Card Body: Transcript or Error message
        val bodyContainer = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(0, dp12, 0, dp12)
        }

        fun showSuccessBody(text: String) {
            bodyContainer.removeAllViews()
            val transcriptView = TextView(this@HistoryActivity).apply {
                this.text = text
                textSize = 15f
                setTextColor(ImeUiHelper.COLOR_TEXT_PRIMARY)
                setTextIsSelectable(true)
                setLineSpacing(0f, 1.25f)
            }
            bodyContainer.addView(transcriptView)
        }

        fun showErrorBody(errMsg: String) {
            bodyContainer.removeAllViews()
            val errorText = TextView(this@HistoryActivity).apply {
                text = errMsg
                textSize = 14f
                setTextColor(ImeUiHelper.COLOR_MIC_ACTIVE_TEXT)
                setTypeface(typeface, Typeface.BOLD)
            }
            bodyContainer.addView(errorText)

            val retryHint = TextView(this@HistoryActivity).apply {
                text = "Bấm Thử lại để nhận diện lại mà không cần nói lại"
                textSize = 13f
                setTextColor(ImeUiHelper.COLOR_TEXT_MUTED)
                setPadding(0, (4 * density).toInt(), 0, 0)
            }
            bodyContainer.addView(retryHint)
        }

        if (item.isSuccess) {
            showSuccessBody(item.transcriptText)
        } else {
            val errMsg = (item.status as? TranscriptionStatus.Failed)?.errorMessage ?: "Lỗi phiên âm"
            showErrorBody(errMsg)
        }
        card.addView(bodyContainer)

        // Action Buttons Row (wrapped in HorizontalScrollView to avoid truncation)
        val actionsScroll = HorizontalScrollView(this).apply {
            isHorizontalScrollBarEnabled = false
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            )
        }

        val actionsRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            )
        }

        // 1. Audio Playback Button (if audio buffer exists)
        if (item.hasAudio) {
            val audioPath = item.audioFilePath!!
            val audioBtn = createActionButton("Nghe thử")
            audioButtonMap[audioPath] = audioBtn
            audioBtn.setOnClickListener {
                audioPlayer.toggle(audioPath)
            }
            actionsRow.addView(audioBtn)
        }

        fun createCopyButton(text: String): Button {
            val copyBtn = createActionButton("Sao chép")
            copyBtn.setOnClickListener {
                val clipboard = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                val clip = ClipData.newPlainText("Bản ghi phiên âm", text)
                clipboard.setPrimaryClip(clip)
                Toast.makeText(this@HistoryActivity, "Đã sao chép vào bộ nhớ tạm", Toast.LENGTH_SHORT).show()
            }
            return copyBtn
        }

        fun createShareButton(text: String): Button {
            val shareBtn = createActionButton("Chia sẻ")
            shareBtn.setOnClickListener {
                val shareIntent = Intent(Intent.ACTION_SEND).apply {
                    type = "text/plain"
                    putExtra(Intent.EXTRA_TEXT, text)
                }
                startActivity(Intent.createChooser(shareIntent, "Chia sẻ phiên âm"))
            }
            return shareBtn
        }

        // 2. Retry Button & Inline Progress Indicator (if failed & has audio)
        val retryContainer = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }

        val retryProgress = android.widget.ProgressBar(this, null, android.R.attr.progressBarStyleSmall).apply {
            visibility = View.GONE
            val pSize = (18 * density).toInt()
            layoutParams = LinearLayout.LayoutParams(pSize, pSize).apply {
                marginEnd = (6 * density).toInt()
            }
        }
        retryContainer.addView(retryProgress)

        val retryBtn = createActionButton(
            text = "Thử lại",
            textColor = ImeUiHelper.COLOR_BUTTON_TEXT,
            bgColor = ImeUiHelper.COLOR_BUTTON_BG,
            strokeColor = null
        )
        retryContainer.addView(retryBtn)

        // 5. Delete Button (declared early so success buttons can insert before it)
        val deleteBtn = createActionButton(
            text = "Xóa",
            textColor = ImeUiHelper.COLOR_MIC_ACTIVE_TEXT,
            bgColor = ImeUiHelper.COLOR_SURFACE,
            strokeColor = ImeUiHelper.COLOR_BORDER
        )
        deleteBtn.setOnClickListener {
            AlertDialog.Builder(this@HistoryActivity)
                .setTitle("Xác nhận xóa")
                .setMessage("Bạn có chắc chắn muốn xóa bản ghi này không?")
                .setPositiveButton("Xóa") { _, _ ->
                    activityScope.launch {
                        val result = engine.deleteRecord(item.id)
                        if (result.isSuccess && result.getOrDefault(false)) {
                            Toast.makeText(this@HistoryActivity, "Đã xóa bản ghi", Toast.LENGTH_SHORT).show()
                            loadHistory()
                        } else {
                            val err = result.exceptionOrNull()?.message ?: "Lỗi khi xóa bản ghi"
                            Toast.makeText(this@HistoryActivity, err, Toast.LENGTH_SHORT).show()
                        }
                    }
                }
                .setNegativeButton("Hủy", null)
                .show()
        }

        retryBtn.setOnClickListener {
            retryBtn.isEnabled = false
            retryBtn.text = "Đang xử lý lại..."
            retryProgress.visibility = View.VISIBLE
            activityScope.launch {
                val result = engine.retrySession(item.id)
                if (result.isSuccess) {
                    val newTranscript = result.getOrThrow()
                    Toast.makeText(this@HistoryActivity, "Nhận diện lại thành công", Toast.LENGTH_SHORT).show()

                    // In-place card update: no jarring full re-renders
                    badgeView.text = "Thành công"
                    badgeView.setTextColor(ImeUiHelper.COLOR_TEXT_PRIMARY)
                    badgeView.background = ImeUiHelper.createRoundedDrawable(
                        this@HistoryActivity,
                        ImeUiHelper.COLOR_BACKGROUND,
                        4f,
                        ImeUiHelper.COLOR_BORDER,
                        1
                    )
                    showSuccessBody(newTranscript)

                    // Remove retry button/spinner
                    actionsRow.removeView(retryContainer)

                    // Insert copy and share buttons in-place before delete button
                    val deleteIdx = actionsRow.indexOfChild(deleteBtn).coerceAtLeast(0)
                    actionsRow.addView(createCopyButton(newTranscript), deleteIdx)
                    actionsRow.addView(createShareButton(newTranscript), deleteIdx + 1)

                    // Update in-memory item
                    allItems = allItems.map {
                        if (it.id == item.id) {
                            it.copy(
                                transcriptText = newTranscript,
                                status = TranscriptionStatus.Success
                            )
                        } else {
                            it
                        }
                    }
                } else {
                    val err = result.exceptionOrNull()?.message ?: "Lỗi không xác định"
                    Toast.makeText(this@HistoryActivity, "Thử lại thất bại: $err", Toast.LENGTH_LONG).show()
                    retryProgress.visibility = View.GONE
                    retryBtn.isEnabled = true
                    retryBtn.text = "Thử lại"
                }
            }
        }

        if (item.isFailed && item.hasAudio) {
            actionsRow.addView(retryContainer)
        }

        if (item.isSuccess) {
            actionsRow.addView(createCopyButton(item.transcriptText))
            actionsRow.addView(createShareButton(item.transcriptText))
        }

        actionsRow.addView(deleteBtn)

        actionsScroll.addView(actionsRow)
        card.addView(actionsScroll)

        return card
    }

    private fun createActionButton(
        text: String,
        textColor: Int = ImeUiHelper.COLOR_TEXT_PRIMARY,
        bgColor: Int = ImeUiHelper.COLOR_SURFACE,
        strokeColor: Int? = ImeUiHelper.COLOR_BORDER
    ): Button {
        val density = resources.displayMetrics.density
        val dp6 = (6 * density).toInt()
        val dp12 = (12 * density).toInt()
        val dp8 = (8 * density).toInt()

        return Button(this).apply {
            this.text = text
            textSize = 12f
            setTextColor(textColor)
            background = ImeUiHelper.createRoundedDrawable(this@HistoryActivity, bgColor, 6f, strokeColor, 1)
            minHeight = 0
            minimumHeight = 0
            minWidth = 0
            minimumWidth = 0
            setPadding(dp12, dp6, dp12, dp6)
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            ).apply {
                setMargins(0, 0, dp8, 0)
            }
        }
    }

    private fun updateAudioButtons() {
        val state = audioPlayer.currentState
        for ((audioPath, button) in audioButtonMap) {
            val isCurrentPath = when (state) {
                is PlaybackState.Playing -> state.audioBufferPath == audioPath
                is PlaybackState.Paused -> state.audioBufferPath == audioPath
                is PlaybackState.Completed -> state.audioBufferPath == audioPath
                else -> false
            }

            button.text = when {
                isCurrentPath && state is PlaybackState.Playing -> "Tạm dừng"
                isCurrentPath && state is PlaybackState.Paused -> "Tiếp tục"
                isCurrentPath && state is PlaybackState.Completed -> "Phát lại"
                else -> "Nghe thử"
            }
        }
    }

    private fun showClearAllConfirmation() {
        AlertDialog.Builder(this)
            .setTitle("Xóa tất cả lịch sử")
            .setMessage("Bạn có chắc chắn muốn xóa toàn bộ lịch sử và bộ đệm âm thanh không?")
            .setPositiveButton("Xóa") { _, _ ->
                activityScope.launch {
                    val result = engine.clearAllHistory()
                    if (result.isSuccess && result.getOrDefault(false)) {
                        Toast.makeText(this@HistoryActivity, "Đã xóa toàn bộ lịch sử", Toast.LENGTH_SHORT).show()
                        loadHistory()
                    } else {
                        val err = result.exceptionOrNull()?.message ?: "Lỗi khi xóa lịch sử"
                        Toast.makeText(this@HistoryActivity, err, Toast.LENGTH_SHORT).show()
                    }
                }
            }
            .setNegativeButton("Hủy", null)
            .show()
    }
}
