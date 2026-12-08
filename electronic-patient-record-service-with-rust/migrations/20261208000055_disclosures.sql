-- Migration: a disclosure of a patient's information to a body outside the organisation (OM-4, spec/openemr; DR-9's
-- compelled disclosures, spec/patient-refusal-of-disclosure-of-records): what, to whom, why, the basis, whether the law
-- compelled it, who decided, and whether the patient was told or why not, with a day to review that.
-- Append-only: a later version records that the patient was told, or marks one entered in error with who and why.
-- Triggers refuse `UPDATE`, `DELETE` and `TRUNCATE`. The patient reads only those they were told about.

CREATE TABLE disclosure_versions (
                disclosure_id UUID NOT NULL,
                version INTEGER NOT NULL CHECK (version >= 1),
                patient_id UUID NOT NULL,
                recorded_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
                author TEXT NOT NULL,
                reason TEXT,
                state TEXT NOT NULL CHECK (state IN ('recorded', 'entered-in-error')),
                basis TEXT NOT NULL CHECK (basis IN ('consent', 'law', 'court-order', 'vital-interests', 'public-interest')),
                told TEXT NOT NULL CHECK (told IN ('yes', 'no', 'not-yet')),
                body JSONB NOT NULL,
                PRIMARY KEY (disclosure_id, version),
                CONSTRAINT disclosure_versions_reason CHECK ((reason IS NOT NULL) = (state = 'entered-in-error'))
            );

CREATE INDEX disclosure_versions_patient ON disclosure_versions (patient_id);

CREATE VIEW disclosure_current AS
             SELECT DISTINCT ON (disclosure_id) disclosure_id, version, patient_id, recorded_at, author, reason, state,
                    basis, told, body
             FROM disclosure_versions ORDER BY disclosure_id, version DESC;

CREATE FUNCTION disclosure_versions_immutable() RETURNS trigger AS $$
             BEGIN
               RAISE EXCEPTION 'disclosure_versions is append-only';
             END;
             $$ LANGUAGE plpgsql;

CREATE TRIGGER disclosure_versions_no_change BEFORE UPDATE OR DELETE ON disclosure_versions
             FOR EACH ROW EXECUTE FUNCTION disclosure_versions_immutable();

CREATE TRIGGER disclosure_versions_no_truncate BEFORE TRUNCATE ON disclosure_versions
             FOR EACH STATEMENT EXECUTE FUNCTION disclosure_versions_immutable();
