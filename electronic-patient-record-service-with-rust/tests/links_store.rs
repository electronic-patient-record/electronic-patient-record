//! DB-gated: merge and unmerge (task ID-5). A merge is a link and nothing else moves, so an unmerge
//! restores exactly what was there; the property test checks that against a model over random
//! sequences of adding allergies, merging and unmerging.
//!
//! ```text
//! TEST_DB_PORT=5543 podman compose -f compose.test.yaml up -d --wait
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main links_store:: -- --ignored --test-threads=1
//! ```

use electronic_patient_record::allergies::{self, AllergyRecord, Status, Summary};
use electronic_patient_record::links;
use electronic_patient_record::patients_store::{self, Search, StoreError};
use electronic_patient_record_matcher::{HumanName, Patient};
use sqlx::Row;
use sqlx::{AssertSqlSafe, PgPool};
use std::collections::{BTreeSet, HashMap};

async fn db() -> PgPool {
    let url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
    let db = PgPool::connect(&url).await.expect("connect");
    electronic_patient_record::MIGRATOR
        .run(&db)
        .await
        .expect("migrate");
    db
}

fn tag(label: &str) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!("Zz{label}{nanos}")
}

/// The same person every time (so the matcher agrees to merge), under a family name unique to the
/// test so searches see only this test's rows.
async fn person(db: &PgPool, family: &str) -> String {
    let p = Patient {
        names: vec![HumanName {
            family: Some(family.into()),
            given: vec!["Sam".into()],
        }],
        birth_date: Some("1975-06-01".into()),
        ..Default::default()
    };
    patients_store::create(db, "t", None, &p).await.unwrap().id
}

fn allergy(substance: &str) -> AllergyRecord {
    AllergyRecord {
        substance: substance.into(),
        coding: None,
        category: None,
        criticality: None,
        reaction: None,
        onset: None,
        status: Status::Active,
        late_entry: None,
    }
}

async fn merge(db: &PgPool, target: &str, source: &str) -> Result<links::StoredLink, StoreError> {
    let mut tx = db.begin().await.unwrap();
    let r = links::merge(&mut *tx, target, source, "admin", "same person").await;
    if r.is_ok() {
        tx.commit().await.unwrap();
    }
    r
}

async fn unmerge(db: &PgPool, target: &str, source: &str) -> Result<links::StoredLink, StoreError> {
    let mut tx = db.begin().await.unwrap();
    let r = links::unmerge(&mut *tx, target, source, "admin", "mistake").await;
    if r.is_ok() {
        tx.commit().await.unwrap();
    }
    r
}

