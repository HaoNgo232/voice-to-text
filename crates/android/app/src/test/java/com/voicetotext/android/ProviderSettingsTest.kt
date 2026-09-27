package com.voicetotext.android

import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.io.File

/**
 * In-memory [PreferenceStore] standing in for `SharedPreferences`, which is unavailable
 * in host JVM unit tests.
 */
class FakePreferenceStore(
    initialStrings: Map<String, String> = emptyMap(),
    initialBooleans: Map<String, Boolean> = emptyMap()
) : PreferenceStore {
    val strings: MutableMap<String, String> = initialStrings.toMutableMap()
    val booleans: MutableMap<String, Boolean> = initialBooleans.toMutableMap()

    override fun getString(key: String, defaultValue: String?): String? = strings[key] ?: defaultValue

    override fun putString(key: String, value: String) {
        strings[key] = value
    }

    override fun getBoolean(key: String, defaultValue: Boolean): Boolean = booleans[key] ?: defaultValue

    override fun putBoolean(key: String, value: Boolean) {
        booleans[key] = value
    }
}

/**
 * Hermetic unit tests for STT Provider settings: preference reads/writes, defaults,
 * corrupt-value resilience, and dispatch of the configured provider to the native engine.
 */
@OptIn(ExperimentalCoroutinesApi::class)
class ProviderSettingsTest {

    private val testDispatcher = StandardTestDispatcher()
    private lateinit var mockBridge: VoiceToTextEngineTest.FakeNativeBridgeDelegate
    private lateinit var engine: VoiceToTextEngine

    @Before
    fun setUp() {
        mockBridge = VoiceToTextEngineTest.FakeNativeBridgeDelegate()
        engine = VoiceToTextEngine(mockBridge, testDispatcher)
    }

    private fun preferences(
        store: PreferenceStore = FakePreferenceStore(),
        environment: Map<String, String> = emptyMap()
    ): ImePreferences = ImePreferences(store) { environment[it] }

    @Test
    fun testDefaultProviderAndModel() {
        val prefs = preferences()

        assertEquals(SttProvider.GROQ, prefs.sttProvider)
        assertEquals("groq", prefs.sttProvider.preferenceValue)
        assertEquals(GeminiModel.FLASH, prefs.geminiModel)
        assertEquals("gemini-3.8-flash", prefs.geminiModel.modelId)
        assertEquals(listOf("gemini-3.8-flash", "gemini-3.5-flash-lite"), GeminiModel.MODEL_IDS)
    }

    @Test
    fun testDefaultKeysFallBackToMockPlaceholder() {
        val prefs = preferences()

        assertEquals(ImePreferences.MOCK_API_KEY, prefs.groqApiKey)
        assertEquals(ImePreferences.MOCK_API_KEY, prefs.geminiApiKey)
        assertFalse(prefs.isConfigured(SttProvider.GROQ))
        assertFalse(prefs.isConfigured(SttProvider.GEMINI))
        assertTrue(prefs.isAutoSwitchBack)
    }

    @Test
    fun testProviderModelAndKeyRoundTrip() {
        val store = FakePreferenceStore()
        preferences(store).apply {
            sttProvider = SttProvider.GEMINI
            geminiModel = GeminiModel.FLASH_LITE
            setApiKeyFor(SttProvider.GEMINI, "  AIzaSyGeminiKey  ")
            setApiKeyFor(SttProvider.GROQ, " gsk_groqKey ")
        }

        assertEquals("gemini", store.strings[ImeSettings.KEY_STT_PROVIDER])
        assertEquals("gemini-3.5-flash-lite", store.strings[ImeSettings.KEY_GEMINI_MODEL])
        assertEquals("AIzaSyGeminiKey", store.strings[ImeSettings.KEY_GEMINI_API_KEY])
        assertEquals("gsk_groqKey", store.strings[ImeSettings.KEY_GROQ_API_KEY])

        val reloaded = preferences(store)
        assertEquals(SttProvider.GEMINI, reloaded.sttProvider)
        assertEquals(GeminiModel.FLASH_LITE, reloaded.geminiModel)
        assertEquals("AIzaSyGeminiKey", reloaded.geminiApiKey)
        assertEquals("gsk_groqKey", reloaded.groqApiKey)
        assertEquals("AIzaSyGeminiKey", reloaded.apiKeyFor(SttProvider.GEMINI))
        assertEquals("gsk_groqKey", reloaded.apiKeyFor(SttProvider.GROQ))
        assertTrue(reloaded.isConfigured(SttProvider.GEMINI))
    }

