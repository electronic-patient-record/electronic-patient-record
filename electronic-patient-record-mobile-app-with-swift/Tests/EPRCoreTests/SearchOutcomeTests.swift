import Foundation
import Testing

@testable import EPRCore

@Suite struct SearchOutcomeTests {
    func one(_ id: String) -> String { #"{"id":"\#(id)","version":1,"author":"a","patient":{}}"# }
    func data(_ text: String) -> Data { Data(text.utf8) }
    func patients(_ text: String) -> [StoredPatient] {
        if case .found(let list, _) = SearchOutcome.read(status: 200, body: data(text)) { return list }
        return []
    }

    @Test func anEmptyListIsFoundNobody() {
        #expect(SearchOutcome.read(status: 200, body: data(#"{"results":[],"limit":50}"#)) == .found(patients: [], limit: 50))
    }

    @Test func aListIsFound() {
        #expect(patients(#"{"results":[\#(one("p1"))],"limit":50}"#).map(\.id) == ["p1"])
    }

    @Test func refusalsNameTheirReason() {
        #expect(SearchOutcome.read(status: 401, body: nil) == .refused(.signInRequired))
        #expect(SearchOutcome.read(status: 403, body: data("{}")) == .refused(.forbidden))
        #expect(SearchOutcome.read(status: 429, body: nil) == .refused(.rateLimited))
    }

    @Test func noAnswerAServerErrorOrAnythingElseIsAnErrorNeverEmpty() {
        for status in [0, 400, 404, 500, 503, 204] {
            #expect(SearchOutcome.read(status: status, body: data(#"{"results":[],"limit":50}"#)) == .refused(.error))
        }
    }

    @Test func aBodyThatDoesNotReadIsAnErrorNeverEmpty() {
        let bodies: [Data?] = [nil, data(""), data("not json"), data("{}"), data(#"{"results":[{"id":"p"}],"limit":50}"#)]
        for body in bodies {
            #expect(SearchOutcome.read(status: 200, body: body) == .refused(.error))
        }
    }

    @Test func theNextPageSkipsWhoIsAlreadyShown() {
        let a = patients(#"{"results":[\#(one("p1")),\#(one("p2"))],"limit":2}"#)
        let b = patients(#"{"results":[\#(one("p2")),\#(one("p3"))],"limit":2}"#)
        #expect(SearchOutcome.append(shown: a, next: b).map(\.id) == ["p1", "p2", "p3"])
    }
}
