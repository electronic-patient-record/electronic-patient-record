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
}
