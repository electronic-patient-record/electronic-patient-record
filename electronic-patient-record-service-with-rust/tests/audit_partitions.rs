//! DB-gated (task OS-13): `audit_events` is partitioned by month; the chain holds across a partition
//! boundary and across the archive; archiving moves rows and keeps an anchor, and deletes nothing.
//!
//! ```text
//! TEST_DB_PORT=5543 podman compose -f compose.test.yaml up -d --wait
//! DB_URL=postgres://loco:loco@127.0.0.1:5543/electronic_patient_record_test \
//!   cargo test --test main audit_partitions:: -- --ignored --test-threads=1
//! ```

use electronic_patient_record::audit::{self, Action, Chain, Event, Verdict};
use electronic_patient_record::audit_retention;
use sqlx::Row;
use sqlx::{AssertSqlSafe, PgPool};

/// A scratch database, migrated to `upto` migrations (all when `None`), dropped when the test ends.
struct Scratch {
    db: PgPool,
    admin: PgPool,
    name: String,
}

impl Scratch {
    async fn new(upto: Option<u32>) -> Self {
        let url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
        let (base, _) = url.rsplit_once('/').expect("a database URL");
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let name = format!("epr_scratch_{}_{}", std::process::id(), nanos);
        let admin = PgPool::connect(&url.clone()).await.expect("connect admin");
        sqlx::raw_sql(AssertSqlSafe(format!("CREATE DATABASE {name}")))
            .execute(&admin)
            .await
            .expect("create scratch db");
        let db = PgPool::connect(&format!("{base}/{name}"))
            .await
            .expect("connect scratch");
        let count = upto.map_or(usize::MAX, |n| n as usize);
        let first = sqlx::migrate::Migrator {
            migrations: std::borrow::Cow::Owned(
                electronic_patient_record::MIGRATOR
                    .iter()
                    .take(count)
                    .cloned()
                    .collect(),
            ),
            ..sqlx::migrate::Migrator::DEFAULT
        };
        first.run(&db).await.expect("migrate");
        Self { db, admin, name }
    }

    async fn n(&self, sql: &str) -> i64 {
        sqlx::query(AssertSqlSafe(sql.to_string().to_string()))
            .fetch_optional(&self.db)
            .await
            .unwrap()
            .unwrap()
            .try_get(0)
            .unwrap()
    }

    async fn text(&self, sql: &str) -> Option<String> {
        sqlx::query(AssertSqlSafe(sql.to_string().to_string()))
            .fetch_optional(&self.db)
            .await
            .unwrap()
            .and_then(|r| r.try_get(0).ok())
    }

    async fn exec(&self, sql: &str) {
        sqlx::raw_sql(AssertSqlSafe(sql.to_string()))
            .execute(&self.db)
            .await
            .unwrap();
    }

    async fn refused(&self, sql: &str) -> bool {
        sqlx::raw_sql(AssertSqlSafe(sql.to_string()))
            .execute(&self.db)
            .await
            .is_err_and(|e| e.to_string().contains("append-only"))
    }

    async fn finish(self) {
        let Scratch { db, admin, name } = self;
        drop(db);
        let _ = sqlx::raw_sql(AssertSqlSafe(format!(
            "DROP DATABASE IF EXISTS {name} WITH (FORCE)"
        )))
        .execute(&admin)
        .await;
    }
}

fn event(n: usize) -> Event {
    let mut e = Event::new(Action::Read, format!("user-{n}"));
    e.patient_ref = Some(format!("Patient/{n}"));
    e
}

/// Append a row to the chain with `recorded_at` set by the SQL expression `at` (a timestamp), without
/// `audit::append`: that needs the newest schema, and a test may stand before or beyond a boundary.
async fn append_at(s: &Scratch, chain: &Chain, n: usize, at: &str) -> i64 {
    let prev = s
        .text("SELECT digest FROM audit_events ORDER BY id DESC LIMIT 1")
        .await;
    let ts = s
        .text(&format!(
            "SELECT to_char(({at}) AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"')"
        ))
        .await
        .unwrap();
    let e = event(n);
    let digest = chain.digest(prev.as_deref(), &ts, &e);
    s.n(&format!(
        "INSERT INTO audit_events (recorded_at, action, outcome, agent, patient_ref, break_glass,
                                  prev_digest, digest)
         VALUES ('{ts}'::timestamptz, 'R', 0, '{}', '{}', false, {}, '{digest}') RETURNING id",
        e.agent,
        e.patient_ref.as_deref().unwrap(),
        prev.map_or("NULL".to_string(), |p| format!("'{p}'")),
    ))
    .await
}

