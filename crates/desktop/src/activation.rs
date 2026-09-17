use std::time::{Duration, Instant};

/// Default threshold to distinguish between a quick tap (Toggle mode)
/// and a sustained hold (Push-to-Talk mode).
pub const DEFAULT_TAP_THRESHOLD: Duration = Duration::from_millis(350);

/// Key event emitted by the global shortcut listener.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutEvent {
    Pressed,
    Released,
}

/// Action commanded by the state machine to the dictation engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivationAction {
    /// No engine transition required.
    None,
    /// Instruct engine to begin dictation session immediately.
    StartSession,
    /// Instruct engine to stop dictation session, persist Audio Buffer, transcribe, and inject text.
    StopAndTranscribe,
}

/// Internal lifecycle state of the dual activation state machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivationState {
    /// System is idle, not capturing audio.
    Idle,
    /// Hotkey was pressed; dictation session has started immediately to preserve audio,
    /// waiting for release or threshold to differentiate between Tap and Hold.
    PressPending { pressed_at: Instant },
    /// Quick tap confirmed (< threshold); dictation session continues until user taps again.
    ToggleActive,
    /// Toggle session was stopped on key press; waiting for key release before returning to Idle.
    ReleasePendingAfterStop { stopped_at: Instant },
}

/// State machine managing dual activation mode (Push-to-Talk vs. Toggle).
///
/// Behavior:
/// - Quick Tap: pressing and releasing `Ctrl + Space` within `tap_threshold` transitions
///   to `ToggleActive`, keeping the microphone open until another tap stops it.
/// - Hold (Push-to-Talk): pressing and holding `Ctrl + Space` beyond `tap_threshold`
///   maintains dictation session until the key is released, automatically finalising and transcribing.
/// - OS Key Repeat Resilience: repeated `Pressed` events while holding do not reset state.
#[derive(Debug, Clone)]
pub struct ActivationStateMachine {
    state: ActivationState,
    tap_threshold: Duration,
}

impl Default for ActivationStateMachine {
    fn default() -> Self {
        Self::new(DEFAULT_TAP_THRESHOLD)
    }
}

impl ActivationStateMachine {
    /// Creates a new activation state machine with the specified tap threshold.
    pub fn new(tap_threshold: Duration) -> Self {
        Self {
            state: ActivationState::Idle,
            tap_threshold,
        }
    }

    /// Returns the current state.
    pub fn state(&self) -> ActivationState {
        self.state
    }

    /// Returns true if a dictation session is currently active.
    pub fn is_session_active(&self) -> bool {
        matches!(
            self.state,
            ActivationState::PressPending { .. } | ActivationState::ToggleActive
        )
    }

    /// Returns true if state is Idle.
    pub fn is_idle(&self) -> bool {
        matches!(self.state, ActivationState::Idle)
    }

    /// Resets the state machine back to Idle unconditionally.
    pub fn reset(&mut self) {
        self.state = ActivationState::Idle;
    }

    /// Processes a shortcut event at the current time.
    pub fn handle_event(&mut self, event: ShortcutEvent) -> ActivationAction {
        self.handle_event_at(event, Instant::now())
    }

