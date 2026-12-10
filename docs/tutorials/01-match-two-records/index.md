# Tutorial 1: match two records

Patient matching assesses whether two records describe the same person. This project's matcher is a small Rust
library that gives a decision and the reasons for it. In this tutorial you run it on the example files in this folder.

**Not for clinical use.** The people in the files are made up, and the national numbers are in the 999 range, which is
reserved for testing and never issued. The matcher's thresholds have not been validated on any real data.

Run as written on 2026-12-10, matcher source after 0.10.0. A test
(`electronic-patient-record-matcher-with-rust/tests/main/tutorial.rs`) fails if these files stop giving the decisions
this page states.

## Step 1: get the code

You need [Git](https://git-scm.com/) and [Rust](https://rustup.rs/). The repository pins the Rust version, and
`rustup` installs it on first use.

```sh
git clone https://github.com/electronic-patient-record/electronic-patient-record.git
cd electronic-patient-record/electronic-patient-record-matcher-with-rust
```

## Step 2: look at two records

[`a.json`](a.json) is one record:

```json
{"names":[{"family":"Rivers","given":["Morgan"]}],"birth_date":"1980-02-14"}
```

[`b.json`](b.json) is the same, with a typing error in the given name (`Morgen`).

## Step 3: run the matcher

```sh
cargo run -- ../docs/tutorials/01-match-two-records/a.json ../docs/tutorials/01-match-two-records/b.json
```

The output, shortened:

```json
{
  "score": 0.98,
  "decision": "review",
  "fields": [
    { "field": "family_name", "similarity": 1.0, "weight": 0.25, "note": "similarity 1.00" },
    { "field": "given_name", "similarity": 0.93, "weight": 0.2, "note": "similarity 0.93" },
    { "field": "birth_date", "similarity": 1.0, "weight": 0.3, "note": "similarity 1.00" },
    { "field": "sex", "similarity": null, "weight": 0.05, "note": "sex unknown on one or both records" }
  ],
  "conflicts": ["no verified identifier is shared, so a person must decide"],
  "conflict_codes": [{ "code": "no_shared_identifier" }]
}
```

Three things to read:

- **The decision is `review`, although the score is 0.98.** A name and a birth date are never enough to link two
  records automatically: twins, and a parent and child with one name, look the same. A person decides.
- **`sex` is `null`, not 0.** It is missing from both records, so it is absent evidence and is left out of the
  score. Missing never counts as agreement or as disagreement.
- **Every reason has a sentence and a stable code.** The sentence is for a person; `conflict_codes` is for software.

## Step 4: a missing birth date

[`c.json`](c.json) is `b.json` without the birth date.

```sh
cargo run -- ../docs/tutorials/01-match-two-records/a.json ../docs/tutorials/01-match-two-records/c.json
```

The decision is still `review`, and `conflicts` now has three reasons:

```text
birth date not available to confirm the link
only 50% of the evidence is present
no verified identifier is shared, so a person must decide
```

## Step 5: a shared national number

[`a-numbered.json`](a-numbered.json) and [`b-numbered.json`](b-numbered.json) are `a.json` and `b.json`, each with
the same national health number (`9991000003`, which passes the number's check digit).

```sh
cargo run -- ../docs/tutorials/01-match-two-records/a-numbered.json ../docs/tutorials/01-match-two-records/b-numbered.json
```

The decision is `auto_link`, and `deterministic` says why: `shared verified national health number`. The number
alone is not enough: the names and the birth date must also agree. Remove the birth date from one file and the
decision goes back to `review`.

## Step 6: two different national numbers

[`d-numbered.json`](d-numbered.json) is `a-numbered.json` with a different valid number.

```sh
cargo run -- ../docs/tutorials/01-match-two-records/a-numbered.json ../docs/tutorials/01-match-two-records/d-numbered.json
```

The decision is `non_match`, with the reason `different verified national health numbers`, although every name and
date agrees. Two different verified numbers are treated as two people.

## Step 7: run the tests

```sh
cargo test
```

## What this did not show

- The matcher compares two records you give it. Searching a database for candidates is the service's job.
- Nothing here was checked by a clinician, and no real data has been used to set the thresholds (0.92 to link, 0.75
  to review).
- The national number rules are the English and Welsh NHS number's. Other countries' identifiers are mostly not built;
  see the [matcher's specification](../../../electronic-patient-record-matcher-with-rust/spec/index.md).

Next: [Tutorial 2: run the record on your machine](../02-run-the-record/index.md).
