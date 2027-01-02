# Release checklist

**NOT FOR CLINICAL USE.** What a person does before and after a tag. The release workflow
([`release.yml`](../../.github/workflows/release.yml)) does the building and publishing. No release has been made with this
list. See also [when a release is bad](bad-release.md) and [a release by hand](by-hand.md).

## Before the tag

1. CI passed on the commit.
2. The changelogs have an entry for the version, with what was not done or not tested. `scripts/release-notes.sh` fails without.
3. The migrations in it were read. A release with one cannot be undone by going back, so its notes say that it holds one.
4. The [hazard log](../../governance/clinical-safety/hazard-log.csv) covers every clinical change in it, and the notes name the
   hazards that changed. The Clinical Safety Officer decides whether it may be used with patients, and nobody has been named.
5. The notes for trainers are written (below), from the same changelog entries.
6. A new version of the matcher in the service needs a new version of the domain crate too, whose types hold the matcher's. Before
   `cargo publish`, package the service (`cargo package --no-verify`) and compare the lock file in it with the one in the source:
   only the domain crate's source and the tools of the tests may differ, and there is one matcher.

## Notes for trainers

A trainer needs to know which lesson is now wrong. A changelog is written for people who change the software, so each release
also has one short page for those who teach it. Leave out what no user can see. Name every role below: a role with nothing
new says "nothing changed", so that silence is not taken for it.

```markdown
# Version X.Y.Z: what changed for people who use it

**Before anyone uses it:** what must be taught first, or "nothing".

## <role>
| What changed | Where | What they did before | What they do now | Lesson or page to change |
|---|---|---|---|---|

## Looks the same and behaves differently
What a trained person would get wrong by doing what they did last week. Never leave this section out; say "nothing" if so.

## Known defects, and what to do instead

## Words that changed on the screen, in each language
Which translations nobody who speaks the language has read.
```

The roles are those of [who may read what](../../electronic-patient-record-service-with-rust/who-may-read.md): clinician, nurse,
pharmacist, allied health professional, receptionist, clinical administrator, vaccinator, on-duty clinician, auditor, the
safety officers, and the patient and proxy. The person who writes the page opens each changed screen and does not work from
the changelog alone.

## After the tag

1. The images, checksums and attestations are there, and the image starts by its digest.
2. The trainers' page is sent to those who teach, before the release is put in front of users.
3. The teaching copy of the service is on the new version before lessons are given again.

## Not done

Training notes exist for [0.7.0](training-0.7.0.md), [0.8.0](training-0.8.0.md), [0.9.0](training-0.9.0.md), [0.10.0](training-0.10.0.md) and [0.10.1](training-0.10.1.md).
There is no trainer to send them to and no teaching copy kept up to date. Nothing checks that a trainers' page was written.
