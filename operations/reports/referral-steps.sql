-- XP-14 report: how long referrals stay in each step, which are still open and where, how they ended, and how many were
-- completed with no appointment booked. Referrals sent in the last 12 months. It names nobody and no service.
--
-- Counts are of referrals. One made up of fewer than 11 patients is withheld, with the reason, and never shown as zero; a
-- true zero is 0. Others are rounded to 5. These are the rules of `electronic-patient-record-domain/src/aggregates.rs`,
-- and the test holds the two together. Times are whole hours and leave out nothing: a referral still in a step is not in
-- `left-step`, so read that beside `open-in-step`, or the slow ones are missed.
--
-- Read only: it changes nothing. Run it in a read-only session, as operations/reports/README.md shows. Drill records are
-- left out. A step starts when it was written, or, for a request typed later, when it was made (CA-9).
WITH words(step, position, ends) AS (
  VALUES ('requested', 1, false), ('information-requested', 2, false), ('accepted', 3, false), ('deferred', 4, false),
         ('appointment-booked', 5, false), ('no-show', 6, false), ('interim-report', 7, false),
         ('cancel-requested', 8, false), ('completed', 9, true), ('declined', 10, true), ('cancelled', 11, true),
         ('redirected', 12, true)
), versions AS (
  SELECT v.referral_id, v.patient_id, v.version, v.state,
         CASE WHEN v.version = 1
              THEN LEAST(v.recorded_at, (v.body->'late_entry'->>'occurred_at')::timestamptz)
              ELSE v.recorded_at END AS began,
         LAG(v.state) OVER (PARTITION BY v.referral_id ORDER BY v.version) AS before
  FROM referral_versions v
  WHERE NOT EXISTS (
    SELECT 1 FROM patient_versions p WHERE p.patient_id = v.patient_id AND p.version = 1 AND p.drill
  )
), sent AS (
  SELECT referral_id FROM versions WHERE version = 1 AND began >= now() - interval '12 months'
), visits AS (
  -- A second interim note is the same step going on, so a visit starts only where the state changes.
  SELECT v.referral_id, v.patient_id, v.state, v.began,
         LEAD(v.began) OVER (PARTITION BY v.referral_id ORDER BY v.version) AS ended
  FROM versions v
  JOIN sent USING (referral_id)
  WHERE v.before IS DISTINCT FROM v.state
), finished AS (
  -- Two visits to one step are one referral, with the time of both.
  SELECT referral_id, patient_id, state, sum(extract(epoch FROM ended - began)) / 3600 AS hours
  FROM visits WHERE ended IS NOT NULL GROUP BY referral_id, patient_id, state
), latest AS (
  SELECT referral_id, patient_id, state, extract(epoch FROM now() - began) / 3600 AS hours
  FROM visits WHERE ended IS NULL
), counted AS (
  SELECT 1 AS part, 'left-step' AS measure, w.step, w.position, count(f.referral_id) AS n,
         count(DISTINCT f.patient_id) AS people,
         percentile_cont(0.5) WITHIN GROUP (ORDER BY f.hours) AS median,
         percentile_cont(0.9) WITHIN GROUP (ORDER BY f.hours) AS ninetieth
  FROM words w LEFT JOIN finished f ON f.state = w.step
  WHERE NOT w.ends GROUP BY w.step, w.position
  UNION ALL
  SELECT 2, 'open-in-step', w.step, w.position, count(l.referral_id), count(DISTINCT l.patient_id),
         percentile_cont(0.5) WITHIN GROUP (ORDER BY l.hours), percentile_cont(0.9) WITHIN GROUP (ORDER BY l.hours)
  FROM words w LEFT JOIN latest l ON l.state = w.step
  WHERE NOT w.ends GROUP BY w.step, w.position
  UNION ALL
  SELECT 3, 'ended', w.step, w.position, count(l.referral_id), count(DISTINCT l.patient_id), NULL, NULL
  FROM words w LEFT JOIN latest l ON l.state = w.step
  WHERE w.ends GROUP BY w.step, w.position
  UNION ALL
  SELECT 4, 'completed-by-route', r.route, r.position, count(c.referral_id), count(DISTINCT c.patient_id), NULL, NULL
  FROM (VALUES ('with-appointment', 1, true), ('no-appointment', 2, false)) AS r(route, position, booked)
  LEFT JOIN (
    SELECT l.referral_id, l.patient_id,
           EXISTS (SELECT 1 FROM visits v WHERE v.referral_id = l.referral_id AND v.state = 'appointment-booked') AS booked
    FROM latest l WHERE l.state = 'completed'
  ) c ON c.booked = r.booked
  GROUP BY r.route, r.position
), judged AS (
  SELECT c.*, n > 0 AND people < 11 AS small,
         -- The two routes add up to the completed ones, so one that is withheld takes the other with it.
         part = 4 AND bool_or(n > 0 AND people < 11) OVER (PARTITION BY part) AS beside_small
  FROM counted c
)
SELECT measure, step,
       CASE WHEN small OR beside_small THEN NULL ELSE (n + 2) / 5 * 5 END AS referrals,
       CASE WHEN small OR beside_small THEN NULL ELSE round(median)::bigint END AS median_hours,
       CASE WHEN small OR beside_small THEN NULL ELSE round(ninetieth)::bigint END AS ninetieth_centile_hours,
       CASE WHEN small THEN 'suppressed: a small number could identify a person'
            WHEN beside_small
            THEN 'suppressed: shown, it would let a suppressed count be worked out from the total'
       END AS reason
FROM judged
ORDER BY part, position
