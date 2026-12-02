import Foundation

/// Why a patient search gave no list. None of these is an empty result.
public enum SearchProblem: Equatable, Sendable {
    /// 401: the session is not valid; sign in again.
    case signInRequired
    /// 403: the caller may not search.
    case forbidden
    /// 429: the service refused before doing anything, so no answer exists.
    case rateLimited
    /// No answer, a server error, an unexpected status or a body that does not read.
    case error
}

/// What a patient search answer means (MP-7), as the web UI's search page reads it.
public enum SearchOutcome: Equatable, Sendable {
    /// A list, possibly empty (`patients` empty means the search found nobody, and only then).
    case found(patients: [StoredPatient], limit: Int)
    /// No list: `problem` says why.
    case refused(SearchProblem)

    /// Reads an answer to `GET /api/patients`. `status` 0 is "no answer" (a network failure). Only a 200 whose body reads
    /// is `found`; anything else is `refused`, so a failure is never shown as "no patients found".
    public static func read(status: Int, body: Data?) -> SearchOutcome {
        switch status {
        case 401: return .refused(.signInRequired)
        case 403: return .refused(.forbidden)
        case 429: return .refused(.rateLimited)
        case 200:
            guard let body, let page = try? PatientSearchResults.decode(body) else { return .refused(.error) }
            return .found(patients: page.results, limit: page.limit)
        default: return .refused(.error)
        }
    }

    /// The next page added below `shown`, leaving out a patient already shown (the web UI's "more").
    public static func append(shown: [StoredPatient], next: [StoredPatient]) -> [StoredPatient] {
        let ids = Set(shown.map(\.id))
        return shown + next.filter { !ids.contains($0.id) }
    }
}
