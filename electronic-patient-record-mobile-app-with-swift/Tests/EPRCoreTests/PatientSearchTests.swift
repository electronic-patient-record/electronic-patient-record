import Foundation
import Testing

@testable import EPRCore

@Suite struct PatientSearchTests {
    let base = URL(string: "https://epr.example.org")!

    @Test func nothingEnteredSendsNothing() throws {
        #expect(PatientSearch.query(family: "", birthDate: "  ", nationalNumber: " - ").isEmpty)
        #expect(try PatientSearch.request(base: base, apiVersion: "1", family: "   ") == nil)
    }

    @Test func allThreeInTheWebUisOrder() {
        let q = PatientSearch.query(family: " Smith ", birthDate: " 1980-02-03 ", nationalNumber: "943 476-5919")
        #expect(q.map(\.name) == ["family", "birth_date", "identifier"])
        #expect(q.map { $0.value ?? "" } == [
            "Smith", "1980-02-03", "https://fhir.nhs.uk/Id/nhs-number|9434765919",
        ])
    }

    @Test func theRequestIsAnApiGetWithTheVersionHeader() throws {
        let r = try #require(
            try PatientSearch.request(base: base, apiVersion: "1", family: "O'Brien", nationalNumber: "9434765919"))
        #expect(r.method == "GET")
        #expect(r.headers[ApiRequest.versionHeader] == "1")
        #expect(r.url.path == "/api/patients")
        let items = URLComponents(url: r.url, resolvingAgainstBaseURL: false)?.queryItems ?? []
        #expect(items.map(\.name) == ["family", "identifier"])
        #expect(items.first?.value == "O'Brien")
    }

    @Test func aBadBaseOrVersionIsStillRefused() {
        #expect(throws: ApiRequestError.baseURLNotHTTPS) {
            try PatientSearch.request(base: URL(string: "http://epr.example.org")!, apiVersion: "1", family: "A")
        }
        #expect(throws: ApiRequestError.badAPIVersion) {
            try PatientSearch.request(base: base, apiVersion: "v 1", family: "A")
        }
    }

    @Test func theNextLinkIsFollowedAsTheSameSearchWithItsCursor() throws {
        let link = "</api/patients?family=O%27Brien&limit=2&cursor=ab%2Bc%3D%3D>; rel=\"next\""
        let r = try #require(try PatientSearch.nextRequest(base: base, apiVersion: "1", linkHeader: link))
        let items = URLComponents(url: r.url, resolvingAgainstBaseURL: false)?.queryItems ?? []
        #expect(items.map(\.name) == ["family", "limit", "cursor"])
        #expect(items.map { $0.value ?? "" } == ["O'Brien", "2", "ab+c=="])
        #expect(r.headers[ApiRequest.versionHeader] == "1")
    }

    @Test func noNextLinkOrAnotherTargetIsNotFollowed() throws {
        for link in [
            nil,
            "</api/patients?family=A>; rel=\"prev\"",
            "<https://evil.example/api/patients?cursor=x>; rel=\"next\"",
            "</api/other?cursor=x>; rel=\"next\"",
            "</api/patients>; rel=\"next\"",
        ] {
            #expect(try PatientSearch.nextRequest(base: base, apiVersion: "1", linkHeader: link) == nil)
        }
    }

    @Test func aPlusInAValueIsSentEncoded() throws {
        let r = try #require(try PatientSearch.request(base: base, apiVersion: "1", family: "a+b"))
        #expect(r.url.absoluteString.hasSuffix("?family=a%2Bb"))
    }
}
