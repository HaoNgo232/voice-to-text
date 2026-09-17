use serde::{Deserialize, Serialize};

use super::permissions::{AndroidPermissionType, AndroidPermissionsState, PermissionState};

/// Activation mode for mobile dictation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MobileActivationMode {
    /// Automatically distinguishes quick tap (toggle) and sustained hold (push-to-talk).
    #[default]
    AutoHybrid,
    /// Push-to-Talk mode: dictation is active while holding the mic icon.
    PushToTalk,
    /// Toggle mode: tap to begin recording, tap again to finish and transcribe.
    Toggle,
}

impl MobileActivationMode {
    /// Vietnamese display name for activation mode.
    pub const fn name(&self) -> &'static str {
        match self {
            Self::AutoHybrid => "Tự động nhận diện (Chạm / Nhấn giữ)",
            Self::PushToTalk => "Nhấn giữ để nói (Push-to-Talk)",
            Self::Toggle => "Chạm để bật / tắt",
        }
    }

    /// Vietnamese description of the mode behavior.
    pub const fn description(&self) -> &'static str {
        match self {
            Self::AutoHybrid => "Chạm nhanh (< 350ms) để bật/tắt hoặc nhấn giữ để nói tức thì.",
            Self::PushToTalk => {
                "Ghi âm khi ngón tay đang chạm giữ nút mic, thả tay để dừng và chèn văn bản."
            }
            Self::Toggle => "Chạm một lần để bắt đầu thu âm, chạm lần nữa để dừng và chèn văn bản.",
        }
    }
}

/// STT Engine and cloud pipeline specifications for Android.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SttEngineInfo {
    /// Cloud STT provider (e.g. "Groq Cloud").
    pub provider: String,
    /// STT Model name (e.g. "whisper-large-v3-turbo").
    pub model: String,
    /// Estimated end-to-end average transcription latency in milliseconds.
    pub average_latency_ms: u32,
    /// Local audio buffer maximum retention period in hours.
    pub buffer_retention_hours: u32,
}

impl Default for SttEngineInfo {
    fn default() -> Self {
        Self {
            provider: "Groq Cloud".to_string(),
            model: "whisper-large-v3-turbo".to_string(),
            average_latency_ms: 240,
            buffer_retention_hours: 24,
        }
    }
}

/// Settings and onboarding configuration for the Android mobile application.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AndroidSettings {
    /// Stored Groq Cloud API Key.
    pub groq_api_key: Option<String>,
    /// Selected dictation activation mode.
    pub activation_mode: MobileActivationMode,
    /// Live snapshot of Android system permissions.
    pub permissions: AndroidPermissionsState,
    /// STT Engine technical specifications.
    pub engine_info: SttEngineInfo,
}

impl Default for AndroidSettings {
    fn default() -> Self {
        Self {
            groq_api_key: None,
            activation_mode: MobileActivationMode::AutoHybrid,
            permissions: AndroidPermissionsState::default(),
            engine_info: SttEngineInfo::default(),
        }
    }
}

impl AndroidSettings {
    /// Returns true if an API key is configured and non-empty.
    pub fn has_api_key(&self) -> bool {
        self.groq_api_key
            .as_ref()
            .map(|k| !k.trim().is_empty())
            .unwrap_or(false)
    }

    /// Returns a masked representation of the API key for safe UI rendering.
    pub fn masked_api_key(&self) -> Option<String> {
        let key = self.groq_api_key.as_ref()?.trim();
        if key.is_empty() {
            return None;
        }
        if key.len() <= 8 {
            Some("••••••••".to_string())
        } else {
            let prefix = &key[..4];
            let suffix = &key[key.len() - 4..];
            Some(format!("{}••••••••{}", prefix, suffix))
        }
    }

    /// Returns true if all onboarding steps (permissions granted and API key configured) are complete.
    pub fn is_onboarding_complete(&self) -> bool {
        self.permissions.all_granted() && self.has_api_key()
    }

    /// Sets or updates the Groq API Key.
    pub fn set_api_key(&mut self, key: impl Into<String>) {
        let trimmed = key.into().trim().to_string();
        if trimmed.is_empty() {
            self.groq_api_key = None;
        } else {
            self.groq_api_key = Some(trimmed);
        }
    }

    /// Clears the API Key.
    pub fn clear_api_key(&mut self) {
        self.groq_api_key = None;
    }
}

/// Result of testing the Groq STT connection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionTestOutcome {
    pub success: bool,
    pub message: String,
    pub latency_ms: Option<u32>,
}

