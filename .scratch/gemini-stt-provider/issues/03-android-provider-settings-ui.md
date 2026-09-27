# 03: Android Provider Settings & Model Selection UI

**What to build:**
Provide a clean settings interface in the Android client (`MainActivity` and `ImeUiHelper`) allowing users to choose their active STT Provider (Groq vs Google Gemini), configure credentials, select Gemini models (`gemini-3.8-flash` vs `gemini-3.5-flash-lite`), and verify connectivity with immediate visual feedback.

**Blocked by:** 02: Multi-Provider JNI Bridge & Native Connection Verification

**Status:** resolved

- [x] `ImeUiHelper` constants and helpers added for `stt_provider`, `gemini_api_key`, and `gemini_model` backed by `SharedPreferences`
- [x] Default values set to provider `"groq"` and Gemini model `"gemini-3.8-flash"`
- [x] `MainActivity` layout upgraded to feature dedicated configuration cards/tabs for Groq and Google Gemini following `minimalist-ui`
- [x] Groq card includes Groq API Key input field, Save button, and "Kiểm tra kết nối Groq" button
- [x] Gemini card includes Gemini API Key input field, Model selector dropdown (`gemini-3.8-flash` / `gemini-3.5-flash-lite`), Save button, and "Kiểm tra kết nối Gemini" button
- [x] Connection test triggers background verification via `VoiceToTextEngine` and displays inline Toast/status message (Success or error diagnostic)
- [x] UI styling strictly adheres to `minimalist-ui`: warm bone surfaces (`#F7F6F3`), off-black text (`#111111`), 1px flat borders, 12dp corner radius, zero gradients
- [x] Unit tests in `crates/android/app/src/test/` verify preferences read/write and default behavior

## Comments

### Implementation (agent)

**Settings layer** — preference keys `stt_provider`, `groq_api_key`, `gemini_api_key`, `gemini_model`, `auto_switch_back` live in `ImeSettings` (new file `crates/android/app/src/main/java/com/voicetotext/android/ImeSettings.kt`; previously co-located inside `ImeUiHelper.kt`, which now holds only minimalist-ui constants/copy). Configuration logic sits in `ImePreferences` over a `PreferenceStore` seam (`SharedPreferencesStore` in production), because `SharedPreferences` is unavailable in host JVM unit tests. Defaults: provider `groq`, model `gemini-3.8-flash`; unknown/corrupt persisted values degrade to those defaults instead of failing engine init. `ImeSettings.getApiKey` keeps its legacy semantics (stored key → `GROQ_API_KEY` env → `mock`), and the legacy `groq_api_key` preference stays readable so existing installs keep dictating unchanged. `SttProvider` / `GeminiModel` are enums mirroring the Rust core identifiers (`jni_bridge.rs` `SttProviderChoice`, `gemini.rs` `DEFAULT_GEMINI_MODEL` / `GEMINI_3_5_FLASH_LITE`).

**UI** — Step 3 of `MainActivity` is now a segmented provider selector (`Groq Whisper` / `Google Gemini`, active option rendered off-black) plus one shared card builder per provider: Groq (API key, `Lưu khóa Groq`, `Kiểm tra kết nối Groq`) and Google Gemini (API key, `Mô hình Gemini` dropdown, `Lưu khóa Gemini`, `Kiểm tra kết nối Gemini`). Cards are rendered with 12dp radius/1px `#EAEAEA` borders on `#FFFFFF` over the `#F7F6F3` surface; inline status lines plus Toasts report verification outcomes. `ProviderCardViews` maps each provider to its card views so provider actions never branch on the provider.

**Connection verification** — `Kiểm tra kết nối *` resolves the key from the input field (falling back to the stored key) and dispatches `VoiceToTextEngine.testConnection(provider, key)` on an Activity `CoroutineScope`, disabling the button while in flight. A blank/placeholder (`mock`) key is rejected locally with `Vui lòng nhập khóa API …` rather than sending a bogus request (Fail-Fast Transport). Selecting a provider, saving a key, or changing the model re-dispatches `ActiveProviderConfig` to the engine; `MainActivity` deliberately does **not** call `engine.destroy()` on finish, because the native engine is a shared global owned by the Voice IME lifecycle (`jni_bridge.rs::destroy_engine` would kill an active IME session and reset the active provider to `groq`).

**Tests** — `ProviderSettingsTest` (12 tests, hermetic: in-memory `PreferenceStore`, injected env lookup, temp-dir cache) covers defaults, provider/model/key round-trips, unsupported-value fallbacks, env/mock key fallback, legacy key compatibility, key-masking/status copy, verification-key resolution, and configuration dispatch to `VoiceToTextEngine` for both providers (`lastProvider` / `lastModel` / `lastApiKey` assertions).

**Verification**

- `cd crates/android && ./gradlew test` → BUILD SUCCESSFUL, 88 tests, 0 failures (76 pre-existing + 12 new); Kotlin compile emits 0 warnings.
- `bun run test` (whole workspace: Rust + Vitest) → all suites pass.
- `cargo fmt --check` / `cargo clippy` unaffected: no Rust sources touched in this ticket.

**Handoff to ticket 04** — `VoiceInputMethodService.onCreate` still calls `engine.initialize(apiKey, cacheDir)`, so it defaults to `provider = "groq"`, `model = null` until 04 wires `ImeSettings.preferences(this).activeConfig()` into the IME (plus the re-init-on-settings-change and header provider indicator bullets). `HistoryActivity` likewise initialises with the Groq default, which is why 04's zero-respeaking retry bullet must pass the active provider. Selecting a provider without a stored credential initialises the engine with the documented `mock` placeholder (offline `FakeSpeechRecognizer` sample text); the UI states this explicitly as `Chưa cấu hình … (sử dụng chế độ mô phỏng)`.

**Code-review notes** — two parallel review axes ran against this work. Standards: `File("/tmp/cache")` in tests replaced with a temp-dir path; `GeminiModel` converted from a stringly-typed object to an enum; unused `ImeSettings` static delegations removed; per-provider view lookups de-duplicated into `ProviderCardViews`. Spec: the "IME runtime ignores the new provider" and "generic error diagnostic" findings are the `testConnection`-only path (`Ok(false)` is unreachable in `groq.rs`/`gemini.rs`, so native diagnostics do reach the UI) and ticket-04 scope, recorded above.
