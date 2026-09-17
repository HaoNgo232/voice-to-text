use async_trait::async_trait;
use std::time::Duration;

use crate::error::InjectionError;
use crate::injector::traits::TextInjector;

/// Default safety delay to allow target desktop applications to process the synthesized paste event
/// before the original clipboard contents are restored.
pub const DEFAULT_PASTE_DELAY: Duration = Duration::from_millis(100);

/// Supported clipboard paste keyboard shortcuts across desktop platforms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PasteShortcut {
    /// Native `Ctrl + V` (Windows and Linux GUI applications).
    #[default]
    CtrlV,
    /// `Shift + Insert` (Linux terminals and legacy X11 applications).
    ShiftInsert,
}

/// Representation of preserved clipboard content (Text, Image, or Empty).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ClipboardContent {
    Text(String),
    Image {
        width: usize,
        height: usize,
        bytes: Vec<u8>,
    },
    #[default]
    Empty,
}

/// Seam trait for OS clipboard read, write, and restore operations.
pub trait ClipboardBackend: Send + Sync {
    fn get_content(&mut self) -> Result<ClipboardContent, InjectionError>;
    fn set_text(&mut self, text: &str) -> Result<(), InjectionError>;
    fn restore_content(&mut self, content: ClipboardContent) -> Result<(), InjectionError>;
}

/// Seam trait for synthesizing keyboard paste events.
pub trait KeyboardSimulator: Send + Sync {
    fn simulate_paste(&mut self, shortcut: PasteShortcut) -> Result<(), InjectionError>;
}

/// Real OS implementation of `ClipboardBackend` backed by `arboard`.
#[cfg(not(target_os = "android"))]
pub struct OsClipboardBackend {
    clipboard: arboard::Clipboard,
}

#[cfg(not(target_os = "android"))]
impl OsClipboardBackend {
    /// Initializes a connection to the platform clipboard (X11/Wayland on Linux, Win32 on Windows).
    pub fn new() -> Result<Self, InjectionError> {
        let clipboard = arboard::Clipboard::new().map_err(|e| {
            InjectionError::Clipboard(format!("Failed to initialize system clipboard: {e}"))
        })?;
        Ok(Self { clipboard })
    }
}

#[cfg(not(target_os = "android"))]
impl ClipboardBackend for OsClipboardBackend {
    fn get_content(&mut self) -> Result<ClipboardContent, InjectionError> {
        if let Ok(text) = self.clipboard.get_text() {
            return Ok(ClipboardContent::Text(text));
        }

        if let Ok(img) = self.clipboard.get_image() {
            return Ok(ClipboardContent::Image {
                width: img.width,
                height: img.height,
                bytes: img.bytes.into_owned(),
            });
        }

        Ok(ClipboardContent::Empty)
    }

    fn set_text(&mut self, text: &str) -> Result<(), InjectionError> {
        self.clipboard
            .set_text(text)
            .map_err(|e| InjectionError::Clipboard(format!("Failed to set clipboard text: {e}")))
    }

    fn restore_content(&mut self, content: ClipboardContent) -> Result<(), InjectionError> {
        match content {
            ClipboardContent::Text(text) => self.clipboard.set_text(text).map_err(|e| {
                InjectionError::Restore(format!("Failed to restore clipboard text: {e}"))
            }),
            ClipboardContent::Image {
                width,
                height,
                bytes,
            } => {
                let img = arboard::ImageData {
                    width,
                    height,
                    bytes: std::borrow::Cow::Owned(bytes),
                };
                self.clipboard.set_image(img).map_err(|e| {
                    InjectionError::Restore(format!("Failed to restore clipboard image: {e}"))
                })
            }
            ClipboardContent::Empty => {
                let _ = self.clipboard.clear();
                Ok(())
            }
        }
    }
}

#[cfg(target_os = "android")]
pub struct OsClipboardBackend;

#[cfg(target_os = "android")]
impl OsClipboardBackend {
    pub fn new() -> Result<Self, InjectionError> {
        Err(InjectionError::Clipboard(
            "Clipboard injection unsupported on Android; use AndroidImeInjector".to_string(),
        ))
    }
}

#[cfg(target_os = "android")]
impl ClipboardBackend for OsClipboardBackend {
    fn get_content(&mut self) -> Result<ClipboardContent, InjectionError> {
        Ok(ClipboardContent::Empty)
    }

    fn set_text(&mut self, _text: &str) -> Result<(), InjectionError> {
        Err(InjectionError::Clipboard(
            "Clipboard injection unsupported on Android".to_string(),
        ))
    }

    fn restore_content(&mut self, _content: ClipboardContent) -> Result<(), InjectionError> {
        Ok(())
    }
}

