use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

/// Types of system permissions required by the Android Voice-to-Text app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AndroidPermissionType {
    /// Accessibility Service permission to observe keyboard and inject text.
    AccessibilityService,
    /// System Alert Window (Overlay) permission to anchor Floating Dictation Bar above keyboard.
    Overlay,
    /// Record Audio (Microphone) permission to capture 16kHz WAV voice buffer.
    RecordAudio,
}

impl AndroidPermissionType {
    /// Returns all required Android permissions.
    pub const fn all() -> &'static [Self] {
        &[Self::AccessibilityService, Self::Overlay, Self::RecordAudio]
    }

    /// User-facing Vietnamese name of the permission.
    pub const fn name(&self) -> &'static str {
        match self {
            Self::AccessibilityService => "Accessibility Service",
            Self::Overlay => "Hiển thị trên ứng dụng khác",
            Self::RecordAudio => "Quyền Microphone",
        }
    }

    /// User-facing Vietnamese description of why this permission is needed.
    pub const fn description(&self) -> &'static str {
        match self {
            Self::AccessibilityService => {
                "Tự động nhận diện bàn phím và chèn văn bản vào trường nhập liệu."
            }
            Self::Overlay => "Cho phép Floating Bar bám phía trên bàn phím ảo.",
            Self::RecordAudio => "Ghi âm trực tiếp vào buffer 16kHz WAV khi người dùng nhấn nói.",
        }
    }

    /// Android system intent action string used to open the corresponding settings screen.
    pub const fn intent_action(&self) -> &'static str {
        match self {
            Self::AccessibilityService => "android.settings.ACCESSIBILITY_SETTINGS",
            Self::Overlay => "android.settings.action.MANAGE_OVERLAY_PERMISSION",
            Self::RecordAudio => "android.settings.APPLICATION_DETAILS_SETTINGS",
        }
    }

    /// Android manifest permission name, if applicable.
    pub const fn manifest_permission(&self) -> Option<&'static str> {
        match self {
            Self::AccessibilityService => Some("android.permission.BIND_ACCESSIBILITY_SERVICE"),
            Self::Overlay => Some("android.permission.SYSTEM_ALERT_WINDOW"),
            Self::RecordAudio => Some("android.permission.RECORD_AUDIO"),
        }
    }

    /// Whether this permission is strictly required for the floating dictation workflow.
    pub const fn is_required(&self) -> bool {
        true
    }
}

/// Status of a specific Android permission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PermissionState {
    /// The user has granted this permission.
    Granted,
    /// The permission is denied or has not yet been granted.
    #[default]
    Denied,
}

impl PermissionState {
    pub fn is_granted(&self) -> bool {
        matches!(self, Self::Granted)
    }

    pub fn is_denied(&self) -> bool {
        matches!(self, Self::Denied)
    }
}

/// Aggregate snapshot of all required Android permissions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct AndroidPermissionsState {
    pub accessibility: PermissionState,
    pub overlay: PermissionState,
    pub record_audio: PermissionState,
}

impl AndroidPermissionsState {
    /// Creates a new state with all permissions denied.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a new state with all permissions granted.
    pub fn all_granted_state() -> Self {
        Self {
            accessibility: PermissionState::Granted,
            overlay: PermissionState::Granted,
            record_audio: PermissionState::Granted,
        }
    }

    /// Returns true if all required permissions are granted.
    pub fn all_granted(&self) -> bool {
        self.accessibility.is_granted()
            && self.overlay.is_granted()
            && self.record_audio.is_granted()
    }

    /// Returns the state of a given permission.
    pub fn get_state(&self, perm: AndroidPermissionType) -> PermissionState {
        match perm {
            AndroidPermissionType::AccessibilityService => self.accessibility,
            AndroidPermissionType::Overlay => self.overlay,
            AndroidPermissionType::RecordAudio => self.record_audio,
        }
    }

    /// Returns whether a specific permission is granted.
    pub fn is_permission_granted(&self, perm: AndroidPermissionType) -> bool {
        self.get_state(perm).is_granted()
    }

    /// Updates the state of a specific permission.
    pub fn set_permission(&mut self, perm: AndroidPermissionType, state: PermissionState) {
        match perm {
            AndroidPermissionType::AccessibilityService => self.accessibility = state,
            AndroidPermissionType::Overlay => self.overlay = state,
            AndroidPermissionType::RecordAudio => self.record_audio = state,
        }
    }

    /// Grants all required permissions.
    pub fn grant_all(&mut self) {
        self.accessibility = PermissionState::Granted;
        self.overlay = PermissionState::Granted;
        self.record_audio = PermissionState::Granted;
    }

    /// Returns a list of permissions that have not yet been granted.
    pub fn missing_permissions(&self) -> Vec<AndroidPermissionType> {
        let mut missing = Vec::new();
        if self.accessibility.is_denied() {
            missing.push(AndroidPermissionType::AccessibilityService);
        }
        if self.overlay.is_denied() {
            missing.push(AndroidPermissionType::Overlay);
        }
        if self.record_audio.is_denied() {
            missing.push(AndroidPermissionType::RecordAudio);
        }
        missing
    }
}

/// Seam trait abstracting native Android permission queries and intent dispatch.
pub trait AndroidPermissionBridge: std::fmt::Debug + Send + Sync {
    /// Queries the live system state of a single permission.
    fn check_permission(&self, perm: AndroidPermissionType) -> PermissionState;

    /// Queries the live system state of all required permissions.
    fn check_all_permissions(&self) -> AndroidPermissionsState {
        AndroidPermissionsState {
            accessibility: self.check_permission(AndroidPermissionType::AccessibilityService),
            overlay: self.check_permission(AndroidPermissionType::Overlay),
            record_audio: self.check_permission(AndroidPermissionType::RecordAudio),
        }
    }

