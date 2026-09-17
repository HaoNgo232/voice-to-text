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
    /// Attempts `SetText` first, and if not supported by the node, falls back to `Paste`.
    AutoFallback,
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
            AndroidInjectionStrategy::AutoFallback => {
                if node.supports_set_text {
                    self.bridge.perform_set_text(&node, text)?;
                } else if node.supports_paste {
                    self.bridge.perform_paste(&node, text)?;
                } else {
                    return Err(InjectionError::AccessibilityActionFailed(
                        "Node không hỗ trợ cả ACTION_SET_TEXT lẫn ACTION_PASTE".to_string(),
                    ));
                }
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
        if let Some(ref err) = *self.fail_action.lock().unwrap() {
            return Err(InjectionError::AccessibilityActionFailed(err.clone()));
        }
        self.injection_records
            .lock()
            .unwrap()
            .push(AndroidInjectionRecord {
                target: node.clone(),
                strategy_used: AndroidInjectionStrategy::SetText,
                text: text.to_string(),
            });
        Ok(())
    }

    fn perform_paste(
        &self,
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
                strategy_used: AndroidInjectionStrategy::Paste,
                text: text.to_string(),
            });
        Ok(())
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
    async fn test_android_auto_fallback_strategy() {
        // Node does not support set_text, only paste
        let node = AccessibilityNodeTarget {
            supports_set_text: false,
            supports_paste: true,
            ..Default::default()
        };
        let bridge = Arc::new(MockAccessibilityBridge::with_node(node));
        let injector = AndroidAccessibilityInjector::with_strategy(
            bridge.clone(),
            AndroidInjectionStrategy::AutoFallback,
        );

        injector.inject("Fallback to paste").await.expect("success");
        let records = bridge.records();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].strategy_used, AndroidInjectionStrategy::Paste);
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
}
