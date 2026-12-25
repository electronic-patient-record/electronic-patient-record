-- AC-11 data check: given names an HL7 message took off a record. Before 2026-12-18 (AC-5, H-021) a message with a family
-- name only erased the given names held, and one with the first given name only erased the middle name. Before 2026-12-25
-- (MN-5) one with the middle name only erased the first. One row per version written by a feed whose first name lost given
-- names and gained none; `given_now` is what the record holds today, so a row already put right can be told apart. A sender
-- may have dropped a name on purpose. **Not listed:** a version that lost one name and changed another.
--
-- Read only: it changes nothing. Run it in a read-only session, as operations/data-checks/README.md shows. The rows name
-- patients: keep them as you keep the record. The record is append-only: a correction is made through the application.
WITH named AS (
  SELECT v.patient_id, v.version, v.recorded_at, v.author, v.reason, v.drill,
         v.body->'names'->0->>'family' AS family,
         ARRAY(
           SELECT g.value FROM jsonb_array_elements_text(
             CASE WHEN jsonb_typeof(v.body->'names'->0->'given') = 'array'
                  THEN v.body->'names'->0->'given' ELSE '[]'::jsonb END
           ) WITH ORDINALITY AS g(value, n) ORDER BY g.n
         ) AS given
  FROM patient_versions v
)
SELECT cur.patient_id, cur.version, cur.recorded_at, cur.author, cur.reason,
       prev.family AS family_before, cur.family AS family_after,
       prev.given AS given_before, cur.given AS given_after, latest.given AS given_now
FROM named cur
JOIN named prev ON prev.patient_id = cur.patient_id AND prev.version = cur.version - 1
JOIN patient_current c ON c.patient_id = cur.patient_id
JOIN named latest ON latest.patient_id = c.patient_id AND latest.version = c.version
WHERE cur.reason LIKE 'HL7 ADT %'
  AND cur.drill = false
  AND cardinality(cur.given) < cardinality(prev.given)
  AND cur.given <@ prev.given
ORDER BY cur.recorded_at, cur.patient_id, cur.version
