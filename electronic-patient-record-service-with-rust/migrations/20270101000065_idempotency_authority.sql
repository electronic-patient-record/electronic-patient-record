-- RV-48, H-043: a key belongs to the token subject alone, so that a role gained or lost between a lost answer and its
-- retry cannot write twice. What the caller was allowed when the key was claimed is kept beside it, and a replay to a
-- caller who is allowed less since is refused. Keys claimed before this migration were stored under another caller
-- name and are not found again; they expire within a day.
ALTER TABLE axa_idempotency ADD COLUMN authority TEXT;
