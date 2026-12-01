import Foundation

/// The 52 locales the app has words for (WL-9), the same codes as the web UI's `LOCALES`
/// (electronic-patient-record-ui-with-svelte/src/lib/locales.ts): lowercase, `<language>-<region>`, `-001` for a
/// language with no region. Every table is machine-written and not reviewed by a speaker.
public enum Locales {
    /// Every locale code, in the UI's order.
    public static let all: [String] = [
        "ar-001", "ar-dz", "ar-eg", "bn-001", "bn-bd", "bn-in", "cy-001", "cy-ar", "cy-gb", "de-001", "de-at", "de-de",
        "en-001", "en-gb", "en-us", "es-001", "es-es", "es-mx", "fr-001", "fr-ca", "fr-fr", "hi-001", "hi-in", "hi-np",
        "id-001", "id-id", "id-my", "it-001", "it-it", "ja-001", "ja-jp", "ko-001", "ko-kr", "sw-001", "sw-tz", "sv-001",
        "sv-se", "nl-001", "nl-nl", "pt-001", "pt-br", "pt-pt", "ur-001", "da-001", "vi-001", "vi-vn", "ru-001", "ru-by",
        "ru-ru", "zh-001", "zh-cn", "zh-tw",
    ]

    /// The locales written right to left.
    public static let rightToLeft: Set<String> = ["ar-001", "ar-dz", "ar-eg", "ur-001"]

    /// The English default.
    public static let fallback = "en-001"

    /// Whether `locale` is written right to left.
    public static func isRightToLeft(_ locale: String) -> Bool { rightToLeft.contains(locale) }

    /// The locale a platform language tag means, or `fallback` when none of the 52 fits. Tags are the platform's
    /// (`fr-CA`, `zh-Hant-TW`, `pt_PT`): case and `_` are ignored, a script of `Hant` reads as `zh-tw` and `Hans` as `zh-cn`
    /// unless the region is listed; a listed region is kept, an unlisted one reads its language's `-001`.
    public static func locale(forTag tag: String) -> String {
        let parts = tag.lowercased().replacingOccurrences(of: "_", with: "-").split(separator: "-").map(String.init)
        guard let language = parts.first else { return fallback }
        let rest = parts.dropFirst()
        let region = rest.first { $0.count == 2 || ($0.count == 3 && $0.allSatisfy(\.isNumber)) }
        if language == "zh", let script = rest.first(where: { $0.count == 4 }) {
            if script == "hant" { return "zh-tw" }
            if script == "hans" { return "zh-cn" }
        }
        if let region, all.contains("\(language)-\(region)") { return "\(language)-\(region)" }
        if all.contains("\(language)-001") { return "\(language)-001" }
        return fallback
    }

    /// The first of the person's preferred language tags that the app has words for, else `fallback`.
    public static func negotiate(_ tags: [String]) -> String {
        for tag in tags {
            let found = locale(forTag: tag)
            if found != fallback || tag.lowercased().hasPrefix("en") { return found }
        }
        return fallback
    }

    /// The table `locale` reads: its own for `zh-tw` and `pt-pt`, else its language's `-001` table, else English.
    static func table(_ locale: String) -> Strings {
        switch locale {
        case "zh-tw": return .zhTW
        case "pt-pt": return .ptPT
        default: break
        }
        switch locale.split(separator: "-").first.map(String.init) ?? "" {
        case "zh": return .zh001
        case "hi": return .hi001
        case "cy": return .cy001
        case "ar": return .ar001
        case "es": return .es001
        case "fr": return .fr001
        case "ru": return .ru001
        case "bn": return .bn001
        case "id": return .id001
        case "ja": return .ja001
        case "ko": return .ko001
        case "sw": return .sw001
        case "sv": return .sv001
        case "nl": return .nl001
        case "vi": return .vi001
        case "de": return .de001
        case "pt": return .pt001
        case "ur": return .ur001
        case "da": return .da001
        case "it": return .it001
        default: return .english
        }
    }
}

extension Strings {
    /// The words for `locale` (one of `Locales.all`); English for anything else.
    public static func `for`(locale: String) -> Strings { Locales.table(locale) }

    /// The words for the person's preferred languages, in order (`Locale.preferredLanguages` on the device).
    public static func preferred(_ tags: [String]) -> Strings { Locales.table(Locales.negotiate(tags)) }
}
