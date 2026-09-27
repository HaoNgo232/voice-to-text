package com.voicetotext.android

import android.content.Context
import android.graphics.drawable.GradientDrawable

/**
 * UI Constants and styling helpers adhering to `minimalist-ui`:
 * - Warm monochrome palette (#F7F6F3, #FFFFFF, #EAEAEA, #111111, #787774)
 * - Muted pastel red accents (#FDEBEC, #9F2F2D)
 * - Card corner radius <= 12dp, button radius 6-8dp
 * - Crisp 1px borders (#EAEAEA)
 *
 * Configuration persistence (STT Provider, API keys, Gemini model) lives in [ImeSettings].
 */
object ImeUiHelper {
    // Minimalist-ui warm monochrome palette
    const val COLOR_BACKGROUND = 0xFFF7F6F3.toInt()
    const val COLOR_SURFACE = 0xFFFFFFFF.toInt()
    const val COLOR_BORDER = 0xFFEAEAEA.toInt()
    const val COLOR_TEXT_PRIMARY = 0xFF111111.toInt()
    const val COLOR_TEXT_MUTED = 0xFF787774.toInt()

    // Primary Buttons & Actions
    const val COLOR_BUTTON_BG = COLOR_TEXT_PRIMARY
    const val COLOR_BUTTON_TEXT = COLOR_SURFACE

    // Mic Active / Accent States
    const val COLOR_MIC_ACTIVE_BG = 0xFFFDEBEC.toInt()
    const val COLOR_MIC_ACTIVE_TEXT = 0xFF9F2F2D.toInt()

    /**
     * Creates a rounded rectangle GradientDrawable with configurable background,
     * corner radius (default 8dp), and optional stroke border.
     */
    fun createRoundedDrawable(
        context: Context,
        bgColor: Int,
        cornerRadiusDp: Float = 8f,
        strokeColor: Int? = null,
        strokeWidthDp: Int = 1
    ): GradientDrawable {
        val density = context.resources.displayMetrics.density
        return GradientDrawable().apply {
            shape = GradientDrawable.RECTANGLE
            cornerRadius = cornerRadiusDp * density
            setColor(bgColor)
            if (strokeColor != null) {
                setStroke((strokeWidthDp * density).toInt(), strokeColor)
            }
        }
    }

    /**
     * Inline status copy for a successful provider connectivity verification.
     */
    fun connectionSuccessMessage(provider: SttProvider): String =
        "Kết nối ${provider.displayLabel} thành công. Khóa API hợp lệ."

    /**
     * Inline status copy for a failed provider connectivity verification,
     * surfacing the native provider diagnostic when one is available.
     */
    fun connectionFailureMessage(provider: SttProvider, diagnostic: String?): String {
        val detail = diagnostic?.trim()?.takeIf { it.isNotEmpty() } ?: "Không rõ nguyên nhân"
        return "Kết nối ${provider.displayLabel} thất bại: $detail"
    }

    /**
     * Guard copy shown before any network call when no credential is configured
     * (Fail-Fast Transport: no bogus request with a placeholder key).
     */
    fun missingApiKeyMessage(provider: SttProvider): String =
        "Vui lòng nhập khóa API ${provider.displayLabel} trước khi kiểm tra kết nối."

    /** Masks an API key for display, e.g. `gsk_...7890`. */
    fun maskApiKey(key: String): String =
        if (key.length > 8) "${key.take(4)}...${key.takeLast(4)}" else "********"

    /**
     * Formatted status line describing the credential state of a provider card.
     */
    fun apiKeyStatusText(provider: SttProvider, key: String, isConfigured: Boolean): String =
        if (isConfigured) {
            "${provider.displayLabel} API Key: [Đã lưu] (${maskApiKey(key)})"
        } else {
            "Chưa cấu hình ${provider.displayLabel} API Key (sử dụng chế độ mô phỏng)"
        }

    /** Indicates which STT Provider currently receives dictation. */
    fun activeProviderText(provider: SttProvider): String =
        "Đang dùng: ${provider.displayLabel}"
}