/// Real OS implementation of `KeyboardSimulator` backed by `enigo`.
#[cfg(not(target_os = "android"))]
pub struct OsKeyboardSimulator {
    enigo: enigo::Enigo,
}

#[cfg(not(target_os = "android"))]
impl OsKeyboardSimulator {
    pub fn new() -> Result<Self, InjectionError> {
        let enigo = enigo::Enigo::new(&enigo::Settings::default()).map_err(|e| {
            InjectionError::KeySimulation(format!("Failed to initialize Enigo: {e}"))
        })?;
        Ok(Self { enigo })
    }

    fn send_combo(
        &mut self,
        modifier: enigo::Key,
        target: enigo::Key,
    ) -> Result<(), InjectionError> {
        use enigo::{Direction, Keyboard};

        self.enigo.key(modifier, Direction::Press).map_err(|e| {
            InjectionError::KeySimulation(format!("Failed to press modifier key: {e}"))
        })?;

        let click_res = self.enigo.key(target, Direction::Click);

        // Guarantee modifier key is released even if click fails
        let release_res = self.enigo.key(modifier, Direction::Release);

        click_res
            .map_err(|e| InjectionError::KeySimulation(format!("Failed to click key: {e}")))?;
        release_res.map_err(|e| {
            InjectionError::KeySimulation(format!("Failed to release modifier key: {e}"))
        })?;
        Ok(())
    }
}

#[cfg(not(target_os = "android"))]
impl KeyboardSimulator for OsKeyboardSimulator {
    fn simulate_paste(&mut self, shortcut: PasteShortcut) -> Result<(), InjectionError> {
        use enigo::Key;

        match shortcut {
            PasteShortcut::CtrlV => self.send_combo(Key::Control, Key::Unicode('v')),
            PasteShortcut::ShiftInsert => self.send_combo(Key::Shift, Key::Insert),
        }
    }
}

#[cfg(target_os = "android")]
pub struct OsKeyboardSimulator;

#[cfg(target_os = "android")]
impl OsKeyboardSimulator {
    pub fn new() -> Result<Self, InjectionError> {
        Err(InjectionError::KeySimulation(
            "Keyboard simulation unsupported on Android; use AndroidImeInjector".to_string(),
        ))
    }
}

#[cfg(target_os = "android")]
impl KeyboardSimulator for OsKeyboardSimulator {
    fn simulate_paste(&mut self, _shortcut: PasteShortcut) -> Result<(), InjectionError> {
        Err(InjectionError::KeySimulation(
            "Keyboard simulation unsupported on Android".to_string(),
        ))
    }
}

/// Production Desktop Text Injection Adapter using Clipboard Save-Paste-Restore.
///
/// Workflow:
/// 1. Reads and preserves the user's existing clipboard contents (text, image, or empty).
/// 2. Sets the transcribed UTF-8 string into the clipboard (supporting all Vietnamese diacritics).
/// 3. Emits a synthesized `Ctrl + V` (or `Shift + Insert`) paste event.
/// 4. Sleeps for a brief safety interval (~100ms) for the target app to absorb the paste event.
/// 5. Restores the user's original clipboard contents.
pub struct DesktopClipboardInjector {
    clipboard: tokio::sync::Mutex<Box<dyn ClipboardBackend>>,
    keyboard: tokio::sync::Mutex<Box<dyn KeyboardSimulator>>,
    paste_delay: Duration,
    shortcut: PasteShortcut,
}

impl DesktopClipboardInjector {
    /// Creates a `DesktopClipboardInjector` connected to the native OS clipboard and input simulation.
    pub fn new() -> Result<Self, InjectionError> {
        let clipboard = OsClipboardBackend::new()?;
        let keyboard = OsKeyboardSimulator::new()?;
        Ok(Self::with_drivers(
            Box::new(clipboard),
            Box::new(keyboard),
            DEFAULT_PASTE_DELAY,
            PasteShortcut::CtrlV,
        ))
    }

    /// Constructs a `DesktopClipboardInjector` with custom clipboard and keyboard drivers.
    pub fn with_drivers(
        clipboard: Box<dyn ClipboardBackend>,
        keyboard: Box<dyn KeyboardSimulator>,
        paste_delay: Duration,
        shortcut: PasteShortcut,
    ) -> Self {
        Self {
            clipboard: tokio::sync::Mutex::new(clipboard),
            keyboard: tokio::sync::Mutex::new(keyboard),
            paste_delay,
            shortcut,
        }
    }

    /// Configures custom delay between paste simulation and clipboard restoration.
    pub fn with_delay(mut self, delay: Duration) -> Self {
        self.paste_delay = delay;
        self
    }

    /// Configures the paste shortcut (default: `Ctrl + V`).
    pub fn with_shortcut(mut self, shortcut: PasteShortcut) -> Self {
        self.shortcut = shortcut;
        self
    }

