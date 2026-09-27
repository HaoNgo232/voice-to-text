use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tracing::info;

use crate::activation::ActivationMode;

/// Supported speech-to-text provider backends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SttProvider {
    #[default]
    Groq,
    Gemini,
}

impl<'de> Deserialize<'de> for SttProvider {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        match s.trim().to_ascii_lowercase().as_str() {
            "" | "groq" => Ok(SttProvider::Groq),
            "gemini" => Ok(SttProvider::Gemini),
            other => Err(serde::de::Error::custom(format!(
                "Unknown STT provider '{other}', expected 'groq' or 'gemini'"
            ))),
        }
    }
}

/// Stored desktop application configuration.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DesktopSettings {
    /// Masked or active Groq Cloud API Key.
    pub groq_api_key: Option<String>,
    /// Global hotkey string (e.g. "ctrl+space").
    pub hotkey: String,
    /// Dictation activation mode.
    pub activation_mode: ActivationMode,
    /// Active STT provider (e.g. Groq or Gemini). Defaults to None (treated as "groq").
    #[serde(default)]
    pub stt_provider: Option<SttProvider>,
    /// Masked or active Google Gemini API Key.
    #[serde(default)]
    pub gemini_api_key: Option<String>,
    /// Selected Gemini model (e.g. "gemini-3.8-flash" or "gemini-3.5-flash-lite").
    #[serde(default)]
    pub gemini_model: Option<String>,
}

impl Default for DesktopSettings {
    fn default() -> Self {
        Self {
            groq_api_key: None,
            hotkey: "ctrl+space".to_string(),
            activation_mode: ActivationMode::AutoHybrid,
            stt_provider: None,
            gemini_api_key: None,
            gemini_model: None,
        }
    }
}

/// Manages local filesystem persistence for desktop settings.
#[derive(Debug, Clone)]
pub struct SettingsStore {
    settings_file: PathBuf,
    settings: DesktopSettings,
}

/// Returns the canonical secure configuration file path for the desktop application.
/// Uses standard user config directory (~/.config/voice-to-text/settings.json or %APPDATA%/voice-to-text/settings.json).
pub fn default_settings_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);

    #[cfg(not(target_os = "windows"))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(std::env::temp_dir);

    base.join("voice-to-text").join("settings.json")
}

impl SettingsStore {
    /// Creates or loads a SettingsStore from the default application configuration path.
    pub fn default_store() -> Self {
        Self::new(default_settings_path())
    }

    /// Creates or loads a SettingsStore from the given file path.
    pub fn new(settings_file: impl Into<PathBuf>) -> Self {
        let settings_file = settings_file.into();
        let settings = fs::read_to_string(&settings_file)
            .ok()
            .and_then(|content| serde_json::from_str(&content).ok())
            .unwrap_or_default();

        Self {
            settings_file,
            settings,
        }
    }

    /// Returns current settings reference.
    pub fn get(&self) -> &DesktopSettings {
        &self.settings
    }

    /// Updates the stored settings and persists to disk.
    pub fn update(&mut self, new_settings: DesktopSettings) -> Result<(), std::io::Error> {
        self.settings = new_settings;
        self.save()
    }

