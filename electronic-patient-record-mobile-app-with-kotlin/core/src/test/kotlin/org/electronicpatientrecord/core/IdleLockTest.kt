package org.electronicpatientrecord.core

import kotlin.test.Test
import kotlin.test.assertEquals

class IdleLockTest {
    private val limits = IdleLimits.DEFAULT

    @Test
    fun activeJustBeforeTheIdleLimit() =
        assertEquals(LockState.ACTIVE, IdleLock.state(limits, 0, 100, 100 + 899))

    @Test
    fun lockedAtTheIdleLimit() =
        assertEquals(LockState.LOCKED, IdleLock.state(limits, 0, 100, 100 + 900))

    @Test
    fun interactionRestartsTheIdleClock() =
        assertEquals(LockState.ACTIVE, IdleLock.state(limits, 0, 1000, 1000 + 899))

    @Test
    fun signedOutAtTheAbsoluteLimitEvenWithInteraction() =
        assertEquals(LockState.SIGNED_OUT, IdleLock.state(limits, 0, 28_799, 28_800))

    @Test
    fun anInteractionBeforeTheSessionStartCountsFromTheStart() =
        assertEquals(LockState.LOCKED, IdleLock.state(limits, 1000, 0, 1900))

    @Test
    fun aClockRunningBackwardsSignsOut() {
        assertEquals(LockState.SIGNED_OUT, IdleLock.state(limits, 1000, 1000, 999))
        assertEquals(LockState.SIGNED_OUT, IdleLock.state(limits, 0, 500, 400))
    }

    @Test
    fun managedValuesShortenAndNeverLengthen() {
        assertEquals(IdleLimits(300, 3600), IdleLimits.managed(300, 3600))
        assertEquals(IdleLimits.DEFAULT, IdleLimits.managed(100_000, 1_000_000))
    }

    @Test
    fun managedValuesThatAreAbsentOrNotPositiveAreIgnored() {
        assertEquals(IdleLimits.DEFAULT, IdleLimits.managed(null, null))
        assertEquals(IdleLimits.DEFAULT, IdleLimits.managed(0, -5))
    }
}
