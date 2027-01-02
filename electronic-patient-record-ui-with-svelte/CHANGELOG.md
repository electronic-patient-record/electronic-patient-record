# Changelog

## Unreleased

See the [repository changelog](../CHANGELOG.md) for the history of the earlier versions.

## [0.10.1] - 2027-01-02

- Dependency updates: Lily Design System `svelte-headless` 0.27.2, `svelte-picker-bar` 0.13.1 and `themes` 0.18, `@sveltia/i18n` 1.7.0, `minimatch` 11.0.33. No source change.
- **Not verified** in clinical use or in every locale; the screens were not opened by a person. Translations are machine-written and unreviewed.

## [0.10.0] - 2027-01-01

- Sign-out leaves nothing of a record in the browser (H-025). "Register anyway" sends what is on the screen. A write whose answer cannot be read is not called saved. A form closed by somebody else's change says why. The emergency sheet prints after about two seconds at most.
- TypeScript 7 is installed beside TypeScript 6 as `@typescript/native`.
- **Not verified** in clinical use or in every locale. Translations are machine-written and unreviewed.

## [0.9.0] - 2026-12-27

- The chart handles missing fields explicitly. Confirmed allergy and referral retries clear the submitted draft. Changing languages or editing a form keeps a refusal visible even when its text matches a success message.
- **Not verified** in clinical use or in every locale. Translations are machine-written and unreviewed.

## [0.8.0] - 2026-12-26

- **Changed (containers, secrets):** moved `Containerfile` runtime to `FROM scratch` (AlmaLinux 10 pinned builder, Node `26.15.1` and pnpm `11.21.0` hash verified, `USER 1000:1000`, no shell or package manager, `ldd`/NSS DNS checks, RPM metadata retained for native Trivy OS CVE scanning and CycloneDX SBOMs). Added `EPR_SESSION_REDIS_URL_FILE` and `EPR_SESSION_ENCRYPTION_KEY_FILE` secret-file support in `src/env.ts` and `src/lib/auth-instance.ts`.
- **Changed (deps):** updated `vite` (`8.4.6`), `@lilydesignsystem/svelte-headless` (`0.24.0`), `@lilydesignsystem/svelte-record-editor` (`0.4.0`), and `@sveltia/i18n` (`1.6.1`).
- **Not done / not verified:** Playwright browser tests were not run in this step; translations remain machine-written and unreviewed; no clinical review or live deployment.

## [0.7.0] - 2026-12-25

- Pending retries keep the original time on five forms. A saved disclosure remains marked saved when reading it is refused.
- The service now supports disclosure reviews on the surviving chart after a merge.
- Component and route coverage is measured separately. No clinical review or end-to-end verification with live patient data.

## [0.1.0] - 2026-10-20

Scaffold. See the [repository changelog](../CHANGELOG.md) for what was and was not done.
