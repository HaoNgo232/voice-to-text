use async_trait::async_trait;
use std::sync::{Arc, Mutex};

use crate::error::InjectionError;
use crate::injector::traits::TextInjector;

/// Action strategy employed when injecting text into an Android accessibility node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AndroidInjectionStrategy {
    /// Injects text using `AccessibilityNodeInfo.ACTION_SET_TEXT`.
    /// Preserves existing text or replaces/appends based on configuration.
    #[default]
    SetText,
    /// Injects text by copying to clipboard and triggering `AccessibilityNodeInfo.ACTION_PASTE`.
    Paste,
}

/// Representation of an Android Accessibility Node target for text injection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessibilityNodeTarget {
    pub package_name: String,
    pub class_name: String,
    pub view_id_resource_name: Option<String>,
    pub is_editable: bool,
    pub is_focused: bool,
    pub supports_set_text: bool,
    pub supports_paste: bool,
}

impl Default for AccessibilityNodeTarget {
    fn default() -> Self {
        Self {
            package_name: "com.example.app".to_string(),
            class_name: "android.widget.EditText".to_string(),
            view_id_resource_name: None,
            is_editable: true,
            is_focused: true,
            supports_set_text: true,
            supports_paste: true,
        }
    }
}

/// Record of an injection action performed on an accessibility node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AndroidInjectionRecord {
    pub target: AccessibilityNodeTarget,
    pub strategy_used: AndroidInjectionStrategy,
    pub text: String,
}

/// Seam trait abstracting the Android Accessibility Node interaction.
///
/// In a live Android environment, this is implemented via JNI/NDK or direct Kotlin/Java bindings
/// calling `AccessibilityNodeInfo.performAction(ACTION_SET_TEXT, bundle)` or `ACTION_PASTE`.
pub trait AccessibilityBridge: Send + Sync {
    /// Retrieves the currently focused editable input node, if any.
    fn find_focused_node(&self) -> Result<Option<AccessibilityNodeTarget>, InjectionError>;

    /// Injects text into the focused node via `ACTION_SET_TEXT`.
    fn perform_set_text(
        &self,
        node: &AccessibilityNodeTarget,
        text: &str,
    ) -> Result<(), InjectionError>;

    /// Injects text into the focused node via `ACTION_PASTE`.
    fn perform_paste(
        &self,
        node: &AccessibilityNodeTarget,
        text: &str,
    ) -> Result<(), InjectionError>;
}

/// Production Android Text Injection Adapter using Accessibility Service node inspection.
///
/// Workflow:
/// 1. Finds the currently focused editable node (`AccessibilityNodeInfo.findFocus(FOCUS_INPUT)`).
/// 2. If no focused editable node is present, returns an `AccessibilityNodeNotFound` error.
/// 3. Performs injection using the configured strategy (`ACTION_SET_TEXT` or `ACTION_PASTE`).
/// 4. Handles UTF-8 Vietnamese diacritics natively without clipboard corruption or IME interference.
pub struct AndroidAccessibilityInjector {
    bridge: Arc<dyn AccessibilityBridge>,
    strategy: AndroidInjectionStrategy,
}

impl AndroidAccessibilityInjector {
    /// Creates a new `AndroidAccessibilityInjector` with the provided bridge and default `SetText` strategy.
    pub fn new(bridge: Arc<dyn AccessibilityBridge>) -> Self {
        Self {
            bridge,
            strategy: AndroidInjectionStrategy::default(),
        }
    }

    /// Creates a new `AndroidAccessibilityInjector` with an explicit injection strategy.
    pub fn with_strategy(
        bridge: Arc<dyn AccessibilityBridge>,
        strategy: AndroidInjectionStrategy,
    ) -> Self {
        Self { bridge, strategy }
    }

    /// Returns the active injection strategy.
    pub fn strategy(&self) -> AndroidInjectionStrategy {
        self.strategy
    }
}

