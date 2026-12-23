# Schema map

Every table and view the service's migrations create. **Generated** by [`scripts/generate-schema-map.py`](../scripts/generate-schema-map.py) from the `CREATE TABLE` and `CREATE VIEW` statements in `electronic-patient-record-service-with-rust/migrations/`; the docs job fails when this page is out of date (task OF-6). Do not edit it by hand.

Not listed: tables made by a statement built at run time (the monthly `audit_events` partitions), and what a column means (the migrations carry few comments, so only the name and SQL type are shown). The clinical tables are append-only: a change is a new row, and triggers refuse `UPDATE`, `DELETE` and `TRUNCATE`.

59 tables, 31 views.

## Tables

| Table | Created in | Columns |
|---|---|---|
| `adjustment_versions` | `20261105000026_adjustments` | `adjustment_id` UUID, `version` INTEGER, `patient_id` UUID, `recorded_at` TIMESTAMPTZ, `author` TEXT, `status` TEXT, `body` JSONB |
| `allergy_assertion_versions` | `20261021000007_allergies` | `patient_id` UUID, `version` INTEGER, `recorded_at` TIMESTAMPTZ, `author` TEXT, `reason` TEXT, `kind` TEXT |
| `allergy_versions` | `20261021000007_allergies` | `allergy_id` UUID, `version` INTEGER, `patient_id` UUID, `recorded_at` TIMESTAMPTZ, `author` TEXT, `reason` TEXT, `status` TEXT, `body` JSONB |
| `amendment_versions` | `20261027000015_amendments` | `amendment_id` UUID, `version` INTEGER, `patient_id` UUID, `recorded_at` TIMESTAMPTZ, `author` TEXT, `state` TEXT, `target_kind` TEXT, `target_id` UUID, `event` JSONB, `body` JSONB |
| `api_token_uses` | `20261118000041_api_tokens` | `token_id` UUID, `last_used_at` TIMESTAMPTZ |
| `api_token_versions` | `20261118000041_api_tokens` | `token_id` UUID, `version` INTEGER, `description` TEXT, `revoked` BOOLEAN, `reason` TEXT, `author` TEXT, `recorded_at` TIMESTAMPTZ |
| `api_tokens` | `20261118000041_api_tokens` | `token_id` UUID, `name` TEXT, `hash` TEXT, `scopes` TEXT[], `expires_at` TIMESTAMPTZ, `created_by` TEXT, `created_at` TIMESTAMPTZ |
| `asking_now_versions` | `20261127000051_asking_now` | `record_id` UUID, `version` INTEGER, `patient_id` UUID, `recorded_at` TIMESTAMPTZ, `author` TEXT, `reason` TEXT, `state` TEXT, `leaving_against_advice` BOOLEAN, `body` JSONB |
| `assessment_versions` | `20261109000030_assessments` | `assessment_id` UUID, `version` INTEGER, `patient_id` UUID, `recorded_at` TIMESTAMPTZ, `author` TEXT, `form_id` TEXT, `form_version` INTEGER, `body` JSONB |
| `audit_archive_anchors` | `20261031000018_audit_partitions` | `partition` TEXT, `first_id` BIGINT, `last_id` BIGINT, `row_count` BIGINT, `first_prev_digest` TEXT, `last_digest` TEXT, `archived_at` TIMESTAMPTZ |
| `audit_events` | `20261020000001_audit_events`, `20261031000018_audit_partitions` | `id` BIGSERIAL, `recorded_at` TIMESTAMPTZ, `action` CHAR(1), `outcome` SMALLINT, `agent` TEXT, `patient_ref` TEXT, `resource_ref` TEXT, `purpose_of_use` TEXT, `break_glass` BOOLEAN, `network_address` TEXT, `detail` JSONB, `prev_digest` TEXT, `digest` TEXT |
| `axa_idempotency` | `20261107000027_axa_idempotency` | `caller` TEXT, `key` TEXT, `fingerprint` TEXT, `claim` UUID, `state` TEXT, `status` INTEGER, `headers` JSONB, `body` BYTEA, `lease_until` TIMESTAMPTZ, `expires_at` TIMESTAMPTZ, `created_at` TIMESTAMPTZ |
| `axa_outbox_attempts` | `20261108100028_axa_outbox` | `id` BIGINT, `event_id` UUID, `outcome` TEXT, `relay` UUID, `claim` UUID, `reason` TEXT, `by` TEXT, `retry_at` TIMESTAMPTZ, `at` TIMESTAMPTZ |
| `axa_outbox_events` | `20261108100028_axa_outbox` | `id` BIGINT, `event_id` UUID, `topic` TEXT, `kind` TEXT, `key` TEXT, `fingerprint` TEXT, `created_at` TIMESTAMPTZ |
| `axa_outbox_leases` | `20261108100028_axa_outbox` | `claim` UUID, `relay` UUID, `heard_at` TIMESTAMPTZ |
| `axa_outbox_owed` | `20261108100028_axa_outbox` | `event_id` UUID, `id` BIGINT, `topic` TEXT, `key` TEXT, `state` TEXT, `claim` UUID, `charges` INTEGER, `reason` TEXT, `retry_at` TIMESTAMPTZ, `held_since` TIMESTAMPTZ, `recheck_at` TIMESTAMPTZ |
| `axa_outbox_payloads` | `20261108100028_axa_outbox` | `event_id` UUID, `payload` JSONB, `sealed` BYTEA |
| `break_glass_grants` | `20261021000010_break_glass` | `grant_id` UUID, `patient_id` UUID, `subject` TEXT, `reason` TEXT, `granted_at` TIMESTAMPTZ, `expires_at` TIMESTAMPTZ |
| `break_glass_reviews` | `20261021000010_break_glass` | `grant_id` UUID, `reviewed_at` TIMESTAMPTZ, `reviewed_by` TEXT, `outcome` TEXT, `note` TEXT |
| `consent_versions` | `20261021000003_consent_versions` | `consent_id` UUID, `version` INTEGER, `patient_id` UUID, `recorded_at` TIMESTAMPTZ, `author` TEXT, `reason` TEXT, `status` TEXT, `body` JSONB |
| `death_assertion_versions` | `20261105000025_death_assertions` | `assertion_id` UUID, `version` INTEGER, `patient_id` UUID, `recorded_at` TIMESTAMPTZ, `author` TEXT, `status` TEXT, `body` JSONB |
| `decision_ability_versions` | `20261126000050_decision_ability` | `judgement_id` UUID, `version` INTEGER, `patient_id` UUID, `recorded_at` TIMESTAMPTZ, `author` TEXT, `reason` TEXT, `state` TEXT, `decides` TEXT, `body` JSONB |
| `declined_refusal_versions` | `20261127000052_declined_refusals` | `decline_id` UUID, `version` INTEGER, `patient_id` UUID, `consent_id` UUID, `recorded_at` TIMESTAMPTZ, `author` TEXT, `reason` TEXT, `state` TEXT, `ground` TEXT, `pack_version` TEXT, `body` JSONB |
| `disclosure_versions` | `20261208000055_disclosures` | `disclosure_id` UUID, `version` INTEGER, `patient_id` UUID, `recorded_at` TIMESTAMPTZ, `author` TEXT, `reason` TEXT, `state` TEXT, `basis` TEXT, `told` TEXT, `body` JSONB |
| `entry_labels` | `20261125000047_entry_labels` | `kind` TEXT, `entry_id` UUID, `seq` INTEGER, `patient_id` UUID, `recorded_at` TIMESTAMPTZ, `act` TEXT, `label` TEXT, `author` TEXT, `basis` TEXT, `reason` TEXT |
| `export_files` | `20261209000057_export_jobs` | `job_id` UUID, `nonce` BYTEA, `ciphertext` BYTEA |
| `export_jobs` | `20261209000057_export_jobs` | `id` UUID, `kind` TEXT, `format` TEXT, `criteria` JSONB, `requested_by` TEXT, `purpose` TEXT, `requested_at` TIMESTAMPTZ, `expires_at` TIMESTAMPTZ, `state` TEXT, `started_at` TIMESTAMPTZ, `finished_at` TIMESTAMPTZ, `expired_at` TIMESTAMPTZ, `row_count` BIGINT, `truncated` BOOLEAN, `next_before` BIGINT, `byte_count` BIGINT, `sha256` TEXT |
| `feed_alarm_states` | `20261117000039_feed_alarm_states` | `seq` BIGSERIAL, `agent` TEXT, `state` TEXT, `reasons` JSONB, `recorded_at` TIMESTAMPTZ |
| `feed_message_times` | `20261117000038_feed_message_times` | `agent` TEXT, `patient_id` UUID, `message_time` TIMESTAMPTZ, `control_id` TEXT, `recorded_at` TIMESTAMPTZ |
| `feed_refusal_resolutions` | `20261021000009_feed_refusals` | `refusal_id` UUID, `resolved_at` TIMESTAMPTZ, `resolved_by` TEXT, `outcome` TEXT, `reason` TEXT |
| `feed_refusals` | `20261021000009_feed_refusals` | `refusal_id` UUID, `received_at` TIMESTAMPTZ, `agent` TEXT, `peer` TEXT, `event` TEXT, `control_id` TEXT, `kind` TEXT, `reasons` JSONB, `message` TEXT |
| `hazard_versions` | `20261028000016_hazard_events` | `hazard_id` UUID, `version` INTEGER, `recorded_at` TIMESTAMPTZ, `author` TEXT, `state` TEXT, `event` JSONB, `body` JSONB |
| `implant_versions` | `20261208000056_implants` | `implant_id` UUID, `version` INTEGER, `patient_id` UUID, `recorded_at` TIMESTAMPTZ, `author` TEXT, `reason` TEXT, `state` TEXT, `mri` TEXT, `body` JSONB |
| `observation_versions` | `20261026000014_observations` | `observation_id` UUID, `version` INTEGER, `patient_id` UUID, `recorded_at` TIMESTAMPTZ, `author` TEXT, `reason` TEXT, `status` TEXT, `effective_at` TIMESTAMPTZ, `site_zone` TEXT, `body` JSONB |
| `outbox_attempts` | `20261030000017_outbox` | `id` BIGSERIAL, `event_id` UUID, `attempted_at` TIMESTAMPTZ, `outcome` TEXT, `reason` TEXT |
| `outbox_events` | `20261030000017_outbox` | `id` UUID, `created_at` TIMESTAMPTZ, `kind` TEXT, `recipient` TEXT, `recipient_roles` TEXT[], `purpose` TEXT, `resource` TEXT, `patient_id` UUID, `payload` JSONB |
| `patient_link_versions` | `20261021000008_patient_links` | `link_id` UUID, `version` INTEGER, `recorded_at` TIMESTAMPTZ, `author` TEXT, `reason` TEXT, `source_patient_id` UUID, `target_patient_id` UUID, `status` TEXT, `match_score` DOUBLE, `match_decision` TEXT |
| `patient_photos` | `20261021000006_patient_photos` | `patient_id` UUID, `version` INTEGER, `recorded_at` TIMESTAMPTZ, `author` TEXT, `reason` TEXT, `content_type` TEXT, `bytes` BYTEA, `sha256` TEXT |
| `patient_versions` | `20261021000002_patient_versions` | `patient_id` UUID, `version` INTEGER, `recorded_at` TIMESTAMPTZ, `author` TEXT, `reason` TEXT, `body` JSONB |
| `problem_versions` | `20261124000042_problems_family_history` | `problem_id` UUID, `version` INTEGER, `patient_id` UUID, `recorded_at` TIMESTAMPTZ, `author` TEXT, `reason` TEXT, `status` TEXT, `body` JSONB |
| `referral_acknowledgements` | `20261103000024_referral_acknowledgements` | `referral_id` UUID, `version` INTEGER, `acknowledged_at` TIMESTAMPTZ, `acknowledged_by` TEXT |
| `referral_suspicion_outcome_errors` | `20261110000035_suspicion_outcome_errors` | `referral_id` UUID, `seq` INTEGER, `patient_id` UUID, `recorded_at` TIMESTAMPTZ, `author` TEXT, `reason` TEXT |
| `referral_suspicion_outcomes` | `20261109000033_suspicion_outcomes` | `referral_id` UUID, `suspicion_version` INTEGER, `patient_id` UUID, `recorded_at` TIMESTAMPTZ, `author` TEXT, `kind` TEXT, `body` JSONB |
| `referral_suspicion_versions` | `20261109000031_referral_suspicions` | `referral_id` UUID, `version` INTEGER, `patient_id` UUID, `recorded_at` TIMESTAMPTZ, `author` TEXT, `reason` TEXT, `pathway_id` TEXT, `pathway_version` INTEGER, `body` JSONB |
| `referral_unmatched` | `20261103000023_referral_unmatched` | `unmatched_id` UUID, `received_at` TIMESTAMPTZ, `agent` TEXT, `kind` TEXT, `referral_ref` TEXT, `event` TEXT, `reasons` JSONB, `note` TEXT, `message` TEXT |
| `referral_unmatched_clearances` | `20261103000023_referral_unmatched` | `unmatched_id` UUID, `cleared_at` TIMESTAMPTZ, `cleared_by` TEXT, `how` TEXT, `referral_id` UUID, `reason` TEXT |
| `referral_versions` | `20261102000022_referrals` | `referral_id` UUID, `version` INTEGER, `patient_id` UUID, `recorded_at` TIMESTAMPTZ, `author` TEXT, `state` TEXT, `event` JSONB, `body` JSONB |
| `relationship_versions` | `20261021000004_relationship_versions` | `relationship_id` UUID, `version` INTEGER, `patient_id` UUID, `subject` TEXT, `kind` TEXT, `status` TEXT, `recorded_at` TIMESTAMPTZ, `author` TEXT, `reason` TEXT, `body` JSONB |
| `relative_history_versions` | `20261124000043_relative_history` | `entry_id` UUID, `version` INTEGER, `patient_id` UUID, `recorded_at` TIMESTAMPTZ, `author` TEXT, `reason` TEXT, `status` TEXT, `body` JSONB |
| `result_signoffs` | `20261109000029_results` | `signoff_id` UUID, `result_id` UUID, `result_version` INTEGER, `patient_id` UUID, `recorded_at` TIMESTAMPTZ, `signed_by` TEXT |
| `result_versions` | `20261109000029_results` | `result_id` UUID, `version` INTEGER, `patient_id` UUID, `recorded_at` TIMESTAMPTZ, `author` TEXT, `status` TEXT, `reason` TEXT, `body` JSONB |
| `speaker_versions` | `20261127000053_speakers` | `speaker_id` UUID, `version` INTEGER, `patient_id` UUID, `recorded_at` TIMESTAMPTZ, `author` TEXT, `reason` TEXT, `state` TEXT, `role` TEXT, `body` JSONB |
| `task_reminder_decisions` | `20261117000040_tasks` | `task_id` UUID, `remind_on` DATE, `decision` TEXT, `reason` TEXT, `recorded_at` TIMESTAMPTZ |
| `task_reminder_runs` | `20261117000040_tasks` | `ran_on` DATE, `recorded_at` TIMESTAMPTZ |
| `task_versions` | `20261117000040_tasks` | `task_id` UUID, `version` INTEGER, `patient_id` UUID, `rule_id` TEXT, `rule_version` INTEGER, `team` TEXT, `recorded_at` TIMESTAMPTZ, `author` TEXT, `status` TEXT, `due_on` DATE, `body` JSONB |
| `treatment_refusal_versions` | `20261126000048_treatment_refusals` | `refusal_id` UUID, `version` INTEGER, `patient_id` UUID, `recorded_at` TIMESTAMPTZ, `author` TEXT, `reason` TEXT, `state` TEXT, `kind` TEXT, `identity` TEXT, `body` JSONB |
| `typing_versions` | `20261125000044_compatibility_typing` | `typing_id` UUID, `version` INTEGER, `patient_id` UUID, `recorded_at` TIMESTAMPTZ, `author` TEXT, `reason` TEXT, `status` TEXT, `body` JSONB |
| `unseen_writes` | `20261223000062_unseen_writes` | `unseen_write_id` BIGINT, `patient_id` UUID, `kind` TEXT, `entry_id` UUID, `version` INTEGER, `author` TEXT, `recorded_at` TIMESTAMPTZ |
| `watch_entry_versions` | `20261109000034_watch_lists` | `entry_id` UUID, `version` INTEGER, `owner` TEXT, `patient_id` UUID, `recorded_at` TIMESTAMPTZ, `author` TEXT, `status` TEXT, `body` JSONB |

