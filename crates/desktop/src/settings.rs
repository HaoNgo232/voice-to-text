use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tracing::{error, info};

use crate::activation::ActivationMode;

/// Stored desktop application configuration.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DesktopSettings {
    /// Masked or active Groq Cloud API Key.
    pub groq_api_key: Option<String>,
    /// Global hotkey string (e.g. "ctrl+space").
    pub hotkey: String,
    /// Dictation activation mode.
    pub activation_mode: ActivationMode,
}

impl Default for DesktopSettings {
    fn default() -> Self {
        Self {
            groq_api_key: None,
            hotkey: "ctrl+space".to_string(),
            activation_mode: ActivationMode::AutoHybrid,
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
        let settings = if settings_file.exists() {
            match fs::read_to_string(&settings_file) {
                Ok(content) => match serde_json::from_str::<DesktopSettings>(&content) {
                    Ok(parsed) => parsed,
                    Err(err) => {
                        error!("Failed to parse settings from {:?}: {err}", settings_file);
                        DesktopSettings::default()
                    }
                },
                Err(err) => {
                    error!("Failed to read settings from {:?}: {err}", settings_file);
                    DesktopSettings::default()
                }
            }
        } else {
            DesktopSettings::default()
        };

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
        };
        store.update(updated.clone()).expect("update settings");

        // Reload store
        let reloaded = SettingsStore::new(&settings_file);
        assert_eq!(reloaded.get(), &updated);
    }
}
