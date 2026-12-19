//! The XP-14 report (`operations/reports/referral-steps.sql`) against Postgres, on synthetic referrals: the time in each
//! step, the open ones, how they ended and those completed with no appointment, with small numbers withheld.
//!
//! The rows are put in temporary tables that stand in front of the real ones for this connection, so what other tests
//! left in the database is not counted and nothing is left behind.

use electronic_patient_record::referral::State;
use electronic_patient_record_domain::aggregates;
use sqlx::{PgConnection, PgPool, Row};
use std::collections::{BTreeMap, BTreeSet};

const REPORT: &str = include_str!("../../operations/reports/referral-steps.sql");

/// Put one referral of `patient` in, as `(state, hours ago)` steps; `made` is when a request typed later was made.
async fn refer(db: &mut PgConnection, patient: &str, steps: &[(&str, i32)], made: Option<i32>) {
    let id: String = sqlx::query_scalar("SELECT gen_random_uuid()::text")
        .fetch_one(&mut *db)
        .await
        .expect("uuid");
    for (version, (state, ago)) in (1_i32..).zip(steps) {
        sqlx::query(
            "INSERT INTO referral_versions (referral_id, version, patient_id, recorded_at, author, state, event, body) \
             VALUES ($1::uuid, $2, $3::uuid, now() - make_interval(hours => $4), 'report-test', $5, '{}', \
                     CASE WHEN $6::int IS NULL THEN '{}'::jsonb ELSE jsonb_build_object('late_entry', \
                          jsonb_build_object('occurred_at', now() - make_interval(hours => $6))) END)",
        )
        .bind(&id)
        .bind(version)
        .bind(patient)
        .bind(ago)
        .bind(state)
        .bind(made.filter(|_| version == 1))
        .execute(&mut *db)
        .await
        .expect("insert a step");
    }
}

/// A patient; `drill` marks a practice record.
async fn patient(db: &mut PgConnection, drill: bool) -> String {
    sqlx::query_scalar(
        "INSERT INTO patient_versions (patient_id, version, author, body, drill) \
         VALUES (gen_random_uuid(), 1, 'report-test', '{}', $1) RETURNING patient_id::text",
    )
    .bind(drill)
    .fetch_one(&mut *db)
    .await
    .expect("insert a patient")
}

