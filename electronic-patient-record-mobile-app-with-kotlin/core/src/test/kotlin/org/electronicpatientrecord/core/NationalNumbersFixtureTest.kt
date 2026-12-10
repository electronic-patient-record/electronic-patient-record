package org.electronicpatientrecord.core

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** The cases the web UI and the iOS app also run (CQ-65): the three banners must say the same thing. */
class NationalNumbersFixtureTest {
    @Serializable
    private data class Case(val name: String, val identifiers: List<Identifier>, val national: String?, val other: String?)

    @Serializable
    private data class Fixture(val cases: List<Case>)

    private val json = Json { ignoreUnknownKeys = true }

    private fun load(): Fixture {
        // Gradle runs a module's tests in the module's directory; walk up to the repository root.
        var dir: File? = File("").absoluteFile
        while (dir != null) {
            val file = File(dir, "spec/mobile-apps/fixtures/national-numbers.json")
            if (file.isFile) return json.decodeFromString(Fixture.serializer(), file.readText())
            dir = dir.parentFile
        }
        error("spec/mobile-apps/fixtures/national-numbers.json was not found above ${File("").absolutePath}")
    }

    @Test fun theBannerShowsWhatTheSharedFixtureSays() {
        val cases = load().cases
        assertTrue(cases.size > 5)
        val strings = Strings.ENGLISH
        for (c in cases) {
            val b = BannerText.of(StoredPatient("p1", 1, "u1", Patient(identifiers = c.identifiers), false))
            assertEquals("${strings.bannerNationalNumber}: ${c.national ?: strings.bannerNone}", b.nationalNumber, c.name)
            assertEquals("${strings.bannerOtherId}: ${c.other ?: strings.bannerNone}", b.otherIdentifier, c.name)
        }
    }

    @Test fun digitsDropsSpacesAndHyphensOnly() {
        assertEquals("9434765919", NationalNumber.digits("943 476-5919"))
        assertEquals("943.476", NationalNumber.digits(" 943.476 "))
    }
}