    @Test
    fun testUnsupportedPersistedValuesFallBackToDefaults() {
        val store = FakePreferenceStore(
            mapOf(
                ImeSettings.KEY_STT_PROVIDER to "openai",
                ImeSettings.KEY_GEMINI_MODEL to "gemini-9.9-ultra"
            )
        )
        val prefs = preferences(store)

        assertEquals(SttProvider.GROQ, prefs.sttProvider)
        assertEquals(GeminiModel.DEFAULT, prefs.geminiModel)
        assertEquals("gemini-3.8-flash", prefs.geminiModel.modelId)
    }

    @Test
    fun testBlankAndMissingKeysFallBackToEnvironment() {
        val store = FakePreferenceStore(mapOf(ImeSettings.KEY_GROQ_API_KEY to "   "))
        val prefs = preferences(
            store = store,
            environment = mapOf(
                ImePreferences.ENV_GROQ_API_KEY to "env_groq_key",
                ImePreferences.ENV_GEMINI_API_KEY to "env_gemini_key"
            )
        )

        assertEquals("env_groq_key", prefs.groqApiKey)
        assertEquals("env_gemini_key", prefs.geminiApiKey)
        assertTrue(prefs.isConfigured(SttProvider.GEMINI))
    }

    @Test
    fun testLegacyGroqKeyRemainsReadable() {
        val store = FakePreferenceStore(mapOf(ImeSettings.KEY_GROQ_API_KEY to "gsk_legacy"))
        val config = preferences(store).activeConfig()

        assertEquals(SttProvider.GROQ, config.provider)
        assertEquals("gsk_legacy", config.apiKey)
        assertNull(config.engineModel)
    }

    @Test
    fun testVerificationKeyPrefersTypedInputOverStoredKey() {
        val store = FakePreferenceStore(mapOf(ImeSettings.KEY_GEMINI_API_KEY to "saved_gemini"))
        val prefs = preferences(store)

        assertEquals("typed_gemini", prefs.resolveVerificationKey(SttProvider.GEMINI, "  typed_gemini  "))
        assertEquals("saved_gemini", prefs.resolveVerificationKey(SttProvider.GEMINI, "   "))
        assertEquals("saved_gemini", prefs.resolveVerificationKey(SttProvider.GEMINI, null))

        assertTrue(prefs.isVerifiableKey("typed_gemini"))
        assertFalse(prefs.isVerifiableKey(""))
        assertFalse(prefs.isVerifiableKey("   "))
        assertFalse(prefs.isVerifiableKey(ImePreferences.MOCK_API_KEY))
    }

    @Test
    fun testGeminiConfigurationDispatchesProviderAndModelToNativeEngine() = runTest(testDispatcher) {
        val store = FakePreferenceStore()
        preferences(store).apply {
            sttProvider = SttProvider.GEMINI
            geminiApiKey = "gemini_secret_key"
            geminiModel = GeminiModel.FLASH_LITE
        }

        val config = preferences(store).activeConfig()
        assertEquals(SttProvider.GEMINI, config.provider)
        assertEquals("gemini", config.provider.preferenceValue)
        assertEquals("gemini_secret_key", config.apiKey)
        assertEquals(GeminiModel.FLASH_LITE, config.geminiModel)
        assertEquals("gemini-3.5-flash-lite", config.engineModel)

        val result = engine.initialize(
            apiKey = config.apiKey,
            cacheDir = testCacheDir(),
            provider = config.provider.preferenceValue,
            model = config.engineModel
        )

        assertTrue(result.isSuccess)
        assertEquals("gemini", mockBridge.lastProvider)
        assertEquals("gemini_secret_key", mockBridge.lastApiKey)
        assertEquals("gemini-3.5-flash-lite", mockBridge.lastModel)
    }