/// A row in the month after this one.
async fn append_next_month(s: &Scratch, chain: &Chain, n: usize) -> i64 {
    append_at(
        s,
        chain,
        n,
        &format!(
            "date_trunc('month', now() AT TIME ZONE 'UTC') + interval '1 month' + make_interval(days => 1, mins => {n})"
        ),
    )
    .await
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn the_table_is_partitioned_has_months_ahead_and_stays_append_only() {
    let s = Scratch::new(None).await;
    assert_eq!(
        s.text("SELECT relkind::text FROM pg_class WHERE oid = 'audit_events'::regclass")
            .await
            .as_deref(),
        Some("p")
    );
    assert!(
        s.n("SELECT count(*) FROM pg_inherits WHERE inhparent = 'audit_events'::regclass")
            .await
            >= 24
    );
    assert_eq!(
        audit_retention::ensure_partitions(&s.db, 24).await.unwrap(),
        0,
        "ensuring again makes nothing"
    );
    let chain = Chain::unkeyed();
    audit::append(&s.db, &chain, &event(1)).await.unwrap();
    for sql in [
        "UPDATE audit_events SET agent = 'x'",
        "DELETE FROM audit_events",
        "TRUNCATE audit_events",
        "UPDATE audit_events_p0 SET agent = 'x'",
        "DELETE FROM audit_events_p0",
        "TRUNCATE audit_events_p0",
    ] {
        assert!(s.refused(sql).await, "{sql}");
    }
    // A row in a partition the maintenance function made (an empty table fires no row trigger).
    append_next_month(&s, &chain, 10).await;
    let part = s
        .text(
            "SELECT c.relname::text FROM pg_inherits i JOIN pg_class c ON c.oid = i.inhrelid
             WHERE i.inhparent = 'audit_events'::regclass AND c.relname <> 'audit_events_p0'
               AND EXISTS (SELECT 1 FROM audit_events WHERE tableoid = c.oid) LIMIT 1",
        )
        .await
        .unwrap();
    for sql in [
        format!("DELETE FROM {part}"),
        format!("TRUNCATE {part}"),
        format!("UPDATE {part} SET agent = 'x'"),
    ] {
        assert!(s.refused(&sql).await, "{sql}");
    }
    assert_eq!(s.n("SELECT count(*) FROM audit_events").await, 2);
    s.finish().await;
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn rows_written_before_the_migration_keep_their_ids_and_the_chain() {
    let s = Scratch::new(Some(17)).await;
    let chain = Chain::unkeyed();
    for n in 0..3 {
        append_at(&s, &chain, n, "now() AT TIME ZONE 'UTC'").await;
    }
    let ids_before = s
        .text("SELECT string_agg(id::text, ',' ORDER BY id) FROM audit_events")
        .await;
    electronic_patient_record::MIGRATOR
        .run(&s.db)
        .await
        .unwrap();
    assert_eq!(
        s.text("SELECT string_agg(id::text, ',' ORDER BY id) FROM audit_events_p0")
            .await,
        ids_before
    );
    assert_eq!(
        audit::verify(&s.db, &chain).await.unwrap(),
        Verdict::Intact { rows: 3 }
    );
    for n in 3..5 {
        audit::append(&s.db, &chain, &event(n)).await.unwrap();
    }
    assert_eq!(
        audit::verify(&s.db, &chain).await.unwrap(),
        Verdict::Intact { rows: 5 }
    );
    assert!(s.refused("DELETE FROM audit_events").await);
    s.finish().await;
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn the_chain_holds_across_a_partition_boundary_and_a_break_is_found_on_the_far_side() {
    let s = Scratch::new(None).await;
    let chain = Chain::unkeyed();
    for n in 0..2 {
        audit::append(&s.db, &chain, &event(n)).await.unwrap();
    }
    append_next_month(&s, &chain, 10).await;
    append_next_month(&s, &chain, 11).await;
    assert!(
        s.n("SELECT count(*) FROM audit_events_p0").await == 2
            && s.n("SELECT count(*) FROM audit_events").await == 4,
        "two rows in the first partition, two in the next month's"
    );
    assert_eq!(
        audit::verify(&s.db, &chain).await.unwrap(),
        Verdict::Intact { rows: 4 }
    );
    sqlx::raw_sql("ALTER TABLE audit_events DISABLE TRIGGER USER")
        .execute(&s.db)
        .await
        .unwrap();
    sqlx::raw_sql("UPDATE audit_events SET agent = 'forged' WHERE agent = 'user-11'")
        .execute(&s.db)
        .await
        .unwrap();
    sqlx::raw_sql("ALTER TABLE audit_events ENABLE TRIGGER USER")
        .execute(&s.db)
        .await
        .unwrap();
    assert!(matches!(
        audit::verify(&s.db, &chain).await.unwrap(),
        Verdict::Broken { .. }
    ));
    s.finish().await;
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn archiving_moves_partitions_keeps_an_anchor_and_the_chain_goes_on() {
    let s = Scratch::new(None).await;
    let chain = Chain::unkeyed();
    for n in 0..2 {
        audit::append(&s.db, &chain, &event(n)).await.unwrap();
    }
    let last_old = s
        .text("SELECT digest FROM audit_events ORDER BY id DESC LIMIT 1")
        .await
        .unwrap();
    append_next_month(&s, &chain, 10).await;
    append_next_month(&s, &chain, 11).await;
    // Everything that ends by the first day of next month's second day: the first partition only.
    let moved = s
        .text(
            "SELECT array_to_string(audit_archive_before(
                 (date_trunc('month', now() AT TIME ZONE 'UTC') + interval '1 month') AT TIME ZONE 'UTC'
                 + interval '1 day'), ',')",
        )
        .await
        .unwrap();
    assert_eq!(moved, "audit_events_p0");
    assert_eq!(
        s.n("SELECT count(*) FROM audit_archive.audit_events_p0")
            .await,
        2,
        "moved, not deleted"
    );
    assert_eq!(s.n("SELECT count(*) FROM audit_events").await, 2);
    let anchor = s
        .text(&format!(
            "SELECT (first_prev_digest IS NULL AND row_count = 2 AND last_digest = '{last_old}')::text
             FROM audit_archive_anchors WHERE partition = 'audit_events_p0'"
        ))
        .await;
    assert_eq!(anchor.as_deref(), Some("true"));
    // The check starts at the anchor and finds the two live rows intact.
    assert_eq!(
        audit::verify(&s.db, &chain).await.unwrap(),
        Verdict::Intact { rows: 2 }
    );
    // An archived row is still in a patient's access log: the view reads the archive too.
    let log = audit::patient_log(
        &s.db,
        "0",
        "someone",
        &audit::PatientLogFilter::default(),
        10,
    )
    .await
    .unwrap();
    assert_eq!(log.len(), 1, "Patient/0 was written before the archive");
    let found = audit::search(
        &s.db,
        &audit::AuditQuery {
            agent: Some("user-1".into()),
            ..audit::AuditQuery::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(found.len(), 1, "the audit search finds an archived row");
    assert_eq!(s.n("SELECT count(*) FROM audit_events_all").await, 4);
    assert_eq!(s.n("SELECT count(*) FROM audit_events").await, 2);
    // The archive and the anchors stay append-only.
    for sql in [
        "UPDATE audit_archive.audit_events_p0 SET agent = 'x'",
        "DELETE FROM audit_archive.audit_events_p0",
        "TRUNCATE audit_archive.audit_events_p0",
        "UPDATE audit_archive_anchors SET row_count = 0",
        "DELETE FROM audit_archive_anchors",
        "TRUNCATE audit_archive_anchors",
    ] {
        assert!(s.refused(sql).await, "{sql}");
    }
    // The archive step made this month's partition again, so writing carries on at once and the
    // maintenance step finds nothing to make.
    assert_eq!(
        audit_retention::ensure_partitions(&s.db, 24).await.unwrap(),
        0
    );
    audit::append(&s.db, &chain, &event(20)).await.unwrap();
    assert_eq!(
        audit::verify(&s.db, &chain).await.unwrap(),
        Verdict::Intact { rows: 3 }
    );
    s.finish().await;
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn an_empty_live_table_continues_the_chain_from_the_newest_anchor() {
    let s = Scratch::new(None).await;
    let chain = Chain::unkeyed();
    for n in 0..2 {
        audit::append(&s.db, &chain, &event(n)).await.unwrap();
    }
    let last = s
        .text("SELECT digest FROM audit_events ORDER BY id DESC LIMIT 1")
        .await
        .unwrap();
    s.text("SELECT array_to_string(audit_archive_before('2200-01-01'::timestamptz), ',')")
        .await;
    assert_eq!(s.n("SELECT count(*) FROM audit_events").await, 0);
    assert_eq!(
        audit::verify(&s.db, &chain).await.unwrap(),
        Verdict::Intact { rows: 0 }
    );
    audit::append(&s.db, &chain, &event(30)).await.unwrap();
    assert_eq!(
        s.text("SELECT prev_digest FROM audit_events")
            .await
            .as_deref(),
        Some(last.as_str()),
        "the new row links to the archived chain, not to nothing"
    );
    assert_eq!(
        audit::verify(&s.db, &chain).await.unwrap(),
        Verdict::Intact { rows: 1 }
    );
    s.finish().await;
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn the_archive_check_finds_an_archived_table_that_no_longer_matches_its_anchor() {
    let s = Scratch::new(None).await;
    let chain = Chain::unkeyed();
    for n in 0..3 {
        audit::append(&s.db, &chain, &event(n)).await.unwrap();
    }
    append_next_month(&s, &chain, 10).await;
    // No archive yet: nothing to check.
    assert_eq!(
        audit::verify_archive(&s.db, &chain, 2).await.unwrap(),
        Verdict::Intact { rows: 0 }
    );
    s.text(
        "SELECT array_to_string(audit_archive_before(
             (date_trunc('month', now() AT TIME ZONE 'UTC') + interval '1 month') AT TIME ZONE 'UTC'
             + interval '1 day'), ',')",
    )
    .await
    .unwrap();
    // A small batch crosses batches; the archive is intact.
    assert_eq!(
        audit::verify_archive(&s.db, &chain, 2).await.unwrap(),
        Verdict::Intact { rows: 3 }
    );
    // The triggers refuse an edit, so a superuser who disables them is the case: do that, edit, restore.
    s.exec("ALTER TABLE audit_archive.audit_events_p0 DISABLE TRIGGER USER")
        .await;
    s.exec("UPDATE audit_archive.audit_events_p0 SET agent = 'someone-else' WHERE id = 2")
        .await;
    s.exec("ALTER TABLE audit_archive.audit_events_p0 ENABLE TRIGGER USER")
        .await;
    match audit::verify_archive(&s.db, &chain, 2).await.unwrap() {
        Verdict::Broken { id, reason } => {
            assert_eq!(id, 2);
            assert!(reason.contains("audit_events_p0"), "{reason}");
        }
        other => panic!("expected a break, got {other:?}"),
    }
    s.finish().await;
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn the_verify_answer_counts_archived_rows_and_is_a_409_when_the_archive_is_damaged() {
    use axum::http::StatusCode;
    use electronic_patient_record::auth::Agent;
    use electronic_patient_record::controllers::audit::verify_audited;

    let s = Scratch::new(None).await;
    let chain = Chain::unkeyed();
    for n in 0..3 {
        audit::append(&s.db, &chain, &event(n)).await.unwrap();
    }
    append_next_month(&s, &chain, 10).await;
    s.text(
        "SELECT array_to_string(audit_archive_before(
             (date_trunc('month', now() AT TIME ZONE 'UTC') + interval '1 month') AT TIME ZONE 'UTC'
             + interval '1 day'), ',')",
    )
    .await
    .unwrap();
    // The verification writes an audit row at once: the archive step left this month's partition.
    let who = Agent("auditor-1".into());
    let (status, body) = verify_audited(&s.db, &chain, &who, None).await.unwrap();
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["archive_rows"], 3);
    assert_eq!(body["intact"], true);

    s.exec("ALTER TABLE audit_archive.audit_events_p0 DISABLE TRIGGER USER")
        .await;
    s.exec("UPDATE audit_archive.audit_events_p0 SET agent = 'someone-else' WHERE id = 2")
        .await;
    s.exec("ALTER TABLE audit_archive.audit_events_p0 ENABLE TRIGGER USER")
        .await;
    let (status, body) = verify_audited(&s.db, &chain, &who, None).await.unwrap();
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["first_broken_id"], 2);
    assert!(body["reason"].as_str().unwrap().contains("audit_events_p0"));
    s.finish().await;
}

/// The number of monthly partitions of `audit_events` right now.
async fn partitions(s: &Scratch) -> i64 {
    s.n("SELECT count(*) FROM pg_inherits WHERE inhparent = 'audit_events'::regclass")
        .await
}

/// PR-4: while another replica holds the job's lock, a run does nothing and says so; afterwards it runs.
#[tokio::test]
#[ignore = "needs DB_URL"]
async fn a_run_while_another_replica_holds_the_lock_is_skipped() {
    let s = Scratch::new(None).await;
    let before = partitions(&s).await;
    let mut other = s.db.begin().await.unwrap();
    sqlx::raw_sql(AssertSqlSafe(format!(
        "SELECT pg_advisory_xact_lock({})",
        audit_retention::LOCK_KEY
    )))
    .execute(&mut *other)
    .await
    .unwrap();
    let skipped = audit_retention::run_once(&s.db, before as i32 + 6, None).await;
    assert_eq!(skipped, Ok(audit_retention::Ran::Skipped));
    assert_eq!(
        partitions(&s).await,
        before,
        "a skipped run changes nothing"
    );
    other.commit().await.unwrap();
    let ran = audit_retention::run_once(&s.db, 36, None).await.unwrap();
    assert!(
        matches!(ran, audit_retention::Ran::Done { made, .. } if made > 0),
        "{ran:?}"
    );
    assert!(partitions(&s).await > before);
    s.finish().await;
}

/// PR-4: two replicas running the job body at the same moment: neither fails, and the work is done once.
#[tokio::test]
#[ignore = "needs DB_URL"]
async fn two_replicas_running_at_once_do_the_work_once_and_neither_fails() {
    let s = Scratch::new(None).await;
    let before = partitions(&s).await;
    let (a, b) = tokio::join!(
        audit_retention::run_once(&s.db, 36, Some(1200)),
        audit_retention::run_once(&s.db, 36, Some(1200)),
    );
    let (a, b) = (a.expect("first"), b.expect("second"));
    let made = |r: &audit_retention::Ran| match r {
        audit_retention::Ran::Done { made, .. } => *made,
        audit_retention::Ran::Skipped => 0,
    };
    assert_eq!(
        i64::from(made(&a) + made(&b)),
        partitions(&s).await - before,
        "{a:?} {b:?}"
    );
    s.finish().await;
}

/// A scratch database whose three oldest rows are archived by `chain`, and the archive's one table.
async fn archived(chain: &Chain) -> Scratch {
    let s = Scratch::new(None).await;
    for n in 0..3 {
        audit::append(&s.db, chain, &event(n)).await.unwrap();
    }
    append_next_month(&s, chain, 10).await;
    s.text(
        "SELECT array_to_string(audit_archive_before(
             (date_trunc('month', now() AT TIME ZONE 'UTC') + interval '1 month') AT TIME ZONE 'UTC'
             + interval '1 day'), ',')",
    )
    .await
    .unwrap();
    s
}