/// One line of the report: referrals, median hours, 90th centile hours and the reason there is no number.
type Line = (Option<i64>, Option<i64>, Option<i64>, Option<String>);

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn the_report_times_each_step_and_withholds_small_numbers() {
    let url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
    let pool = PgPool::connect(&url).await.expect("connect");
    electronic_patient_record::MIGRATOR
        .run(&pool)
        .await
        .expect("migrate");
    let mut tx = pool.begin().await.expect("begin");
    for table in [
        "CREATE TEMP TABLE referral_versions (LIKE public.referral_versions INCLUDING DEFAULTS) ON COMMIT DROP",
        "CREATE TEMP TABLE patient_versions (LIKE public.patient_versions INCLUDING DEFAULTS) ON COMMIT DROP",
    ] {
        sqlx::query(table).execute(&mut *tx).await.expect("a table");
    }

    // Twelve patients: made 150 hours ago and typed 110 ago, accepted at 100, booked at 80, completed at 50.
    for _ in 0_i32..12 {
        let p = patient(&mut tx, false).await;
        let steps = [
            ("requested", 110),
            ("accepted", 100),
            ("appointment-booked", 80),
            ("completed", 50),
        ];
        refer(&mut tx, &p, &steps, Some(150)).await;
    }
    // Three completed by letter, with no appointment.
    for _ in 0_i32..3 {
        let p = patient(&mut tx, false).await;
        refer(
            &mut tx,
            &p,
            &[("requested", 190), ("accepted", 150), ("completed", 130)],
            None,
        )
        .await;
    }
    // Twelve with two interim notes: one step, open since the first.
    for _ in 0_i32..12 {
        let p = patient(&mut tx, false).await;
        let steps = [
            ("requested", 190),
            ("accepted", 150),
            ("interim-report", 130),
            ("interim-report", 10),
        ];
        refer(&mut tx, &p, &steps, None).await;
    }
    // One patient with twelve open referrals is one patient.
    let one = patient(&mut tx, false).await;
    for _ in 0_i32..12 {
        refer(
            &mut tx,
            &one,
            &[("requested", 190), ("accepted", 150), ("deferred", 130)],
            None,
        )
        .await;
    }
    // Twelve practice records, and twelve sent more than a year ago, are not counted.
    for _ in 0_i32..12 {
        let drill = patient(&mut tx, true).await;
        refer(
            &mut tx,
            &drill,
            &[("requested", 190), ("declined", 150)],
            None,
        )
        .await;
        let old = patient(&mut tx, false).await;
        refer(
            &mut tx,
            &old,
            &[("requested", 9_500), ("redirected", 9_400)],
            None,
        )
        .await;
    }

    let rows = sqlx::query(REPORT)
        .fetch_all(&mut *tx)
        .await
        .expect("the report runs");
    tx.rollback().await.expect("rollback");
    let report: BTreeMap<(String, String), Line> = rows
        .iter()
        .map(|r| {
            (
                (r.get("measure"), r.get("step")),
                (
                    r.get("referrals"),
                    r.get("median_hours"),
                    r.get("ninetieth_centile_hours"),
                    r.get("reason"),
                ),
            )
        })
        .collect();
    let line = |measure: &str, step: &str| -> Line {
        report
            .get(&(measure.to_string(), step.to_string()))
            .unwrap_or_else(|| panic!("no line for {measure} {step}"))
            .clone()
    };
    let small = || (None, None, None, Some(aggregates::SUPPRESSED.to_string()));
    let shown = |n: u64| {
        aggregates::show("referrals", n)
            .value
            .map(|v| i64::try_from(v).expect("small"))
    };

    // 12 of 27 people waited 50 hours, counted from when the request was made, and the others 40.
    assert_eq!(
        line("left-step", "requested"),
        (shown(39), Some(40), Some(50), None)
    );
    assert_eq!(
        line("left-step", "appointment-booked"),
        (shown(12), Some(30), Some(30), None)
    );
    assert_eq!(
        line("left-step", "interim-report"),
        (Some(0), None, None, None)
    );
    assert_eq!(
        line("open-in-step", "interim-report"),
        (shown(12), Some(130), Some(130), None)
    );
    assert_eq!(
        line("open-in-step", "deferred"),
        small(),
        "twelve referrals of one patient"
    );
    assert_eq!(
        line("open-in-step", "requested"),
        (Some(0), None, None, None),
        "a true zero is zero"
    );
    assert_eq!(line("ended", "completed"), (shown(15), None, None, None));
    assert_eq!(
        line("ended", "declined"),
        (Some(0), None, None, None),
        "practice records"
    );
    assert_eq!(
        line("ended", "redirected"),
        (Some(0), None, None, None),
        "sent over a year ago"
    );
    assert_eq!(line("completed-by-route", "no-appointment"), small());
    assert_eq!(
        line("completed-by-route", "with-appointment"),
        (
            None,
            None,
            None,
            Some(aggregates::SUPPRESSED_COMPLEMENT.to_string())
        ),
        "fifteen less twelve would give the three"
    );

    // Every state has its line, so a new one cannot be left out of the report unseen.
    let steps = |measure: &str| -> BTreeSet<String> {
        report
            .keys()
            .filter(|(m, _)| m == measure)
            .map(|(_, s)| s.clone())
            .collect()
    };
    let states = |ends: bool| -> BTreeSet<String> {
        State::ALL
            .iter()
            .filter(|s| s.is_end() == ends)
            .map(|s| s.as_str().to_string())
            .collect()
    };
    assert_eq!(steps("left-step"), states(false));
    assert_eq!(steps("open-in-step"), states(false));
    assert_eq!(steps("ended"), states(true));
}

#[test]
fn the_report_uses_the_limit_and_the_rounding_of_the_aggregates() {
    let limit = format!("people < {}", aggregates::SUPPRESS_BELOW);
    assert_eq!(
        REPORT.matches("people < ").count(),
        REPORT.matches(&limit).count()
    );
    assert!(REPORT.contains(&limit));
    for n in 11_u64..200 {
        let half = 2_u64;
        let sql = n.saturating_add(half) / 5 * 5;
        assert_eq!(aggregates::show("n", n).value, Some(sql), "{n}");
    }
    assert!(REPORT.contains("(n + 2) / 5 * 5"));
}
