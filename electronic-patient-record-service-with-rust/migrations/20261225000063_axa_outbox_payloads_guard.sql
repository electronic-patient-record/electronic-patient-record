-- Migration: the outbox moves to `axa-transactional-outbox` 0.5.5 (axa 0.29.0).
--
-- The statement below is the one entry of `axa::outbox::SETUP_STATEMENTS` that changed since migration
-- 20261220000060, in axa's exact words; `outbox::tests` fails if the five migrations together drift from axa.
-- The guard that lets the content of a message be blanked, and only once it was erased, now runs with
-- `search_path = pg_catalog` and names the attempts by their schema, so a table of the same name somewhere else in a
-- session's path cannot answer for them. No row is read or altered here.

CREATE OR REPLACE FUNCTION axa_outbox_payloads_guard() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
DECLARE
    erased boolean := false;
BEGIN
    IF TG_OP = 'UPDATE'
        AND NEW.payload IS NULL AND NEW.sealed IS NULL
        AND (OLD.payload IS NOT NULL OR OLD.sealed IS NOT NULL)
        AND to_jsonb(NEW) - 'payload' - 'sealed' = to_jsonb(OLD) - 'payload' - 'sealed'
    THEN
        EXECUTE pg_catalog.format(
            'SELECT EXISTS (SELECT 1 FROM %I.axa_outbox_attempts
                WHERE event_id = $1 AND outcome = ''erased'')',
            TG_TABLE_SCHEMA
        ) INTO erased USING OLD.event_id;
    END IF;
    IF erased THEN
        RETURN NEW;
    END IF;
    RAISE EXCEPTION '% on axa_outbox_payloads is refused: a payload is only blanked, once erased',
        TG_OP;
END
$$;
