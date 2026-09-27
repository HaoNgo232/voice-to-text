package com.voicetotext.android

import android.content.Context
import android.content.SharedPreferences

/**
 * Minimal key-value persistence seam.
 *
 * Keeps STT Provider configuration logic pure and hermetically unit-testable on the
 * host JVM, where the `SharedPreferences` implementation is not available.
 */
interface PreferenceStore {
    fun getString(key: String, defaultValue: String?): String?
    fun putString(key: String, value: String)
    fun getBoolean(key: String, defaultValue: Boolean): Boolean
    fun putBoolean(key: String, value: Boolean)
}

/** [PreferenceStore] backed by Android `SharedPreferences` (the production implementation). */
class SharedPreferencesStore(private val prefs: SharedPreferences) : PreferenceStore {
    override fun getString(key: String, defaultValue: String?): String? =
        prefs.getString(key, defaultValue)

    override fun putString(key: String, value: String) {
        prefs.edit().putString(key, value).apply()
    }

    override fun getBoolean(key: String, defaultValue: Boolean): Boolean =
        prefs.getBoolean(key, defaultValue)

    override fun putBoolean(key: String, value: Boolean) {
        prefs.edit().putBoolean(key, value).apply()
    }
}

/** Resolved STT Provider configuration dispatched to the native dictation engine. */
data class ActiveProviderConfig(
    val provider: SttProvider,
    val apiKey: String,
    val geminiModel: GeminiModel
) {
    /** Model identifier handed to the JNI bridge; only meaningful for Google Gemini. */
    val engineModel: String? get() = if (provider == SttProvider.GEMINI) geminiModel.modelId else null

    /** Short UI indicator label for the active provider and model. */
    val indicatorLabel: String
        get() = when (provider) {
            SttProvider.GROQ -> "Groq Whisper"
            SttProvider.GEMINI -> when (geminiModel) {
                GeminiModel.FLASH_LITE -> "Gemini Flash-Lite"
                GeminiModel.FLASH -> "Gemini Flash"
            }
        }
}

/**
 * Typed accessors for the Voice to Text configuration:
 * active STT Provider, per-provider API keys, Gemini model, and keyboard behaviour.
 *
 * All reads are validated, so unsupported persisted values degrade to safe defaults
 * instead of failing engine initialization.
 */
