//! AD-57: the worklists of overdue checks and of reports of death make the same number of statements however many rows
//! they show. DB-gated.
//!
//! ```text
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main worklist_queries:: -- --ignored --test-threads=1
//! ```

use electronic_patient_record::death::{self, Actor, Occurred, Source};
use electronic_patient_record::{adjustments, adjustments_store, death_store, patients_store};
use electronic_patient_record_matcher::{HumanName, Patient};
use sqlx::PgPool;
use std::sync::{Arc, Mutex};

/// The log, kept in memory: sqlx writes one `sqlx::query` line for each statement it runs.
#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Lines {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Lines {
    fn statements(&self) -> usize {
        let text = String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned();
        text.matches("sqlx::query").count()
    }
}

/// One patient with a report of death waiting and a check due today.
async fn due(db: &PgPool, n: usize) {
    let today = electronic_patient_record::site::today();
    let person = Patient {
        names: vec![HumanName {
            family: Some(format!("Zzworklist{n}")),
            given: vec![],
        }],
        ..Default::default()
    };
    let id = patients_store::create(db, "t", None, &person)
        .await
        .unwrap()
        .id;
    let report = death::report(
        Source::OtherSystem,
        Actor::Feed("mllp:adt-feed".into()),
        Occurred::NotKnown {
            reason: "the message gave no date".into(),
        },
        "HL7 ADT A08 C1",
        jiff::Timestamp::now(),
        today,
    )
    .unwrap();
    death_store::report(db, &id, &report).await.unwrap();
    let due = today.to_string();
    let check = adjustments::record("large-print", None, Some(&due), "they asked", today).unwrap();
    adjustments_store::record(db, &id, "t", &check, today)
        .await
        .unwrap();
}

/// How many statements each worklist runs, and how many rows it shows.
async fn measure(db: &PgPool) -> ((usize, usize), (usize, usize)) {
    let lines = Lines::default();
    let writer = lines.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(move || writer.clone())
        .with_ansi(false)
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    let later = electronic_patient_record::site::today().tomorrow().unwrap();
    let waiting = death_store::waiting(db).await.unwrap().rows.len();
    let after_waiting = lines.statements();
    let overdue = adjustments_store::overdue(db, later)
        .await
        .unwrap()
        .rows
        .len();
    let after_overdue = lines.statements() - after_waiting;
    ((after_waiting, waiting), (after_overdue, overdue))
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_worklists_statements_do_not_grow_with_its_rows() {
    let scratch = crate::scratch::Scratch::new().await;
    let db = scratch.db.clone();
    due(&db, 0).await;
    let one = measure(&db).await;
    for n in 1..6 {
        due(&db, n).await;
    }
    let six = measure(&db).await;
    assert!(one.0.0 > 0 && one.1.0 > 0, "no statement was seen: {one:?}");
    assert_eq!((one.0.1, one.1.1), (1, 1));
    assert_eq!((six.0.1, six.1.1), (6, 6));
    assert_eq!(
        (six.0.0, six.1.0),
        (one.0.0, one.1.0),
        "statements for one row and for six"
    );
    scratch.finish().await;
}
