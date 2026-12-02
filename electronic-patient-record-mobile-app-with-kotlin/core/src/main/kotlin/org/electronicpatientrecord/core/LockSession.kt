package org.electronicpatientrecord.core

/**
 * A session's lock as something that is remembered (spec/mobile-apps/index.md §3 rule 6). [IdleLock.state] alone forgets:
 * a touch on the lock screen would read as "active" again with no biometric check. Here a lock, once seen, stays until
 * [unlock], and a sign-out stays for good. Every call takes a reading of the monotonic clock in seconds; nothing here
 * reads a clock, and nothing calls this yet.
 */
public data class LockSession(
    val limits: IdleLimits,
    val sessionStart: Long,
    val lastInteraction: Long = sessionStart,
    val locked: Boolean = false,
    val signedOut: Boolean = false,
) {
    /** What the app must do now, as last remembered; call [advance] first for the clock's reading. */
    val state: LockState
        get() = when {
            signedOut -> LockState.SIGNED_OUT
            locked -> LockState.LOCKED
            else -> LockState.ACTIVE
        }

    /** The session at [now]: a limit that has passed is remembered, and nothing already remembered is forgotten. */
    public fun advance(now: Long): LockSession {
        if (signedOut) return this
        return when (IdleLock.state(limits, sessionStart, lastInteraction, now)) {
            LockState.SIGNED_OUT -> copy(signedOut = true)
            LockState.LOCKED -> if (locked) this else copy(locked = true)
            LockState.ACTIVE -> this
        }
    }

    /** The person touched the screen at [now]. A touch counts only when the session is still active after [advance]. */
    public fun touch(now: Long): LockSession {
        val current = advance(now)
        return if (current.state == LockState.ACTIVE) current.copy(lastInteraction = now) else current
    }

    /** The platform's biometrics or passcode succeeded at [now]. A signed-out session stays signed out. */
    public fun unlock(now: Long): LockSession {
        val current = advance(now)
        return if (current.signedOut) current else current.copy(locked = false, lastInteraction = now)
    }
}