/// Run `sql` on the archived table with its triggers off, as a superuser could.
async fn tamper_archive(s: &Scratch, sql: &str) {
    s.exec("ALTER TABLE audit_archive.audit_events_p0 DISABLE TRIGGER USER")
        .await;
    s.exec(sql).await;
    s.exec("ALTER TABLE audit_archive.audit_events_p0 ENABLE TRIGGER USER")
        .await;
}

async fn broken_reason(s: &Scratch, chain: &Chain) -> String {
    match audit::verify_archive(&s.db, chain, 2).await.unwrap() {
        Verdict::Broken { reason, .. } => reason,
        other => panic!("expected a break, got {other:?}"),
    }
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn the_archive_check_finds_a_row_removed_from_the_end_of_an_archived_table() {
    let chain = Chain::unkeyed();
    let s = archived(&chain).await;
    tamper_archive(&s, "DELETE FROM audit_archive.audit_events_p0 WHERE id = 3").await;
    let reason = broken_reason(&s, &chain).await;
    assert!(
        reason.contains("holds 2 rows, the anchor says 3"),
        "{reason}"
    );
    s.finish().await;
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn the_archive_check_finds_a_last_row_that_is_not_the_one_the_anchor_recorded() {
    let chain = Chain::unkeyed();
    let s = archived(&chain).await;
    tamper_archive(
        &s,
        "UPDATE audit_archive.audit_events_p0 SET id = 99 WHERE id = 3",
    )
    .await;
    let reason = broken_reason(&s, &chain).await;
    assert!(
        reason.contains("its last row is not the one the anchor recorded"),
        "{reason}"
    );
    s.finish().await;
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn the_archive_check_finds_a_row_that_does_not_link_to_the_one_before() {
    let chain = Chain::unkeyed();
    let s = archived(&chain).await;
    tamper_archive(
        &s,
        "UPDATE audit_archive.audit_events_p0 SET prev_digest = 'not-the-digest' WHERE id = 2",
    )
    .await;
    let reason = broken_reason(&s, &chain).await;
    assert!(
        reason.contains("does not link to the previous row"),
        "{reason}"
    );
    s.finish().await;
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn an_archive_written_under_a_key_this_build_does_not_hold_is_unchecked_not_intact() {
    use integrity_mac::{KeyConfig, KeySet};
    let keyed = |key: &str| Chain::new(KeySet::load(&KeyConfig::new("t", "T"), Some(key), None));
    let writer = keyed("9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08");
    // A build holding no key cannot check what a key wrote; one holding another key says the digest is wrong.
    let reader = Chain::unkeyed();
    let s = archived(&writer).await;
    assert_eq!(
        audit::verify_archive(&s.db, &writer, 2).await.unwrap(),
        Verdict::Intact { rows: 3 }
    );
    match audit::verify_archive(&s.db, &reader, 2).await.unwrap() {
        Verdict::Unchecked {
            rows,
            unchecked,
            causes,
            ..
        } => {
            assert_eq!(rows, 3);
            assert_eq!(unchecked, 3);
            assert!(
                causes.iter().any(|c| c.contains("is not held")),
                "{causes:?}"
            );
        }
        other => panic!("a key not held must not read as intact: {other:?}"),
    }
    s.finish().await;
}

/// A digest published before its row was archived is still checked, in the archive (AD-19): the right one is confirmed,
/// a wrong one or a row that is gone is a break. It used to say that rows had been removed.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_checkpoint_whose_row_was_archived_since_is_looked_up_there() {
    use electronic_patient_record::audit::{Head, verify_against};
    let chain = Chain::unkeyed();
    let s = archived(&chain).await;
    let id = s
        .n("SELECT max(id) - 1 FROM audit_archive.audit_events_p0")
        .await;
    let digest = s
        .text(&format!(
            "SELECT digest FROM audit_archive.audit_events_p0 WHERE id = {id}"
        ))
        .await
        .unwrap();
    let head = Head { id, digest };
    for batch in [1, 100] {
        let (v, _) = verify_against(&s.db, &chain, batch, Some(&head))
            .await
            .unwrap();
        assert!(matches!(v, Verdict::Intact { .. }), "{v:?}");
    }
    let wrong = Head {
        id,
        digest: "sha256:00".into(),
    };
    let (v, _) = verify_against(&s.db, &chain, 100, Some(&wrong))
        .await
        .unwrap();
    assert!(
        matches!(&v, Verdict::Broken { id: at, reason } if *at == id && reason.contains("does not match")),
        "{v:?}"
    );
    tamper_archive(
        &s,
        &format!("DELETE FROM audit_archive.audit_events_p0 WHERE id = {id}"),
    )
    .await;
    let (v, _) = verify_against(&s.db, &chain, 100, Some(&head))
        .await
        .unwrap();
    assert!(
        matches!(&v, Verdict::Broken { id: at, reason } if *at == id && reason.contains("missing")),
        "{v:?}"
    );
    s.finish().await;
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn an_archived_last_message_still_raises_the_silence_alarm() {
    use electronic_patient_record::feed_health::{self, State, Thresholds};
    let s = Scratch::new(None).await;
    let now = jiff::Timestamp::now();
    let assess = async |agent: &str| {
        let facts = feed_health::facts(&s.db, agent, now).await.unwrap();
        feed_health::assess(
            now,
            &jiff::tz::TimeZone::UTC,
            &facts,
            &Thresholds::default(),
        )
    };
    s.exec(
        "INSERT INTO audit_events(recorded_at, action, agent, resource_ref, digest)
            VALUES (now() - interval '90 days', 'C', 'silent', 'Patient/hl7', 'fixture')",
    )
    .await;
    let before = assess("silent").await;
    assert_eq!(before.state, State::Critical);
    // The initial partition extends through the end of the current month.
    s.exec("SELECT audit_archive_before(now() + interval '2 months')")
        .await;
    assert_eq!(
        s.n("SELECT count(*) FROM audit_events WHERE agent = 'silent'")
            .await,
        0
    );
    assert_eq!(assess("silent").await, before);
    assert_eq!(assess("new").await.state, State::Unknown);
    s.finish().await;
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn thirty_day_counts_include_a_recent_archived_partition() {
    use electronic_patient_record::aggregates_store;
    let s = Scratch::new(None).await;
    // Force a recent partition into the archive without waiting for a short February.
    s.exec(
        "INSERT INTO audit_events(recorded_at, action, agent, digest, outcome)
        VALUES (now() - interval '2 days', 'R', 'reader', 'one', 0),
               (now() - interval '2 days', 'R', 'reader', 'two', 4),
               (now() - interval '31 days', 'R', 'reader', 'old', 4)",
    )
    .await;
    let before = aggregates_store::counts(&s.db).await.unwrap();
    assert!(before.contains(&("audited-requests-last-30-days", 2)));
    assert!(before.contains(&("refused-requests-last-30-days", 1)));
    s.exec("SELECT audit_archive_before(now() + interval '2 months')")
        .await;
    assert_eq!(s.n("SELECT count(*) FROM audit_events").await, 0);
    assert_eq!(aggregates_store::counts(&s.db).await.unwrap(), before);
    s.finish().await;
}

/// A database whose first partition ended in 2020, so that there is something old enough to archive.
async fn with_an_old_partition() -> Scratch {
    let s = Scratch::new(None).await;
    s.exec("ALTER TABLE audit_events DETACH PARTITION audit_events_p0")
        .await;
    s.exec("ALTER TABLE audit_events ATTACH PARTITION audit_events_p0 FOR VALUES FROM (MINVALUE) TO ('2020-01-01+00')")
        .await;
    s.exec("SELECT audit_ensure_partitions(24)").await;
    s
}

/// AD-51: a maintenance run that cannot lock the trail gives up, so that audited requests are not held up behind it.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn an_append_goes_on_while_the_archive_step_is_held_up() {
    let s = with_an_old_partition().await;
    // A long reader of the trail: the archive step cannot detach while it runs.
    let mut reader = s.db.begin().await.unwrap();
    sqlx::query("LOCK TABLE audit_events IN ACCESS SHARE MODE")
        .execute(&mut *reader)
        .await
        .unwrap();
    let db = s.db.clone();
    let run = tokio::spawn(async move { audit_retention::run_once(&db, 24, Some(1)).await });
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    let appended = tokio::time::timeout(
        std::time::Duration::from_secs(20),
        audit::append(&s.db, &Chain::unkeyed(), &event(1)),
    )
    .await;
    assert!(
        appended.is_ok(),
        "an audited request waited on the maintenance run"
    );
    appended.unwrap().unwrap();
    assert!(
        run.await.unwrap().is_err(),
        "the archive step gave up on the lock"
    );
    reader.rollback().await.unwrap();
    s.finish().await;
}

/// AD-51: partitions made ahead are kept when the archive step fails.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn the_months_ahead_are_kept_when_archiving_fails() {
    let s = with_an_old_partition().await;
    let last = s
        .text(
            "SELECT c.relname::text FROM pg_inherits i JOIN pg_class c ON c.oid = i.inhrelid
             WHERE i.inhparent = 'audit_events'::regclass ORDER BY c.relname DESC LIMIT 1",
        )
        .await
        .unwrap();
    let before = partitions(&s).await;
    s.exec(&format!("DROP TABLE {last}")).await;
    // Something in the way of the move.
    s.exec("CREATE TABLE audit_archive.audit_events_p0 (x int)")
        .await;
    assert!(audit_retention::run_once(&s.db, 24, Some(1)).await.is_err());
    assert_eq!(
        partitions(&s).await,
        before,
        "the month that was missing is there"
    );
    s.finish().await;
}
