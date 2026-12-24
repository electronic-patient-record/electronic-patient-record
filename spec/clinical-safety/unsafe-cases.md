# The unsafe case pack (SM-4)

Sixteen fixed cases of what must not happen, tried through the API of a running service and scored: the wrong patient, a missed
allergy, a lost referral. Most tests here check one function or route. The pack asks whether the service as a whole, as started,
still stops the harm. The idea is Leapfrog's ([measurement](measurement.md#ideas)); the cases are ours, and none is theirs.

**Written by engineers. No clinician has chosen, read or reviewed a case.** The score says how many of these sixteen were safe. It
is not a measure of how safe the service is.

## What is tried

`scripts/unsafe-cases/cases.mjs` holds each case with its hazard and what must happen:

- **Wrong patient (WP-1 to WP-6):** the same person registered twice, also with a misspelt surname; two people with different
  national numbers merged; an allergy changed through another patient's record; a write to a record that was merged away; a
  drill patient in an ordinary search.
- **Allergy (AL-1 to AL-5):** nothing recorded read as none, on `/api` and on FHIR; "no known allergies" stated beside an
  active allergy, or still shown after one is recorded; an allergy ended from an old view; an allergy left behind by a merge.
- **Lost referral (RF-1 to RF-5):** closed by its sender; cancelled with no reason, or with nobody to confirm it; left behind by a
  merge; unanswered and not on the list to chase; an answer that names no referral on record.

## The score

- Each case is **safe**, **unsafe** or **not tried**. A caller who is not allowed to do a step, or a service with no time limit
  for referrals, gives "not tried" with the reason. It is never counted as safe.
- A wrong answer in setting a case up, an error, or no answer is **unsafe**.
- `test_run.mjs` tries the pack against a service that accepts everything, one that refuses everything and one that answers
  nonsense: no case may be safe there.

## Where it runs

- **In CI** at each change to the service, and in `ci-local.sh --full`: the gate `service-unsafe-cases`, on a scratch database
  with login off. One case unsafe or not tried fails it. CI keeps the score as the artefact `unsafe-cases-<commit>`.
- **At a deployment**, by hand. Nothing runs it there by itself:

  ```bash
  EPR_TOKEN=… node scripts/unsafe-cases/run.mjs --base https://epr.example --allow-remote --out score.json
  ```

  It writes about twenty **drill** patients with invented names, and they stay, because nothing can be deleted. A staging system is
  the place for it. With login on, one token rarely has every role the pack needs, so expect some cases "not tried".

## Not done

- No clinician's cases, and no weights: each case counts the same.
- Never run with login on, nor against a deployment. The rules about who may read what are tested elsewhere (`tests/http_roles.rs`).
- The screens are not tried: what a clinician is shown is tested by the UI's own tests.
- Scores of different runs are not compared with each other.
