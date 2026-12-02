package org.electronicpatientrecord.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs

class SearchOutcomeTest {
    private fun one(id: String) = """{"id":"$id","version":1,"author":"a","patient":{}}"""

    @Test
    fun anEmptyListIsFoundNobody() {
        val out = SearchOutcome.read(200, """{"results":[],"limit":50}""")
        assertEquals(SearchOutcome.Found(emptyList(), 50), out)
    }

    @Test
    fun aListIsFound() {
        val out = SearchOutcome.read(200, """{"results":[${one("p1")}],"limit":50}""")
        assertEquals(listOf("p1"), assertIs<SearchOutcome.Found>(out).patients.map { it.id })
    }

    @Test
    fun refusalsNameTheirReason() {
        assertEquals(SearchOutcome.Refused(SearchProblem.SIGN_IN_REQUIRED), SearchOutcome.read(401, null))
        assertEquals(SearchOutcome.Refused(SearchProblem.FORBIDDEN), SearchOutcome.read(403, "{}"))
        assertEquals(SearchOutcome.Refused(SearchProblem.RATE_LIMITED), SearchOutcome.read(429, null))
    }

    @Test
    fun noAnswerAServerErrorOrAnythingElseIsAnErrorNeverEmpty() {
        for (status in listOf(0, 400, 404, 500, 503, 204)) {
            assertEquals(SearchOutcome.Refused(SearchProblem.ERROR), SearchOutcome.read(status, """{"results":[],"limit":50}"""))
        }
    }

    @Test
    fun aBodyThatDoesNotReadIsAnErrorNeverEmpty() {
        for (body in listOf(null, "", "not json", "{}", """{"results":[{"id":"p"}],"limit":50}""")) {
            assertEquals(SearchOutcome.Refused(SearchProblem.ERROR), SearchOutcome.read(200, body))
        }
    }

    @Test
    fun theNextPageSkipsWhoIsAlreadyShown() {
        val a = (SearchOutcome.read(200, """{"results":[${one("p1")},${one("p2")}],"limit":2}""") as SearchOutcome.Found).patients
        val b = (SearchOutcome.read(200, """{"results":[${one("p2")},${one("p3")}],"limit":2}""") as SearchOutcome.Found).patients
        assertEquals(listOf("p1", "p2", "p3"), SearchOutcome.append(a, b).map { it.id })
    }
}