    /// Persists current settings to disk JSON file.
    pub fn save(&self) -> Result<(), std::io::Error> {
        if let Some(parent) = self.settings_file.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(&self.settings)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))?;
        fs::write(&self.settings_file, json)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&self.settings_file, fs::Permissions::from_mode(0o600));
        }
        info!("Saved desktop settings to {:?}", self.settings_file);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_settings_store_persistence() {
        let dir = tempdir().expect("tempdir");
        let settings_file = dir.path().join("settings.json");

        let mut store = SettingsStore::new(&settings_file);
        assert_eq!(store.get().hotkey, "ctrl+space");
        assert_eq!(store.get().activation_mode, ActivationMode::AutoHybrid);
        assert_eq!(store.get().groq_api_key, None);

        // Update settings
        let updated = DesktopSettings {
            groq_api_key: Some("gsk_test123".to_string()),
            hotkey: "ctrl+shift+d".to_string(),
            activation_mode: ActivationMode::PushToTalk,
            stt_provider: Some(SttProvider::Gemini),
            gemini_api_key: Some("AIzaSy_fake_test_key".to_string()),
            gemini_model: Some("gemini-3.5-flash-lite".to_string()),
        };
        store.update(updated.clone()).expect("update settings");

        // Reload store
        let reloaded = SettingsStore::new(&settings_file);
        assert_eq!(reloaded.get(), &updated);
    }

    #[test]
    fn test_settings_backwards_compatibility_with_legacy_json() {
        // Legacy settings JSON without stt_provider, gemini_api_key, or gemini_model
        let legacy_json = r#"{
            "groq_api_key": "gsk_legacy_key_123",
            "hotkey": "ctrl+space",
            "activation_mode": "auto_hybrid"
        }"#;

        let parsed: DesktopSettings =
            serde_json::from_str(legacy_json).expect("deserialize legacy settings");
        assert_eq!(parsed.groq_api_key, Some("gsk_legacy_key_123".to_string()));
        assert_eq!(parsed.hotkey, "ctrl+space");
        assert_eq!(parsed.activation_mode, ActivationMode::AutoHybrid);
        assert_eq!(parsed.stt_provider, None);
        assert_eq!(parsed.gemini_api_key, None);
        assert_eq!(parsed.gemini_model, None);
    }

    #[test]
    fn test_settings_forward_compatibility_and_serialization() {
        let settings = DesktopSettings {
            groq_api_key: Some("gsk_valid_key".to_string()),
            hotkey: "ctrl+shift+space".to_string(),
            activation_mode: ActivationMode::Toggle,
            stt_provider: Some(SttProvider::Gemini),
            gemini_api_key: Some("AIzaSy_gemini_test_key".to_string()),
            gemini_model: Some("gemini-3.8-flash".to_string()),
        };

        let json = serde_json::to_string_pretty(&settings).expect("serialize settings");
        let deserialized: DesktopSettings =
            serde_json::from_str(&json).expect("deserialize settings");
        assert_eq!(deserialized, settings);
        assert_eq!(deserialized.stt_provider, Some(SttProvider::Gemini));
        assert_eq!(
            deserialized.gemini_api_key.as_deref(),
            Some("AIzaSy_gemini_test_key")
        );
        assert_eq!(
            deserialized.gemini_model.as_deref(),
            Some("gemini-3.8-flash")
        );
    }

    #[test]
    fn test_stt_provider_deserialization_and_serialization() {
        // Case-insensitive & trimmed valid values
        assert_eq!(
            serde_json::from_str::<SttProvider>("\"groq\"").unwrap(),
            SttProvider::Groq
        );
        assert_eq!(
            serde_json::from_str::<SttProvider>("\"  Groq  \"").unwrap(),
            SttProvider::Groq
        );
        assert_eq!(
            serde_json::from_str::<SttProvider>("\"\"").unwrap(),
            SttProvider::Groq
        );
        assert_eq!(
            serde_json::from_str::<SttProvider>("\"gemini\"").unwrap(),
            SttProvider::Gemini
        );
        assert_eq!(
            serde_json::from_str::<SttProvider>("\" GEMINI \"").unwrap(),
            SttProvider::Gemini
        );

        // Serialization snake_case
        assert_eq!(
            serde_json::to_string(&SttProvider::Groq).unwrap(),
            "\"groq\""
        );
        assert_eq!(
            serde_json::to_string(&SttProvider::Gemini).unwrap(),
            "\"gemini\""
        );

        // Invalid provider string returns error
        assert!(serde_json::from_str::<SttProvider>("\"deepseek\"").is_err());
    }
}
