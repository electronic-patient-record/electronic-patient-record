-- Migration (AD-12): seven more `*_current` views as an anti-join, as 20261021000011 did for the first four.
--
-- They were written with `DISTINCT ON` the entry's id, under which Postgres cannot push a `patient_id` filter down: each
-- read of one patient's chart built the current version of every patient's entries. The columns and the rows are the same.
-- `tests/current_views.rs` compares them with the old definition, and finds any later view written the old way.
--
-- The index is for a patient's sign-offs, which had none. No row is changed.

CREATE OR REPLACE VIEW treatment_refusal_current AS
             SELECT v.refusal_id, v.version, v.patient_id, v.recorded_at, v.author, v.reason, v.state, v.kind, v.identity, v.body
             FROM treatment_refusal_versions v
             WHERE NOT EXISTS (
                 SELECT 1 FROM treatment_refusal_versions n WHERE n.refusal_id = v.refusal_id AND n.version > v.version
             );

CREATE OR REPLACE VIEW decision_ability_current AS
             SELECT v.judgement_id, v.version, v.patient_id, v.recorded_at, v.author, v.reason, v.state, v.decides, v.body
             FROM decision_ability_versions v
             WHERE NOT EXISTS (
                 SELECT 1 FROM decision_ability_versions n WHERE n.judgement_id = v.judgement_id AND n.version > v.version
             );

CREATE OR REPLACE VIEW asking_now_current AS
             SELECT v.record_id, v.version, v.patient_id, v.recorded_at, v.author, v.reason, v.state, v.leaving_against_advice, v.body
             FROM asking_now_versions v
             WHERE NOT EXISTS (
                 SELECT 1 FROM asking_now_versions n WHERE n.record_id = v.record_id AND n.version > v.version
             );

CREATE OR REPLACE VIEW declined_refusal_current AS
             SELECT v.decline_id, v.version, v.patient_id, v.consent_id, v.recorded_at, v.author, v.reason, v.state, v.ground, v.pack_version, v.body
             FROM declined_refusal_versions v
             WHERE NOT EXISTS (
                 SELECT 1 FROM declined_refusal_versions n WHERE n.decline_id = v.decline_id AND n.version > v.version
             );

CREATE OR REPLACE VIEW speaker_current AS
             SELECT v.speaker_id, v.version, v.patient_id, v.recorded_at, v.author, v.reason, v.state, v.role, v.body
             FROM speaker_versions v
             WHERE NOT EXISTS (
                 SELECT 1 FROM speaker_versions n WHERE n.speaker_id = v.speaker_id AND n.version > v.version
             );

CREATE OR REPLACE VIEW disclosure_current AS
             SELECT v.disclosure_id, v.version, v.patient_id, v.recorded_at, v.author, v.reason, v.state, v.basis, v.told, v.body
             FROM disclosure_versions v
             WHERE NOT EXISTS (
                 SELECT 1 FROM disclosure_versions n WHERE n.disclosure_id = v.disclosure_id AND n.version > v.version
             );

CREATE OR REPLACE VIEW implant_current AS
             SELECT v.implant_id, v.version, v.patient_id, v.recorded_at, v.author, v.reason, v.state, v.mri, v.body
             FROM implant_versions v
             WHERE NOT EXISTS (
                 SELECT 1 FROM implant_versions n WHERE n.implant_id = v.implant_id AND n.version > v.version
             );

CREATE INDEX result_signoffs_patient ON result_signoffs (patient_id);
