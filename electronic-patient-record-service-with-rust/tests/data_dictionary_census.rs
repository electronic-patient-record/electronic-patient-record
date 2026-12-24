//! The data dictionary (DX-5): every field that a person can write into a patient's record has a meaning, says what its
//! absence means, and names the rules that apply to it or `none`. A new field, or a new kind of record, fails here first.
//!
//! The fields are read from the API document, which `openapi_census` holds to the routes, and whose own tests hold most
//! record schemas to the types.

use electronic_patient_record::{data_dictionary, openapi};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Bodies that are an act on a record or a step in its life and not a record: they name what they change.
const ACTS: [&str; 19] = [
    "ChangeAdjustment",
    "CreateAllergyStatement",
    "CreateAmendment",
    "DisclosureTold",
    "EndWatchEntry",
    "LabelChange",
    "LinkRequest",
    "MarkAskedInError",
    "MarkAssessmentInError",
    "MarkDeclineInError",
    "MarkDisclosureInError",
    "MarkJudgementInError",
    "MarkSuspicionOutcomeInError",
    "OpenBreakGlass",
    "Printed",
    "ReferralEvent",
    "SignOffResult",
    "StepDeathAssertion",
    "UpdateAmendment",
];

/// Rules that are about a whole registration, or a field that is not taken, and so about no field.
const NO_FIELD: [&str; 2] = ["DQ-3", "DQ-47"];

fn ref_of(schema: &Value) -> Option<&str> {
    let choices = ["oneOf", "anyOf"]
        .into_iter()
        .filter_map(|k| schema[k].as_array())
        .flatten();
    std::iter::once(schema)
        .chain(choices)
        .find_map(|s| s["$ref"].as_str())?
        .rsplit('/')
        .next()
}

/// The schemas of the records: what each body written under a patient holds, or the body itself where its fields are the
/// record's own.
fn records(doc: &Value) -> BTreeSet<String> {
    let schemas = &doc["components"]["schemas"];
    let mut out = BTreeSet::new();
    for (path, operations) in doc["paths"].as_object().unwrap() {
        if !path.starts_with("/api/patients") {
            continue;
        }
        for method in ["post", "put"] {
            let body = &operations[method]["requestBody"]["content"]["application/json"]["schema"];
            let Some(name) = ref_of(body) else { continue };
            if ACTS.contains(&name) {
                continue;
            }
            let held: BTreeSet<String> = schemas[name]["properties"]
                .as_object()
                .unwrap_or_else(|| panic!("{name} has no fields: say in ACTS that it is no record"))
                .values()
                .filter_map(ref_of)
                .map(str::to_string)
                .collect();
            if held
                .iter()
                .all(|h| h == "LateEntry" || h == "DeathOccurred")
            {
                out.insert(name.to_string());
            }
            out.extend(held);
        }
    }
    out
}

/// Each field of a schema: its name, its description, and whether it must be sent. A field held by reference is one field
/// here; its own schema is read apart.
fn walk(schemas: &Value, name: &str, schema: &Value, out: &mut BTreeMap<String, (String, bool)>) {
    let Some(properties) = schema["properties"].as_object() else {
        return;
    };
    let required = schema["required"].as_array();
    for (key, field) in properties {
        let name = format!("{name}.{key}");
        let target = ref_of(field).map_or(field, |r| &schemas[r]);
        let said = field["description"]
            .as_str()
            .or(target["description"].as_str());
        let must = required.is_some_and(|all| all.iter().any(|r| r == key));
        out.insert(name.clone(), (said.unwrap_or("").to_string(), must));
        if ref_of(field).is_none() {
            walk(schemas, &name, field.get("items").unwrap_or(field), out);
        }
    }
}

fn fields_of(doc: &Value) -> BTreeMap<String, (String, bool)> {
    let schemas = &doc["components"]["schemas"];
    let mut out = BTreeMap::new();
    for name in records(doc) {
        walk(schemas, &name, &schemas[&name], &mut out);
    }
    out
}

#[test]
fn every_field_of_a_record_is_in_the_dictionary_and_has_a_meaning() {
    let written = fields_of(&openapi::document());
    assert!(
        written.len() > 200,
        "the fields are no longer found: {}",
        written.len()
    );
    let mut listed = BTreeMap::new();
    for f in data_dictionary::fields() {
        assert!(
            listed.insert(f.name.to_string(), f).is_none(),
            "{} is there twice",
            f.name
        );
    }
    let missing: Vec<&String> = written
        .keys()
        .filter(|k| !listed.contains_key(*k))
        .collect();
    assert!(
        missing.is_empty(),
        "add to src/data_dictionary.tsv: {missing:#?}"
    );
    let gone: Vec<&String> = listed
        .keys()
        .filter(|k| !written.contains_key(*k))
        .collect();
    assert!(
        gone.is_empty(),
        "in the dictionary and in no record: {gone:#?}"
    );

    for (name, (said, must)) in &written {
        let row = listed[name];
        assert!(!said.is_empty(), "{name} has no meaning");
        assert!(
            said.starts_with(row.meaning),
            "{name}: the API document does not give the dictionary's meaning"
        );
        assert_eq!(
            *must,
            row.absent == "-",
            "{name}: `-` says that it must be sent"
        );
        assert!(
            !row.absent.is_empty(),
            "{name} does not say what its absence means"
        );
    }
}

#[test]
fn every_rule_named_is_in_the_catalogue_and_every_rule_about_a_field_is_named() {
    let catalogue = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../spec/data-quality/rules.csv"),
    )
    .unwrap();
    let rules: BTreeSet<&str> = catalogue
        .lines()
        .skip(1)
        .filter_map(|l| l.split(',').next())
        .collect();
    let mut named: BTreeSet<&str> = NO_FIELD.into();
    for f in data_dictionary::fields().filter(|f| f.rules != "none") {
        for rule in f.rules.split(';') {
            assert!(rules.contains(rule), "{}: no rule {rule}", f.name);
            named.insert(rule);
        }
    }
    assert_eq!(
        named, rules,
        "a rule is on no field: name it, or say in NO_FIELD why not"
    );
}

#[test]
fn a_new_field_and_a_new_record_are_found() {
    let mut doc = openapi::document();
    let before = fields_of(&doc);
    doc["components"]["schemas"]["AllergyRecord"]["properties"]["planted"] =
        serde_json::json!({"type": "string"});
    doc["components"]["schemas"]["Planted"] =
        serde_json::json!({"properties": {"one": {"type": "string"}}});
    doc["paths"]["/api/patients/{id}/planted"]["post"]["requestBody"]["content"]["application/json"]
        ["schema"] = serde_json::json!({"$ref": "#/components/schemas/Planted"});
    let new: Vec<String> = fields_of(&doc)
        .into_keys()
        .filter(|k| !before.contains_key(k))
        .collect();
    assert_eq!(new, ["AllergyRecord.planted", "Planted.one"]);
}
