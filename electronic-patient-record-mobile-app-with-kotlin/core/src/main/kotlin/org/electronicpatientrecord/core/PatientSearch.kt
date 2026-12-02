package org.electronicpatientrecord.core

/**
 * The patient search request (MP-7), the same three searches as the web UI's `searchQuery`
 * (electronic-patient-record-ui-with-svelte/src/lib/patient.ts): `family`, `birth_date` and `identifier`.
 *
 * Text is trimmed; a national health number is sent as its digits, with spaces and hyphens removed, under the system
 * `https://fhir.nhs.uk/Id/nhs-number`. A search with nothing entered is not sent: the service refuses it (400).
 */
public object PatientSearch {
    /** The path of the search. */
    public const val PATH: String = "/api/patients"

    /** The identifier system of the national health number. */
    public const val NATIONAL_NUMBER_SYSTEM: String = "https://fhir.nhs.uk/Id/nhs-number"

    /** The digits of a national health number written as "943 476 5919" or "943-476-5919". */
    public fun nationalNumberDigits(text: String): String = text.filterNot { it.isWhitespace() || it == '-' }

    /** The query items for what was entered, in the web UI's order; empty when nothing was entered. */
    public fun query(family: String, birthDate: String, nationalNumber: String): List<Pair<String, String>> {
        val items = mutableListOf<Pair<String, String>>()
        if (family.isNotBlank()) items += "family" to family.trim()
        if (birthDate.isNotBlank()) items += "birth_date" to birthDate.trim()
        val digits = nationalNumberDigits(nationalNumber)
        if (digits.isNotEmpty()) items += "identifier" to "$NATIONAL_NUMBER_SYSTEM|$digits"
        return items
    }

    /**
     * The `GET /api/patients` request for what was entered, or `null` when nothing was entered.
     *
     * @throws ApiRequestException when [base] or [apiVersion] breaks an [ApiRequest] rule.
     */
    public fun request(
        base: String,
        apiVersion: String,
        family: String = "",
        birthDate: String = "",
        nationalNumber: String = "",
        allowLoopbackHttp: Boolean = false,
    ): ApiRequest? {
        val items = query(family, birthDate, nationalNumber)
        if (items.isEmpty()) return null
        return ApiRequest.get(base, PATH, items, apiVersion, allowLoopbackHttp)
    }
}
