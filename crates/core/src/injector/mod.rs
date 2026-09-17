pub mod android;
pub mod desktop;
pub mod in_memory;
pub mod traits;

pub use android::{
    AccessibilityBridge, AccessibilityNodeTarget, AndroidAccessibilityInjector,
    AndroidInjectionRecord, AndroidInjectionStrategy, MockAccessibilityBridge,
};
pub use desktop::{
    ClipboardBackend, ClipboardContent, DesktopClipboardInjector, KeyboardSimulator,
    OsClipboardBackend, OsKeyboardSimulator, PasteShortcut, DEFAULT_PASTE_DELAY,
};
pub use in_memory::InMemoryRecordingInjector;
pub use traits::TextInjector;
