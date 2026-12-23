-- Migration: the mark on what was written by somebody who could not see the record (H-108, OQ-DR14). A patient's refusal
-- of disclosure closes reading and does not stop a write, so an entry may repeat or contradict what its writer could not
-- see. One row for each version so written, in the transaction that wrote it (`written_unseen.rs`). A reader who may read
-- the entry is told; a later version by somebody who can see it has no row, so the mark ends there.
-- Append-only: triggers refuse `UPDATE`, `DELETE` and `TRUNCATE`. It holds nothing of what was written.

CREATE TABLE unseen_writes (
                unseen_write_id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
                patient_id UUID NOT NULL,
                kind TEXT NOT NULL CHECK (length(kind) > 0),
                entry_id UUID NOT NULL,
                version INTEGER NOT NULL CHECK (version >= 1),
                author TEXT NOT NULL,
                recorded_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp()
            );

CREATE INDEX unseen_writes_patient ON unseen_writes (patient_id);

CREATE FUNCTION unseen_writes_immutable() RETURNS trigger AS $$
             BEGIN
               RAISE EXCEPTION 'unseen_writes is append-only';
             END;
             $$ LANGUAGE plpgsql;

CREATE TRIGGER unseen_writes_no_change BEFORE UPDATE OR DELETE ON unseen_writes
             FOR EACH ROW EXECUTE FUNCTION unseen_writes_immutable();

CREATE TRIGGER unseen_writes_no_truncate BEFORE TRUNCATE ON unseen_writes
             FOR EACH STATEMENT EXECUTE FUNCTION unseen_writes_immutable();
