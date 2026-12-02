package org.electronicpatientrecord.app

import android.app.LocaleManager
import android.content.res.Resources
import android.os.Build
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.lilydesignsystem.compose.LilyCard
import io.github.lilydesignsystem.compose.LocalLilyTextStyles
import io.github.lilydesignsystem.compose.WarningText
import org.electronicpatientrecord.core.Locales
import org.electronicpatientrecord.core.Strings

/**
 * The first screen: the product name, the not-for-clinical-use notice and a sample banner on a synthetic patient.
 * Nothing here calls the service; sign-in and search are MP-5 and MP-7.
 */
@Composable
fun HomeScreen(locale: String = deviceLocale()) {
    val strings = Locales.strings(locale)
    CompositionLocalProvider(
        LocalLayoutDirection provides if (Locales.isRightToLeft(locale)) LayoutDirection.Rtl else LayoutDirection.Ltr,
    ) { HomeContent(strings) }
}

/**
 * The locale for the person's preferred languages, first one the app has (WL-9). The app's own language (Android 13 and
 * later) comes first, then the system's list. `LocalConfiguration.locales` is not used: Android reorders it to put a
 * language the app has Android resources for first, so Welsh, which no library ships, came after `en-US` and lost to it.
 */
@Composable
private fun deviceLocale(): String {
    val context = LocalContext.current
    val tags = mutableListOf<String>()
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        val own = context.getSystemService(LocaleManager::class.java).applicationLocales
        tags += (0 until own.size()).map { own[it].toLanguageTag() }
    }
    val system = Resources.getSystem().configuration.locales
    tags += (0 until system.size()).map { system[it].toLanguageTag() }
    return Locales.negotiate(tags)
}

@Composable
private fun HomeContent(strings: Strings) {
    val styles = LocalLilyTextStyles.current
    Column(
        modifier = Modifier
            .fillMaxSize()
            .safeDrawingPadding()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        BasicText(
            strings.homeTitle,
            modifier = Modifier.semantics { heading() },
            style = styles.heading.copy(fontSize = 30.sp),
        )
        WarningText(prefix = strings.warningPrefix, text = strings.notClinical)
        LilyCard(heading = strings.sampleHeading) {
            PatientBanner(SyntheticPatients.SAMPLE, strings = strings)
        }
    }
}
