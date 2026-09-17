use std::time::{Duration, Instant};

/// Visibility state of the soft keyboard (Gboard, Laban Key, SwiftKey, etc.).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KeyboardVisibility {
    #[default]
    Hidden,
    Visible {
        height_px: u32,
        bounding_top: u32,
    },
}

/// Floating Dictation Bar overlay states matching prototype/mobile.html:
/// - `state-idle`: Minimal mic bar with "Chạm để nói" and "Groq Turbo" badge.
/// - `state-recording`: Active waveform animation, live timer (00:SS), "Huỷ", and "Xong" buttons.
/// - `state-transcribing`: Spinner indicator with "Đang xử lý Groq...".
/// - `state-injected`: Brief success indicator ("✓ Đã chèn văn bản!") with latency (e.g. "240ms").
/// - `state-retry`: Network failure state exposing immediate `[Thử lại]` action.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum FloatingBarState {
    /// Sẵn sàng / Chạm để nói (Idle).
    #[default]
    Idle,
    /// Đang ghi âm (Recording) with live duration and waveform activity.
    Recording {
        started_at: Instant,
        duration: Duration,
    },
    /// Đang giải mã âm thanh / Groq Whisper (Transcribing).
    Transcribing,
    /// Đã chèn văn bản thành công (Success / Injected).
    Injected {
        latency_ms: u64,
        transcript_snippet: String,
    },
    /// Lỗi mạng / Thử lại (Retry Toast state in bar).
    Retry {
        error_message: String,
        buffer_duration_sec: f32,
    },
}

/// Anchoring geometry for positioning the Floating Dictation Bar overlay directly above the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlayAnchorBounds {
    pub is_visible: bool,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub keyboard_top_edge: u32,
}

impl Default for OverlayAnchorBounds {
    fn default() -> Self {
        Self {
            is_visible: false,
            x: 0,
            y: 0,
            width: 0,
            height: 48,
            keyboard_top_edge: 0,
        }
    }
}

/// Accessibility service controller that coordinates keyboard visibility detection,
/// overlay window anchoring, and floating dictation bar states.
#[derive(Debug)]
pub struct AndroidAccessibilityBarController {
    keyboard_visibility: KeyboardVisibility,
    bar_state: FloatingBarState,
    bar_height: u32,
    screen_width: u32,
    screen_height: u32,
}

impl AndroidAccessibilityBarController {
    /// Creates a controller with standard screen dimensions and default 48px bar height.
    pub fn new(screen_width: u32, screen_height: u32) -> Self {
        Self {
            keyboard_visibility: KeyboardVisibility::Hidden,
            bar_state: FloatingBarState::Idle,
            bar_height: 48,
            screen_width,
            screen_height,
        }
    }

    /// Handles keyboard appearance (e.g. from `TYPE_WINDOWS_CHANGED` or `WindowInsets`).
    /// Automatically makes the floating bar visible and anchors it above the keyboard's top edge.
    pub fn on_keyboard_shown(&mut self, height_px: u32) {
        let bounding_top = self.screen_height.saturating_sub(height_px);
        self.keyboard_visibility = KeyboardVisibility::Visible {
            height_px,
            bounding_top,
        };
    }

    /// Handles keyboard dismissal. Automatically hides the floating bar.
    pub fn on_keyboard_hidden(&mut self) {
        self.keyboard_visibility = KeyboardVisibility::Hidden;
        // If recording or transcribing was underway when keyboard dismissed, reset to Idle
        if matches!(
            self.bar_state,
            FloatingBarState::Recording { .. } | FloatingBarState::Transcribing
        ) {
            self.bar_state = FloatingBarState::Idle;
        }
    }

    /// Returns the current keyboard visibility.
    pub fn keyboard_visibility(&self) -> KeyboardVisibility {
        self.keyboard_visibility
    }

    /// Returns the current floating bar state.
    pub fn bar_state(&self) -> &FloatingBarState {
        &self.bar_state
    }

