import Foundation
import Testing

@testable import EPRCore

/// The cases the web UI and the Android app also run (CQ-65): the three banners must say the same thing.
private struct Fixture: Decodable {
    struct Case: Decodable {
        let name: String
        let identifiers: [Identifier]
        let national: String?
        let other: String?
    }
    let cases: [Case]

    static func load() throws -> Fixture {
        // Tests/EPRCoreTests/<this file>: the repository root is three directories above the package.
        let root = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent()
        let file = root.appendingPathComponent("spec/mobile-apps/fixtures/national-numbers.json")
        return try JSONDecoder().decode(Fixture.self, from: Data(contentsOf: file))
    }
}

@Suite struct NationalNumbersFixtureTests {
    @Test func theBannerShowsWhatTheSharedFixtureSays() throws {
        let fixture = try Fixture.load()
        #expect(fixture.cases.count > 5)
        let strings = Strings.english
        for c in fixture.cases {
            let b = BannerText(
                stored: StoredPatient(id: "p1", version: 1, author: "u1", patient: Patient(identifiers: c.identifiers)))
            #expect(
                b.nationalNumber == "\(strings.bannerNationalNumber): \(c.national ?? strings.bannerNone)",
                "\(c.name)")
            #expect(b.otherIdentifier == "\(strings.bannerOtherId): \(c.other ?? strings.bannerNone)", "\(c.name)")
        }
    }

    @Test func digitsDropsSpacesAndHyphensOnly() {
        #expect(NationalNumber.digits("943 476-5919") == "9434765919")
        #expect(NationalNumber.digits(" 943.476 ") == "943.476")
    }
}
