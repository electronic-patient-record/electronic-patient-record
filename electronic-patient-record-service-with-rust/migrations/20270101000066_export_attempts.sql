-- Migration: how many times an export job has been claimed (AD-59). A job whose writing stops the process is claimed
-- again after 15 minutes; past the limit in exports.rs it is failed instead.
ALTER TABLE export_jobs ADD COLUMN attempts INTEGER NOT NULL DEFAULT 0 CHECK (attempts >= 0);
