# iOS app — Specification

How the iOS app meets the shared contract, [`../../spec/mobile-apps/index.md`](../../spec/mobile-apps/index.md), which
wins where the two disagree.

## 1. Built (scaffold, MP-2)

- **`EPRCore`** (no UI, no networking):
  - `ApiRequest.get(base:path:query:apiVersion:allowLoopbackHTTP:)` builds a `GET` and refuses, before any request: a
    base URL that is not `https` (plain `http` only to `127.0.0.1`, `::1` or `localhost`, and only when the caller allows
    it), a base URL with a path, query, fragment or user information, a path not under `/api/`, an empty, `.` or `..`
    segment or one holding `%`, `\`, `?` or `#`, a version segment straight after `/api` (`/api/v1`), and an API version
    that is not 1 to 32 letters, digits, dots and hyphens. Headers: `Accept: application/json` and `Accepts-version`. It
    never adds `Authorization`.
  - `PatientSearchResults`, `StoredPatient`, `Patient`, `HumanName`, `Identifier`, `AdministrativeSex` decode the service's
    `GET /api/patients` answer. An omitted or `null` list is empty and an omitted or `null` value is `nil`; an unknown
    `sex` value is a decoding error, not a guess. Fields the scaffold does not show (addresses, telecom, death date) are
    ignored.
  - `BannerText` gives the banner's lines with the web UI's words: drill and temporary-identity alerts first, then
    `FAMILY, Given` (or "not available"), `Born: …` (or "Birth date not recorded", also for an empty string), the national
    health number in `3 3 4` groups (or "none recorded") and the first other identifier. Nothing is shortened. Every
    different national health number is shown, in record order, separated by ", " (`NationalNumber.all`, `.text`, `.digits`;
    CQ-65); `NationalNumbersFixtureTests` runs the cases shared with the web UI and the Android app
    (`spec/mobile-apps/fixtures/national-numbers.json`).
  - `Strings.english`: the words above, named as the web UI's keys where the meaning is the same.
  - **Words in 52 locales (WL-9).** `StringsTables.swift` has 22 tables of the 13 words: `zh-tw` and `pt-pt` have their own, and
    every other regional locale reads its language's `-001` table; English and an unknown locale read `Strings.english`.
    Eleven words are copied from the UI's tables (`strings.*.ts`; `pt-pt` is the Brazilian table with the UI's `pt-pt` word
    swaps), and `warningPrefix` and `sampleHeading` are written only here. `Locales.all` is the UI's 52 codes;
    `Locales.locale(forTag:)` maps a platform tag (`fr-CA`, `zh-Hant-TW`, `pt_PT`) to one, an unlisted region to its language's
    `-001`, `Hant` to `zh-tw` and `Hans` to `zh-cn`; `Locales.negotiate` takes the first preferred language the app has.
    `HomeView(locale:)` defaults to the device's preferred languages and sets a right-to-left layout for `ar-001`, `ar-dz`,
    `ar-eg` and `ur-001`. **Machine-written; no speaker has read any table, and none may be called reviewed.**
- **`EPRAppUI`**: `HomeView` (title, Lily `WarningText` with the notice, a Lily `Card` holding the sample banner) and
  `PatientBannerView` (every line wraps; one accessibility group named "Patient banner").
  `SyntheticPatients.sample` is a drill record with a 999-range number.
- **App**: `App/ElectronicPatientRecord.xcodeproj`, bundle id `org.electronicpatientrecord.app`, display name
  "EPR (not for clinical use)", iPhone and iPad, warnings as errors.

## 2. Tests

`swift test`: `ApiRequestTests` (every refusal above, query encoding, loopback only when allowed), `PatientTests`
(the search answer, absent and `null` fields, an unknown sex, a missing limit), `BannerTests` (every part present and
absent, a long name and identifier kept whole, alert order, the number grouping) and `RenderTests` (each view renders at
320 points) and `LocalesTests` (52 distinct locales, every word filled, no non-English locale equal to the English notices, tag
negotiation, right to left, region tables). The simulator build compiles the app for iOS.

## 3. Not built, not verified

The words are in 52 locales but were not looked at in any of them on a simulator or device, nor in right-to-left, nor with VoiceOver in
another language. "Born: …" keeps an ASCII colon in every language. The display name and the App Store listing stay English. The
shared key census (MP-9) is not built.


No UI test reads the accessibility tree yet, and none runs on a simulator in a gate (MP-10). The gates
`mobile-swift-test` and `mobile-swift-build` run these in `ci-local.sh` and CI (MP-4). The banner was looked at by
hand once on an iPhone 16e simulator (iOS 27.2) at the default and the largest accessibility text size: every line
wrapped. Not tried on a device, with VoiceOver, on an iPad, in landscape, or in dark mode. The age, sex, photo,
allergy, death and needs lines of the web banner are not here. Lily's plain styles are used, so the screen is unstyled.