#[async_trait]
impl TextInjector for AndroidAccessibilityInjector {
    async fn inject(&self, text: &str) -> Result<(), InjectionError> {
        if text.is_empty() {
            return Ok(());
        }

        let focused_node = self.bridge.find_focused_node()?;
        let node = focused_node.ok_or_else(|| {
            InjectionError::AccessibilityNodeNotFound(
                "Không tìm thấy trường nhập liệu (Accessibility Node) đang được chọn".to_string(),
            )
        })?;

        if !node.is_editable {
            return Err(InjectionError::AccessibilityNodeNotEditable(format!(
                "Node thuộc lớp {} không hỗ trợ nhập liệu",
                node.class_name
            )));
        }

        match self.strategy {
            AndroidInjectionStrategy::SetText => {
                if !node.supports_set_text {
                    return Err(InjectionError::AccessibilityActionFailed(
                        "Node không hỗ trợ ACTION_SET_TEXT".to_string(),
                    ));
                }
                self.bridge.perform_set_text(&node, text)?;
            }
            AndroidInjectionStrategy::Paste => {
                if !node.supports_paste {
                    return Err(InjectionError::AccessibilityActionFailed(
                        "Node không hỗ trợ ACTION_PASTE".to_string(),
                    ));
                }
                self.bridge.perform_paste(&node, text)?;
            }
        }

        Ok(())
    }
}

/// Test double / mock implementation of `AccessibilityBridge` for hermetic testing.
#[derive(Debug, Default)]
pub struct MockAccessibilityBridge {
    pub focused_node: Mutex<Option<AccessibilityNodeTarget>>,
    pub injection_records: Mutex<Vec<AndroidInjectionRecord>>,
    pub fail_find: Mutex<Option<String>>,
    pub fail_action: Mutex<Option<String>>,
}

impl MockAccessibilityBridge {
    pub fn new() -> Self {
        Self {
            focused_node: Mutex::new(Some(AccessibilityNodeTarget::default())),
            injection_records: Mutex::new(Vec::new()),
            fail_find: Mutex::new(None),
            fail_action: Mutex::new(None),
        }
    }

    pub fn with_no_focus() -> Self {
        Self {
            focused_node: Mutex::new(None),
            injection_records: Mutex::new(Vec::new()),
            fail_find: Mutex::new(None),
            fail_action: Mutex::new(None),
        }
    }

    pub fn with_node(node: AccessibilityNodeTarget) -> Self {
        Self {
            focused_node: Mutex::new(Some(node)),
            injection_records: Mutex::new(Vec::new()),
            fail_find: Mutex::new(None),
            fail_action: Mutex::new(None),
        }
    }

    pub fn records(&self) -> Vec<AndroidInjectionRecord> {
        self.injection_records.lock().unwrap().clone()
    }

    fn record_action(
        &self,
        strategy: AndroidInjectionStrategy,
        node: &AccessibilityNodeTarget,
        text: &str,
    ) -> Result<(), InjectionError> {
        if let Some(ref err) = *self.fail_action.lock().unwrap() {
            return Err(InjectionError::AccessibilityActionFailed(err.clone()));
        }
        self.injection_records
            .lock()
            .unwrap()
            .push(AndroidInjectionRecord {
                target: node.clone(),
                strategy_used: strategy,
                text: text.to_string(),
            });
        Ok(())
    }
}

impl AccessibilityBridge for MockAccessibilityBridge {
    fn find_focused_node(&self) -> Result<Option<AccessibilityNodeTarget>, InjectionError> {
        if let Some(ref err) = *self.fail_find.lock().unwrap() {
            return Err(InjectionError::AccessibilityBridge(err.clone()));
        }
        Ok(self.focused_node.lock().unwrap().clone())
    }

    fn perform_set_text(
        &self,
        node: &AccessibilityNodeTarget,
        text: &str,
    ) -> Result<(), InjectionError> {
        self.record_action(AndroidInjectionStrategy::SetText, node, text)
    }

    fn perform_paste(
        &self,
        node: &AccessibilityNodeTarget,
        text: &str,
    ) -> Result<(), InjectionError> {
        self.record_action(AndroidInjectionStrategy::Paste, node, text)
    }
}

/// Seam trait abstracting direct Android InputMethodService `InputConnection` text injection.
///
/// In production on Android, this connects via JNI to Kotlin's
/// `InputMethodService.getCurrentInputConnection().commitText(text, newCursorPosition)`.
pub trait InputConnectionBridge: Send + Sync {
    /// Commits text into the currently active InputConnection.
    fn commit_text(&self, text: &str, new_cursor_position: i32) -> Result<(), InjectionError>;

    /// Returns true if an active InputConnection is currently bound.
    fn has_active_connection(&self) -> bool {
        true
    }
}