    /// Calculates overlay anchoring coordinates.
    /// When keyboard is visible, the bar sits directly above `keyboard_top_edge`:
    /// `y = keyboard_top_edge - bar_height`.
    pub fn compute_anchor_bounds(&self) -> OverlayAnchorBounds {
        match self.keyboard_visibility {
            KeyboardVisibility::Hidden => OverlayAnchorBounds {
                is_visible: false,
                x: 0,
                y: 0,
                width: self.screen_width,
                height: self.bar_height,
                keyboard_top_edge: self.screen_height,
            },
            KeyboardVisibility::Visible { bounding_top, .. } => {
                let y = bounding_top.saturating_sub(self.bar_height) as i32;
                OverlayAnchorBounds {
                    is_visible: true,
                    x: 0,
                    y,
                    width: self.screen_width,
                    height: self.bar_height,
                    keyboard_top_edge: bounding_top,
                }
            }
        }
    }

    /// User tapped microphone button: transitions from Idle/Retry to Recording.
    pub fn on_mic_tap(&mut self, now: Instant) {
        match self.bar_state {
            FloatingBarState::Idle | FloatingBarState::Retry { .. } => {
                self.bar_state = FloatingBarState::Recording {
                    started_at: now,
                    duration: Duration::ZERO,
                };
            }
            FloatingBarState::Recording { .. } => {
                // Tapping while recording stops and starts transcribing
                self.bar_state = FloatingBarState::Transcribing;
            }
            _ => {}
        }
    }

    /// Updates live recording duration timer.
    pub fn update_recording_timer(&mut self, now: Instant) {
        if let FloatingBarState::Recording {
            started_at,
            ref mut duration,
        } = self.bar_state
        {
            *duration = now.saturating_duration_since(started_at);
        }
    }

    /// Finishes recording and starts STT processing.
    pub fn on_stop_recording(&mut self) {
        if matches!(self.bar_state, FloatingBarState::Recording { .. }) {
            self.bar_state = FloatingBarState::Transcribing;
        }
    }

    /// Cancels active dictation and returns to Idle.
    pub fn on_cancel(&mut self) {
        self.bar_state = FloatingBarState::Idle;
    }

    /// Speech recognition succeeded and text was injected into focused node.
    pub fn on_transcription_success(&mut self, latency_ms: u64, snippet: String) {
        self.bar_state = FloatingBarState::Injected {
            latency_ms,
            transcript_snippet: snippet,
        };
    }

    /// Speech recognition or network failed; transitions to retry state.
    pub fn on_transcription_error(&mut self, error_message: String, buffer_duration_sec: f32) {
        self.bar_state = FloatingBarState::Retry {
            error_message,
            buffer_duration_sec,
        };
    }

    /// User tapped `[Thử lại]` on the retry bar.
    pub fn on_retry_tap(&mut self) {
        if matches!(self.bar_state, FloatingBarState::Retry { .. }) {
            self.bar_state = FloatingBarState::Transcribing;
        }
    }

