package org.electronicpatientrecord.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue

// WL-9. Every table is machine-written and unreviewed: these tests check its shape (every word filled, none English
// passed off as a translation, the notices kept), never its quality.
class LocalesTest {
    private fun words(s: Strings) = listOf(
        s.homeTitle, s.notClinical, s.warningPrefix, s.notAvailable, s.bannerLabel, s.bannerBorn, s.bannerNoBirthDate,
        s.bannerNationalNumber, s.bannerOtherId, s.bannerNone, s.bannerDrill, s.bannerTemporaryIdentity, s.sampleHeading,
        s.signInRequired, s.forbidden, s.rateLimited, s.searchNothing, s.noResults, s.error,
    )

    @Test fun thereAreFiftyTwoDistinctLocales() {
        assertEquals(52, Locales.all.size)
        assertEquals(52, Locales.all.toSet().size)
        assertTrue(Locales.all.all { it == it.lowercase() && '-' in it })
    }

    @Test fun everyLocaleHasEveryWordFilled() {
        for (locale in Locales.all) {
            val w = words(Locales.strings(locale))
            assertEquals(19, w.size)
            assertTrue(w.all { it.isNotBlank() }, locale)
        }
    }

    @Test fun noNonEnglishLocaleIsEnglishPassedOff() {
        val english = words(Strings.ENGLISH)
        for (locale in Locales.all.filterNot { it.startsWith("en-") }) {
            val w = words(Locales.strings(locale))
            for (i in listOf(1, 10, 11, 13, 14, 15, 16, 17, 18)) assertNotEquals(english[i], w[i], "$locale word $i")
        }
    }

    @Test fun englishLocalesReadEnglish() {
        for (locale in listOf("en-001", "en-gb", "en-us", "xx-yy", "")) assertEquals(Strings.ENGLISH, Locales.strings(locale))
    }

    @Test fun aRegionReadsItsLanguageTableExceptTwoWithTheirOwn() {
        assertEquals(Locales.strings("fr-001"), Locales.strings("fr-ca"))
        assertEquals(Locales.strings("es-001"), Locales.strings("es-mx"))
        assertEquals(Locales.strings("zh-001"), Locales.strings("zh-cn"))
        assertNotEquals(Locales.strings("zh-001"), Locales.strings("zh-tw"))
        assertNotEquals(Locales.strings("pt-br"), Locales.strings("pt-pt"))
        assertTrue(Locales.strings("pt-pt").homeTitle.contains("Eletrónico"))
        assertTrue(Locales.strings("pt-br").homeTitle.contains("Eletrônico"))
    }

    @Test fun theAlertsAndTheNoticeDifferFromEachOtherInEveryLanguage() {
        for (locale in Locales.all) {
            val s = Locales.strings(locale)
            assertNotEquals(s.bannerTemporaryIdentity, s.bannerDrill, locale)
            assertNotEquals(s.notClinical, s.bannerDrill, locale)
        }
    }

    @Test fun platformTagsMapToLocales() {
        assertEquals("fr-ca", Locales.localeForTag("fr-CA"))
        assertEquals("fr-001", Locales.localeForTag("fr_BE"))
        assertEquals("fr-001", Locales.localeForTag("fr"))
        assertEquals("zh-tw", Locales.localeForTag("zh-Hant-TW"))
        assertEquals("zh-tw", Locales.localeForTag("zh-Hant-HK"))
        assertEquals("zh-cn", Locales.localeForTag("zh-Hans-CN"))
        assertEquals("zh-cn", Locales.localeForTag("zh-Hans"))
        assertEquals("pt-pt", Locales.localeForTag("pt-PT"))
        assertEquals("pt-br", Locales.localeForTag("pt-BR"))
        assertEquals("ar-001", Locales.localeForTag("ar-SA"))
        assertEquals("en-001", Locales.localeForTag("tr-TR"))
        assertEquals("en-001", Locales.localeForTag(""))
    }

    @Test fun negotiationTakesTheFirstLanguageWeHave() {
        assertEquals("de-at", Locales.negotiate(listOf("tr-TR", "de-AT", "fr")))
        assertEquals("en-us", Locales.negotiate(listOf("en-US", "fr")))
        assertEquals("en-001", Locales.negotiate(listOf("en", "fr")))
        assertEquals("en-001", Locales.negotiate(listOf("tr", "xx")))
        assertEquals("en-001", Locales.negotiate(emptyList()))
    }

    @Test fun theAppsOwnLanguageBeatsTheReorderedSystemList() {
        // Android lists en-US before cy-GB when the app's locale is Welsh; the app's own tag must win (WL-9).
        assertEquals("cy-gb", Locales.fromDevice(listOf("cy-GB"), listOf("en-US", "cy-GB")))
        assertEquals("de-at", Locales.fromDevice(listOf("de-AT"), listOf("en-US")))
        assertEquals("en-us", Locales.fromDevice(emptyList(), listOf("en-US", "cy-GB")))
        assertEquals("de-at", Locales.fromDevice(listOf("tr"), listOf("de-AT")))
    }

    @Test fun rightToLeftIsArabicAndUrduOnly() {
        assertEquals(setOf("ar-001", "ar-dz", "ar-eg", "ur-001"), Locales.rightToLeft)
        assertTrue(Locales.isRightToLeft("ar-eg"))
        assertTrue(!Locales.isRightToLeft("fr-ca"))
    }

    @Test fun theBannerSpeaksTheLocale() {
        val w = Locales.strings("de-001")
        val b = BannerText.of(StoredPatient("p", 1, "a", Patient()), strings = w)
        assertEquals("${w.bannerBorn}: ${w.bannerNoBirthDate}", b.born)
        assertEquals(w.notAvailable, b.name)
        assertNotEquals(Strings.ENGLISH.bannerBorn, w.bannerBorn)
    }
}
