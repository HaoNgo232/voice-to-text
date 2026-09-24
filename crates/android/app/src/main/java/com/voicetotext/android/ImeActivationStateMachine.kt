package com.voicetotext.android

/**
 * Action commanded by the IME activation state machine to the dictation engine.
 */
enum class TouchAction {
    /** No engine transition required. */
    None,
    /** Instruct engine to begin audio capture and dictation session. */
    StartSession,
    /** Instruct engine to stop audio capture, transcribe, and commit text. */
    StopAndTranscribe,
}

/**
 * Internal lifecycle state of the dual activation state machine.
 */
enum class ImeActivationState {
    /** System is idle, not capturing audio. */
    Idle,
    /** Touch down detected; session started immediately, waiting for release to distinguish tap vs hold. */
    PressPending,
    /** Quick tap confirmed (< threshold); dictation continues until user taps again. */
    ToggleActive,
    /** User tapped to stop toggle session; waiting for touch release before returning to Idle. */
    ReleasePendingAfterStop,
}

/**
 * State machine managing dual activation mode (Push-to-Talk vs. Toggle) on Android Voice IME.
 *
 * Symmetrical to the Desktop Rust Core activation state machine (`crates/desktop/src/activation.rs`):
 * - Quick Tap (< 350ms): Starts recording and remains in `ToggleActive` mode until tapped again.
 * - Press-and-Hold (>= 350ms): Push-to-Talk mode; records while held down and auto-submits on release.
 */
class ImeActivationStateMachine(
    val tapThresholdMs: Long = DEFAULT_TAP_THRESHOLD_MS
) {
    companion object {
        const val DEFAULT_TAP_THRESHOLD_MS = 350L
    }

    var state: ImeActivationState = ImeActivationState.Idle
        private set

    private var pressedAt: Long = 0L
    private var stoppedAt: Long = 0L

    val isSessionActive: Boolean
        get() = state == ImeActivationState.PressPending || state == ImeActivationState.ToggleActive

    val isIdle: Boolean
        get() = state == ImeActivationState.Idle

    fun reset() {
        state = ImeActivationState.Idle
        pressedAt = 0L
        stoppedAt = 0L
    }

    /**
     * Handles touch down event at timestamp [now] (milliseconds).
     */
    fun onDown(now: Long): TouchAction {
        return when (state) {
            ImeActivationState.Idle -> {
                pressedAt = now
                state = ImeActivationState.PressPending
                TouchAction.StartSession
            }
            ImeActivationState.PressPending -> {
                // Redundant down event ignored
                TouchAction.None
            }
            ImeActivationState.ToggleActive -> {
                // Second tap to stop toggle session
                stoppedAt = now
                state = ImeActivationState.ReleasePendingAfterStop
                TouchAction.StopAndTranscribe
            }
            ImeActivationState.ReleasePendingAfterStop -> {
                if (now - stoppedAt > tapThresholdMs) {
                    pressedAt = now
                    state = ImeActivationState.PressPending
                    TouchAction.StartSession
                } else {
                    TouchAction.None
                }
            }
        }
    }

    /**
     * Handles touch up event at timestamp [now] (milliseconds).
     */
    fun onUp(now: Long): TouchAction {
        return when (state) {
            ImeActivationState.Idle -> TouchAction.None
            ImeActivationState.PressPending -> {
                val duration = now - pressedAt
                if (duration < tapThresholdMs) {
                    // Tap confirmed: keep session active in Toggle mode!
                    state = ImeActivationState.ToggleActive
                    TouchAction.None
                } else {
                    // Hold confirmed: Push-to-Talk finished on release!
                    state = ImeActivationState.Idle
                    TouchAction.StopAndTranscribe
                }
            }
            ImeActivationState.ToggleActive -> {
                // Extraneous release during toggle session ignored
                TouchAction.None
            }
            ImeActivationState.ReleasePendingAfterStop -> {
                state = ImeActivationState.Idle
                TouchAction.None
            }
        }
    }

    /**
     * Handles gesture cancellation (e.g. finger dragged away or window focus lost).
     */
    fun onCancel(): TouchAction {
        val wasActive = isSessionActive
        reset()
        return if (wasActive) TouchAction.StopAndTranscribe else TouchAction.None
    }
}
