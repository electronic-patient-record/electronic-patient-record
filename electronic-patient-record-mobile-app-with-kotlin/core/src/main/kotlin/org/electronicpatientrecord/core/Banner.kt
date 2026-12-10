package org.electronicpatientrecord.core

/** The national health number system (UI `NATIONAL_NUMBER_SYSTEM`). */
public object NationalNumber {
    /** The identifier system URI. */
    public const val SYSTEM: String = "https://fhir.nhs.uk/Id/nhs-number"

    /** A number as written ("943 476 5919", "943-476-5919") without its spaces and hyphens (UI `nationalNumberDigits`). */
    public fun digits(text: String): String = text.filterNot { it.isWhitespace() || it == '-' }

    /**
     * Every different national health number among [identifiers], in record order, as digits (UI `nationalNumbers`). A
     * number written twice, with or without spaces, is one number.
     */
    public fun all(identifiers: List<Identifier>): List<String> =
        identifiers.filter { it.system == SYSTEM }.map { digits(it.value) }.distinct()

    /** What a reader is shown: every different number, never only the first (CQ-47, CQ-65); `null` for none. */
    public fun text(identifiers: List<Identifier>): String? =
        all(identifiers).takeIf { it.isNotEmpty() }?.joinToString(", ") { display(it) }

    /** Ten digits as `3 3 4` groups; anything else as stored (UI `nationalNumberDisplay`). */
    public fun display(value: String): String =
        if (value.length == 10 && value.all { it in '0'..'9' }) {
            "${value.substring(0, 3)} ${value.substring(3, 6)} ${value.substring(6)}"
        } else {
            value
        }
}

/**
 * The patient banner's words for one stored patient (UI `PatientBanner.svelte`; spec/mobile-apps/index.md §3).
 *
 * Every line is whole: nothing here shortens a name or an identifier, and the screen must wrap, never truncate (hazard
 * H-061). An absent part says so in words; it is never an empty line. Not here yet: the age (it needs the site's time
 * zone), sex, photo, allergies, death and needs lines.
 */
public data class BannerText(
    /** Lines that must be read before the identity, in order: drill, then temporary identity. */
    val alerts: List<String>,
    /** `FAMILY, Given Given`, or "not available". */
    val name: String,
    /** `Born: …`. */
    val born: String,
    /** `National health number: …`: every different one, separated by ", " (CQ-65). */
    val nationalNumber: String,
    /** `Other identifier: …`, the first identifier of another system. */
    val otherIdentifier: String,
) {
    /** Every line in reading order, as a screen reader should hear the banner. */
    val lines: List<String> get() = alerts + listOf(name, born, nationalNumber, otherIdentifier)

    public companion object {
        /** The banner for [stored], in [strings]. */
        public fun of(stored: StoredPatient, strings: Strings = Strings.ENGLISH): BannerText {
            val p = stored.patient
            val alerts = buildList {
                if (stored.drill) add(strings.bannerDrill)
                if (p.temporaryIdentity) add(strings.bannerTemporaryIdentity)
            }
            val first = p.names.firstOrNull()
            val parts = listOfNotNull(first?.family?.uppercase(java.util.Locale.ROOT), first?.given?.joinToString(" ")).filter { it.isNotEmpty() }
            val name = if (parts.isEmpty()) strings.notAvailable else parts.joinToString(", ")
            val birth = p.birthDate?.takeIf { it.isNotEmpty() } ?: strings.bannerNoBirthDate
            val national = NationalNumber.text(p.identifiers)
            val other = p.identifiers.firstOrNull { it.system != NationalNumber.SYSTEM }
            return BannerText(
                alerts = alerts,
                name = name,
                born = "${strings.bannerBorn}: $birth",
                nationalNumber = "${strings.bannerNationalNumber}: ${national ?: strings.bannerNone}",
                otherIdentifier = "${strings.bannerOtherId}: ${other?.let { "${it.system} ${it.value}" } ?: strings.bannerNone}",
            )
        }
    }
}
