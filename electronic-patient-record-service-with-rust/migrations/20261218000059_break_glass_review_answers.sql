-- Migration: what the person who reviews an emergency access says about it (EC-11). Three answers, each their word: was the
-- access necessary, was only what was needed read, and has the patient been told. A review written before this migration
-- has none, and reads as "not asked"; a review has all three or none. The table stays append-only (its triggers are
-- unchanged); adding columns writes no row.

ALTER TABLE break_glass_reviews
    ADD COLUMN necessary TEXT CHECK (necessary IN ('yes', 'no', 'not-known')),
    ADD COLUMN minimum_data TEXT CHECK (minimum_data IN ('yes', 'no', 'not-known')),
    ADD COLUMN patient_told TEXT CHECK (patient_told IN ('yes', 'no', 'not-known')),
    ADD CONSTRAINT break_glass_reviews_answered CHECK (
        (necessary IS NULL) = (minimum_data IS NULL) AND (necessary IS NULL) = (patient_told IS NULL)
    );
