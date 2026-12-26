-- Migration: the outbox moves to `axa-transactional-outbox` 0.6.0 (axa 0.31.0).
--
-- These three statements are the entries of `axa::outbox::SETUP_STATEMENTS` that changed since migration
-- 20261225000063, in axa's exact words; `outbox::tests` fails if the six migrations together drift from axa.
-- 1. `axa_outbox_owed_line` indexes `(coalesce(tenant, ''))` so an absent tenant has its own index key, and rebuilds
--    both the pre-tenant 3-column index and the plain 4-column tenant index.
-- 2. `axa_outbox_owed_guard` bounds `recheck_at` by `interval '24 hours'` rather than `interval '1 day'`, so a 24-hour
--    hold counts elapsed hours across daylight-saving changes.
-- 3. `axa_outbox_leases_guard` checks `heard_at > clock_timestamp()` so a lease heartbeat inserted during a slow
--    transaction is accepted.
-- No row is read or deleted here.

DO $$
DECLARE
    legacy boolean;
BEGIN
    SELECT i.indnkeyatts = 3 OR (i.indnkeyatts = 4 AND i.indexprs IS NULL) INTO legacy
    FROM pg_class idx
    JOIN pg_namespace n ON n.oid = idx.relnamespace
    JOIN pg_index i ON i.indexrelid = idx.oid
    WHERE n.nspname = current_schema()
      AND idx.relname = 'axa_outbox_owed_line'
      AND idx.relkind = 'i';
    IF legacy THEN
        DROP INDEX axa_outbox_owed_line;
    END IF;
    CREATE INDEX IF NOT EXISTS axa_outbox_owed_line
        ON axa_outbox_owed (topic, key, (coalesce(tenant, '')), id) WHERE state <> 'failed';
END
$$;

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
        AND (NEW.recheck_at IS NULL OR NEW.recheck_at <= now() + interval '24 hours')
    THEN
        RETURN NEW;
    END IF;
    RAISE EXCEPTION '% on axa_outbox_owed is refused: it changes only as the record does',
        TG_OP;
END
$$;

CREATE OR REPLACE FUNCTION axa_outbox_leases_guard() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.heard_at > clock_timestamp() THEN
        RAISE EXCEPTION 'a lease in axa_outbox_leases cannot be heard from in the future';
    END IF;
    IF TG_OP = 'UPDATE' AND (NEW.claim <> OLD.claim OR NEW.relay <> OLD.relay) THEN
        RAISE EXCEPTION 'a lease in axa_outbox_leases cannot change its claim or relay';
    END IF;
    RETURN NEW;
END
$$;