async fn ids_of(db: &PgPool, patient: &str) -> BTreeSet<String> {
    allergies::list(db, patient)
        .await
        .unwrap()
        .into_iter()
        .map(|a| a.id)
        .collect()
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_merge_hides_the_old_record_from_search_and_an_unmerge_brings_it_back() {
    let db = db().await;
    let family = tag("merge");
    let (target, source) = (person(&db, &family).await, person(&db, &family).await);
    let search = || Search {
        family: Some(family.clone()),
        ..Default::default()
    };
    assert_eq!(
        patients_store::search(&db, &search()).await.unwrap().len(),
        2
    );

    let link = merge(&db, &target, &source).await.unwrap();
    assert_eq!((link.version, link.status.as_str()), (1, "active"));
    assert_eq!(
        (link.source.as_str(), link.target.as_str()),
        (source.as_str(), target.as_str())
    );
    assert!(link.match_decision.is_some() && link.match_score.is_some());
    assert_eq!(
        links::merged_into(&db, &source).await.unwrap().as_deref(),
        Some(target.as_str())
    );
    assert_eq!(links::merged_into(&db, &target).await.unwrap(), None);
    assert_eq!(
        links::sources_of(&db, &target).await.unwrap(),
        vec![source.clone()]
    );
    // The old record is not a live patient: not in search, not a duplicate candidate; its own row is unchanged.
    let found = patients_store::search(&db, &search()).await.unwrap();
    assert_eq!(
        found.iter().map(|s| s.id.clone()).collect::<Vec<_>>(),
        vec![target.clone()]
    );
    let probe = Patient {
        names: vec![HumanName {
            family: Some(family.clone()),
            given: vec!["Sam".into()],
        }],
        birth_date: Some("1975-06-01".into()),
        ..Default::default()
    };
    let candidates = patients_store::candidates(&db, &probe).await.unwrap();
    assert!(candidates.iter().all(|c| c.id != source) && candidates.iter().any(|c| c.id == target));
    assert_eq!(
        patients_store::current(&db, &source).await.unwrap().version,
        1
    );
    assert_eq!(links::list(&db, &source).await.unwrap().len(), 1);
    assert_eq!(links::list(&db, &target).await.unwrap().len(), 1);

    let undone = unmerge(&db, &target, &source).await.unwrap();
    assert_eq!(
        (undone.id.as_str(), undone.version, undone.status.as_str()),
        (link.id.as_str(), 2, "reversed")
    );
    assert_eq!(links::merged_into(&db, &source).await.unwrap(), None);
    assert!(links::sources_of(&db, &target).await.unwrap().is_empty());
    assert_eq!(
        patients_store::search(&db, &search()).await.unwrap().len(),
        2
    );
    // Both versions of the link remain, with authors and reasons.
    let rows = sqlx::query("SELECT version, status, reason FROM patient_link_versions WHERE link_id = $1::uuid ORDER BY version")
.bind(link.id.clone())
.fetch_all(&db)
        .await
        .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1].try_get::<String, _>("reason").unwrap(), "mistake");
    // Merging again after an unmerge is a new link.
    let again = merge(&db, &target, &source).await.unwrap();
    assert_ne!(again.id, link.id);
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn bad_merges_are_refused_with_a_reason() {
    let db = db().await;
    let family = tag("refuse");
    let (a, b, c) = (
        person(&db, &family).await,
        person(&db, &family).await,
        person(&db, &family).await,
    );
    let msg = |e: Result<links::StoredLink, StoreError>| match e {
        Err(StoreError::BadQuery(m) | StoreError::NotSamePerson { message: m, .. }) => m,
        other => panic!("expected a refusal, got {other:?}"),
    };
    assert!(msg(merge(&db, &a, &a).await).contains("itself"));
    // A blank reason.
    let mut tx = db.begin().await.unwrap();
    assert!(matches!(
        links::merge(&mut *tx, &a, &b, "x", "   ").await,
        Err(StoreError::BadQuery(_))
    ));
    drop(tx);
    assert_eq!(
        merge(&db, "00000000-0000-4000-8000-000000000000", &b).await,
        Err(StoreError::NotFound)
    );
    assert_eq!(
        merge(&db, &a, "not-a-uuid").await,
        Err(StoreError::NotFound)
    );

    merge(&db, &a, &b).await.unwrap();
    // The record merged away cannot be merged again, and cannot be a surviving record.
    assert!(msg(merge(&db, &c, &b).await).contains("already merged"));
    assert!(msg(merge(&db, &b, &c).await).contains("itself merged into"));
    // No cycles: A survives, so A cannot be merged into B (which is merged into A).
    assert!(msg(merge(&db, &b, &a).await).contains("itself merged into"));
    // Unmerging what is not merged.
    assert!(msg(unmerge(&db, &a, &c).await).contains("not currently merged"));
    assert!(msg(unmerge(&db, &c, &b).await).contains("not currently merged"));

    // Different people, and two different verified national health numbers, are refused.
    let other = Patient {
        names: vec![HumanName {
            family: Some(tag("other")),
            given: vec!["Zed".into()],
        }],
        birth_date: Some("1999-12-31".into()),
        ..Default::default()
    };
    let o = patients_store::create(&db, "t", None, &other)
        .await
        .unwrap()
        .id;
    assert!(msg(merge(&db, &a, &o).await).contains("do not look like the same person"));
    let numbers = |n: &str| Patient {
        names: vec![HumanName {
            family: Some(family.clone()),
            given: vec!["Sam".into()],
        }],
        birth_date: Some("1975-06-01".into()),
        identifiers: vec![electronic_patient_record_matcher::Identifier {
            system: electronic_patient_record_matcher::NATIONAL_NUMBER_SYSTEM.into(),
            value: n.into(),
        }],
        ..Default::default()
    };
    let n1 = patients_store::create(&db, "t", None, &numbers("9434765919"))
        .await
        .unwrap()
        .id;
    let n2 = patients_store::create(&db, "t", None, &numbers("4010232137"))
        .await
        .unwrap()
        .id;
    assert!(msg(merge(&db, &n1, &n2).await).contains("do not look like the same person"));
    // The refusal carries the reasons as stable codes for a client that translates them (CQ-38).
    match merge(&db, &a, &o).await {
        Err(StoreError::NotSamePerson { conflict_codes, .. }) => {
            assert!(conflict_codes.is_array(), "{conflict_codes}");
        }
        other => panic!("expected NotSamePerson, got {other:?}"),
    }
}

