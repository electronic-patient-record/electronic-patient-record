//! The SM-3 report (`operations/reports/identity-measures.sql`) against Postgres, on synthetic rows: queue ages, merges
//! and unmerges, and "no data" with its reason where the record cannot say. Temporary tables stand in front of the real
//! ones for this connection, so what other tests left is not counted.

use sqlx::{PgConnection, PgPool, Row};
use std::collections::BTreeMap;

const REPORT: &str = include_str!("../../operations/reports/identity-measures.sql");

/// Each figure by its measure and name: the value as text, and why there is none.
async fn read(db: &mut PgConnection) -> BTreeMap<String, (Option<String>, Option<String>)> {
    // The columns are named here, not the report's, so the value is read as the text a person would see.
    let sql = format!(
        "SELECT measure || ' ' || figure AS name, trim_scale(value)::text AS value, no_figure_because FROM (\n{REPORT}\n) r"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .fetch_all(db)
        .await
        .expect("the report runs")
        .iter()
        .map(|r| (r.get("name"), (r.get("value"), r.get("no_figure_because"))))
        .collect()
}

async fn run(db: &mut PgConnection, sql: &'static str) {
    sqlx::query(sql).execute(db).await.expect(sql);
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn the_report_counts_queues_and_merges_and_says_where_there_is_no_data() {
    let url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
    let pool = PgPool::connect(&url).await.expect("connect");
    electronic_patient_record::MIGRATOR
        .run(&pool)
        .await
        .expect("migrate");
    let mut tx = pool.begin().await.expect("begin");
    for table in [
        "CREATE TEMP TABLE patient_versions (LIKE public.patient_versions INCLUDING DEFAULTS) ON COMMIT DROP",
        "CREATE TEMP TABLE patient_link_versions (LIKE public.patient_link_versions INCLUDING DEFAULTS) ON COMMIT DROP",
        "CREATE TEMP TABLE referral_unmatched (LIKE public.referral_unmatched INCLUDING DEFAULTS) ON COMMIT DROP",
        "CREATE TEMP TABLE referral_unmatched_clearances (LIKE public.referral_unmatched_clearances INCLUDING DEFAULTS) ON COMMIT DROP",
        "CREATE TEMP TABLE feed_refusals (LIKE public.feed_refusals INCLUDING DEFAULTS) ON COMMIT DROP",
        "CREATE TEMP TABLE feed_refusal_resolutions (LIKE public.feed_refusal_resolutions INCLUDING DEFAULTS) ON COMMIT DROP",
    ] {
        run(&mut tx, table).await;
    }
    let value = |v: &str| (Some(v.to_string()), None);
    let none = |why: &str| (None, Some(why.to_string()));
    let figure = |report: &BTreeMap<String, (Option<String>, Option<String>)>, name: &str| {
        report
            .get(name)
            .unwrap_or_else(|| panic!("no figure {name}"))
            .clone()
    };

    // Nothing is stored: a count is a true zero, and an age or a rate is no figure and not zero.
    let empty = read(&mut tx).await;
    assert_eq!(figure(&empty, "M-01 feed-queue: waiting"), value("0"));
    assert_eq!(
        figure(&empty, "M-01 feed-queue: oldest age"),
        none("nothing is waiting")
    );
    assert_eq!(figure(&empty, "M-02 merges"), value("0"));
    assert_eq!(
        figure(&empty, "M-02 merges for each 1000 patient records"),
        none("there are no patient records")
    );
    assert_eq!(
        figure(&empty, "M-02 of those merges, undone since"),
        none("there were no merges")
    );

    // Three messages wait 2, 10 and 30 hours in the feed queue, and a fourth, older, was dealt with. One referral outcome waits.
    run(
        &mut tx,
        "INSERT INTO feed_refusals (refusal_id, received_at, agent, event, control_id, kind, message) \
         SELECT ('00000000-0000-4000-8000-00000000000' || n)::uuid, now() - make_interval(hours => h), 't', 'A08', 'c', 'conflict', 'm' \
         FROM (VALUES (1, 2), (2, 10), (3, 30), (4, 500)) v(n, h)",
    )
    .await;
    run(
        &mut tx,
        "INSERT INTO feed_refusal_resolutions (refusal_id, resolved_by, outcome, reason) \
         VALUES ('00000000-0000-4000-8000-000000000004', 't', 'handled', 'r')",
    )
    .await;
    run(
        &mut tx,
        "INSERT INTO referral_unmatched (received_at, agent, kind, reasons, message) \
         VALUES (now() - interval '7 hours', 't', 'no-id', '[]', 'm')",
    )
    .await;
    // Twenty patients and two practice records. Four merges this year, one of them undone; one merge of long ago undone
    // this year; one merge of practice records.
    run(
        &mut tx,
        "INSERT INTO patient_versions (patient_id, version, author, body, drill) \
         SELECT ('00000000-0000-4000-9000-0000000000' || lpad(n::text, 2, '0'))::uuid, 1, 't', '{}', n > 20 FROM generate_series(1, 22) n",
    )
    .await;
    run(
        &mut tx,
        "INSERT INTO patient_link_versions (link_id, version, recorded_at, author, reason, source_patient_id, target_patient_id, status) \
         SELECT ('00000000-0000-4000-a000-00000000000' || link)::uuid, version, now() - make_interval(days => ago), 't', 'r', \
                ('00000000-0000-4000-9000-0000000000' || lpad(a::text, 2, '0'))::uuid, \
                ('00000000-0000-4000-9000-0000000000' || lpad((a + 1)::text, 2, '0'))::uuid, status \
         FROM (VALUES (1, 1, 100, 1, 'active'), (2, 1, 90, 3, 'active'), (3, 1, 80, 5, 'active'), (4, 1, 70, 7, 'active'), \
                      (4, 2, 60, 7, 'reversed'), (5, 1, 900, 9, 'active'), (5, 2, 50, 9, 'reversed'), (6, 1, 40, 21, 'active')) \
              v(link, version, ago, a, status)",
    )
    .await;

    let full = read(&mut tx).await;
    tx.rollback().await.expect("rollback");
    assert_eq!(
        figure(&full, "M-01 feed-queue: waiting"),
        value("3"),
        "the one dealt with is not waiting"
    );
    assert_eq!(figure(&full, "M-01 feed-queue: median age"), value("10"));
    assert_eq!(figure(&full, "M-01 feed-queue: oldest age"), value("30"));
    assert_eq!(figure(&full, "M-01 referral-queue: waiting"), value("1"));
    assert_eq!(figure(&full, "M-01 referral-queue: oldest age"), value("7"));
    assert_eq!(
        figure(&full, "M-02 merges"),
        value("4"),
        "not the old one, or the practice one"
    );
    assert_eq!(
        figure(&full, "M-02 merges for each 1000 patient records"),
        value("200")
    );
    assert_eq!(
        figure(&full, "M-02 unmerges"),
        value("2"),
        "also of a merge made before the year"
    );
    assert_eq!(
        figure(&full, "M-02 of those merges, undone since"),
        value("25")
    );

    // What the record cannot say has a reason both times, and every other figure has exactly one of the two.
    for report in [&empty, &full] {
        for name in [
            "M-01 feed-queue: past the local limit",
            "M-01 referral-queue: past the local limit",
            "M-02 records later found to be two people",
            "M-03 duplicates found after both records existed",
        ] {
            let (value, why) = figure(report, name);
            assert!(
                value.is_none() && why.is_some_and(|w| w.starts_with("no data: ")),
                "{name}"
            );
        }
        for (name, (value, why)) in report {
            assert_ne!(
                value.is_some(),
                why.is_some(),
                "{name}: a figure or a reason, never both or neither"
            );
        }
    }
}
