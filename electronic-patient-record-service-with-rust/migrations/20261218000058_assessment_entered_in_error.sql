-- Migration: an assessment can be marked entered in error (WL-3, H-052). Its answers are never changed: the mark is a second
-- version that repeats them, with who, when and why, and a correct assessment is recorded anew. The rows there are stand
-- as recorded, and the triggers that refuse `UPDATE`, `DELETE` and `TRUNCATE` stay.

ALTER TABLE assessment_versions
             ADD COLUMN state TEXT NOT NULL DEFAULT 'recorded' CHECK (state IN ('recorded', 'entered-in-error')),
             ADD COLUMN reason TEXT,
             ADD CONSTRAINT assessment_versions_reason CHECK ((reason IS NOT NULL) = (state = 'entered-in-error'));

CREATE OR REPLACE VIEW assessment_current AS
             SELECT v.assessment_id, v.version, v.patient_id, v.recorded_at, v.author, v.form_id, v.form_version, v.body,
                    v.state, v.reason
             FROM assessment_versions v
             WHERE NOT EXISTS (
                 SELECT 1 FROM assessment_versions n
                 WHERE n.assessment_id = v.assessment_id AND n.version > v.version
             );
