-- Migration: export jobs (OF-4, decided 2026-12-09: a large export is queued, encrypted, expires and is logged). A job is
-- asked for, written later by the service's worker, fetched until it expires, and then its file is deleted. The file
-- is sealed (AES-256-GCM) under a key held outside the database, so this table holds no readable export. The job row
-- is operational state, not the clinical record: its state changes, and every change is an audit row. Only the file
-- is ever deleted, at expiry; a job row is never deleted.

CREATE TABLE export_jobs (
                id UUID PRIMARY KEY,
                kind TEXT NOT NULL CHECK (kind IN ('audit')),
                format TEXT NOT NULL CHECK (format IN ('csv', 'ndjson')),
                criteria JSONB NOT NULL,
                requested_by TEXT NOT NULL,
                purpose TEXT NOT NULL,
                requested_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
                expires_at TIMESTAMPTZ NOT NULL,
                state TEXT NOT NULL DEFAULT 'queued' CHECK (state IN ('queued', 'running', 'ready', 'failed', 'expired')),
                started_at TIMESTAMPTZ,
                finished_at TIMESTAMPTZ,
                expired_at TIMESTAMPTZ,
                row_count BIGINT CHECK (row_count >= 0),
                truncated BOOLEAN,
                next_before BIGINT,
                byte_count BIGINT CHECK (byte_count >= 0),
                sha256 TEXT,
                CONSTRAINT export_jobs_expires_after_request CHECK (expires_at > requested_at),
                CONSTRAINT export_jobs_ready_has_a_file CHECK (state <> 'ready' OR (row_count IS NOT NULL AND sha256 IS NOT NULL))
            );

CREATE INDEX export_jobs_queued ON export_jobs (requested_at) WHERE state = 'queued';
CREATE INDEX export_jobs_live ON export_jobs (expires_at) WHERE state <> 'expired';

CREATE FUNCTION export_jobs_no_delete() RETURNS trigger AS $$
             BEGIN
               RAISE EXCEPTION 'export_jobs: a job is never deleted; its file is, at expiry';
             END;
             $$ LANGUAGE plpgsql;

CREATE TRIGGER export_jobs_no_delete BEFORE DELETE ON export_jobs
             FOR EACH ROW EXECUTE FUNCTION export_jobs_no_delete();

CREATE TRIGGER export_jobs_no_truncate BEFORE TRUNCATE ON export_jobs
             FOR EACH STATEMENT EXECUTE FUNCTION export_jobs_no_delete();

-- The sealed file: the nonce and the ciphertext with its tag. Deleted when its job expires.
CREATE TABLE export_files (
                job_id UUID PRIMARY KEY REFERENCES export_jobs (id),
                nonce BYTEA NOT NULL CHECK (octet_length(nonce) = 12),
                ciphertext BYTEA NOT NULL
            );
