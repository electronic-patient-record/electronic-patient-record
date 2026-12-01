import EPRCore
import LilyUI
import SwiftUI

/// The first screen: the product name, the not-for-clinical-use notice and a sample banner on a synthetic patient.
/// Nothing here calls the service; sign-in and search are MP-5 and MP-7.
public struct HomeView: View {
    private let strings: Strings
    private let direction: LayoutDirection

    /// The home screen in `locale` (one of `Locales.all`), by default the person's first preferred language the app has
    /// words for. A right-to-left locale lays the screen out right to left even when the device is set otherwise.
    public init(locale: String = Locales.negotiate(Locale.preferredLanguages)) {
        strings = Strings.for(locale: locale)
        direction = Locales.isRightToLeft(locale) ? .rightToLeft : .leftToRight
    }

    /// The home screen in `strings`, left to right.
    public init(strings: Strings) {
        self.strings = strings
        direction = .leftToRight
    }

    public var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                Text(verbatim: strings.homeTitle)
                    .font(.largeTitle.weight(.bold))
                    .accessibilityAddTraits(.isHeader)
                    .fixedSize(horizontal: false, vertical: true)
                WarningText(prefix: strings.warningPrefix, text: strings.notClinical)
                Card(heading: strings.sampleHeading, headingLevel: .h2) {
                    PatientBannerView(stored: SyntheticPatients.sample, strings: strings)
                }
            }
            .padding()
        }
        .environment(\.layoutDirection, direction)
    }
}

#Preview {
    HomeView()
}