    /// Returns the configured paste delay.
    pub fn paste_delay(&self) -> Duration {
        self.paste_delay
    }

    /// Returns the configured paste shortcut.
    pub fn shortcut(&self) -> PasteShortcut {
        self.shortcut
    }
}

#[async_trait]
impl TextInjector for DesktopClipboardInjector {
    async fn inject(&self, text: &str) -> Result<(), InjectionError> {
        if text.is_empty() {
            return Ok(());
        }

        let mut cb = self.clipboard.lock().await;

        // Step 1: Save current clipboard content
        let previous_content = cb.get_content()?;

        // Step 2: Write transcribed text into clipboard
        cb.set_text(text)?;

        // Step 3: Simulate paste event
        let paste_result = {
            let mut kb = self.keyboard.lock().await;
            kb.simulate_paste(self.shortcut)
        };

        // Step 4: Pause briefly to let the focused target application handle the paste event
        if !self.paste_delay.is_zero() {
            tokio::time::sleep(self.paste_delay).await;
        }

        // Step 5: Restore original clipboard contents regardless of paste result
        let restore_result = cb.restore_content(previous_content);

        // Check errors
        paste_result?;
        restore_result?;

        Ok(())
    }
}

pub mod mock {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Debug, Clone, Default)]
    pub struct MockClipboardState {
        pub current: ClipboardContent,
        pub history: Vec<ClipboardContent>,
        pub set_text_calls: Vec<String>,
        pub restore_calls: Vec<ClipboardContent>,
        pub fail_set_text: Option<String>,
        pub fail_restore: Option<String>,
    }

    #[derive(Debug, Clone, Default)]
    pub struct MockClipboardBackend {
        pub state: Arc<Mutex<MockClipboardState>>,
    }

    impl MockClipboardBackend {
        pub fn with_initial_text(text: impl Into<String>) -> Self {
            let state = MockClipboardState {
                current: ClipboardContent::Text(text.into()),
                ..Default::default()
            };
            Self {
                state: Arc::new(Mutex::new(state)),
            }
        }

        pub fn with_initial_image(width: usize, height: usize, bytes: Vec<u8>) -> Self {
            let state = MockClipboardState {
                current: ClipboardContent::Image {
                    width,
                    height,
                    bytes,
                },
                ..Default::default()
            };
            Self {
                state: Arc::new(Mutex::new(state)),
            }
        }
    }

    impl ClipboardBackend for MockClipboardBackend {
        fn get_content(&mut self) -> Result<ClipboardContent, InjectionError> {
            let state = self.state.lock().expect("mutex");
            Ok(state.current.clone())
        }

        fn set_text(&mut self, text: &str) -> Result<(), InjectionError> {
            let mut state = self.state.lock().expect("mutex");
            if let Some(ref err) = state.fail_set_text {
                return Err(InjectionError::Clipboard(err.clone()));
            }
            state.set_text_calls.push(text.to_string());
            let current = ClipboardContent::Text(text.to_string());
            state.history.push(current.clone());
            state.current = current;
            Ok(())
        }

        fn restore_content(&mut self, content: ClipboardContent) -> Result<(), InjectionError> {
            let mut state = self.state.lock().expect("mutex");
            if let Some(ref err) = state.fail_restore {
                return Err(InjectionError::Restore(err.clone()));
            }
            state.restore_calls.push(content.clone());
            state.history.push(content.clone());
            state.current = content;
            Ok(())
        }
    }

    #[derive(Debug, Clone, Default)]
    pub struct MockKeyboardSimulator {
        pub paste_events: Arc<Mutex<Vec<PasteShortcut>>>,
        pub fail_paste: Arc<Mutex<Option<String>>>,
    }

    impl MockKeyboardSimulator {
        pub fn new() -> Self {
            Self::default()
        }

        pub fn with_error(err: impl Into<String>) -> Self {
            Self {
                paste_events: Arc::new(Mutex::new(Vec::new())),
                fail_paste: Arc::new(Mutex::new(Some(err.into()))),
            }
        }

        pub fn events(&self) -> Vec<PasteShortcut> {
            self.paste_events.lock().expect("mutex").clone()
        }
    }

    impl KeyboardSimulator for MockKeyboardSimulator {
        fn simulate_paste(&mut self, shortcut: PasteShortcut) -> Result<(), InjectionError> {
            let fail = self.fail_paste.lock().expect("mutex").clone();
            if let Some(err) = fail {
                return Err(InjectionError::KeySimulation(err));
            }
            self.paste_events.lock().expect("mutex").push(shortcut);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::mock::*;
    use super::*;

    #[tokio::test]
    async fn test_desktop_injector_save_paste_restore_text_flow() {
        let initial_text = "Mật khẩu hoặc đoạn văn bản quan trọng của người dùng";
        let mock_cb = MockClipboardBackend::with_initial_text(initial_text);
        let cb_state = mock_cb.state.clone();
        let mock_kb = MockKeyboardSimulator::new();
        let kb_events = mock_kb.paste_events.clone();

        let injector = DesktopClipboardInjector::with_drivers(
            Box::new(mock_cb),
            Box::new(mock_kb),
            Duration::from_millis(5), // Fast delay for test
            PasteShortcut::CtrlV,
        );

        let vietnamese_text =
            "Xin chào Việt Nam! Hệ thống chuyển giọng nói thành văn bản tiếng Việt.";
        injector
            .inject(vietnamese_text)
            .await
            .expect("Injection should succeed");

        // 1. Text was loaded into clipboard
        let set_calls = cb_state.lock().unwrap().set_text_calls.clone();
        assert_eq!(set_calls, vec![vietnamese_text.to_string()]);

        // 2. Ctrl + V paste was simulated
        let events = kb_events.lock().unwrap().clone();
        assert_eq!(events, vec![PasteShortcut::CtrlV]);

        // 3. User's initial clipboard content was safely restored
        let current_clipboard = cb_state.lock().unwrap().current.clone();
        assert_eq!(
            current_clipboard,
            ClipboardContent::Text(initial_text.to_string())
        );
    }

    #[tokio::test]
    async fn test_desktop_injector_save_paste_restore_image_flow() {
        let initial_image_bytes = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]; // PNG magic
        let mock_cb = MockClipboardBackend::with_initial_image(10, 10, initial_image_bytes.clone());
        let cb_state = mock_cb.state.clone();
        let mock_kb = MockKeyboardSimulator::new();

        let injector = DesktopClipboardInjector::with_drivers(
            Box::new(mock_cb),
            Box::new(mock_kb),
            Duration::from_millis(5),
            PasteShortcut::CtrlV,
        );

        let transcript = "Đoạn dịch mới";
        injector
            .inject(transcript)
            .await
            .expect("Injection should succeed");

        // Clipboard is restored to the image!
        let current = cb_state.lock().unwrap().current.clone();
        assert_eq!(
            current,
            ClipboardContent::Image {
                width: 10,
                height: 10,
                bytes: initial_image_bytes,
            }
        );
    }

    #[tokio::test]
    async fn test_desktop_injector_preserves_clipboard_when_paste_fails() {
        let initial_text = "Nội dung ban đầu";
        let mock_cb = MockClipboardBackend::with_initial_text(initial_text);
        let cb_state = mock_cb.state.clone();
        let mock_kb = MockKeyboardSimulator::with_error("Window focus lost");

        let injector = DesktopClipboardInjector::with_drivers(
            Box::new(mock_cb),
            Box::new(mock_kb),
            Duration::from_millis(5),
            PasteShortcut::CtrlV,
        );

        let result = injector.inject("Text mới").await;
        assert!(result.is_err());
        assert!(
            matches!(result, Err(InjectionError::KeySimulation(e)) if e == "Window focus lost")
        );

        // Crucial: Original clipboard was still restored even though paste failed!
        let current = cb_state.lock().unwrap().current.clone();
        assert_eq!(current, ClipboardContent::Text(initial_text.to_string()));
    }

    #[tokio::test]
    async fn test_desktop_injector_shift_insert_shortcut() {
        let mock_cb = MockClipboardBackend::default();
        let mock_kb = MockKeyboardSimulator::new();
        let kb_events = mock_kb.paste_events.clone();

        let injector = DesktopClipboardInjector::with_drivers(
            Box::new(mock_cb),
            Box::new(mock_kb),
            Duration::from_millis(5),
            PasteShortcut::ShiftInsert,
        );

        injector.inject("Dòng lệnh terminal").await.expect("inject");
        let events = kb_events.lock().unwrap().clone();
        assert_eq!(events, vec![PasteShortcut::ShiftInsert]);
    }

    #[tokio::test]
    async fn test_desktop_injector_empty_text_is_noop() {
        let mock_cb = MockClipboardBackend::with_initial_text("giữ nguyên");
        let cb_state = mock_cb.state.clone();
        let mock_kb = MockKeyboardSimulator::new();
        let kb_events = mock_kb.paste_events.clone();

        let injector = DesktopClipboardInjector::with_drivers(
            Box::new(mock_cb),
            Box::new(mock_kb),
            Duration::from_millis(5),
            PasteShortcut::CtrlV,
        );

        injector.inject("").await.expect("empty string inject");

        // No paste events, no sets
        assert!(kb_events.lock().unwrap().is_empty());
        assert!(cb_state.lock().unwrap().set_text_calls.is_empty());
    }
}
