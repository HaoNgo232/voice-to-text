package com.voicetotext.android

/**
 * Active STT Provider choice (see CONTEXT.md: "STT Provider").
 *
 * [preferenceValue] mirrors the identifier accepted by the Rust core JNI bridge
 * (`initEngineWithProvider`), so the preference value can be dispatched verbatim.
 */
enum class SttProvider(val preferenceValue: String, val displayLabel: String) {
    GROQ("groq", "Groq Whisper"),
    GEMINI("gemini", "Google Gemini");

    companion object {
        /** Provider used when nothing has been configured yet. */
        val DEFAULT: SttProvider = GROQ

        /**
         * Resolves a persisted preference value into an [SttProvider], falling back to
         * [DEFAULT] for missing or unrecognised values so a corrupt preference never
         * blocks dictation.
         */
        fun fromPreferenceValue(raw: String?): SttProvider {
            val normalized = raw?.trim()?.lowercase()
            return entries.firstOrNull { it.preferenceValue == normalized } ?: DEFAULT
        }
    }
}

/**
 * Supported Google Gemini multimodal STT models, mirroring the Rust core constants
 * (`DEFAULT_GEMINI_MODEL` and `GEMINI_3_5_FLASH_LITE`).
 */
enum class GeminiModel(val modelId: String, val displayLabel: String) {
    /** Highest semantic fidelity; recommended for Vietnamese technical code-switching. */
    FLASH("gemini-3.8-flash", "gemini-3.8-flash (chất lượng cao)"),

    /** Optimised for lowest latency. */
    FLASH_LITE("gemini-3.5-flash-lite", "gemini-3.5-flash-lite (độ trễ thấp)");

    companion object {
        /** Model used when the user has not selected one. */
        val DEFAULT: GeminiModel = FLASH

        /** Model identifiers in dropdown order, matching [entries]. */
        val MODEL_IDS: List<String> = entries.map { it.modelId }

        /**
         * Resolves a persisted model identifier, falling back to [DEFAULT] when the stored
         * model is unsupported by the engine.
         */
        fun fromModelId(raw: String?): GeminiModel {
            val trimmed = raw?.trim()
            return entries.firstOrNull { it.modelId == trimmed } ?: DEFAULT
        }
    }
}