    @Test
    fun testGroqConfigurationDispatchesWithoutGeminiModel() = runTest(testDispatcher) {
        val store = FakePreferenceStore()
        preferences(store).apply {
            sttProvider = SttProvider.GROQ
            groqApiKey = "gsk_groq_key"
            geminiModel = GeminiModel.FLASH_LITE
        }

        val config = preferences(store).activeConfig()
        assertNull(config.engineModel)

        val result = engine.initialize(
            apiKey = config.apiKey,
            cacheDir = testCacheDir(),
            provider = config.provider.preferenceValue,
            model = config.engineModel
        )

        assertTrue(result.isSuccess)
        assertEquals("groq", mockBridge.lastProvider)
        assertEquals("gsk_groq_key", mockBridge.lastApiKey)
        assertNull(mockBridge.lastModel)
    }

    @Test
    fun testConnectionVerificationDispatchesToSelectedProvider() = runTest(testDispatcher) {
        val groqResult = engine.testConnection(SttProvider.GROQ.preferenceValue, "gsk_key")
        assertTrue(groqResult.isSuccess)
        assertTrue(groqResult.getOrThrow())

        val geminiResult = engine.testConnection(SttProvider.GEMINI.preferenceValue, "AIza_key")
        assertTrue(geminiResult.isSuccess)
        assertTrue(geminiResult.getOrThrow())

        mockBridge.shouldFailTestConnection = true
        val failedResult = engine.testConnection(SttProvider.GEMINI.preferenceValue, "invalid_key")
        assertTrue(failedResult.isFailure)
        assertTrue(failedResult.exceptionOrNull()?.message?.contains("Lỗi xác thực") == true)
    }

    @Test
    fun testProviderStatusCopyAndKeyMasking() {
        assertTrue(ImeUiHelper.connectionSuccessMessage(SttProvider.GEMINI).contains("Google Gemini"))
        assertTrue(
            ImeUiHelper.connectionFailureMessage(SttProvider.GROQ, "Lỗi mạng")
                .contains("Kết nối Groq Whisper thất bại: Lỗi mạng")
        )
        assertTrue(
            ImeUiHelper.connectionFailureMessage(SttProvider.GROQ, null)
                .contains("Không rõ nguyên nhân")
        )
        assertTrue(ImeUiHelper.missingApiKeyMessage(SttProvider.GEMINI).contains("Google Gemini"))
        assertEquals("Đang dùng: Google Gemini", ImeUiHelper.activeProviderText(SttProvider.GEMINI))

        assertEquals("gsk_...7890", ImeUiHelper.maskApiKey("gsk_abcdef7890"))
        assertEquals("********", ImeUiHelper.maskApiKey("short"))
        assertEquals(
            "Groq Whisper API Key: [Đã lưu] (gsk_...7890)",
            ImeUiHelper.apiKeyStatusText(SttProvider.GROQ, "gsk_abcdef7890", isConfigured = true)
        )
        assertEquals(
            "Chưa cấu hình Google Gemini API Key (sử dụng chế độ mô phỏng)",
            ImeUiHelper.apiKeyStatusText(SttProvider.GEMINI, ImePreferences.MOCK_API_KEY, isConfigured = false)
        )
    }

    @Test
    fun testGeminiModelLabelsAndNormalisation() {
        assertTrue(GeminiModel.FLASH.displayLabel.startsWith("gemini-3.8-flash"))
        assertTrue(GeminiModel.FLASH_LITE.displayLabel.startsWith("gemini-3.5-flash-lite"))
        assertEquals(GeminiModel.FLASH, GeminiModel.fromModelId(null))
        assertEquals(GeminiModel.FLASH_LITE, GeminiModel.fromModelId("  gemini-3.5-flash-lite  "))
        assertEquals(GeminiModel.FLASH, GeminiModel.fromModelId("unknown-model"))

        assertEquals(SttProvider.GEMINI, SttProvider.fromPreferenceValue("  GEMINI "))
        assertEquals(SttProvider.GROQ, SttProvider.fromPreferenceValue(null))
        assertEquals(SttProvider.GROQ, SttProvider.fromPreferenceValue(""))
    }

    /** Isolated cache directory so engine initialization never writes outside the temp dir. */
    private fun testCacheDir(): File =
        File(System.getProperty("java.io.tmpdir"), "provider_settings_test_cache")
}
