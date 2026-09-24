package com.voicetotext.android

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

/**
 * Hermetic unit tests for the IME dual-activation state machine.
 * Verifies Tap-to-Toggle (< 350ms) and Press-and-Hold / Push-to-Talk (>= 350ms) gestures.
 */
class ImeActivationStateMachineTest {

    private lateinit var sm: ImeActivationStateMachine

    @Before
    fun setUp() {
        sm = ImeActivationStateMachine(tapThresholdMs = 350L)
    }

    @Test
    fun testInitialStateIsIdle() {
        assertEquals(ImeActivationState.Idle, sm.state)
        assertTrue(sm.isIdle)
        assertFalse(sm.isSessionActive)
    }

    @Test
    fun testTapToToggleFlow() {
        val t0 = 1000L

        // 1. Initial touch down -> Starts recording session immediately
        val act1 = sm.onDown(t0)
        assertEquals(TouchAction.StartSession, act1)
        assertEquals(ImeActivationState.PressPending, sm.state)
        assertTrue(sm.isSessionActive)
        assertFalse(sm.isIdle)

        // 2. Quick release (< 350ms threshold, e.g. 120ms) -> Confirms ToggleActive mode
        val act2 = sm.onUp(t0 + 120L)
        assertEquals(TouchAction.None, act2)
        assertEquals(ImeActivationState.ToggleActive, sm.state)
        assertTrue(sm.isSessionActive)

        // 3. User speaks for 3 seconds; extraneous touch up ignored
        val act3 = sm.onUp(t0 + 2000L)
        assertEquals(TouchAction.None, act3)
        assertEquals(ImeActivationState.ToggleActive, sm.state)

        // 4. Second tap touch down -> Requests StopAndTranscribe immediately
        val act4 = sm.onDown(t0 + 3500L)
        assertEquals(TouchAction.StopAndTranscribe, act4)
        assertEquals(ImeActivationState.ReleasePendingAfterStop, sm.state)
        assertFalse(sm.isSessionActive)

        // 5. Release from second tap -> Returns to Idle
        val act5 = sm.onUp(t0 + 3600L)
        assertEquals(TouchAction.None, act5)
        assertEquals(ImeActivationState.Idle, sm.state)
        assertTrue(sm.isIdle)
    }

    @Test
    fun testPushToTalkHoldFlow() {
        val t0 = 1000L

        // 1. Initial touch down -> Starts recording session immediately
        val act1 = sm.onDown(t0)
        assertEquals(TouchAction.StartSession, act1)
        assertEquals(ImeActivationState.PressPending, sm.state)
        assertTrue(sm.isSessionActive)

        // 2. Finger lifted after 800ms (>= 350ms threshold) -> Auto-stops and transcribes
        val act2 = sm.onUp(t0 + 800L)
        assertEquals(TouchAction.StopAndTranscribe, act2)
        assertEquals(ImeActivationState.Idle, sm.state)
        assertTrue(sm.isIdle)
        assertFalse(sm.isSessionActive)
    }

    @Test
    fun testExactBoundaryThreshold() {
        val t0 = 1000L

        // Exactly 350ms hold -> treated as Push-to-Talk (auto submits)
        sm.onDown(t0)
        val act = sm.onUp(t0 + 350L)
        assertEquals(TouchAction.StopAndTranscribe, act)
        assertEquals(ImeActivationState.Idle, sm.state)

        sm.reset()

        // 349ms hold (< 350ms) -> treated as quick tap (ToggleActive)
        sm.onDown(t0)
        val actTap = sm.onUp(t0 + 349L)
        assertEquals(TouchAction.None, actTap)
        assertEquals(ImeActivationState.ToggleActive, sm.state)
    }

    @Test
    fun testCancelWhilePressPending() {
        val t0 = 1000L
        sm.onDown(t0)
        assertTrue(sm.isSessionActive)

        val cancelAct = sm.onCancel()
        assertEquals(TouchAction.StopAndTranscribe, cancelAct)
        assertEquals(ImeActivationState.Idle, sm.state)
        assertTrue(sm.isIdle)
    }

    @Test
    fun testCancelWhileToggleActive() {
        val t0 = 1000L
        sm.onDown(t0)
        sm.onUp(t0 + 100L)
        assertEquals(ImeActivationState.ToggleActive, sm.state)

        val cancelAct = sm.onCancel()
        assertEquals(TouchAction.StopAndTranscribe, cancelAct)
        assertEquals(ImeActivationState.Idle, sm.state)
    }

    @Test
    fun testCancelWhileIdleReturnsNone() {
        val cancelAct = sm.onCancel()
        assertEquals(TouchAction.None, cancelAct)
        assertEquals(ImeActivationState.Idle, sm.state)
    }

    @Test
    fun testRedundantDownIgnoredInPressPending() {
        val t0 = 1000L
        sm.onDown(t0)
        val redundantDown = sm.onDown(t0 + 50L)
        assertEquals(TouchAction.None, redundantDown)
        assertEquals(ImeActivationState.PressPending, sm.state)
    }

    @Test
    fun testReset() {
        sm.onDown(1000L)
        assertTrue(sm.isSessionActive)

        sm.reset()
        assertEquals(ImeActivationState.Idle, sm.state)
        assertFalse(sm.isSessionActive)
        assertTrue(sm.isIdle)
    }

    @Test
    fun testRecoveryAfterReleasePendingGracePeriod() {
        val t0 = 1000L
        sm.onDown(t0)
        sm.onUp(t0 + 100L)
        sm.onDown(t0 + 2000L) // stops toggle session
        assertEquals(ImeActivationState.ReleasePendingAfterStop, sm.state)

        // User taps again after > 350ms without up event (e.g. system dropped up event)
        val actNew = sm.onDown(t0 + 2500L)
        assertEquals(TouchAction.StartSession, actNew)
        assertEquals(ImeActivationState.PressPending, sm.state)
    }

    @Test
    fun testConsecutiveToggleSessionsDoNotGetStuck() {
        val t0 = 1000L

        // Session 1: Tap to start
        assertEquals(TouchAction.StartSession, sm.onDown(t0))
        assertEquals(TouchAction.None, sm.onUp(t0 + 100L))
        assertEquals(ImeActivationState.ToggleActive, sm.state)

        // Session 1: Tap down to stop
        assertEquals(TouchAction.StopAndTranscribe, sm.onDown(t0 + 2000L))
        assertEquals(ImeActivationState.ReleasePendingAfterStop, sm.state)

        // Session 1: Release up -> Must transition to Idle cleanly
        assertEquals(TouchAction.None, sm.onUp(t0 + 2100L))
        assertEquals(ImeActivationState.Idle, sm.state)
        assertTrue(sm.isIdle)

        // Session 2: Immediate new tap to start -> Must start without delay
        val act2 = sm.onDown(t0 + 2200L)
        assertEquals(TouchAction.StartSession, act2)
        assertEquals(ImeActivationState.PressPending, sm.state)
        assertTrue(sm.isSessionActive)

        // Session 2: Quick release confirms ToggleActive
        assertEquals(TouchAction.None, sm.onUp(t0 + 2250L))
        assertEquals(ImeActivationState.ToggleActive, sm.state)
    }
}
