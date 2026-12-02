package org.electronicpatientrecord.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNull

class PatientSearchTest {
    private val base = "https://epr.example.org"

    @Test
    fun nothingEnteredSendsNothing() {
        assertEquals(emptyList(), PatientSearch.query("", "  ", " - "))
        assertNull(PatientSearch.request(base, "1", family = "   "))
    }

    @Test
    fun allThreeInTheWebUisOrder() {
        val q = PatientSearch.query(" Smith ", " 1980-02-03 ", "943 476-5919")
        assertEquals(
            listOf(
                "family" to "Smith",
                "birth_date" to "1980-02-03",
                "identifier" to "https://fhir.nhs.uk/Id/nhs-number|9434765919",
            ),
            q,
        )
    }

    @Test
    fun theRequestIsAnApiGetWithTheVersionHeaderAndEncodedValues() {
        val r = PatientSearch.request(base, "1", family = "O'Brien", nationalNumber = "9434765919")!!
        assertEquals("GET", r.method)
        assertEquals("1", r.headers[ApiRequest.VERSION_HEADER])
        assertEquals(
            "$base/api/patients?family=O%27Brien&identifier=https%3A%2F%2Ffhir.nhs.uk%2FId%2Fnhs-number%7C9434765919",
            r.url,
        )
    }

    @Test
    fun aBadBaseOrVersionIsStillRefused() {
        assertFailsWith<ApiRequestException> { PatientSearch.request("http://epr.example.org", "1", family = "A") }
        assertFailsWith<ApiRequestException> { PatientSearch.request(base, "v 1", family = "A") }
    }
}
