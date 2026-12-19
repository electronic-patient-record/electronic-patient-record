-- SM-3 report: the identity measures M-01 and M-02 of `governance/clinical-safety/measures.csv`, and M-03 as far as
-- it can be known. The last 12 months for merges; the queues as they are now. One row per figure. It names nobody.
--
-- A figure that cannot be given is NULL with the reason in `no_figure_because`, and never zero. A zero is a true zero.
-- Small numbers are NOT withheld, unlike `referral-steps.sql`: one wrong merge is the whole point. So the output is for
-- the people who answer for safety at the site, and is not published.
--
-- Read only: it changes nothing. Run it in a read-only session, as operations/reports/README.md shows. Drill records are
-- left out of the merges and the patients.
WITH drills AS (
  SELECT patient_id FROM patient_versions WHERE version = 1 AND drill
), queues AS (
  SELECT 1 AS place, 'referral-queue' AS queue, u.received_at
  FROM referral_unmatched u
  WHERE NOT EXISTS (SELECT 1 FROM referral_unmatched_clearances c WHERE c.unmatched_id = u.unmatched_id)
  UNION ALL
  SELECT 2, 'feed-queue', f.received_at
  FROM feed_refusals f
  WHERE NOT EXISTS (SELECT 1 FROM feed_refusal_resolutions r WHERE r.refusal_id = f.refusal_id)
), waiting AS (
  SELECT q.place, q.queue, count(w.received_at) AS n,
         percentile_cont(0.5) WITHIN GROUP (ORDER BY extract(epoch FROM now() - w.received_at) / 3600) AS median_hours,
         max(extract(epoch FROM now() - w.received_at)) / 3600 AS oldest_hours
  FROM (VALUES (1, 'referral-queue'), (2, 'feed-queue')) AS q(place, queue)
  LEFT JOIN queues w ON w.queue = q.queue
  GROUP BY q.place, q.queue
), links AS (
  SELECT l.link_id, l.version, l.status, l.recorded_at
  FROM patient_link_versions l
  WHERE NOT EXISTS (
    SELECT 1 FROM drills d WHERE d.patient_id IN (l.source_patient_id, l.target_patient_id)
  )
), merges AS (
  SELECT link_id, recorded_at,
         EXISTS (SELECT 1 FROM links u WHERE u.link_id = m.link_id AND u.version > m.version AND u.status = 'reversed')
           AS undone
  FROM links m
  WHERE m.status = 'active' AND m.recorded_at >= now() - interval '12 months'
), facts AS (
  SELECT (SELECT count(*) FROM merges) AS merged,
         (SELECT count(*) FROM merges WHERE undone) AS undone,
         (SELECT count(*) FROM links WHERE status = 'reversed' AND recorded_at >= now() - interval '12 months') AS unmerges,
         (SELECT count(*) FROM patient_versions v WHERE v.version = 1 AND NOT v.drill) AS patients
), figures(position, measure, figure, value, unit, no_figure_because) AS (
  SELECT place * 10 + 1, 'M-01', queue || ': waiting', n::numeric, 'items', NULL::text FROM waiting
  UNION ALL
  SELECT place * 10 + 2, 'M-01', queue || ': median age', round(median_hours::numeric), 'hours',
         CASE WHEN n = 0 THEN 'nothing is waiting' END FROM waiting
  UNION ALL
  SELECT place * 10 + 3, 'M-01', queue || ': oldest age', round(oldest_hours::numeric), 'hours',
         CASE WHEN n = 0 THEN 'nothing is waiting' END FROM waiting
  UNION ALL
  SELECT place * 10 + 4, 'M-01', queue || ': past the local limit', NULL, 'items',
         'no data: the limit is a setting of the service and is not in the database' FROM waiting
  UNION ALL
  SELECT 41, 'M-02', 'merges', merged, 'merges', NULL FROM facts
  UNION ALL
  SELECT 42, 'M-02', 'merges for each 1000 patient records', round(merged * 1000.0 / NULLIF(patients, 0), 1), 'merges',
         CASE WHEN patients = 0 THEN 'there are no patient records' END FROM facts
  UNION ALL
  SELECT 43, 'M-02', 'unmerges', unmerges, 'unmerges', NULL FROM facts
  UNION ALL
  SELECT 44, 'M-02', 'of those merges, undone since', round(undone * 100.0 / NULLIF(merged, 0), 1), 'percent',
         CASE WHEN merged = 0 THEN 'there were no merges' END FROM facts
  UNION ALL
  SELECT 45, 'M-02', 'records later found to be two people', NULL, 'records',
         'no data: an unmerge keeps its reason in words, and nothing counts which were two people'
  UNION ALL
  SELECT 51, 'M-03', 'duplicates found after both records existed', NULL, 'pairs',
         'no data: nothing compares the stored records with each other; a merge shows only the ones a person found'
)
SELECT measure, figure, value, unit, no_figure_because FROM figures ORDER BY position
