-- Migration: the outbox moves to `axa-transactional-outbox` 0.5.2 (axa 0.27.0).
--
-- The statements below are the three entries of `axa::outbox::SETUP_STATEMENTS` that changed since migrations
-- 20261108100028, 20261115000036 and 20261206000054, in axa's exact words; `outbox::tests` fails if the four
-- migrations together drift from axa.
-- They lock `axa_outbox_owe()` and `axa_outbox_follow()` (`SECURITY DEFINER`) to `search_path = pg_catalog`,
-- refuse `pg_temp%` schemas, schema-qualify `axa_outbox_owed` via `pg_catalog.format('%I.axa_outbox_owed',
-- TG_TABLE_SCHEMA)`, and include axa's idempotent `DO` check for `axa_outbox_owed_line`.
-- No row is deleted or altered.

DO $$
DECLARE
    cols smallint;
BEGIN
    SELECT i.indnatts INTO cols
    FROM pg_class idx
    JOIN pg_namespace n ON n.oid = idx.relnamespace
    JOIN pg_index i ON i.indexrelid = idx.oid
    WHERE n.nspname = current_schema()
      AND idx.relname = 'axa_outbox_owed_line'
      AND idx.relkind = 'i';
    IF cols = 3 THEN
        DROP INDEX axa_outbox_owed_line;
    END IF;
    CREATE INDEX IF NOT EXISTS axa_outbox_owed_line
        ON axa_outbox_owed (topic, key, tenant, id) WHERE state <> 'failed';
END
$$;

CREATE OR REPLACE FUNCTION axa_outbox_owe() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog AS $$
BEGIN
    IF TG_TABLE_SCHEMA LIKE 'pg_temp%' OR TG_TABLE_NAME <> 'axa_outbox_events' THEN
        RAISE EXCEPTION 'axa_outbox_owe only runs on axa_outbox_events';
    END IF;
    EXECUTE pg_catalog.format(
        'INSERT INTO %I.axa_outbox_owed (event_id, id, topic, key, tenant) VALUES ($1, $2, $3, $4, $5)',
        TG_TABLE_SCHEMA
    ) USING NEW.event_id, NEW.id, NEW.topic, NEW.key, NEW.tenant;
    RETURN NULL;
END
$$;

CREATE OR REPLACE FUNCTION axa_outbox_follow() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog AS $$
DECLARE
    owed CONSTANT text := pg_catalog.format('%I.axa_outbox_owed', TG_TABLE_SCHEMA);
BEGIN
    IF TG_TABLE_SCHEMA LIKE 'pg_temp%' OR TG_TABLE_NAME <> 'axa_outbox_attempts' THEN
        RAISE EXCEPTION 'axa_outbox_follow only runs on axa_outbox_attempts';
    END IF;
    IF NEW.outcome = 'claimed' THEN
        EXECUTE 'UPDATE ' || owed || '
            SET state = ''claimed'', claim = $1, reason = NULL, sending_since = NULL,
                held_since = NULL, recheck_at = NULL
            WHERE event_id = $2'
            USING NEW.claim, NEW.event_id;
    ELSIF NEW.outcome IN ('returned', 'imported') THEN
        EXECUTE 'UPDATE ' || owed || '
            SET state = ''pending'', claim = NULL, sending_since = NULL, reason = $1,
                retry_at = coalesce($2, $3)
            WHERE event_id = $4'
            USING NEW.reason, NEW.retry_at, NEW.at, NEW.event_id;
    ELSIF NEW.outcome IN ('rejected', 'lost') THEN
        EXECUTE 'UPDATE ' || owed || '
            SET state = ''pending'', claim = NULL, sending_since = NULL, reason = $1, charges = charges + 1,
                retry_at = coalesce($2, $3)
            WHERE event_id = $4'
            USING NEW.reason, NEW.retry_at, NEW.at, NEW.event_id;
    ELSIF NEW.outcome IN ('failed', 'abandoned') THEN
        EXECUTE 'UPDATE ' || owed || '
            SET state = ''failed'', claim = NULL, sending_since = NULL, reason = $1, charges = charges + 1,
                held_since = NULL, recheck_at = NULL
            WHERE event_id = $2'
            USING NEW.reason, NEW.event_id;
    ELSIF NEW.outcome = 'released' THEN
        EXECUTE 'UPDATE ' || owed || '
            SET state = ''pending'', claim = NULL, sending_since = NULL, reason = NULL, charges = 0, retry_at = $1
            WHERE event_id = $2'
            USING NEW.at, NEW.event_id;
    ELSE
        -- delivered, refused, and erased: nothing more is owed.
        EXECUTE 'DELETE FROM ' || owed || ' WHERE event_id = $1'
            USING NEW.event_id;
    END IF;
    RETURN NULL;
END
$$;