    /// Processes a shortcut event at a deterministic timestamp (enables deterministic testing).
    pub fn handle_event_at(&mut self, event: ShortcutEvent, now: Instant) -> ActivationAction {
        match (self.state, event) {
            (ActivationState::Idle, ShortcutEvent::Pressed) => {
                self.state = ActivationState::PressPending { pressed_at: now };
                ActivationAction::StartSession
            }

            (ActivationState::Idle, ShortcutEvent::Released) => {
                // Extraneous release while idle is ignored
                ActivationAction::None
            }

            (ActivationState::PressPending { pressed_at }, ShortcutEvent::Pressed) => {
                // OS keyboard repeat event while holding down Ctrl+Space:
                // Ignore repeat, preserve original pressed_at timestamp
                let _ = pressed_at;
                ActivationAction::None
            }

            (ActivationState::PressPending { pressed_at }, ShortcutEvent::Released) => {
                let elapsed = now.saturating_duration_since(pressed_at);
                if elapsed < self.tap_threshold {
                    // Tap detected: Keep session active in Toggle mode!
                    self.state = ActivationState::ToggleActive;
                    ActivationAction::None
                } else {
                    // Hold detected: Push-to-Talk completed on key release!
                    self.state = ActivationState::Idle;
                    ActivationAction::StopAndTranscribe
                }
            }

            (ActivationState::ToggleActive, ShortcutEvent::Pressed) => {
                // Second tap to stop toggle session:
                // Immediately stop session and transcribe, wait for key release
                self.state = ActivationState::ReleasePendingAfterStop { stopped_at: now };
                ActivationAction::StopAndTranscribe
            }

            (ActivationState::ToggleActive, ShortcutEvent::Released) => {
                // Extraneous release during toggle session
                ActivationAction::None
            }

            (ActivationState::ReleasePendingAfterStop { .. }, ShortcutEvent::Released) => {
                // Released the second tap key
                self.state = ActivationState::Idle;
                ActivationAction::None
            }

            (ActivationState::ReleasePendingAfterStop { stopped_at }, ShortcutEvent::Pressed) => {
                // If a new press arrives after a reasonable grace period (e.g. 400ms),
                // treat it as a fresh press instead of dropped release
                if now.saturating_duration_since(stopped_at) > self.tap_threshold {
                    self.state = ActivationState::PressPending { pressed_at: now };
                    ActivationAction::StartSession
                } else {
                    ActivationAction::None
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_initial_state_is_idle() {
        let sm = ActivationStateMachine::default();
        assert_eq!(sm.state(), ActivationState::Idle);
        assert!(sm.is_idle());
        assert!(!sm.is_session_active());
    }

    #[test]
    fn test_push_to_talk_hold_flow() {
        let mut sm = ActivationStateMachine::new(Duration::from_millis(350));
        let t0 = Instant::now();

        // 1. Initial Press -> Starts dictation session immediately
        let act1 = sm.handle_event_at(ShortcutEvent::Pressed, t0);
        assert_eq!(act1, ActivationAction::StartSession);
        assert!(sm.is_session_active());
        assert!(!sm.is_idle());

        // 2. OS Key repeats while held -> Ignored
        let act_rep1 = sm.handle_event_at(ShortcutEvent::Pressed, t0 + Duration::from_millis(100));
        assert_eq!(act_rep1, ActivationAction::None);
        let act_rep2 = sm.handle_event_at(ShortcutEvent::Pressed, t0 + Duration::from_millis(250));
        assert_eq!(act_rep2, ActivationAction::None);
        assert!(sm.is_session_active());

        // 3. Released after 1000ms (>= 350ms) -> Push-to-Talk auto-submits
        let act_rel = sm.handle_event_at(ShortcutEvent::Released, t0 + Duration::from_millis(1000));
        assert_eq!(act_rel, ActivationAction::StopAndTranscribe);
        assert_eq!(sm.state(), ActivationState::Idle);
        assert!(sm.is_idle());
        assert!(!sm.is_session_active());
    }

    #[test]
    fn test_toggle_mode_tap_start_and_tap_stop() {
        let mut sm = ActivationStateMachine::new(Duration::from_millis(350));
        let t0 = Instant::now();

        // 1. Quick tap press at t0
        let act1 = sm.handle_event_at(ShortcutEvent::Pressed, t0);
        assert_eq!(act1, ActivationAction::StartSession);
        assert!(sm.is_session_active());

        // 2. Quick tap release at t0 + 100ms (< 350ms) -> Transitions to ToggleActive
        let act2 = sm.handle_event_at(ShortcutEvent::Released, t0 + Duration::from_millis(100));
        assert_eq!(act2, ActivationAction::None); // Keep session active!
        assert_eq!(sm.state(), ActivationState::ToggleActive);
        assert!(sm.is_session_active());

        // 3. User speaks for 3 seconds; extraneous release ignored
        let act3 = sm.handle_event_at(ShortcutEvent::Released, t0 + Duration::from_millis(1500));
        assert_eq!(act3, ActivationAction::None);
        assert_eq!(sm.state(), ActivationState::ToggleActive);

        // 4. Second tap press at t0 + 3500ms -> Stops session and transcribes!
        let act4 = sm.handle_event_at(ShortcutEvent::Pressed, t0 + Duration::from_millis(3500));
        assert_eq!(act4, ActivationAction::StopAndTranscribe);
        assert_eq!(
            sm.state(),
            ActivationState::ReleasePendingAfterStop {
                stopped_at: t0 + Duration::from_millis(3500)
            }
        );
        assert!(!sm.is_session_active());

        // 5. Release from second tap at t0 + 3600ms -> Returns to Idle
        let act5 = sm.handle_event_at(ShortcutEvent::Released, t0 + Duration::from_millis(3600));
        assert_eq!(act5, ActivationAction::None);
        assert_eq!(sm.state(), ActivationState::Idle);
        assert!(sm.is_idle());
    }

    #[test]
    fn test_extraneous_releases_ignored_when_idle() {
        let mut sm = ActivationStateMachine::default();
        let act = sm.handle_event(ShortcutEvent::Released);
        assert_eq!(act, ActivationAction::None);
        assert!(sm.is_idle());
    }

    #[test]
    fn test_reset_returns_to_idle() {
        let mut sm = ActivationStateMachine::default();
        sm.handle_event(ShortcutEvent::Pressed);
        assert!(sm.is_session_active());

        sm.reset();
        assert!(sm.is_idle());
        assert!(!sm.is_session_active());
    }

    #[test]
    fn test_release_pending_timeout_recovery() {
        let mut sm = ActivationStateMachine::new(Duration::from_millis(350));
        let t0 = Instant::now();

        // Tap to start
        sm.handle_event_at(ShortcutEvent::Pressed, t0);
        sm.handle_event_at(ShortcutEvent::Released, t0 + Duration::from_millis(80));

        // Tap to stop
        sm.handle_event_at(ShortcutEvent::Pressed, t0 + Duration::from_millis(2000));
        // Suppose Release was dropped by OS!

        // After 600ms (> 350ms threshold), user presses again
        let act = sm.handle_event_at(ShortcutEvent::Pressed, t0 + Duration::from_millis(2600));
        assert_eq!(act, ActivationAction::StartSession);
        assert!(sm.is_session_active());
    }
}
