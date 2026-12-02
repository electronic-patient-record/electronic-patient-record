package org.electronicpatientrecord.core

import java.util.Locale

/**
 * The 52 locales the app has words for (WL-9), the same codes as the web UI's `LOCALES`
 * (electronic-patient-record-ui-with-svelte/src/lib/locales.ts): lowercase, `<language>-<region>`, `-001` for a
 * language with no region. Every table is machine-written and not reviewed by a speaker.
 */
public object Locales {
    /** Every locale code, in the UI's order. */
    public val all: List<String> = listOf(
        "ar-001", "ar-dz", "ar-eg", "bn-001", "bn-bd", "bn-in", "cy-001", "cy-ar", "cy-gb", "de-001", "de-at", "de-de",
        "en-001", "en-gb", "en-us", "es-001", "es-es", "es-mx", "fr-001", "fr-ca", "fr-fr", "hi-001", "hi-in", "hi-np",
        "id-001", "id-id", "id-my", "it-001", "it-it", "ja-001", "ja-jp", "ko-001", "ko-kr", "sw-001", "sw-tz", "sv-001",
        "sv-se", "nl-001", "nl-nl", "pt-001", "pt-br", "pt-pt", "ur-001", "da-001", "vi-001", "vi-vn", "ru-001", "ru-by",
        "ru-ru", "zh-001", "zh-cn", "zh-tw",
    )

    /** The locales written right to left. */
    public val rightToLeft: Set<String> = setOf("ar-001", "ar-dz", "ar-eg", "ur-001")

    /** The English default. */
    public const val FALLBACK: String = "en-001"

    /** Whether [locale] is written right to left. */
    public fun isRightToLeft(locale: String): Boolean = locale in rightToLeft

    /**
     * The locale a platform language tag means, or [FALLBACK] when none of the 52 fits. Tags are the platform's
     * (`fr-CA`, `zh-Hant-TW`, `pt_PT`): case and `_` are ignored, a script of `Hant` reads as `zh-tw` and `Hans` as `zh-cn`
     * unless the region is listed; a listed region is kept, an unlisted one reads its language's `-001`.
     */
    public fun localeForTag(tag: String): String {
        val parts = tag.lowercase(Locale.ROOT).replace('_', '-').split('-').filter { it.isNotEmpty() }
        val language = parts.firstOrNull() ?: return FALLBACK
        val rest = parts.drop(1)
        val region = rest.firstOrNull { it.length == 2 || (it.length == 3 && it.all(Char::isDigit)) }
        if (language == "zh") {
            val script = rest.firstOrNull { it.length == 4 }
            if (script == "hant") return "zh-tw"
            if (script == "hans") return "zh-cn"
        }
        if (region != null && "$language-$region" in all) return "$language-$region"
        if ("$language-001" in all) return "$language-001"
        return FALLBACK
    }

    /** The first of the person's preferred language [tags] that the app has words for, else [FALLBACK]. */
    public fun negotiate(tags: List<String>): String {
        for (tag in tags) {
            val found = localeForTag(tag)
            if (found != FALLBACK || tag.lowercase(Locale.ROOT).startsWith("en")) return found
        }
        return FALLBACK
    }

    /** The words for [locale] (one of [all]): its own table for `zh-tw` and `pt-pt`, else its language's, else English. */
    public fun strings(locale: String): Strings = when (locale) {
        "zh-tw" -> StringsTables.zhTW
        "pt-pt" -> StringsTables.ptPT
        else -> when (locale.substringBefore('-')) {
            "zh" -> StringsTables.zh001
            "hi" -> StringsTables.hi001
            "cy" -> StringsTables.cy001
            "ar" -> StringsTables.ar001
            "es" -> StringsTables.es001
            "fr" -> StringsTables.fr001
            "ru" -> StringsTables.ru001
            "bn" -> StringsTables.bn001
            "id" -> StringsTables.id001
            "ja" -> StringsTables.ja001
            "ko" -> StringsTables.ko001
            "sw" -> StringsTables.sw001
            "sv" -> StringsTables.sv001
            "nl" -> StringsTables.nl001
            "vi" -> StringsTables.vi001
            "de" -> StringsTables.de001
            "pt" -> StringsTables.pt001
            "ur" -> StringsTables.ur001
            "da" -> StringsTables.da001
            "it" -> StringsTables.it001
            else -> Strings.ENGLISH
        }
    }

    /** The locale for the person's preferred languages, in order (the device's locale list). */
    public fun preferred(tags: List<String>): String = negotiate(tags)

    /**
     * The locale on an Android device: the app's own language tags [own] come first, then the system's [system]. The
     * platform reorders `Configuration.locales` to put a language with Android resources first, so a Welsh app locale
     * arrives as `[en-US, cy-GB]`; [own] has no such reordering, and so it is read first.
     */
    public fun fromDevice(own: List<String>, system: List<String>): String = negotiate(own + system)
}
