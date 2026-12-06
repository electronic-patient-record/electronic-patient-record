-- Migration: the outbox moves to `axa-transactional-outbox` 0.5.0 (axa 0.25).
--
-- The statements below are the ones of `axa::outbox::SETUP_STATEMENTS` that are new or changed since migrations
-- 20261108100028 and 20261115000036, in axa's words; `outbox::tests` fails if the three together drift from axa.
-- They add `axa_outbox_owed.sending_since` (when publishing a claimed event began, which an erasure waits out),
-- replace the functions that keep `axa_outbox_owed` in step with the record (now `SECURITY DEFINER` with a fixed
-- `search_path`) and its guard, and keep two triggers enabled. No row is changed and nothing in the record is removed.
--
-- One statement is this service's own: axa's index `axa_outbox_owed_line` now includes `tenant`, and its
-- `CREATE INDEX IF NOT EXISTS` would leave the old index of that name in place, so it is dropped first.

ALTER TABLE axa_outbox_owed ADD COLUMN IF NOT EXISTS sending_since TIMESTAMPTZ;

DROP INDEX IF EXISTS axa_outbox_owed_line;

CREATE INDEX IF NOT EXISTS axa_outbox_owed_line
    ON axa_outbox_owed (topic, key, tenant, id) WHERE state <> 'failed';

CREATE OR REPLACE FUNCTION axa_outbox_owed_guard() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'TRUNCATE' THEN
        RAISE EXCEPTION 'TRUNCATE on axa_outbox_owed is refused: it is derived from the record';
    END IF;
    IF pg_trigger_depth() > 1 THEN
        RETURN coalesce(NEW, OLD);
    END IF;
    IF TG_OP = 'UPDATE'
        AND to_jsonb(NEW) - 'held_since' - 'recheck_at' - 'sending_since'
            = to_jsonb(OLD) - 'held_since' - 'recheck_at' - 'sending_since'
        AND (NEW.sending_since IS NOT DISTINCT FROM OLD.sending_since
            OR (OLD.sending_since IS NULL AND OLD.state = 'claimed'
                AND NEW.sending_since <= now()))
        AND (NEW.held_since IS NULL OR NEW.held_since <= now())
        AND (NEW.recheck_at IS NULL OR NEW.recheck_at <= now() + interval '1 day')
    THEN
        RETURN NEW;
    END IF;
    RAISE EXCEPTION '% on axa_outbox_owed is refused: it changes only as the record does',
        TG_OP;
END
$$;

CREATE OR REPLACE FUNCTION axa_outbox_owe() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, public AS $$
BEGIN
    IF TG_RELID <> 'axa_outbox_events'::regclass THEN
        RAISE EXCEPTION 'axa_outbox_owe only runs on axa_outbox_events';
    END IF;
    INSERT INTO axa_outbox_owed (event_id, id, topic, key, tenant)
    VALUES (NEW.event_id, NEW.id, NEW.topic, NEW.key, NEW.tenant);
    RETURN NULL;
END
$$;

CREATE OR REPLACE FUNCTION axa_outbox_follow() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, public AS $$
BEGIN
    IF TG_RELID <> 'axa_outbox_attempts'::regclass THEN
        RAISE EXCEPTION 'axa_outbox_follow only runs on axa_outbox_attempts';
    END IF;
    IF NEW.outcome = 'claimed' THEN
        UPDATE axa_outbox_owed
        SET state = 'claimed', claim = NEW.claim, reason = NULL, sending_since = NULL,
            held_since = NULL, recheck_at = NULL
        WHERE event_id = NEW.event_id;
    ELSIF NEW.outcome IN ('returned', 'imported') THEN
        UPDATE axa_outbox_owed
        SET state = 'pending', claim = NULL, sending_since = NULL, reason = NEW.reason,
            retry_at = coalesce(NEW.retry_at, NEW.at)
        WHERE event_id = NEW.event_id;
    ELSIF NEW.outcome IN ('rejected', 'lost') THEN
        UPDATE axa_outbox_owed
        SET state = 'pending', claim = NULL, sending_since = NULL, reason = NEW.reason, charges = charges + 1,
            retry_at = coalesce(NEW.retry_at, NEW.at)
        WHERE event_id = NEW.event_id;
    ELSIF NEW.outcome IN ('failed', 'abandoned') THEN
        UPDATE axa_outbox_owed
        SET state = 'failed', claim = NULL, sending_since = NULL, reason = NEW.reason, charges = charges + 1,
            held_since = NULL, recheck_at = NULL
        WHERE event_id = NEW.event_id;
    ELSIF NEW.outcome = 'released' THEN
        UPDATE axa_outbox_owed
        SET state = 'pending', claim = NULL, sending_since = NULL, reason = NULL, charges = 0, retry_at = NEW.at
        WHERE event_id = NEW.event_id;
    ELSE
        -- delivered, refused, and erased: nothing more is owed.
        DELETE FROM axa_outbox_owed WHERE event_id = NEW.event_id;
    END IF;
    RETURN NULL;
END
$$;

ALTER TABLE axa_outbox_events
    ENABLE ALWAYS TRIGGER axa_outbox_events_refuse,
    ENABLE ALWAYS TRIGGER axa_outbox_events_refuse_truncate,
    ENABLE TRIGGER axa_outbox_events_owe;

ALTER TABLE axa_outbox_attempts
    ENABLE ALWAYS TRIGGER axa_outbox_attempts_refuse,
    ENABLE ALWAYS TRIGGER axa_outbox_attempts_refuse_truncate,
    ENABLE TRIGGER axa_outbox_attempts_follow;
