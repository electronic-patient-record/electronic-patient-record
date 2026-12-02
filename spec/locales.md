# Locales

A locale is named `<language>-<region>`, lowercase and hyphenated (`en-001`, `zh-cn`); `-001` is the UN M.49 code for
"world" and stands for a language with no regional variant. A bare two-letter code is not a locale: `/en/patients` is an
ordinary unprefixed path. The supported set is `LOCALES` in `electronic-patient-record-ui-with-svelte/src/lib/locales.ts`:
`ar-001 cy-001 de-001 de-de en-001 es-001 fr-001 hi-001 zh-001 zh-cn`. URLs carry the prefix (`/en-001/patients`); a bare
URL gains the remembered, browser-preferred or default (`en-001`) locale. **Equity:** locale data is a pack like any other. Right-to-left (`ar-001`), non-Gregorian calendars, name order, plural rules, number and date forms, and scripts without spaces must work in the core, not be patched per language; the set above is a start, not a ranking, and a language that is spoken by many but absent here is a gap to name (IO-19), not a choice. **Words (WL-8):** English
(`STRINGS`, `src/lib/strings.ts`) is the source and its key set is the contract. `cy-001` has a full table of every key
(`src/lib/strings.cy.ts`), **machine-written and not reviewed** by a Welsh speaker; it must not be called reviewed until a
named reviewer has read it (`REVIEW` in `src/lib/i18n.ts`, and `governance/translation-review.md`). Every other locale
has no table and reads English for every key; the small machine-written tables in `src/lib/translations.ts` (the
access-log filter form, the reasons a link cannot be automatic, the merge refusals) cover their own words only. Pages
read `TEXT`, which picks the table of the URL's locale per request on the server and from `page.data` in the browser.
No translation is claimed to be reviewed.
The matcher's conflict words are in all 52 locales too, machine-written and unreviewed (`electronic-patient-record-matcher-with-rust/spec/messages.md`, WL-9).

**The agent skill (WL-9).** `skills/electronic-patient-record-skill/SKILL.md` is the English source; the same text is in
`skills/electronic-patient-record-skill/locales/<locale>.md` for 20 other languages (22 files: `pt-pt` and `zh-tw` have their own, every other region
reads its language's `-001` file, and English reads `SKILL.md`). A translation keeps the headings, tables, fenced code blocks and every inline-code
token (command, path, setting, directory) as they are in English and translates the prose; each starts with a notice that it is
machine-written and not reviewed. `scripts/check-skill-locales.py` checks that shape (not the quality of the words): the same
files as the 52 locales need, the same headings, rows and list items, code blocks equal to English, every inline-code token kept, and no prose
line left in English. The maintainer skill (`skills/electronic-patient-record-maintainer-skill/`) has the same 22 files and the same check. The short user skill at the repository root, `electronic-patient-record-skill/SKILL.md`, points to those and is English only.
No translation is claimed to be reviewed.