/// Direct Android InputMethodService (`InputConnection`) text injector.
///
/// Unlike accessibility-based injection, this does not require AccessibilityService
/// or SYSTEM_ALERT_WINDOW permissions, allowing sensitive banking apps to run unimpeded.
pub struct AndroidImeInjector {
    bridge: Arc<dyn InputConnectionBridge>,
    cursor_position: i32,
}

impl AndroidImeInjector {
    /// Constructs a new `AndroidImeInjector` with default cursor position 1
    /// (places cursor immediately after injected text).
    pub fn new(bridge: Arc<dyn InputConnectionBridge>) -> Self {
        Self {
            bridge,
            cursor_position: 1,
        }
    }

    /// Constructs a new `AndroidImeInjector` with custom cursor position.
    pub fn with_cursor_position(
        bridge: Arc<dyn InputConnectionBridge>,
        cursor_position: i32,
    ) -> Self {
        Self {
            bridge,
            cursor_position,
        }
    }

    /// Access the underlying bridge.
    pub fn bridge(&self) -> &Arc<dyn InputConnectionBridge> {
        &self.bridge
    }

    /// Configured cursor position applied on commit.
    pub fn cursor_position(&self) -> i32 {
        self.cursor_position
    }
}

#[async_trait]
impl TextInjector for AndroidImeInjector {
    async fn inject(&self, text: &str) -> Result<(), InjectionError> {
        if text.is_empty() {
            return Ok(());
        }

        if !self.bridge.has_active_connection() {
            return Err(InjectionError::NoActiveInputConnection);
        }

        self.bridge.commit_text(text, self.cursor_position)
    }
}

/// Test double / mock implementation of `InputConnectionBridge` for hermetic testing.
#[derive(Debug, Default)]
pub struct MockInputConnectionBridge {
    pub committed_texts: Mutex<Vec<(String, i32)>>,
    pub is_active: Mutex<bool>,
    pub fail_error: Mutex<Option<String>>,
}

impl MockInputConnectionBridge {
    pub fn new() -> Self {
        Self {
            committed_texts: Mutex::new(Vec::new()),
            is_active: Mutex::new(true),
            fail_error: Mutex::new(None),
        }
    }

    pub fn with_inactive() -> Self {
        Self {
            committed_texts: Mutex::new(Vec::new()),
            is_active: Mutex::new(false),
            fail_error: Mutex::new(None),
        }
    }

    pub fn with_error(error_msg: impl Into<String>) -> Self {
        Self {
            committed_texts: Mutex::new(Vec::new()),
            is_active: Mutex::new(true),
            fail_error: Mutex::new(Some(error_msg.into())),
        }
    }

    pub fn set_active(&self, active: bool) {
        *self.is_active.lock().unwrap() = active;
    }

    pub fn committed(&self) -> Vec<(String, i32)> {
        self.committed_texts.lock().unwrap().clone()
    }

    pub fn last_committed(&self) -> Option<String> {
        self.committed_texts
            .lock()
            .unwrap()
            .last()
            .map(|(text, _)| text.clone())
    }
}

impl InputConnectionBridge for MockInputConnectionBridge {
    fn commit_text(&self, text: &str, new_cursor_position: i32) -> Result<(), InjectionError> {
        if let Some(ref err) = *self.fail_error.lock().unwrap() {
            return Err(InjectionError::InputConnectionFailed(err.clone()));
        }
        self.committed_texts
            .lock()
            .unwrap()
            .push((text.to_string(), new_cursor_position));
        Ok(())
    }

