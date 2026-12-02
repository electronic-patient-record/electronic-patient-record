package org.electronicpatientrecord.core

import kotlin.test.Test
import kotlin.test.assertEquals

class LockSessionTest {
    private val start = LockSession(IdleLimits.DEFAULT, 0)

    @Test
    fun aTouchWithinTheLimitKeepsItActiveAndRestartsTheIdleClock() {
        val s = start.touch(800)
        assertEquals(LockState.ACTIVE, s.state)
        assertEquals(800, s.lastInteraction)
        assertEquals(LockState.ACTIVE, s.advance(800 + 899).state)
    }

    @Test
    fun anIdleSessionLocksAndANewTouchDoesNotUnlockIt() {
        val s = start.touch(100).advance(1000)
        assertEquals(LockState.LOCKED, s.state)
        val touched = s.touch(1001)
        assertEquals(LockState.LOCKED, touched.state)
        assertEquals(100, touched.lastInteraction)
    }

    @Test
    fun aTouchAtTheIdleLimitLocksInsteadOfCounting() {
        val s = start.touch(900)
        assertEquals(LockState.LOCKED, s.state)
        assertEquals(0, s.lastInteraction)
    }

    @Test
    fun unlockingRestartsTheIdleClock() {
        val s = start.advance(1000).unlock(1010)
        assertEquals(LockState.ACTIVE, s.state)
        assertEquals(LockState.ACTIVE, s.advance(1010 + 899).state)
        assertEquals(LockState.LOCKED, s.advance(1010 + 900).state)
    }

    @Test
    fun anUnlockAfterTheAbsoluteLimitStaysSignedOut() {
        val s = start.advance(1000).unlock(28_800)
        assertEquals(LockState.SIGNED_OUT, s.state)
    }

    @Test
    fun aSignOutIsRememberedWhateverTheClockDoesNext() {
        val s = start.advance(28_800)
        assertEquals(LockState.SIGNED_OUT, s.state)
        assertEquals(LockState.SIGNED_OUT, s.advance(5).state)
        assertEquals(LockState.SIGNED_OUT, s.touch(5).state)
        assertEquals(LockState.SIGNED_OUT, s.unlock(5).state)
    }

    @Test
    fun aClockRunningBackwardsSignsOutAndItIsRemembered() {
        val s = start.touch(500).advance(400)
        assertEquals(LockState.SIGNED_OUT, s.state)
        assertEquals(LockState.SIGNED_OUT, s.advance(600).state)
    }

    @Test
    fun aLockIsRememberedWhenTheClockStepsBackToBeforeIt() {
        val s = start.touch(100).advance(1000)
        assertEquals(LockState.LOCKED, s.advance(500).state)
        assertEquals(LockState.SIGNED_OUT, s.advance(50).state)
    }
}
