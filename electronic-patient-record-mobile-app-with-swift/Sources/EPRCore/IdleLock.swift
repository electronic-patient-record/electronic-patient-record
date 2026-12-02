/// What the app must do now (spec/mobile-apps/index.md §3 rule 6).
public enum LockState: Equatable, Sendable {
    /// Within both limits.
    case active
    /// Idle past the idle limit: hide the record and ask for the platform's biometrics or passcode.
    case locked
    /// Past the absolute limit, or the clock cannot be trusted: wipe (§6 rule 3) and sign out.
    case signedOut
}

/// The two limits, in seconds. A managed value may shorten them and never lengthen them (§6).
public struct IdleLimits: Equatable, Sendable {
    public let idleSeconds: Int64
    public let absoluteSeconds: Int64

    public init(idleSeconds: Int64, absoluteSeconds: Int64) {
        self.idleSeconds = idleSeconds
        self.absoluteSeconds = absoluteSeconds
    }

    /// The service's defaults: `EPR_SESSION_IDLE_SECONDS` 900 and an absolute limit of 28800.
    public static let standard = IdleLimits(idleSeconds: 900, absoluteSeconds: 28_800)

    /// The defaults, shortened by `idle` and `absolute` when each is positive and shorter; anything else is ignored.
    public static func managed(idle: Int64?, absolute: Int64?) -> IdleLimits {
        IdleLimits(
            idleSeconds: idle.flatMap { $0 > 0 ? min($0, standard.idleSeconds) : nil } ?? standard.idleSeconds,
            absoluteSeconds: absolute.flatMap { $0 > 0 ? min($0, standard.absoluteSeconds) : nil } ?? standard.absoluteSeconds
        )
    }
}

/// The idle lock and the absolute sign-out, as a pure function of three readings of a monotonic clock in seconds.
/// `lastInteraction` is the last touch, key or gesture of the person: a background poll must never set it (hazard H-025).
/// A clock that runs backwards signs out, because a moved clock must not extend a session.
public enum IdleLock {
    /// The state at `now` for a session begun at `sessionStart`.
    public static func state(limits: IdleLimits, sessionStart: Int64, lastInteraction: Int64, now: Int64) -> LockState {
        if now < sessionStart || now < lastInteraction { return .signedOut }
        if now - sessionStart >= limits.absoluteSeconds { return .signedOut }
        if now - max(lastInteraction, sessionStart) >= limits.idleSeconds { return .locked }
        return .active
    }
}
