# Changelog

## [Unreleased]

## [0.14.0] - 2027-01-01

- **Changed decision:** two records numbered or lettered apart (`Twin 1` and `Twin 2`, `Baby A` and `Baby B`) have their given-name similarity capped at 0.8, so under a shared number they go to a person (RV-43). **Not done / not verified:** number words (`first`, `second`) are not read; opposite recorded sex still raises no conflict (for the Clinical Safety Officer).

- **Changed decision, so a minor version:** initials written together (`J.P.`, `J-P`) and a single letter of any script with capitals (`Ŋ`, `Ə`, `Ж`, `Ω`) are initials, capped at 0.8 like one Latin letter; two such records under one shared number now go to a person (RV-42). **Not done / not verified:** letters with nothing between them (`JP`) are still a name; how many more pairs go to a person was not measured; no clinician has reviewed the rule.

## [0.13.0] - 2026-12-27

- A Latin initial alone, even when accents or transliteration equate the spellings, stays below the default automatic threshold. With a shared number E and É now require review (RV-24). **Not verified** on clinical data. The matcher passed 168 tests. No clinical validation has been performed.

## [0.12.0] - 2026-12-25

- **Changed decision, so a minor version:** with a shared verified number (or IHI), a given name below `min_given_for_auto` (0.85) sends the pair to `Review` with `field_below_minimum` for the given name. Before, only a given **and** a family name that both disagreed did, so `Sam` and `Olive` of one family name and one birth date were `AutoLink`, as twins given one number would be (the project's CQ-81 and AC-4). No type or function changed, and no score.
- **Also to a person now, under a shared number:** a short form alone (`Bill`, `William`), an initial alone (`J`, `James`), and two people who share only a middle name (`Anna Maria`, `Eva Maria`).
- **As before:** a family name that changed by itself still links; small differences of spelling (`Jane`, `Janet`) still link, so **twins whose given names are that alike are still `AutoLink` under one number**; when both names disagree the one conflict `same_national_number_different_names` says it. Somebody known by a middle name agrees where both records hold it, in either order.
- **Not done / not verified:** how many more pairs go to a person was not measured. No clinician has reviewed the rule. The service builds 0.11.0 until it takes this version.

## [0.11.0] - 2026-12-23

- **Changed decision, so a minor version:** the fix below lets more pairs reach `AutoLink`. No type or function changed.
- **Fixed:** family names that differ only in what separates their parts (`O'Brien` and `OBrien`, `Smith-Jones` and `SmithJones`) match fully; they scored 0.79. Latin letters that Unicode does not decompose (`ı đ ð ł ħ ø æ œ þ`) are transliterated, so `Yıldız` and `Yildiz`, and `Đặng` and `Dang`, match fully; they scored 0.80 and 0.83. All were under the 0.85 that `AutoLink` needs, so such pairs went to a person (the project's AD-29). `AutoLink` still needs a shared verified identifier.
- **Not done / not verified:** a given name joined on one record and split on the other (`Anne-Marie`, `Annemarie`) is as before. `Møller` against `Moeller` is similar, not full. How many pairs change decision was not measured, and no speaker of these languages has reviewed the letters. The service still builds 0.10.1, during the two-day crates.io wait.

## [0.10.1] - 2026-12-20

- **Fixed:** a combining mark that Unicode also counts as alphabetic (Devanagari vowel sign AA, `U+093E`, and others like it) passed as a letter when nothing came before it, so a given name that was only such a mark counted as a name and a shared national number could give `AutoLink`. `fold_name` now tests for a mark first: a mark with no letter before it is dropped, and the pair is `Review` with `field_unavailable` for the given name, in both orders. A mark after its letter is kept as before (the project's CQ-60).
- **Added / Package:** `repository`, `homepage` and `documentation` crate metadata and full-URL README links (`HO-8`); `tests/main/crypto_inventory.rs` asserting no cryptographic crate enters `Cargo.lock` (`PQ-1`); a `fuzz/` target (`CQ-30`, not packaged on crates.io and run by hand); and `Cargo.lock` dependency patch updates (`serde`, `serde_core`, `serde_derive` 1.0.230).
- **Not done / not verified:** not reviewed by a clinician or a speaker of an Indic language. `CQ-52` (whether differing national-number sets should be `NonMatch` or `Review`) remains open. Fuzzing is run by hand rather than in CI. The service crate remains on `0.10.0` during the two-day crates.io publish-age wait.

## [0.10.0] - 2026-12-07

- **Breaking:** two records that both carry national numbers (or IHIs) and do not carry the **same set** are `NonMatch`; before, one number in common was enough. Both conflict codes are listed when both clash.
- **Breaking:** birth dates contradict on any part both carry (a year against a full date included), not only between two full dates; with a shared number a partial date below the minimum blocks `AutoLink`, and swapped or extra given names are listed as conflicts, in `Review` too.
- **Changed:** phones are compared with phones and emails with emails, so one of each is absent evidence, not zero; other telecom systems and unusable email values are ignored. A parenthesised `(0)` after any country code is dropped. `parse_date` takes only `YYYY`, `YYYY-MM` and `YYYY-MM-DD` with all digits written.
- **Changed:** multi-word given names are split; a name made only of placeholder words is absent; combining marks after a Latin letter are ignored; a one-character name in another script is not an initial.
- **Added:** `messages` module: `ConflictCode::message_in(locale)` gives a conflict's sentence in any of the 52 locales (`messages::LOCALES`), machine-written and not reviewed by a speaker; an unknown locale reads English. `message()` is unchanged.
- **Not done / not verified:** not reviewed by a clinician; no site's own data; how many pairs change decision was not measured. Whether differing number sets should be `NonMatch` or `Review` is still open (the project's CQ-52), so this may change again.

## [0.9.0] - 2026-11-25

- **Breaking:** `AutoLink` needs a verified identifier that both records carry (a national health number, or an IHI where that is on). Before this, a family name, a given name and a birth date were enough, twins one letter apart included, and a shared postcode or telephone number could tip a pair over. Such a pair is now `Review`, with the new conflict code `no_shared_identifier` last. No configuration turns this off. An exhaustive match on `ConflictCode` needs the new variant.
- **Unchanged:** every score, `NonMatch`, what a shared number decides, and the other conflicts.
- **Changed:** the package no longer holds `lcov.info` (a coverage report with local paths, which 0.8.1 does) or `.vibe`.
- **Not done / not verified:** no site's own data; more pairs go to a person, and how many was not measured; the service takes this version in a commit of its own.

## [0.8.1] - 2026-11-24

- **Fixed:** a family name with an empty part (two spaces, or a leading or trailing space) scored 0/0, NaN, for that part in the compound-name comparison. Empty parts are now ignored, and a name with no part at all scores 0.0: absent evidence is never agreement. Names of one part per word score as before.
- **Changed:** the production code passes the checked-arithmetic lints (no `as` casts, no unchecked arithmetic, no float `==`), and `clippy.toml` bans `Iterator::sum`, `product`, `Option::unwrap_or_default`, `Ord::clamp` and the `Saturating` and `Wrapping` types. No rule changed.

- **Added:** `benches/matcher.rs` (criterion 0.8, a dev dependency only): name folding, transliteration, Soundex, nicknames, partial dates, postcodes, phone numbers, the national number and IHI checks, one comparison in six shapes, and one record scored against 1, 50 and 1,000 candidates. `cargo bench --bench matcher -- --test` runs each once (the `matcher-bench` gate). No library code changed.
- **Not done / not verified:** numbers are from one laptop run (`BENCHMARKS.md`); no stored baseline, so a regression shows only against criterion's last local run.

## [0.8.0] - 2026-11-13

- **Breaking:** the national health number is no longer named for one country's health service. The module `nhs` is `national_number`; `NHS_NUMBER_SYSTEM`, `is_valid_nhs_number` and `is_placeholder_nhs_number` are `NATIONAL_NUMBER_SYSTEM`, `is_valid_national_number` and `is_placeholder_national_number`. The conflict codes `different_nhs_numbers`, `same_nhs_different_birth_dates` and `same_nhs_different_names` are `different_national_numbers`, `same_national_number_different_birth_dates` and `same_national_number_different_names` (the enum variants follow), and their English messages and the `deterministic` reason say "national health number". A client that reads the old codes must change with this version.
- **Unchanged:** every rule. The check (ten digits, modulus 11, no repeated-digit placeholder), what a shared or a different number decides, and the identifier system URI that records carry, which `NATIONAL_NUMBER_SYSTEM` still holds, so existing records are recognised as before.
- **Not done / not verified:** this version is not published, so the service still uses 0.7.0 and still sends the old codes. Earlier entries below keep the old names, as they were.

## [0.7.0] - 2026-11-05

- **Added:** `Patient.death_date` and `Weights.death_date` (0.05), weak match evidence decided as OQ-BV3. Counted only when both records carry one. Omitted from JSON when absent, and defaults to absent, so existing records score as before.
- **Breaking:** a `Patient` or `Weights` struct literal must name the new field or use `..Default::default()`.
- **Not done / not verified:** the weight is a guess, like the others, and has not been tried on real data. Two people who die on one day, such as in one accident, gain a little score from it, and a shared date can raise a pair over `auto_link_threshold` when the guards already pass. Nothing has been reviewed by a clinician. The service does not use this field yet, and it must never accept it from a client: it should come only from a standing death assertion.

## [0.6.0] - 2026-11-04

- **Added:** `Patient.temporary_identity` and the conflict code `temporary_identity` (TT-1, hazard H-047). If either record has the flag, names and birth dates are withheld and `AutoLink` is impossible. Omitted from JSON when false, and defaults to false, so existing records read as before.
- **Breaking:** a `Patient` struct literal must name the new field or use `..Patient::default()`, and an exhaustive match on `ConflictCode` needs the new variant.
- **Not done / not verified:** the flag must be set by a person; the matcher does not detect a temporary name. Nothing in FHIR carries it. No clinician has reviewed the rule. The service does not use this release yet.

## [0.5.0] - 2026-10-31

- **Added:** an opt-in Australian IHI rule (OS-10, step c). `MatchConfig::use_ihi` (default `false`, `#[serde(default)]`, so a saved config still loads) makes a shared valid IHI (system `http://ns.electronichealth.net.au/id/hi/ihi/1.0`; sixteen digits, prefix `800360`, Luhn) decide as a shared NHS number does, with the same guards; two different valid IHIs give `NonMatch`. New `ihi` module (`is_valid_ihi`, `IHI_SYSTEM`) and three new `ConflictCode` variants, `different_ihis`, `same_ihi_different_birth_dates`, `same_ihi_different_names`. The default behaviour is unchanged: every existing test passes untouched.
- **Changed:** the NHS lookup is now one helper shared with the IHI. A clash on either number forbids a link even when the other number is shared.
- **Not done / not verified:** the IHI rule is not enabled by any pack yet; the check was tested against numbers the tests complete themselves, not against an official test IHI; the prefix and Luhn rule come from the plan's sourced note and were not re-read against the Digital Health specification for this release; `ConflictCode` has new variants, so a caller that matches exhaustively must handle them (a semver-minor break for such a caller, which is why this is 0.5.0).

## [0.4.0] - 2026-10-26

- **Changed:** a shared valid NHS number no longer links automatically when the given name, family name or birth date is absent on either record: the pair goes to `Review` with a `FieldUnavailable` conflict per missing field, as for every other pair (CQ-37). A fully present agreeing pair still links, and a family name that differs (marriage) with everything else present still links. Behaviour change for any caller that relied on a bare number linking.

## [0.3.0] - 2026-10-25

- **Changed:** a family name of several parts is compared part by part; `Smith-Jones` no longer scores as a close
  match to `Smithson` (CQ-19).
- **Changed:** a given name on the longer list that nothing on the shorter list matches blocks `AutoLink` (conflict
  "one record has a given name the other lacks"); the score is unchanged, so such a pair goes to Review (CQ-19).

- **Changed:** names are also compared transliterated (`Müller`/`Mueller`, `José`/`Jose`); the better score is kept, so a
  similarity can rise but never fall. `normalize::transliterate` is public (CQ-19).
- **Changed:** given and family names that match each other's boxes (not as written) score at 0.9 of that similarity and
  block `AutoLink` with the conflict "given and family names appear swapped" (CQ-19).
- **Fixed:** `fold_name` keeps combining marks that follow a letter; a virama or similar mark used to turn into a space and
  split an Indic name into fragments (CQ-19).
- **Added:** `ConflictCode`, `GuardField` and `MatchResult.conflict_codes` (serde default empty): each conflict as a stable code
  with its numbers, in the order of the unchanged English `conflicts` (CQ-19).
- **Added:** `normalize::is_placeholder_name` and `is_usable_name`: a placeholder name part (`Unknown`, `UNK-001`) is absent evidence in every name rule, so unidentified patients never auto-link (EC-2, first slice).
- **Added:** `MatchResult.phonetic_match` (serde default false) and `normalize::soundex`; a sound-alike pair with the same
  birth date that would be `NonMatch` goes to Review. The score is unchanged (CQ-19).
- **Added:** a built-in table of English nicknames; a nickname and its formal name score 0.8 and cannot auto-link on the
  name alone. `normalize::are_nicknames` is public (CQ-19).
- **Changed:** the postcode field, and the telecom field unless an email address is shared, count at half weight as household
  evidence; `FieldScore.weight` shows the weight used. Identical records still score 1.0 (CQ-19).
- **Changed:** phone numbers are compared in E.164 form, and a number under 7 digits is absent (CQ-19). `MatchConfig` gains
  `default_calling_code` (44; `serde` default, so older JSON still loads) and `ConfigError::InvalidCallingCode`;
  `normalize::normalize_phone` is public.
- **Added:** `MatchConfig::validate()`, `ConfigError` and `MatchingEngine::try_new` (CQ-19). `new` is unchanged.

## [0.2.0] - 2026-10-21

Patient-safety fixes to matching. Behaviour changes, so pairs scored by 0.1.0 may score differently. See the
[repository changelog](../CHANGELOG.md) entries CQ-1 to CQ-5 for tests and what is not done.

- **Changed:** `compare` is symmetric when both given-name lists have the same length; it averages both ways and keeps
  the lower (CQ-1).
- **Changed:** `is_valid_nhs_number` rejects repeated-digit placeholders (`0000000000` … `9999999999`) (CQ-2).
- **Added:** `is_placeholder_nhs_number` (CQ-2).
- **Changed:** a shared NHS number goes to Review when both names disagree (CQ-2), or when the full birth dates differ
  at all (CQ-3).
- **Changed:** birth-date typo credit needs a one-digit slip or an adjacent swap (CQ-4).
- **Changed:** impossible calendar dates are absent (CQ-4).
- **Changed:** given-name tokens that fold to nothing are absent (CQ-5).

## [0.1.0] - 2026-10-20

Scaffold. See the [repository changelog](../CHANGELOG.md) for what was and was not done.