    fn has_active_connection(&self) -> bool {
        *self.is_active.lock().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_android_set_text_injection_vietnamese() {
        let bridge = Arc::new(MockAccessibilityBridge::new());
        let injector = AndroidAccessibilityInjector::new(bridge.clone());

        let sample = "Xin chào Việt Nam! Gboard và Android Accessibility Service hoạt động tốt.";
        injector.inject(sample).await.expect("injection success");

        let records = bridge.records();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].text, sample);
        assert_eq!(records[0].strategy_used, AndroidInjectionStrategy::SetText);
        assert_eq!(records[0].target.class_name, "android.widget.EditText");
    }

    #[tokio::test]
    async fn test_android_paste_strategy_injection() {
        let bridge = Arc::new(MockAccessibilityBridge::new());
        let injector = AndroidAccessibilityInjector::with_strategy(
            bridge.clone(),
            AndroidInjectionStrategy::Paste,
        );

        let sample = "Chèn văn bản qua ACTION_PASTE";
        injector.inject(sample).await.expect("injection success");

        let records = bridge.records();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].text, sample);
        assert_eq!(records[0].strategy_used, AndroidInjectionStrategy::Paste);
    }

    #[tokio::test]
    async fn test_android_unsupported_action_error() {
        let node = AccessibilityNodeTarget {
            supports_set_text: false,
            supports_paste: true,
            ..Default::default()
        };
        let bridge = Arc::new(MockAccessibilityBridge::with_node(node));
        let injector =
            AndroidAccessibilityInjector::with_strategy(bridge, AndroidInjectionStrategy::SetText);

        let res = injector.inject("Lỗi không hỗ trợ action").await;
        assert!(matches!(
            res,
            Err(InjectionError::AccessibilityActionFailed(_))
        ));
    }

    #[tokio::test]
    async fn test_android_error_when_no_focused_node() {
        let bridge = Arc::new(MockAccessibilityBridge::with_no_focus());
        let injector = AndroidAccessibilityInjector::new(bridge);

        let res = injector.inject("Không có trường focus").await;
        assert!(matches!(
            res,
            Err(InjectionError::AccessibilityNodeNotFound(_))
        ));
    }

    #[tokio::test]
    async fn test_android_error_when_node_not_editable() {
        let node = AccessibilityNodeTarget {
            is_editable: false,
            ..Default::default()
        };
        let bridge = Arc::new(MockAccessibilityBridge::with_node(node));
        let injector = AndroidAccessibilityInjector::new(bridge);

        let res = injector.inject("Không cho phép sửa").await;
        assert!(matches!(
            res,
            Err(InjectionError::AccessibilityNodeNotEditable(_))
        ));
    }

    #[tokio::test]
    async fn test_android_empty_text_is_noop() {
        let bridge = Arc::new(MockAccessibilityBridge::new());
        let injector = AndroidAccessibilityInjector::new(bridge.clone());

        injector.inject("").await.expect("noop success");
        assert!(bridge.records().is_empty());
    }

    #[tokio::test]
    async fn test_ime_injector_commits_vietnamese_text() {
        let bridge = Arc::new(MockInputConnectionBridge::new());
        let injector = AndroidImeInjector::new(bridge.clone());

        let vietnamese_sample = "Xin chào Việt Nam, giọng nói chuyển thành văn bản chính xác!";
        injector
            .inject(vietnamese_sample)
            .await
            .expect("IME injection should succeed");

        let committed = bridge.committed();
        assert_eq!(committed.len(), 1);
        assert_eq!(committed[0].0, vietnamese_sample);
        assert_eq!(committed[0].1, 1);
        assert_eq!(bridge.last_committed().as_deref(), Some(vietnamese_sample));
    }

    #[tokio::test]
    async fn test_ime_injector_empty_text_is_noop() {
        let bridge = Arc::new(MockInputConnectionBridge::new());
        let injector = AndroidImeInjector::new(bridge.clone());

        injector.inject("").await.expect("empty text is noop");
        assert!(bridge.committed().is_empty());
    }

    #[tokio::test]
    async fn test_ime_injector_error_when_no_active_connection() {
        let bridge = Arc::new(MockInputConnectionBridge::with_inactive());
        let injector = AndroidImeInjector::new(bridge);

        let res = injector.inject("Test").await;
        assert_eq!(res, Err(InjectionError::NoActiveInputConnection));
    }

    #[tokio::test]
    async fn test_ime_injector_error_when_commit_fails() {
        let bridge = Arc::new(MockInputConnectionBridge::with_error("IPC disconnected"));
        let injector = AndroidImeInjector::new(bridge);

        let res = injector.inject("Test").await;
        assert_eq!(
            res,
            Err(InjectionError::InputConnectionFailed(
                "IPC disconnected".to_string()
            ))
        );
    }

    #[tokio::test]
    async fn test_ime_injector_custom_cursor_position() {
        let bridge = Arc::new(MockInputConnectionBridge::new());
        let injector = AndroidImeInjector::with_cursor_position(bridge.clone(), 0);

        assert_eq!(injector.cursor_position(), 0);
        injector.inject("Hello").await.expect("success");
        assert_eq!(bridge.committed(), vec![("Hello".to_string(), 0)]);
    }
}
