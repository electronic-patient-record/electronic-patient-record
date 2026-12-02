import Testing

@testable import EPRCore

@Suite struct LockSessionTests {
    let start = LockSession(limits: .standard, sessionStart: 0)

    @Test func aTouchWithinTheLimitKeepsItActiveAndRestartsTheIdleClock() {
        let s = start.touch(now: 800)
        #expect(s.state == .active)
        #expect(s.lastInteraction == 800)
        #expect(s.advance(now: 800 + 899).state == .active)
    }

    @Test func anIdleSessionLocksAndANewTouchDoesNotUnlockIt() {
        let s = start.touch(now: 100).advance(now: 1000)
        #expect(s.state == .locked)
        let touched = s.touch(now: 1001)
        #expect(touched.state == .locked)
        #expect(touched.lastInteraction == 100)
    }

    @Test func aTouchAtTheIdleLimitLocksInsteadOfCounting() {
        let s = start.touch(now: 900)
        #expect(s.state == .locked)
        #expect(s.lastInteraction == 0)
    }

    @Test func unlockingRestartsTheIdleClock() {
        let s = start.advance(now: 1000).unlock(now: 1010)
        #expect(s.state == .active)
        #expect(s.advance(now: 1010 + 899).state == .active)
        #expect(s.advance(now: 1010 + 900).state == .locked)
    }

    @Test func anUnlockAfterTheAbsoluteLimitStaysSignedOut() {
        #expect(start.advance(now: 1000).unlock(now: 28_800).state == .signedOut)
    }

    @Test func aSignOutIsRememberedWhateverTheClockDoesNext() {
        let s = start.advance(now: 28_800)
        #expect(s.state == .signedOut)
        #expect(s.advance(now: 5).state == .signedOut)
        #expect(s.touch(now: 5).state == .signedOut)
        #expect(s.unlock(now: 5).state == .signedOut)
    }

    @Test func aClockRunningBackwardsSignsOutAndItIsRemembered() {
        let s = start.touch(now: 500).advance(now: 400)
        #expect(s.state == .signedOut)
        #expect(s.advance(now: 600).state == .signedOut)
    }

    @Test func aLockIsRememberedWhenTheClockStepsBackToBeforeIt() {
        let s = start.touch(now: 100).advance(now: 1000)
        #expect(s.advance(now: 500).state == .locked)
        #expect(s.advance(now: 50).state == .signedOut)
    }
}
