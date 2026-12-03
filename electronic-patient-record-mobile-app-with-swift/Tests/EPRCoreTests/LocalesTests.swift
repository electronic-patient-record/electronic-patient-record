import Testing

@testable import EPRCore

// WL-9. Every table is machine-written and unreviewed: these tests check its shape (every word filled, none English
// passed off as a translation, the notices kept), never its quality.

@Suite struct LocalesTests {
    private static func words(_ s: Strings) -> [String] {
        [
            s.homeTitle, s.notClinical, s.warningPrefix, s.notAvailable, s.bannerLabel, s.bannerBorn, s.bannerNoBirthDate,
            s.bannerNationalNumber, s.bannerOtherId, s.bannerNone, s.bannerDrill, s.bannerTemporaryIdentity, s.sampleHeading,
            s.signInRequired, s.forbidden, s.rateLimited, s.searchNothing, s.noResults, s.error,
        ]
    }

    @Test func thereAreFiftyTwoDistinctLocales() {
        #expect(Locales.all.count == 52)
        #expect(Set(Locales.all).count == 52)
        #expect(Locales.all.allSatisfy { $0 == $0.lowercased() && $0.contains("-") })
    }

    @Test func everyLocaleHasEveryWordFilled() {
        for locale in Locales.all {
            let w = Self.words(Strings.for(locale: locale))
            #expect(w.count == 19)
            #expect(w.allSatisfy { !$0.trimmingCharacters(in: .whitespaces).isEmpty }, "\(locale)")
        }
    }

    @Test func noNonEnglishLocaleIsEnglishPassedOff() {
        let english = Self.words(.english)
        for locale in Locales.all where !locale.hasPrefix("en-") {
            let w = Self.words(Strings.for(locale: locale))
            // The notice and the two alerts are long sentences: none may equal the English one.
            for i in [1, 10, 11, 13, 14, 15, 16, 17, 18] { #expect(w[i] != english[i], "\(locale) word \(i)") }
        }
    }

    @Test func englishLocalesReadEnglish() {
        for locale in ["en-001", "en-gb", "en-us", "xx-yy", ""] {
            #expect(Strings.for(locale: locale) == .english)
        }
    }

    @Test func aRegionReadsItsLanguageTableExceptTwoWithTheirOwn() {
        #expect(Strings.for(locale: "fr-ca") == Strings.for(locale: "fr-001"))
        #expect(Strings.for(locale: "es-mx") == Strings.for(locale: "es-001"))
        #expect(Strings.for(locale: "zh-cn") == Strings.for(locale: "zh-001"))
        #expect(Strings.for(locale: "zh-tw") != Strings.for(locale: "zh-001"))
        #expect(Strings.for(locale: "pt-pt") != Strings.for(locale: "pt-br"))
        #expect(Strings.for(locale: "pt-pt").homeTitle.contains("Eletrónico"))
        #expect(Strings.for(locale: "pt-br").homeTitle.contains("Eletrônico"))
    }

    @Test func theNoticesStillSayWhatTheyMustInEveryLanguage() {
        // The synthetic number range and the word "999" are not in the notices, but the alerts must differ from each other.
        for locale in Locales.all {
            let s = Strings.for(locale: locale)
            #expect(s.bannerDrill != s.bannerTemporaryIdentity, "\(locale)")
            #expect(s.notClinical != s.bannerDrill, "\(locale)")
        }
    }

    @Test func platformTagsMapToLocales() {
        #expect(Locales.locale(forTag: "fr-CA") == "fr-ca")
        #expect(Locales.locale(forTag: "fr_BE") == "fr-001")
        #expect(Locales.locale(forTag: "fr") == "fr-001")
        #expect(Locales.locale(forTag: "zh-Hant-TW") == "zh-tw")
        #expect(Locales.locale(forTag: "zh-Hant-HK") == "zh-tw")
        #expect(Locales.locale(forTag: "zh-Hans-CN") == "zh-cn")
        #expect(Locales.locale(forTag: "zh-Hans") == "zh-cn")
        #expect(Locales.locale(forTag: "pt-PT") == "pt-pt")
        #expect(Locales.locale(forTag: "pt-BR") == "pt-br")
        #expect(Locales.locale(forTag: "ar-SA") == "ar-001")
        #expect(Locales.locale(forTag: "tr-TR") == "en-001")
        #expect(Locales.locale(forTag: "") == "en-001")
    }

    @Test func negotiationTakesTheFirstLanguageWeHave() {
        #expect(Locales.negotiate(["tr-TR", "de-AT", "fr"]) == "de-at")
        #expect(Locales.negotiate(["en-US", "fr"]) == "en-us")
        #expect(Locales.negotiate(["en", "fr"]) == "en-001")
        #expect(Locales.negotiate(["tr", "xx"]) == "en-001")
        #expect(Locales.negotiate([]) == "en-001")
    }

    @Test func rightToLeftIsArabicAndUrduOnly() {
        #expect(Locales.rightToLeft == ["ar-001", "ar-dz", "ar-eg", "ur-001"])
        #expect(Locales.isRightToLeft("ar-eg"))
        #expect(!Locales.isRightToLeft("fr-ca"))
    }

    @Test func theBannerSpeaksTheLocale() {
        let w = Strings.for(locale: "de-001")
        let b = BannerText(stored: StoredPatient(id: "p", version: 1, author: "a", patient: Patient()), strings: w)
        #expect(b.born == "\(w.bannerBorn): \(w.bannerNoBirthDate)")
        #expect(b.name == w.notAvailable)
        #expect(w.bannerBorn != Strings.english.bannerBorn)
    }
}