    /// Returns the Android system intent action string to launch settings for this permission.
    fn get_intent_for_permission(&self, perm: AndroidPermissionType) -> String {
        perm.intent_action().to_string()
    }

    /// Simulates or executes launching the intent for granting a permission.
    fn request_permission(&self, perm: AndroidPermissionType) -> Result<(), String>;
}

/// In-memory mock implementation of `AndroidPermissionBridge` for tests and desktop preview.
#[derive(Debug, Clone)]
pub struct MockAndroidPermissionBridge {
    state: Arc<Mutex<AndroidPermissionsState>>,
}

impl MockAndroidPermissionBridge {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(AndroidPermissionsState::default())),
        }
    }

    pub fn with_state(state: AndroidPermissionsState) -> Self {
        Self {
            state: Arc::new(Mutex::new(state)),
        }
    }

    pub fn set_state(&self, perm: AndroidPermissionType, state: PermissionState) {
        let mut lock = self.state.lock().unwrap();
        lock.set_permission(perm, state);
    }
}

impl Default for MockAndroidPermissionBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl AndroidPermissionBridge for MockAndroidPermissionBridge {
    fn check_permission(&self, perm: AndroidPermissionType) -> PermissionState {
        let lock = self.state.lock().unwrap();
        lock.get_state(perm)
    }

    fn check_all_permissions(&self) -> AndroidPermissionsState {
        let lock = self.state.lock().unwrap();
        lock.clone()
    }

    fn request_permission(&self, perm: AndroidPermissionType) -> Result<(), String> {
        let mut lock = self.state.lock().unwrap();
        lock.set_permission(perm, PermissionState::Granted);
        Ok(())
    }
}

/// High-level manager coordinating permission checking and intent dispatch.
#[derive(Debug, Clone)]
pub struct AndroidPermissionManager {
    bridge: Arc<dyn AndroidPermissionBridge>,
}

impl AndroidPermissionManager {
    pub fn new(bridge: Arc<dyn AndroidPermissionBridge>) -> Self {
        Self { bridge }
    }

    pub fn with_mock() -> (Self, MockAndroidPermissionBridge) {
        let mock = MockAndroidPermissionBridge::new();
        let manager = Self::new(Arc::new(mock.clone()));
        (manager, mock)
    }

    pub fn get_permissions(&self) -> AndroidPermissionsState {
        self.bridge.check_all_permissions()
    }

    pub fn is_permission_granted(&self, perm: AndroidPermissionType) -> bool {
        self.bridge.check_permission(perm).is_granted()
    }

    pub fn are_all_granted(&self) -> bool {
        self.get_permissions().all_granted()
    }

    pub fn get_intent_action(&self, perm: AndroidPermissionType) -> String {
        self.bridge.get_intent_for_permission(perm)
    }

    pub fn request_permission(&self, perm: AndroidPermissionType) -> Result<(), String> {
        self.bridge.request_permission(perm)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_permission_type_attributes_and_intents() {
        for perm in AndroidPermissionType::all() {
            assert!(!perm.name().is_empty());
            assert!(!perm.description().is_empty());
            assert!(perm.intent_action().starts_with("android.settings."));
            assert!(perm.is_required());
            assert!(perm.manifest_permission().is_some());
        }

        assert_eq!(
            AndroidPermissionType::AccessibilityService.intent_action(),
            "android.settings.ACCESSIBILITY_SETTINGS"
        );
        assert_eq!(
            AndroidPermissionType::Overlay.intent_action(),
            "android.settings.action.MANAGE_OVERLAY_PERMISSION"
        );
        assert_eq!(
            AndroidPermissionType::RecordAudio.intent_action(),
            "android.settings.APPLICATION_DETAILS_SETTINGS"
        );
    }

    #[test]
    fn test_permissions_state_lifecycle() {
        let mut state = AndroidPermissionsState::new();
        assert!(!state.all_granted());
        assert_eq!(state.missing_permissions().len(), 3);

        state.set_permission(AndroidPermissionType::RecordAudio, PermissionState::Granted);
        assert!(state.is_permission_granted(AndroidPermissionType::RecordAudio));
        assert!(!state.is_permission_granted(AndroidPermissionType::AccessibilityService));
        assert!(!state.all_granted());
        assert_eq!(state.missing_permissions().len(), 2);

        state.set_permission(AndroidPermissionType::Overlay, PermissionState::Granted);
        state.set_permission(
            AndroidPermissionType::AccessibilityService,
            PermissionState::Granted,
        );
        assert!(state.all_granted());
        assert!(state.missing_permissions().is_empty());

        let all = AndroidPermissionsState::all_granted_state();
        assert!(all.all_granted());
    }

    #[test]
    fn test_mock_permission_bridge_and_manager() {
        let (manager, mock) = AndroidPermissionManager::with_mock();
        assert!(!manager.are_all_granted());
        assert_eq!(
            manager.get_intent_action(AndroidPermissionType::AccessibilityService),
            "android.settings.ACCESSIBILITY_SETTINGS"
        );

        // Requesting permission via mock marks it as granted
        manager
            .request_permission(AndroidPermissionType::AccessibilityService)
            .unwrap();
        assert!(manager.is_permission_granted(AndroidPermissionType::AccessibilityService));
        assert!(!manager.are_all_granted());

        mock.set_state(AndroidPermissionType::Overlay, PermissionState::Granted);
        mock.set_state(AndroidPermissionType::RecordAudio, PermissionState::Granted);
        assert!(manager.are_all_granted());
    }
}
