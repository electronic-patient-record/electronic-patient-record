# Matcher — conflict words in the 52 locales (WL-9)

`MatchResult.conflicts` keeps its English text, and `conflict_codes` keeps the stable codes a client should
translate. For a caller that has only the matcher to show a person, `ConflictCode::message_in(locale)` (module
`messages`) gives the same sentence as `message()` in any of the 52 locales of the clinician UI (`messages::LOCALES`).

- A locale is `<language>-<region>`, lowercase and hyphenated; case and `_` are forgiven. A region reads its language's
  table, except `zh-tw` (Traditional characters) and `pt-pt` (European Portuguese), which have their own. A locale of no
  known language reads English, never an empty word.
- Each table holds the three field names (given name, family name, birth date) and the fourteen sentences, in the order of
  `ConflictCode`'s variants, with `{field}`, `{similarity}`, `{minimum}` and `{percent}` slots. Numbers keep Western digits
  and a point for the decimal, as `message()` does.
- English is `message()` itself: a test requires `message_in("en-001") == message()` for every code.
- **Machine-written, not reviewed by a speaker.** Nothing here may be called reviewed; the register is
  `governance/translation-review.md`. Wording a reviewer should check: "IHI" kept in Latin letters in every script;
  "national health number" rendered as each language's nearest term (not a national identifier such as the Italian codice
  fiscale); several languages use a colon form for "{field}: not available" to avoid grammatical agreement with a
  field name.

Tests (`messages::tests`, 5): every one of the 52 locales answers every code with no slot left and, outside English,
not the English sentence; both numbers survive in every locale; a region reads its language; the list is 52 distinct
locales.

**Not built:** the other words a person may see from the matcher (`ConfigError`'s `Display`, the `FieldScore.note`
text and the demo binary's output) stay English; the service does not call `message_in` (it sends `message()`);
no speaker has read any table; this is a new public API and is not yet in a release (see the crate changelog).
