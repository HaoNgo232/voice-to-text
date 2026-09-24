package com.voicetotext.android

import android.content.Context
import android.content.SharedPreferences
import android.graphics.drawable.GradientDrawable

/**
 * Shared preferences and configuration accessors for Voice IME and MainActivity.
 * Eliminates duplicate preference keys and primitive obsession.
 */
object ImeSettings {
    const val PREFS_NAME = "voice_to_text_prefs"
    const val KEY_GROQ_API_KEY = "groq_api_key"
    const val KEY_AUTO_SWITCH_BACK = "auto_switch_back"

    fun getPrefs(context: Context): SharedPreferences =
        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    fun getApiKey(context: Context): String {
        val prefs = getPrefs(context)
        return prefs.getString(KEY_GROQ_API_KEY, null)?.takeIf { it.isNotBlank() }
            ?: System.getenv("GROQ_API_KEY")?.takeIf { it.isNotBlank() }
            ?: "mock"
    }

    fun setApiKey(context: Context, key: String) {
        getPrefs(context).edit().putString(KEY_GROQ_API_KEY, key.trim()).apply()
    }

    fun isAutoSwitchBackEnabled(context: Context): Boolean =
        getPrefs(context).getBoolean(KEY_AUTO_SWITCH_BACK, true)

    fun setAutoSwitchBackEnabled(context: Context, enabled: Boolean) {
        getPrefs(context).edit().putBoolean(KEY_AUTO_SWITCH_BACK, enabled).apply()
    }
}

/**
 * UI Constants and styling helpers adhering to `minimalist-ui`:
 * - Warm monochrome palette (#F7F6F3, #FFFFFF, #EAEAEA, #111111, #787774)
 * - Muted pastel red accents (#FDEBEC, #9F2F2D)
 * - Card corner radius <= 12dp, button radius 6-8dp
 * - Crisp 1px borders (#EAEAEA)
 */
object ImeUiHelper {
    // Minimalist-ui warm monochrome palette
    const val COLOR_BACKGROUND = 0xFFF7F6F3.toInt()
    const val COLOR_SURFACE = 0xFFFFFFFF.toInt()
    const val COLOR_BORDER = 0xFFEAEAEA.toInt()
    const val COLOR_TEXT_PRIMARY = 0xFF111111.toInt()
    const val COLOR_TEXT_MUTED = 0xFF787774.toInt()

    // Primary Buttons & Actions
    const val COLOR_BUTTON_BG = 0xFF111111.toInt()
    const val COLOR_BUTTON_TEXT = 0xFFFFFFFF.toInt()

    // Mic Button & Active / Accent States
    const val COLOR_MIC_IDLE_BG = 0xFF111111.toInt()
    const val COLOR_MIC_IDLE_TEXT = 0xFFFFFFFF.toInt()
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
}
