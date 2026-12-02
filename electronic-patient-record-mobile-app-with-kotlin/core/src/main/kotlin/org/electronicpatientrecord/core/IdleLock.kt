package org.electronicpatientrecord.core

/** What the app must do now (spec/mobile-apps/index.md §3 rule 6). */
public enum class LockState {
    /** Within both limits. */
    ACTIVE,

    /** Idle past the idle limit: hide the record and ask for the platform's biometrics or passcode. */
    LOCKED,

    /** Past the absolute limit, or the clock cannot be trusted: wipe (§6 rule 3) and sign out. */
    SIGNED_OUT,
}

/** The two limits, in seconds. A managed value may shorten them and never lengthen them (§6). */
public data class IdleLimits(val idleSeconds: Long, val absoluteSeconds: Long) {
    public companion object {
        /** The service's defaults: `EPR_SESSION_IDLE_SECONDS` 900 and an absolute limit of 28800. */
        public val DEFAULT: IdleLimits = IdleLimits(900, 28_800)

        /** The defaults, shortened by [idle] and [absolute] when each is positive and shorter; anything else is ignored. */
        public fun managed(idle: Long?, absolute: Long?): IdleLimits = IdleLimits(
            if (idle != null && idle > 0) minOf(idle, DEFAULT.idleSeconds) else DEFAULT.idleSeconds,
            if (absolute != null && absolute > 0) minOf(absolute, DEFAULT.absoluteSeconds) else DEFAULT.absoluteSeconds,
        )
    }
}

/**
 * The idle lock and the absolute sign-out, as a pure function of three readings of a monotonic clock in seconds.
 * [lastInteraction] is the last touch, key or gesture of the person: a background poll must never set it (hazard H-025).
 * A clock that runs backwards signs out, because a moved clock must not extend a session.
 */
public object IdleLock {
    /** The state at [now] for a session begun at [sessionStart]. */
    public fun state(limits: IdleLimits, sessionStart: Long, lastInteraction: Long, now: Long): LockState {
        if (now < sessionStart || now < lastInteraction) return LockState.SIGNED_OUT
        if (now - sessionStart >= limits.absoluteSeconds) return LockState.SIGNED_OUT
        if (now - maxOf(lastInteraction, sessionStart) >= limits.idleSeconds) return LockState.LOCKED
        return LockState.ACTIVE
    }
}
