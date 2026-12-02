/// A session's lock as something that is remembered (spec/mobile-apps/index.md §3 rule 6). `IdleLock.state` alone forgets:
/// a touch on the lock screen would read as active again with no biometric check. Here a lock, once seen, stays until
/// `unlock`, and a sign-out stays for good. Every call takes a reading of the monotonic clock in seconds; nothing here
/// reads a clock, and nothing calls this yet.
public struct LockSession: Equatable, Sendable {
    public let limits: IdleLimits
    public let sessionStart: Int64
    public let lastInteraction: Int64
    public let locked: Bool
    public let signedOut: Bool

    public init(limits: IdleLimits, sessionStart: Int64, lastInteraction: Int64? = nil, locked: Bool = false, signedOut: Bool = false) {
        self.limits = limits
        self.sessionStart = sessionStart
        self.lastInteraction = lastInteraction ?? sessionStart
        self.locked = locked
        self.signedOut = signedOut
    }

    /// What the app must do now, as last remembered; call `advance` first for the clock's reading.
    public var state: LockState {
        if signedOut { return .signedOut }
        if locked { return .locked }
        return .active
    }

    private func with(lastInteraction: Int64? = nil, locked: Bool? = nil, signedOut: Bool? = nil) -> LockSession {
        LockSession(
            limits: limits, sessionStart: sessionStart, lastInteraction: lastInteraction ?? self.lastInteraction,
            locked: locked ?? self.locked, signedOut: signedOut ?? self.signedOut)
    }

    /// The session at `now`: a limit that has passed is remembered, and nothing already remembered is forgotten.
    public func advance(now: Int64) -> LockSession {
        if signedOut { return self }
        switch IdleLock.state(limits: limits, sessionStart: sessionStart, lastInteraction: lastInteraction, now: now) {
        case .signedOut: return with(signedOut: true)
        case .locked: return locked ? self : with(locked: true)
        case .active: return self
        }
    }

    /// The person touched the screen at `now`. A touch counts only when the session is still active after `advance`.
    public func touch(now: Int64) -> LockSession {
        let current = advance(now: now)
        return current.state == .active ? current.with(lastInteraction: now) : current
    }

    /// The platform's biometrics or passcode succeeded at `now`. A signed-out session stays signed out.
    public func unlock(now: Int64) -> LockSession {
        let current = advance(now: now)
        return current.signedOut ? current : current.with(lastInteraction: now, locked: false)
    }
}
