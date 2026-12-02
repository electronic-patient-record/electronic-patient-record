package org.electronicpatientrecord.core

/** Why a patient search gave no list. None of these is an empty result. */
public enum class SearchProblem {
    /** 401: the session is not valid; sign in again. */
    SIGN_IN_REQUIRED,

    /** 403: the caller may not search. */
    FORBIDDEN,

    /** 429: the service refused before doing anything, so no answer exists. */
    RATE_LIMITED,

    /** No answer, a server error, an unexpected status or a body that does not read. */
    ERROR,
}

/** What a patient search answer means (MP-7), as the web UI's search page reads it. */
public sealed interface SearchOutcome {
    /** A list, possibly empty ([patients] empty means the search found nobody, and only then). */
    public data class Found(val patients: List<StoredPatient>, val limit: Int) : SearchOutcome

    /** No list: [problem] says why. */
    public data class Refused(val problem: SearchProblem) : SearchOutcome

    public companion object {
        /**
         * Reads an answer to `GET /api/patients`. [status] 0 is "no answer" (a network failure). Only a 200 whose body reads
         * is [Found]; anything else is [Refused], so a failure is never shown as "no patients found".
         */
        public fun read(status: Int, body: String?): SearchOutcome = when {
            status == 401 -> Refused(SearchProblem.SIGN_IN_REQUIRED)
            status == 403 -> Refused(SearchProblem.FORBIDDEN)
            status == 429 -> Refused(SearchProblem.RATE_LIMITED)
            status != 200 || body == null -> Refused(SearchProblem.ERROR)
            else -> try {
                val page = PatientSearchResults.decode(body)
                Found(page.results, page.limit)
            } catch (_: kotlinx.serialization.SerializationException) {
                Refused(SearchProblem.ERROR)
            } catch (_: IllegalArgumentException) {
                Refused(SearchProblem.ERROR)
            }
        }

        /** [next] page added below [shown], leaving out a patient already shown (the web UI's "more"). */
        public fun append(shown: List<StoredPatient>, next: List<StoredPatient>): List<StoredPatient> {
            val ids = shown.map { it.id }.toSet()
            return shown + next.filter { it.id !in ids }
        }
    }
}
