import Foundation

/// The patient search request (MP-7), the same three searches as the web UI's `searchQuery`
/// (electronic-patient-record-ui-with-svelte/src/lib/patient.ts): `family`, `birth_date` and `identifier`.
///
/// Text is trimmed; a national health number is sent as its digits, with spaces and hyphens removed, under the system
/// `https://fhir.nhs.uk/Id/nhs-number`. A search with nothing entered is not sent: the service refuses it (400).
public enum PatientSearch {
    /// The path of the search.
    public static let path = "/api/patients"

    /// The identifier system of the national health number.
    public static let nationalNumberSystem = "https://fhir.nhs.uk/Id/nhs-number"

    /// The digits of a national health number written as "943 476 5919" or "943-476-5919".
    public static func nationalNumberDigits(_ text: String) -> String {
        text.filter { !$0.isWhitespace && $0 != "-" }
    }

    /// The query items for what was entered, in the web UI's order; empty when nothing was entered.
    public static func query(family: String, birthDate: String, nationalNumber: String) -> [URLQueryItem] {
        var items: [URLQueryItem] = []
        let familyText = family.trimmingCharacters(in: .whitespacesAndNewlines)
        let birthText = birthDate.trimmingCharacters(in: .whitespacesAndNewlines)
        if !familyText.isEmpty { items.append(URLQueryItem(name: "family", value: familyText)) }
        if !birthText.isEmpty { items.append(URLQueryItem(name: "birth_date", value: birthText)) }
        let digits = nationalNumberDigits(nationalNumber)
        if !digits.isEmpty {
            items.append(URLQueryItem(name: "identifier", value: "\(nationalNumberSystem)|\(digits)"))
        }
        return items
    }

    /// The `GET /api/patients` request for what was entered, or `nil` when nothing was entered.
    public static func request(
        base: URL,
        apiVersion: String,
        family: String = "",
        birthDate: String = "",
        nationalNumber: String = "",
        allowLoopbackHTTP: Bool = false
    ) throws(ApiRequestError) -> ApiRequest? {
        let items = query(family: family, birthDate: birthDate, nationalNumber: nationalNumber)
        if items.isEmpty { return nil }
        return try ApiRequest.get(
            base: base, path: path, query: items, apiVersion: apiVersion, allowLoopbackHTTP: allowLoopbackHTTP)
    }

    /// The request for the next page named by a `Link` header, or `nil` when the header names none.
    ///
    /// Only a relative `rel="next"` target on `path` is followed (the service sends `</api/patients?...&cursor=...>`); any
    /// other target, an absolute URL included, is ignored, so a header can never send the app to another host or path.
    public static func nextRequest(
        base: URL,
        apiVersion: String,
        linkHeader: String?,
        allowLoopbackHTTP: Bool = false
    ) throws(ApiRequestError) -> ApiRequest? {
        guard let target = nextTarget(linkHeader), target.hasPrefix(path + "?"),
            let parts = URLComponents(string: target), parts.path == path,
            let items = parts.queryItems, !items.isEmpty
        else { return nil }
        return try ApiRequest.get(
            base: base, path: path, query: items, apiVersion: apiVersion, allowLoopbackHTTP: allowLoopbackHTTP)
    }

    private static func nextTarget(_ header: String?) -> String? {
        for link in (header ?? "").split(separator: ",") {
            let parts = link.split(separator: ";").map { $0.trimmingCharacters(in: .whitespaces) }
            guard let target = parts.first, target.hasPrefix("<"), target.hasSuffix(">") else { continue }
            if parts.dropFirst().contains(where: { $0.replacingOccurrences(of: " ", with: "").lowercased() == "rel=\"next\"" }) {
                return String(target.dropFirst().dropLast())
            }
        }
        return nil
    }
}