    /// Injected state timeout expired; transitions back to Idle.
    pub fn on_injected_timeout(&mut self) {
        if matches!(self.bar_state, FloatingBarState::Injected { .. }) {
            self.bar_state = FloatingBarState::Idle;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_keyboard_visibility_and_overlay_anchoring() {
        let mut controller = AndroidAccessibilityBarController::new(1080, 2400);

        // Initially keyboard is hidden -> overlay is not visible
        let bounds = controller.compute_anchor_bounds();
        assert!(!bounds.is_visible);
        assert_eq!(bounds.keyboard_top_edge, 2400);

        // Soft keyboard appears (e.g. Gboard height = 800px)
        controller.on_keyboard_shown(800);
        assert_eq!(
            controller.keyboard_visibility(),
            KeyboardVisibility::Visible {
                height_px: 800,
                bounding_top: 1600,
            }
        );

        // Overlay is visible and anchored directly above keyboard top edge (1600 - 48 = 1552)
        let bounds = controller.compute_anchor_bounds();
        assert!(bounds.is_visible);
        assert_eq!(bounds.y, 1552);
        assert_eq!(bounds.keyboard_top_edge, 1600);
        assert_eq!(bounds.height, 48);

        // Dismiss keyboard -> overlay automatically hidden
        controller.on_keyboard_hidden();
        let bounds = controller.compute_anchor_bounds();
        assert!(!bounds.is_visible);
    }

    #[test]
    fn test_dictation_bar_lifecycle_tap_transcribe_inject() {
        let mut controller = AndroidAccessibilityBarController::new(1080, 2400);
        controller.on_keyboard_shown(700);

        let t0 = Instant::now();
        assert_eq!(*controller.bar_state(), FloatingBarState::Idle);

        // Tap microphone -> starts recording
        controller.on_mic_tap(t0);
        assert!(matches!(
            *controller.bar_state(),
            FloatingBarState::Recording { .. }
        ));

        // Update timer
        controller.update_recording_timer(t0 + Duration::from_secs(2));
        if let FloatingBarState::Recording { duration, .. } = controller.bar_state() {
            assert_eq!(*duration, Duration::from_secs(2));
        } else {
            panic!("Expected Recording state");
        }

        // Tap done / stop recording -> transcribing
        controller.on_stop_recording();
        assert_eq!(*controller.bar_state(), FloatingBarState::Transcribing);

        // STT completes -> injected state
        controller.on_transcription_success(240, "Đã gửi bản báo cáo".to_string());
        assert!(matches!(
            *controller.bar_state(),
            FloatingBarState::Injected {
                latency_ms: 240,
                ..
            }
        ));

        // Injected timeout -> Idle
        controller.on_injected_timeout();
        assert_eq!(*controller.bar_state(), FloatingBarState::Idle);
    }

    #[test]
    fn test_dictation_bar_network_failure_and_retry() {
        let mut controller = AndroidAccessibilityBarController::new(1080, 2400);
        controller.on_keyboard_shown(700);

        let t0 = Instant::now();
        controller.on_mic_tap(t0);
        controller.on_stop_recording();
        assert_eq!(*controller.bar_state(), FloatingBarState::Transcribing);

        // Network error -> retry state
        controller.on_transcription_error("Lỗi kết nối Groq API".to_string(), 3.5);
        assert!(matches!(
            *controller.bar_state(),
            FloatingBarState::Retry { ref error_message, buffer_duration_sec }
            if error_message == "Lỗi kết nối Groq API" && (buffer_duration_sec - 3.5).abs() < f32::EPSILON
        ));

        // Tap retry -> transcribing
        controller.on_retry_tap();
        assert_eq!(*controller.bar_state(), FloatingBarState::Transcribing);
    }

    #[test]
    fn test_dictation_bar_mic_tap_in_retry_starts_new_recording() {
        let mut controller = AndroidAccessibilityBarController::new(1080, 2400);
        controller.on_keyboard_shown(700);

        controller.on_transcription_error("Lỗi mạng".to_string(), 2.0);
        assert!(matches!(
            *controller.bar_state(),
            FloatingBarState::Retry { .. }
        ));

        // Tapping mic while in retry starts a brand new recording session
        let t1 = Instant::now();
        controller.on_mic_tap(t1);
        assert!(matches!(
            *controller.bar_state(),
            FloatingBarState::Recording { .. }
        ));
    }

    #[test]
    fn test_keyboard_dismissal_resets_recording_to_idle() {
        let mut controller = AndroidAccessibilityBarController::new(1080, 2400);
        controller.on_keyboard_shown(700);
        controller.on_mic_tap(Instant::now());
        assert!(matches!(
            *controller.bar_state(),
            FloatingBarState::Recording { .. }
        ));

        // Dismiss keyboard while recording
        controller.on_keyboard_hidden();
        assert_eq!(*controller.bar_state(), FloatingBarState::Idle);
        assert!(!controller.compute_anchor_bounds().is_visible);
    }
}