## Views

| View | Created in |
|---|---|
| `adjustment_current` | `20261105000026_adjustments` |
| `allergy_assertion_current` | `20261021000007_allergies` |
| `allergy_current` | `20261021000007_allergies`, `20261021000011_current_views_seek` |
| `amendment_current` | `20261027000015_amendments` |
| `api_token_current` | `20261118000041_api_tokens` |
| `asking_now_current` | `20261127000051_asking_now`, `20261223000061_current_views_seek_more` |
| `assessment_current` | `20261109000030_assessments`, `20261218000058_assessment_entered_in_error` |
| `audit_events_all` | `20261031000019_audit_archive_view` |
| `consent_current` | `20261021000003_consent_versions`, `20261021000011_current_views_seek` |
| `death_assertion_current` | `20261105000025_death_assertions` |
| `decision_ability_current` | `20261126000050_decision_ability`, `20261223000061_current_views_seek_more` |
| `declined_refusal_current` | `20261127000052_declined_refusals`, `20261223000061_current_views_seek_more` |
| `disclosure_current` | `20261208000055_disclosures`, `20261223000061_current_views_seek_more` |
| `hazard_current` | `20261028000016_hazard_events` |
| `implant_current` | `20261208000056_implants`, `20261223000061_current_views_seek_more` |
| `observation_current` | `20261026000014_observations` |
| `patient_current` | `20261021000002_patient_versions`, `20261021000012_patient_search_indexes`, `20261024000013_patient_drill`, `20261125000046_name_keys` |
| `patient_link_current` | `20261021000008_patient_links`, `20261021000011_current_views_seek` |
| `patient_photo_current` | `20261021000006_patient_photos` |
| `problem_current` | `20261124000042_problems_family_history` |
| `referral_current` | `20261102000022_referrals` |
| `referral_suspicion_current` | `20261109000031_referral_suspicions`, `20261109000032_suspicion_carried_from` |
| `referral_suspicion_outcome_current` | `20261110000035_suspicion_outcome_errors` |
| `relationship_current` | `20261021000004_relationship_versions`, `20261021000011_current_views_seek` |
| `relative_history_current` | `20261124000043_relative_history` |
| `result_current` | `20261109000029_results` |
| `speaker_current` | `20261127000053_speakers`, `20261223000061_current_views_seek_more` |
| `task_current` | `20261117000040_tasks` |
| `treatment_refusal_current` | `20261126000048_treatment_refusals`, `20261223000061_current_views_seek_more` |
| `typing_current` | `20261125000044_compatibility_typing` |
| `watch_entry_current` | `20261109000034_watch_lists` |