class ImePreferences(
    private val store: PreferenceStore,
    private val environment: (String) -> String? = System::getenv
) {
    /** Active STT Provider (default [SttProvider.DEFAULT]). */
    var sttProvider: SttProvider
        get() = SttProvider.fromPreferenceValue(store.getString(ImeSettings.KEY_STT_PROVIDER, null))
        set(value) {
            store.putString(ImeSettings.KEY_STT_PROVIDER, value.preferenceValue)
        }

    /** Selected Gemini model (default [GeminiModel.DEFAULT]). */
    var geminiModel: GeminiModel
        get() = GeminiModel.fromModelId(store.getString(ImeSettings.KEY_GEMINI_MODEL, null))
        set(value) {
            store.putString(ImeSettings.KEY_GEMINI_MODEL, value.modelId)
        }

    /** Groq API key: stored value, then `GROQ_API_KEY` from the environment, then [MOCK_API_KEY]. */
    var groqApiKey: String
        get() = resolveApiKey(ImeSettings.KEY_GROQ_API_KEY, ENV_GROQ_API_KEY)
        set(value) {
            store.putString(ImeSettings.KEY_GROQ_API_KEY, value.trim())
        }

    /** Gemini API key: stored value, then `GEMINI_API_KEY` then [MOCK_API_KEY]. */
    var geminiApiKey: String
        get() = resolveApiKey(ImeSettings.KEY_GEMINI_API_KEY, ENV_GEMINI_API_KEY)
        set(value) {
            store.putString(ImeSettings.KEY_GEMINI_API_KEY, value.trim())
        }

    /** Whether the keyboard switches back to the primary keyboard after text injection. */
    var isAutoSwitchBack: Boolean
        get() = store.getBoolean(ImeSettings.KEY_AUTO_SWITCH_BACK, true)
        set(value) {
            store.putBoolean(ImeSettings.KEY_AUTO_SWITCH_BACK, value)
        }

    /** API key resolved for the requested [provider], including environment/mock fallback. */
    fun apiKeyFor(provider: SttProvider): String = when (provider) {
        SttProvider.GROQ -> groqApiKey
        SttProvider.GEMINI -> geminiApiKey
    }

    /** Persists an API key for the requested [provider]. */
    fun setApiKeyFor(provider: SttProvider, key: String) {
        when (provider) {
            SttProvider.GROQ -> groqApiKey = key
            SttProvider.GEMINI -> geminiApiKey = key
        }
    }

    /** Configuration snapshot ready to be dispatched to the native engine. */
    fun activeConfig(): ActiveProviderConfig =
        ActiveProviderConfig(sttProvider, apiKeyFor(sttProvider), geminiModel)

    /**
     * Resolves which key a "Kiểm tra kết nối" action verifies: the text currently typed
     * into the input field wins, otherwise the persisted key is used.
     */
    fun resolveVerificationKey(provider: SttProvider, typedInput: String?): String {
        val typed = typedInput?.trim().orEmpty()
        return typed.ifEmpty { apiKeyFor(provider) }
    }

    /**
     * Whether a key can be verified against the provider. The [MOCK_API_KEY] placeholder
     * means "no credential configured", so verification fails fast locally instead of
     * sending a bogus request (Fail-Fast Transport).
     */
    fun isVerifiableKey(key: String): Boolean = key.isNotBlank() && key != MOCK_API_KEY

    /** Whether a real credential is configured for the requested [provider]. */
    fun isConfigured(provider: SttProvider): Boolean = isVerifiableKey(apiKeyFor(provider))

    private fun resolveApiKey(preferenceKey: String, environmentVariable: String): String =
        store.getString(preferenceKey, null)?.takeIf { it.isNotBlank() }
            ?: environment(environmentVariable)?.takeIf { it.isNotBlank() }
            ?: MOCK_API_KEY

    companion object {
        /**
         * Placeholder signaling simulated (offline) recognition instead of a real provider
         * call; the Rust core falls back to `FakeSpeechRecognizer` for this key.
         */
        const val MOCK_API_KEY: String = "mock"

        const val ENV_GROQ_API_KEY: String = "GROQ_API_KEY"
        const val ENV_GEMINI_API_KEY: String = "GEMINI_API_KEY"
    }
}

/**
 * Shared preferences keys and `Context`-based configuration accessors for the Android client.
 * Eliminates duplicate preference keys and primitive obsession.
 */
object ImeSettings {
    const val PREFS_NAME = "voice_to_text_prefs"
    const val KEY_STT_PROVIDER = "stt_provider"
    const val KEY_GROQ_API_KEY = "groq_api_key"
    const val KEY_GEMINI_API_KEY = "gemini_api_key"
    const val KEY_GEMINI_MODEL = "gemini_model"
    const val KEY_AUTO_SWITCH_BACK = "auto_switch_back"

    fun getPrefs(context: Context): SharedPreferences =
        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    /** Preferences facade for the given [context], backed by `SharedPreferences`. */
    fun preferences(context: Context): ImePreferences =
        ImePreferences(SharedPreferencesStore(getPrefs(context)))

    /**
     * Groq API key preserving legacy semantics: stored key, then `GROQ_API_KEY`
     * environment variable, then the "mock" placeholder (offline simulation).
     */
    fun getApiKey(context: Context): String = preferences(context).groqApiKey

    fun setApiKey(context: Context, key: String) {
        preferences(context).groqApiKey = key
    }

    fun isAutoSwitchBackEnabled(context: Context): Boolean = preferences(context).isAutoSwitchBack

    fun setAutoSwitchBackEnabled(context: Context, enabled: Boolean) {
        preferences(context).isAutoSwitchBack = enabled
    }
}
