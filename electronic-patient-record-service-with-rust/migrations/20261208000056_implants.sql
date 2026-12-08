-- Migration: an implantable device in a patient (OM-8, spec/openemr): what it is, its UDI where known, where it is, when
-- it went in and came out, its MRI safety as recorded, and where that is known from. Append-only versions: a removal or an
-- MRI status found later is a new version; entered in error is a state that ends changes. Triggers refuse `UPDATE`,
-- `DELETE` and `TRUNCATE`.

CREATE TABLE implant_versions (
                implant_id UUID NOT NULL,
                version INTEGER NOT NULL CHECK (version >= 1),
                patient_id UUID NOT NULL,
                recorded_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
                author TEXT NOT NULL,
                reason TEXT,
                state TEXT NOT NULL CHECK (state IN ('stands', 'entered-in-error')),
                mri TEXT NOT NULL CHECK (mri IN ('safe', 'conditional', 'unsafe', 'not-known')),
                body JSONB NOT NULL,
                PRIMARY KEY (implant_id, version),
                CONSTRAINT implant_versions_reason CHECK (state = 'stands' OR reason IS NOT NULL)
            );

CREATE INDEX implant_versions_patient ON implant_versions (patient_id);

CREATE VIEW implant_current AS
             SELECT DISTINCT ON (implant_id) implant_id, version, patient_id, recorded_at, author, reason, state, mri, body
             FROM implant_versions ORDER BY implant_id, version DESC;

CREATE FUNCTION implant_versions_immutable() RETURNS trigger AS $$
             BEGIN
               RAISE EXCEPTION 'implant_versions is append-only';
             END;
             $$ LANGUAGE plpgsql;

CREATE TRIGGER implant_versions_no_change BEFORE UPDATE OR DELETE ON implant_versions
             FOR EACH ROW EXECUTE FUNCTION implant_versions_immutable();

CREATE TRIGGER implant_versions_no_truncate BEFORE TRUNCATE ON implant_versions
             FOR EACH STATEMENT EXECUTE FUNCTION implant_versions_immutable();
