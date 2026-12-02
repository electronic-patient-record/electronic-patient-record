import Testing

@testable import EPRCore

@Suite struct IdleLockTests {
    let limits = IdleLimits.standard

    @Test func activeJustBeforeTheIdleLimit() {
        #expect(IdleLock.state(limits: limits, sessionStart: 0, lastInteraction: 100, now: 999) == .active)
    }

    @Test func lockedAtTheIdleLimit() {
        #expect(IdleLock.state(limits: limits, sessionStart: 0, lastInteraction: 100, now: 1000) == .locked)
    }

    @Test func interactionRestartsTheIdleClock() {
        #expect(IdleLock.state(limits: limits, sessionStart: 0, lastInteraction: 1000, now: 1899) == .active)
    }

    @Test func signedOutAtTheAbsoluteLimitEvenWithInteraction() {
        #expect(IdleLock.state(limits: limits, sessionStart: 0, lastInteraction: 28_799, now: 28_800) == .signedOut)
    }

    @Test func anInteractionBeforeTheSessionStartCountsFromTheStart() {
        #expect(IdleLock.state(limits: limits, sessionStart: 1000, lastInteraction: 0, now: 1900) == .locked)
    }

    @Test func aClockRunningBackwardsSignsOut() {
        #expect(IdleLock.state(limits: limits, sessionStart: 1000, lastInteraction: 1000, now: 999) == .signedOut)
        #expect(IdleLock.state(limits: limits, sessionStart: 0, lastInteraction: 500, now: 400) == .signedOut)
    }

    @Test func managedValuesShortenAndNeverLengthen() {
        #expect(IdleLimits.managed(idle: 300, absolute: 3600) == IdleLimits(idleSeconds: 300, absoluteSeconds: 3600))
        #expect(IdleLimits.managed(idle: 100_000, absolute: 1_000_000) == .standard)
    }

    @Test func managedValuesThatAreAbsentOrNotPositiveAreIgnored() {
        #expect(IdleLimits.managed(idle: nil, absolute: nil) == .standard)
        #expect(IdleLimits.managed(idle: 0, absolute: -5) == .standard)
    }
}