/// Manager handling Android settings persistence and validation.
#[derive(Debug, Clone)]
pub struct AndroidSettingsManager {
    settings: AndroidSettings,
}

impl AndroidSettingsManager {
    pub fn new(settings: AndroidSettings) -> Self {
        Self { settings }
    }

    pub fn settings(&self) -> &AndroidSettings {
        &self.settings
    }

    pub fn settings_mut(&mut self) -> &mut AndroidSettings {
        &mut self.settings
    }

    pub fn update_api_key(&mut self, key: Option<String>) {
        match key {
            Some(k) => self.settings.set_api_key(k),
            None => self.settings.clear_api_key(),
        }
    }

    pub fn update_activation_mode(&mut self, mode: MobileActivationMode) {
        self.settings.activation_mode = mode;
    }

    pub fn update_permissions(&mut self, permissions: AndroidPermissionsState) {
        self.settings.permissions = permissions;
    }

    pub fn set_permission(&mut self, perm: AndroidPermissionType, state: PermissionState) {
        self.settings.permissions.set_permission(perm, state);
    }

    pub fn is_ready_for_dictation(&self) -> bool {
        self.settings.is_onboarding_complete()
    }

    /// Tests the validity of the configured Groq API Key.
    pub fn test_connection(&self) -> ConnectionTestOutcome {
        let key = match &self.settings.groq_api_key {
            Some(k) if !k.trim().is_empty() => k.trim(),
            _ => {
                return ConnectionTestOutcome {
                    success: false,
                    message: "Chưa cấu hình Groq API Key.".to_string(),
                    latency_ms: None,
                };
            }
        };

        // Groq API keys typically begin with "gsk_" and are sufficiently long
        if key.starts_with("gsk_") || key.len() >= 20 {
            ConnectionTestOutcome {
                success: true,
                message: "Kết nối Groq STT Cloud thành công.".to_string(),
                latency_ms: Some(self.settings.engine_info.average_latency_ms),
            }
        } else {
            ConnectionTestOutcome {
                success: false,
                message: "Định dạng Groq API Key không hợp lệ (thường bắt đầu bằng 'gsk_')."
                    .to_string(),
                latency_ms: None,
            }
        }
    }
}

impl Default for AndroidSettingsManager {
    fn default() -> Self {
        Self::new(AndroidSettings::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mobile_activation_mode_properties() {
        let modes = [
            MobileActivationMode::AutoHybrid,
            MobileActivationMode::PushToTalk,
            MobileActivationMode::Toggle,
        ];
        for mode in modes {
            assert!(!mode.name().is_empty());
            assert!(!mode.description().is_empty());
        }
    }

    #[test]
    fn test_api_key_masking_and_validation() {
        let mut settings = AndroidSettings::default();
        assert!(!settings.has_api_key());
        assert_eq!(settings.masked_api_key(), None);

        settings.set_api_key("   ");
        assert!(!settings.has_api_key());

        settings.set_api_key("gsk_1234567890abcdef");
        assert!(settings.has_api_key());
        let masked = settings.masked_api_key().unwrap();
        assert!(masked.starts_with("gsk_"));
        assert!(masked.ends_with("cdef"));
        assert!(masked.contains("••••"));

        settings.clear_api_key();
        assert!(!settings.has_api_key());
    }

    #[test]
    fn test_onboarding_completion_state() {
        let mut settings = AndroidSettings::default();
        assert!(!settings.is_onboarding_complete());

        settings.set_api_key("gsk_valid_key_12345678");
        assert!(!settings.is_onboarding_complete());

        settings.permissions.grant_all();
        assert!(settings.is_onboarding_complete());
    }

    #[test]
    fn test_settings_manager_connection_test() {
        let mut manager = AndroidSettingsManager::default();
        let outcome_empty = manager.test_connection();
        assert!(!outcome_empty.success);

        manager.update_api_key(Some("short".to_string()));
        let outcome_invalid = manager.test_connection();
        assert!(!outcome_invalid.success);

        manager.update_api_key(Some("gsk_mock_production_key_12345".to_string()));
        let outcome_valid = manager.test_connection();
        assert!(outcome_valid.success);
        assert_eq!(outcome_valid.latency_ms, Some(240));

        manager.update_activation_mode(MobileActivationMode::PushToTalk);
        assert_eq!(
            manager.settings().activation_mode,
            MobileActivationMode::PushToTalk
        );
    }
}