/// A valid national number that no other test or earlier run is likely to hold.
fn national_number(salt: u32) -> String {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .subsec_nanos()
        .wrapping_add(salt * 7919);
    (0..)
        .map(|i: u32| format!("{:09}", (seed + i) % 1_000_000_000))
        .find_map(|nine| {
            (0..10)
                .map(|check| format!("{nine}{check}"))
                .find(|n| electronic_patient_record_matcher::is_valid_national_number(n))
        })
        .unwrap()
}

/// The person of [`person`], holding `number` as a national number.
fn numbered(family: &str, number: Option<&str>) -> Patient {
    Patient {
        names: vec![HumanName {
            family: Some(family.into()),
            given: vec!["Sam".into()],
        }],
        birth_date: Some("1975-06-01".into()),
        identifiers: number
            .into_iter()
            .map(|n| electronic_patient_record_matcher::Identifier {
                system: electronic_patient_record_matcher::NATIONAL_NUMBER_SYSTEM.into(),
                value: n.into(),
            })
            .collect(),
        ..Default::default()
    }
}

async fn register(db: &PgPool, patient: &Patient) -> String {
    patients_store::create(db, "t", None, patient)
        .await
        .unwrap()
        .id
}

fn clashes(refused: Result<impl std::fmt::Debug, StoreError>, why: &str) {
    match refused {
        Err(StoreError::NotSamePerson { conflict_codes, .. }) => assert!(
            conflict_codes
                .to_string()
                .contains("different_national_numbers"),
            "{why}: {conflict_codes}"
        ),
        other => panic!("{why}: expected a refusal, got {other:?}"),
    }
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_chain_of_merges_cannot_join_two_different_national_numbers() {
    // CQ-46, H-020: B has no number, so each direct pair is acceptable, and A and C are not.
    let db = db().await;
    let family = tag("bridge");
    let (x, y) = (national_number(1), national_number(2));
    for (why, first, second) in [
        ("the numbered record merged first", Some(&x), Some(&y)),
        ("the other way round", Some(&y), Some(&x)),
    ] {
        let a = register(&db, &numbered(&family, first.map(String::as_str))).await;
        let b = register(&db, &numbered(&family, None)).await;
        let c = register(&db, &numbered(&family, second.map(String::as_str))).await;
        // A into B, then B into C: C would stand for A.
        merge(&db, &b, &a).await.unwrap();
        clashes(merge(&db, &c, &b).await, why);
        // And C into B, where the number that clashes is already underneath the survivor.
        clashes(merge(&db, &b, &c).await, why);
        assert_eq!(
            links::sources_of(&db, &b).await.unwrap(),
            vec![a.clone()],
            "{why}: the first link stands and nothing was added"
        );
        assert_eq!(links::merged_into(&db, &c).await.unwrap(), None, "{why}");
    }
    // The same number written another way is the same number.
    let spaced = format!("{} {} {}", &x[..3], &x[3..6], &x[6..]);
    let a = register(&db, &numbered(&family, Some(&x))).await;
    let b = register(&db, &numbered(&family, None)).await;
    let c = register(&db, &numbered(&family, Some(&spaced))).await;
    merge(&db, &b, &a).await.unwrap();
    merge(&db, &c, &b).await.unwrap();
}

/// Every clash [`links::clashes`] reports, page after page.
async fn every_clash(db: &PgPool) -> Vec<links::Clash> {
    let mut found = Vec::new();
    let mut after: Option<String> = None;
    loop {
        let mut tx = db.begin().await.unwrap();
        let page = links::clashes(&mut tx, after.as_deref()).await.unwrap();
        assert!(page.groups <= usize::try_from(page.limit).unwrap());
        found.extend(page.clashes);
        match page.next {
            Some(next) => after = Some(next),
            None => return found,
        }
    }
}

/// A full page can be the last page. The extra group determines whether to offer another one.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_clash_report_has_a_cursor_only_when_another_group_remains() {
    let db = db().await;
    let mut tx = db.begin().await.unwrap();
    // These survivor ids sort after every generated v4 UUID, even in a shared test database.
    let survivor = |n: i64| format!("ffffffff-ffff-ffff-ffff-{n:012x}");
    let limit = links::CLASH_GROUP_LIMIT;
    let size = usize::try_from(limit).unwrap();
    let body = serde_json::to_value(numbered(&tag("page"), None)).unwrap();
    sqlx::query(
        "WITH pairs AS (
             SELECT gen_random_uuid() AS src,
                    ('ffffffff-ffff-ffff-ffff-' || lpad(to_hex(n), 12, '0'))::uuid AS dst
             FROM generate_series(1, $1::bigint) n
         ), records AS (
             INSERT INTO patient_versions (patient_id, version, author, body)
             SELECT id, 1, 'tester', $2 FROM (SELECT src AS id FROM pairs UNION ALL SELECT dst FROM pairs) ids
         )
         INSERT INTO patient_link_versions
             (link_id, version, author, reason, source_patient_id, target_patient_id, status)
         SELECT gen_random_uuid(), 1, 'tester', 'same person', src, dst, 'active' FROM pairs",
    )
    .bind(limit + 1)
    .bind(body)
    .execute(&mut *tx)
    .await
    .unwrap();

    let first = links::clashes(&mut tx, Some(&survivor(0))).await.unwrap();
    assert_eq!(first.groups, size);
    assert_eq!(first.next, Some(survivor(limit)));
    let last = links::clashes(&mut tx, first.next.as_deref())
        .await
        .unwrap();
    assert_eq!((last.groups, last.next), (1, None));

    let full = links::clashes(&mut tx, Some(&survivor(1))).await.unwrap();
    assert_eq!((full.groups, full.next), (size, None));
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_group_that_already_holds_two_national_numbers_is_found_and_left_as_it_is() {
    // CQ-46, H-020: a group joined before the merge refused it. The refusal cannot be asked to make one, so the
    // second link is written as a merge once wrote it: a row in the link table.
    let db = db().await;
    let family = tag("joined");
    let (x, y) = (national_number(5), national_number(6));
    let a = register(&db, &numbered(&family, Some(&x))).await;
    let b = register(&db, &numbered(&family, None)).await;
    let c = register(&db, &numbered(&family, Some(&y))).await;
    merge(&db, &b, &a).await.unwrap();
    // A group with one number, written two ways, is not a clash.
    let spaced = format!("{} {} {}", &x[..3], &x[3..6], &x[6..]);
    let same = register(&db, &numbered(&family, Some(&spaced))).await;
    let same_into = register(&db, &numbered(&family, None)).await;
    merge(&db, &same_into, &same).await.unwrap();
    let mine = |found: &[links::Clash]| -> Vec<links::Clash> {
        found
            .iter()
            .filter(|f| [&b, &c, &same_into].contains(&&f.survivor))
            .cloned()
            .collect()
    };
    assert_eq!(mine(&every_clash(&db).await), vec![], "nothing clashes yet");

    sqlx::query(
        "INSERT INTO patient_link_versions
             (link_id, version, author, reason, source_patient_id, target_patient_id, status, match_score,
              match_decision)
         VALUES (gen_random_uuid(), 1, 't', 'joined before the check', $1::uuid, $2::uuid, 'active', 0.75, 'review')",
    )
    .bind(&b)
    .bind(&c)
    .execute(&db)
    .await
    .unwrap();
    let found = mine(&every_clash(&db).await);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].survivor, c, "read through the top of the chain");
    let mut records = found[0].records.clone();
    records.sort();
    let mut expected = [a.clone(), c.clone()];
    expected.sort();
    assert_eq!(
        records, expected,
        "the two records that differ, not the one between"
    );
    assert_eq!(
        serde_json::to_value(&found[0].conflict_codes).unwrap(),
        serde_json::json!([{ "code": "different_national_numbers" }])
    );
    // No identifier is in what is reported.
    let said = serde_json::to_string(&found).unwrap();
    assert!(!said.contains(&x) && !said.contains(&y), "{said}");
    // It changed nothing: both links stand.
    assert_eq!(links::merged_into(&db, &a).await.unwrap(), Some(c.clone()));
    // A person separates them, and the group is no longer reported.
    unmerge(&db, &c, &b).await.unwrap();
    assert_eq!(mine(&every_clash(&db).await), vec![]);
    // Something that is not a record id is refused, not read as "from the start".
    let mut tx = db.begin().await.unwrap();
    assert!(matches!(
        links::clashes(&mut tx, Some("not-an-id")).await,
        Err(StoreError::BadQuery(_))
    ));
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn an_edit_cannot_give_a_merged_person_a_second_national_number() {
    // CQ-46: the same joining of two numbers, made by an edit after the merge.
    let db = db().await;
    let family = tag("late");
    let (x, y) = (national_number(3), national_number(4));
    let source = register(&db, &numbered(&family, Some(&x))).await;
    let survivor = register(&db, &numbered(&family, None)).await;
    merge(&db, &survivor, &source).await.unwrap();
    let update = async |version: i32, patient: Patient| {
        let mut tx = db.begin().await.unwrap();
        let r = patients_store::update(&mut *tx, &survivor, version, "t", None, &patient).await;
        if r.is_ok() {
            tx.commit().await.unwrap();
        }
        r
    };
    clashes(
        update(1, numbered(&family, Some(&y))).await,
        "a number that differs from the merged record's",
    );
    assert_eq!(
        patients_store::current(&db, &survivor)
            .await
            .unwrap()
            .version,
        1
    );
    // The number the merged record holds, and an edit that touches no identifier, are both fine.
    update(1, numbered(&family, Some(&x))).await.unwrap();
    let mut moved = numbered(&family, Some(&x));
    moved.birth_date = Some("1975-06-02".into());
    update(2, moved).await.unwrap();
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_merge_that_would_make_a_chain_too_long_to_read_is_refused() {
    let db = db().await;
    let family = tag("deep");
    let mut people = Vec::new();
    for _ in 0..18 {
        people.push(person(&db, &family).await);
    }
    for i in 0..16 {
        merge(&db, &people[i + 1], &people[i]).await.unwrap();
    }
    // Sixteen merges: the top is found.
    assert_eq!(
        links::merged_into(&db, &people[0])
            .await
            .unwrap()
            .as_deref(),
        Some(people[16].as_str())
    );
    // A seventeenth is refused and nothing is appended (CQ-50): the first record could not be read.
    let too_long = |r: Result<links::StoredLink, StoreError>| match r {
        Err(StoreError::BadQuery(m)) => {
            assert_eq!(
                links::refusal(&m).map(|r| r.0),
                Some("chain_too_long"),
                "{m}"
            );
        }
        other => panic!("expected chain_too_long, got {other:?}"),
    };
    too_long(merge(&db, &people[17], &people[16]).await);
    assert_eq!(links::merged_into(&db, &people[16]).await.unwrap(), None);
    for p in &people {
        links::merged_into(&db, p)
            .await
            .expect("every record reads");
    }
    // A short record merged into the deep top lengthens no chain past sixteen.
    let leaf = person(&db, &family).await;
    merge(&db, &people[16], &leaf).await.unwrap();
    // The depth is that of the deepest branch merged away, not of the record named: one more above it is too long.
    let top = person(&db, &family).await;
    too_long(merge(&db, &top, &people[16]).await);
    // A chain already too long (written before this check) is an error, not a wrong answer, and can be undone.
    sqlx::query(
        "INSERT INTO patient_link_versions
             (link_id, version, author, reason, source_patient_id, target_patient_id, status)
         VALUES (gen_random_uuid(), 1, 't', 'older data', $1::uuid, $2::uuid, 'active')",
    )
    .bind(&people[16])
    .bind(&people[17])
    .execute(&db)
    .await
    .unwrap();
    let e = links::merged_into(&db, &people[0]).await.unwrap_err();
    assert!(e.to_string().contains("more than 16"), "{e}");
    // Shorter chains from the same top are unaffected.
    assert_eq!(
        links::merged_into(&db, &people[1])
            .await
            .unwrap()
            .as_deref(),
        Some(people[17].as_str())
    );
    unmerge(&db, &people[17], &people[16]).await.unwrap();
    assert_eq!(
        links::merged_into(&db, &people[0])
            .await
            .unwrap()
            .as_deref(),
        Some(people[16].as_str())
    );
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn chains_resolve_to_the_top_and_unmerging_a_middle_link_splits_them() {
    let db = db().await;
    let family = tag("chain");
    let (a, b, c) = (
        person(&db, &family).await,
        person(&db, &family).await,
        person(&db, &family).await,
    );
    merge(&db, &b, &a).await.unwrap(); // A -> B
    merge(&db, &c, &b).await.unwrap(); // B -> C
    assert_eq!(
        links::merged_into(&db, &a).await.unwrap().as_deref(),
        Some(c.as_str())
    );
    assert_eq!(
        links::merged_into(&db, &b).await.unwrap().as_deref(),
        Some(c.as_str())
    );
    let mut sources = links::sources_of(&db, &c).await.unwrap();
    sources.sort();
    let mut want = vec![a.clone(), b.clone()];
    want.sort();
    assert_eq!(sources, want);
    unmerge(&db, &c, &b).await.unwrap(); // B is live again; A still points at B
    assert_eq!(links::merged_into(&db, &b).await.unwrap(), None);
    assert_eq!(
        links::merged_into(&db, &a).await.unwrap().as_deref(),
        Some(b.as_str())
    );
    assert_eq!(
        links::sources_of(&db, &c).await.unwrap(),
        Vec::<String>::new()
    );
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn allergies_follow_the_merge_by_provenance_and_return_on_unmerge() {
    let db = db().await;
    let family = tag("allergy");
    let (t, s) = (person(&db, &family).await, person(&db, &family).await);
    let on_source = allergies::create(&db, &s, "n", None, &allergy("Penicillin"))
        .await
        .unwrap();
    let on_target = allergies::create(&db, &t, "n", None, &allergy("Latex"))
        .await
        .unwrap();
    let (before_t, before_s) = (ids_of(&db, &t).await, ids_of(&db, &s).await);
    assert_eq!((before_t.len(), before_s.len()), (1, 1));

    merge(&db, &t, &s).await.unwrap();
    // The surviving record shows both, and each allergy still names the record it was made on.
    let both = allergies::list(&db, &t).await.unwrap();
    assert_eq!(both.len(), 2);
    assert!(
        both.iter()
            .any(|a| a.id == on_source.id && a.patient_id == s)
    );
    assert!(
        both.iter()
            .any(|a| a.id == on_target.id && a.patient_id == t)
    );
    let Summary::Active { items } = allergies::summary(&db, &t).await.unwrap() else {
        panic!()
    };
    assert_eq!(items.len(), 2);
    // The merged-away record reads as itself.
    assert_eq!(ids_of(&db, &s).await, before_s);

    // An allergy found through the surviving record can be ended there; it keeps its own patient.
    let mut ended = on_source.allergy.clone();
    ended.status = Status::Inactive;
    let v2 = allergies::update(&db, &t, &on_source.id, 1, "dr", Some("resolved"), &ended)
        .await
        .unwrap();
    assert_eq!((v2.version, v2.patient_id.as_str()), (2, s.as_str()));

    unmerge(&db, &t, &s).await.unwrap();
    assert_eq!(
        ids_of(&db, &t).await,
        before_t,
        "the surviving record has only its own again"
    );
    assert_eq!(
        ids_of(&db, &s).await,
        before_s,
        "the other record has its own again"
    );
    assert_eq!(
        allergies::current(&db, &s, &on_source.id)
            .await
            .unwrap()
            .version,
        2
    );
}

/// A tiny deterministic generator, so a failing sequence can be replayed from its seed.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from((self.0 >> 33) % n as u64).unwrap()
    }
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn property_unmerging_everything_restores_every_record_exactly() {
    let db = db().await;
    for seed in 1..=6u64 {
        let family = tag(&format!("prop{seed}"));
        let mut rng = Lcg(seed * 7919);
        let people: Vec<String> = {
            let mut v = Vec::new();
            for _ in 0..4 {
                v.push(person(&db, &family).await);
            }
            v
        };
        // The model: who each allergy was made on, and the active merges (source index -> target).
        let mut own: Vec<Vec<String>> = vec![Vec::new(); 4];
        let mut parent: HashMap<usize, usize> = HashMap::new();
        let top = |parent: &HashMap<usize, usize>, mut i: usize| {
            while let Some(&p) = parent.get(&i) {
                i = p;
            }
            i
        };
        let expected = |own: &Vec<Vec<String>>,
                        parent: &HashMap<usize, usize>,
                        p: usize|
         -> BTreeSet<String> {
            // p plus everyone whose chain of merges ends at or passes through p.
            (0..4)
                .filter(|&q| {
                    let mut i = q;
                    loop {
                        if i == p {
                            return true;
                        }
                        match parent.get(&i) {
                            Some(&n) => i = n,
                            None => return false,
                        }
                    }
                })
                .flat_map(|q| own[q].clone())
                .collect()
        };

        for step in 0..40 {
            match rng.next(3) {
                0 => {
                    let p = rng.next(4);
                    let a = allergies::create(
                        &db,
                        &people[p],
                        "n",
                        None,
                        &allergy(&format!("Thing{seed}-{step}")),
                    )
                    .await
                    .unwrap();
                    own[p].push(a.id);
                }
                1 => {
                    let (s, t) = (rng.next(4), rng.next(4));
                    let allowed = s != t && !parent.contains_key(&s) && !parent.contains_key(&t);
                    let got = merge(&db, &people[t], &people[s]).await;
                    assert_eq!(
                        got.is_ok(),
                        allowed,
                        "seed {seed} step {step}: merge {s}->{t}: {got:?}"
                    );
                    if allowed {
                        parent.insert(s, t);
                    }
                }
                _ => {
                    let active: Vec<(usize, usize)> =
                        parent.iter().map(|(&s, &t)| (s, t)).collect();
                    if active.is_empty() {
                        continue;
                    }
                    let (s, t) = active[rng.next(active.len())];
                    unmerge(&db, &people[t], &people[s]).await.unwrap();
                    parent.remove(&s);
                }
            }
            for p in 0..4 {
                assert_eq!(
                    ids_of(&db, &people[p]).await,
                    expected(&own, &parent, p),
                    "seed {seed} step {step}: person {p}"
                );
                assert_eq!(
                    links::merged_into(&db, &people[p]).await.unwrap(),
                    parent
                        .contains_key(&p)
                        .then(|| people[top(&parent, p)].clone()),
                    "seed {seed} step {step}: merged_into {p}"
                );
            }
        }
        // Undo everything that is still merged: every record has exactly its own allergies again,
        // and no allergy row was ever moved or changed.
        let active: Vec<(usize, usize)> = parent.iter().map(|(&s, &t)| (s, t)).collect();
        for (s, t) in active {
            unmerge(&db, &people[t], &people[s]).await.unwrap();
        }
        for p in 0..4 {
            assert_eq!(
                ids_of(&db, &people[p]).await,
                own[p].iter().cloned().collect::<BTreeSet<_>>(),
                "seed {seed}: person {p} after unmerging everything"
            );
            for id in &own[p] {
                assert_eq!(
                    allergies::current(&db, &people[p], id)
                        .await
                        .unwrap()
                        .patient_id,
                    people[p]
                );
            }
        }
    }
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn two_merges_of_the_same_record_into_different_targets_get_one_winner() {
    let db = db().await;
    let family = tag("race");
    let (t1, t2, s) = (
        person(&db, &family).await,
        person(&db, &family).await,
        person(&db, &family).await,
    );
    let (a, b) = tokio::join!(merge(&db, &t1, &s), merge(&db, &t2, &s));
    assert_eq!(
        [a.is_ok(), b.is_ok()].iter().filter(|x| **x).count(),
        1,
        "{a:?} / {b:?}"
    );
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn link_versions_cannot_be_changed_or_removed() {
    let db = db().await;
    let family = tag("immutable");
    let (t, s) = (person(&db, &family).await, person(&db, &family).await);
    let link = merge(&db, &t, &s).await.unwrap();
    for sql in [
        format!(
            "UPDATE patient_link_versions SET reason = 'x' WHERE link_id = '{}'",
            link.id
        ),
        format!(
            "DELETE FROM patient_link_versions WHERE link_id = '{}'",
            link.id
        ),
        "TRUNCATE patient_link_versions".to_string(),
    ] {
        let e = sqlx::raw_sql(AssertSqlSafe(sql.to_string()))
            .execute(&db)
            .await
            .unwrap_err()
            .to_string();
        assert!(e.contains("append-only"), "{sql}: {e}");
    }
}

/// Each merge alone is sound, so only the lock stops the two together, after which neither record would be on top (H-020).
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn two_records_cannot_be_merged_into_each_other_at_the_same_moment() {
    let db = db().await;
    let family = tag("circle");
    let (a, b) = (person(&db, &family).await, person(&db, &family).await);
    // A into B is written and not committed, so nobody else can see it yet.
    let mut first = db.begin().await.unwrap();
    links::merge(&mut *first, &b, &a, "admin", "same person")
        .await
        .unwrap();
    let second = {
        let (db, a, b) = (db.clone(), a.clone(), b.clone());
        tokio::spawn(async move { merge(&db, &a, &b).await })
    };
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(
        !second.is_finished(),
        "the second merge waits for the first"
    );
    first.commit().await.unwrap();
    assert!(
        matches!(second.await.unwrap(), Err(StoreError::BadQuery(_))),
        "and is refused by it"
    );
    assert_eq!(links::merged_into(&db, &a).await.unwrap(), Some(b.clone()));
    assert_eq!(links::merged_into(&db, &b).await.unwrap(), None);
}
