-- H-021 data check: patients who hold a word such as UNKNOWN, zeros only or a sign in place of a sender's number. Before
-- 2026-12-25 the HL7 feed took such a word for a number, so the second person sent with it was written over the first. One
-- row per patient and word, those with the most family names first: `family_names` counts the first names of every version
-- by family name, so more than one may be several people written over each other, or one person whose name changed. The
-- words are those of `NO_NUMBER` in src/interop/hl7_adt.rs. Records merged away and drill records are left out.
--
-- Read only: it changes nothing. Run it in a read-only session, as operations/data-checks/README.md shows. The rows name
-- patients: keep them as you keep the record. The record is append-only: a correction is made through the application.
WITH held AS (
  SELECT c.patient_id, i ->> 'system' AS system, i ->> 'value' AS value,
         regexp_replace(upper(i ->> 'value'), '[^[:alnum:]]', '', 'g') AS said
  FROM patient_current c
  CROSS JOIN LATERAL jsonb_array_elements(COALESCE(c.body -> 'identifiers', '[]'::jsonb)) AS i
  WHERE c.drill = false
    AND NOT EXISTS (
      SELECT 1 FROM patient_link_current l WHERE l.source_patient_id = c.patient_id AND l.status = 'active'
    )
)
SELECT h.system || '|' || h.value AS identifier, h.patient_id, count(*) AS versions,
       count(DISTINCT lower(v.body #>> '{names,0,family}')) AS family_names,
       count(*) FILTER (WHERE v.reason LIKE 'HL7 ADT %') AS versions_by_feed,
       min(v.recorded_at) AS first_recorded, max(v.recorded_at) AS last_changed
FROM held h
JOIN patient_versions v ON v.patient_id = h.patient_id
WHERE h.said ~ '^0*$'
   OR h.said IN ('ANONYMOUS', 'NA', 'NEW', 'NIL', 'NONE', 'NOTAPPLICABLE', 'NOTAVAILABLE', 'NOTKNOWN', 'NOTRECORDED',
                 'NULL', 'PENDING', 'TBA', 'TBC', 'TBD', 'TEMP', 'UNIDENTIFIED', 'UNK', 'UNKNOWN')
GROUP BY h.system, h.value, h.patient_id
ORDER BY family_names DESC, h.system, h.value, h.patient_id
