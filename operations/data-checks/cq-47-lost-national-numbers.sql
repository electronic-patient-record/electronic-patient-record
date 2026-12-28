-- CQ-47 data check: versions that lost one of several national health numbers or removed the last one.
-- A single number replaced by another is a possible correction and is excluded.
-- Before 2026-12-04 (H-085) an edit wrote the first national number over every one
-- ([X, mrn, Y] became [X, mrn, X]), blanking the field removed them all, and the HL7 feed replaced them by system
-- ([X, Y] became [X]). Each row is a version to review, not proof of harm: a person may have removed a number on
-- purpose. Numbers are compared as digits, so "943 476 5919" and "9434765919" are the same number.
--
-- Read only: it changes nothing. Run it in a read-only session, as operations/data-checks/README.md shows.
-- The record is append-only: a number wrongly removed is put back by a new edit with a reason, never by changing
-- a row here.
WITH numbers AS (
  SELECT v.patient_id, v.version, v.recorded_at, v.author, v.reason,
         ARRAY(
           SELECT DISTINCT regexp_replace(i->>'value', '[^0-9]', '', 'g')
           FROM jsonb_array_elements(COALESCE(v.body->'identifiers', '[]'::jsonb)) AS i
           WHERE i->>'system' = 'https://fhir.nhs.uk/Id/nhs-number'
         ) AS held
  FROM patient_versions v
)
SELECT cur.patient_id, cur.version, cur.recorded_at, cur.author, cur.reason,
       prev.held AS numbers_before,
       cur.held AS numbers_after,
       ARRAY(SELECT unnest(prev.held) EXCEPT SELECT unnest(cur.held) ORDER BY 1) AS lost
FROM numbers cur
JOIN numbers prev ON prev.patient_id = cur.patient_id AND prev.version = cur.version - 1
WHERE (cardinality(prev.held) > 1 OR cardinality(cur.held) = 0)
  AND NOT prev.held <@ cur.held
ORDER BY cur.recorded_at, cur.patient_id, cur.version
