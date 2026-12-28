//! The OpenAPI document (task OS-7), served at `GET /api/openapi.json` and kept in
//! `openapi.json` at the crate root.
//!
//! It is **derived**, never written by hand: the paths and methods are the routes the service
//! really serves ([`crate::controllers::all_routes`]), and each operation carries the resource and
//! action of its row in the policy table ([`crate::routes::TABLE`]). A route that is served but
//! missing from the document is therefore not possible, and `tests/openapi_census.rs` fails when
//! the committed copy differs from what this module produces.
//!
//! **What it describes of bodies:** the error bodies, which `api_error.rs` builds in one place
//! (`components.schemas.Error`, `ErrorList` and `OperationOutcome`, referenced by the 401 and 403
//! responses; a unit test checks real `ApiError` bodies against the required keys). **What it does
//! not describe:** any request body or success response except the patient create and update pair below, so a client cannot be generated from it.
//! The patient identity record (`Patient`, `Stored`, `CreatePatient`, `UpdatePatient`) is described for
//! `POST /api/patients` and `PUT /api/patients/{id}`; unit tests compare each schema's property names
//! with the fields the real types serialise, in both directions. It is an inventory of the surface with its authentication and authorization requirements, not
//! a contract. FHIR resource shapes are in `/fhir/R4/metadata`.

use crate::{auth, policy::Resource, routes};
use axa::prelude::*;
use axa::problem::PROBLEM_JSON;
use axum::{Json, response::Response};
use serde_json::{Map, Value, json};

/// The served `(method, path template)` pairs, normalised to `{name}` segments.
#[must_use]
pub fn served() -> Vec<(String, String)> {
    routes::mounted()
        .into_iter()
        .map(|(method, path)| (method, routes::normalise(&path)))
        .collect()
}

/// The operation id of a route: the lower-case method followed by the path's segments in capitals with the braces
/// removed, so `GET /api/patients/{id}` is `getApiPatientsId`. The census requires them to be unique.
fn operation_id(method: &str, path: &str) -> String {
    let words: Vec<String> = path
        .split('/')
        .filter(|s| !s.is_empty())
        .map(|s| {
            let s = s.trim_start_matches('{').trim_end_matches('}');
            let mut c = s.chars();
            c.next().map_or_else(String::new, |f| {
                f.to_uppercase().collect::<String>() + c.as_str()
            })
        })
        .collect();
    format!("{}{}", method.to_ascii_lowercase(), words.concat())
}

/// The tag a route is grouped under: the segment after `api` (`/api/patients/{id}` is `patients`), `fhir-r4` or `fhir-r5`
/// for the FHIR routes, else the first segment with any leading underscore removed, else `root`.
fn tag(path: &str) -> String {
    let mut parts = path.split('/').filter(|s| !s.is_empty());
    match (parts.next(), parts.next()) {
        (Some("api"), Some(second)) => second.to_string(),
        (Some("fhir"), Some(release)) => format!("fhir-{}", release.to_ascii_lowercase()),
        (Some(first), _) => first.trim_start_matches('_').to_string(),
        _ => "root".to_string(),
    }
}

/// The `parameters` entries for the `{name}` segments of a path: each a required string in the path.
fn path_parameters(path: &str) -> Vec<Value> {
    path.split('/')
        .filter_map(|s| s.strip_prefix('{').and_then(|s| s.strip_suffix('}')))
        .map(|name| {
            json!({"name": name, "in": "path", "required": true, "schema": {"type": "string"}})
        })
        .collect()
}

/// The route table's name for a resource kind, as the document's `x-resource` extension writes it.
fn resource_name(resource: Resource) -> String {
    format!("{resource:?}")
}

/// The media type and schema of an error body on `path`: an `OperationOutcome` under `/fhir`.
fn error_ref(path: &str) -> (&'static str, Value) {
    if path.starts_with("/fhir/") {
        (
            "application/fhir+json",
            json!({"$ref": "#/components/schemas/OperationOutcome"}),
        )
    } else {
        (PROBLEM_JSON, json!({"$ref": "#/components/schemas/Error"}))
    }
}

/// A named body schema under its media type: `application/problem+json` for a problem, the error
/// bodies `api_error.rs` builds, and `application/json` for anything else.
fn body_ref(description: &str, name: &str) -> Value {
    let media = if matches!(
        name,
        "Error" | "ErrorList" | "DuplicateConflict" | "VersionConflict"
    ) {
        PROBLEM_JSON
    } else {
        "application/json"
    };
    json!({"description": description, "content": {media: {
        "schema": {"$ref": format!("#/components/schemas/{name}")}}}})
}

/// An RFC 9457 body: the members `ApiError::problem` always sends, then this schema's own.
fn problem_schema(description: &str, required: &[&str], properties: &Value) -> Value {
    let mut all = json!({
        "type": {"type": "string"},
        "title": {"type": "string"},
        "status": {"type": "integer"},
        "detail": {"type": "string"}
    });
    crate::json::extend(&mut all, properties);
    let mut names = vec!["type", "title", "status", "detail"];
    names.extend_from_slice(required);
    json!({
        "type": "object", "required": names, "properties": all,
        "additionalProperties": true, "description": description
    })
}

/// The patient identity schemas, matching the matcher's `Patient`, `patients_store::Stored` and the
/// request types in `controllers/patients.rs`.
fn identity_schemas() -> Value {
    let pair = json!({"type": "object", "required": ["system", "value"],
        "properties": {"system": {"type": "string"}, "value": {"type": "string"}}});
    json!({
        "Patient": {
            "type": "object",
            "description": "The thin identity record (the matcher's Patient). Absent evidence is null or empty, never zero.",
            "properties": {
                "id": {"type": ["string", "null"]},
                "names": {"type": "array", "items": {"type": "object", "properties": {
                    "family": {"type": ["string", "null"]},
                    "given": {"type": "array", "items": {"type": "string"}}}}},
                "birth_date": {"type": ["string", "null"], "description": "ISO 8601; may be partial (YYYY, YYYY-MM, YYYY-MM-DD)."},
                "sex": {"enum": ["male", "female", "other", "unknown", null]},
                "identifiers": {"type": "array", "items": pair.clone()},
                "addresses": {"type": "array", "items": {"type": "object", "properties": {
                    "postal_code": {"type": ["string", "null"]}}}},
                "telecom": {"type": "array", "items": pair},
                "temporary_identity": {"type": "boolean", "default": false, "description": "Set by a person for someone who cannot yet be identified. The names and birth date are then not evidence (matcher rule 7), and the record can never be linked automatically. Absent means false. Every write replaces the whole record, so a write that drops this needs a reason, or it is refused with temporary_identity_reason_required."}
            }
        },
        "Stored": {
            "type": "object", "required": ["id", "version", "author", "patient"],
            "properties": {
                "id": {"type": "string", "description": "Server-assigned UUID."},
                "version": {"type": "integer", "description": "1 for the first version."},
                "author": {"type": "string"},
                "patient": {"$ref": "#/components/schemas/Patient"},
                "drill": {"type": "boolean"}
            }
        },
        "CreatePatient": {
            "type": "object", "required": ["patient"],
            "properties": {
                "patient": {"$ref": "#/components/schemas/Patient"},
                "reason": {"type": ["string", "null"]},
                "override_reason": {"type": ["string", "null"], "description": "Register despite likely duplicates (409 otherwise); a reason is required."},
                "drill": {"type": "boolean", "description": "Register a drill or test record, not a real patient (EC-10). Only a clinical administrator may: anyone else is a 403 and nothing is registered. It cannot be changed later."}
            }
        },
        "UpdatePatient": {
            "type": "object", "required": ["patient", "expected_version"],
            "properties": {
                "patient": {"$ref": "#/components/schemas/Patient"},
                "expected_version": {"type": "integer", "description": "Any other current version is a 409."},
                "reason": {"type": ["string", "null"]}
            }
        },
        "PatientView": {
            "type": "object",
            "required": ["id", "version", "author", "patient", "replaces", "merges", "site_time_zone", "site_time_zone_set"],
            "description": "A patient as read: the stored version plus the photo version, merge status and the site time zone.",
            "properties": {
                "id": {"type": "string"},
                "version": {"type": "integer"},
                "author": {"type": "string"},
                "patient": {"$ref": "#/components/schemas/Patient"},
                "drill": {"type": "boolean"},
                "photo_version": {"type": ["integer", "null"], "description": "Null when there is no photo or it was withdrawn."},
                "photo_record_version": {"type": ["integer", "null"], "description": "The latest photo record's version, a withdrawal included; send it as expected_version when writing a photo. Null when none was ever recorded."},
                "replaced_by": {"type": ["string", "null"], "description": "The surviving record, when this one was merged away."},
                "replaces": {"type": "array", "items": {"type": "string"}},
                "merges": {"type": "array", "description": "The active merges behind replaces, link by link, nearest this record first: what can be undone, at /api/patients/{target}/unmerge.", "items": {"type": "object", "required": ["source", "target"], "properties": {"source": {"type": "string"}, "target": {"type": "string"}}}},
                "site_time_zone": {"type": "string"},
                "site_time_zone_set": {"type": "boolean", "description": "False when EPR_SITE_TIME_ZONE is unset and site_time_zone is only the default, UTC: a typed time must not be read in it."}
            }
        },
        "PatientSearchResults": {
            "type": "object", "required": ["results", "limit"],
            "description": "One page, filled past patients whose refusal of disclosure hides them from the caller, so that a short page does not say how many were hidden. limit (1 to 50) and cursor are query parameters; Link: rel=\"next\" names the next page when more may follow, holds only for the same caller and purpose of use, and a cursor from anywhere else is a 400. There is no total.",
            "properties": {
                "results": {"type": "array", "items": {"$ref": "#/components/schemas/Stored"}},
                "limit": {"type": "integer", "description": "The most results returned."}
            }
        },
        "DuplicateConflict": problem_schema(
            "409 on create: likely duplicates. A candidate the caller may not see is {\"restricted\": true}.",
            &["candidates", "candidates_cut"],
            &json!({
                "candidates": {"type": "array", "items": {"type": "object"}},
                "candidates_cut": {"type": "boolean"}
            }),
        ),
        "DependencyReport": {
            "type": "object", "required": ["ok", "checked", "degraded"],
            "description": "What was asked and what did not answer, as labels: database, keycloak, paseto-keys.",
            "properties": {
                "ok": {"type": "boolean"},
                "checked": {"type": "array", "items": {"type": "string"}},
                "degraded": {"type": "array", "items": {"type": "string"}}
            }
        },
        "PhotoVersion": {
            "type": "object", "required": ["version", "withdrawn"],
            "description": "What a photo write answers: the new version, and whether it withdrew the photo.",
            "properties": {"version": {"type": "integer"}, "withdrawn": {"type": "boolean"}}
        },
        "VersionConflict": problem_schema(
            "409 on update: expected_version is not the current one.",
            &["current_version"],
            &json!({"current_version": {"type": "integer"}}),
        )
    })
}

/// The schemas for allergies: the record, the stored version, the create and update bodies, the "no known allergies"
/// statement and the list. A unit test compares their property names with what the real types serialise.
fn allergy_schemas() -> Value {
    json!({
        "AllergyRecord": {
            "type": "object", "required": ["substance", "status"],
            "description": "One allergy as recorded. An absent optional field means not stated; criticality is never defaulted to low.",
            "properties": {
                "substance": {"type": "string", "maxLength": 200, "description": "In words; required."},
                "coding": {"type": "object", "required": ["system", "code"], "properties": {
                    "system": {"type": "string", "description": "A URI; a SNOMED CT code is checked."},
                    "code": {"type": "string", "maxLength": 64}}},
                "category": {"enum": ["food", "medication", "environment", "biologic"]},
                "criticality": {"enum": ["low", "high", "unable-to-assess"]},
                "reaction": {"type": "string", "maxLength": 500},
                "onset": {"type": "string", "description": "YYYY, YYYY-MM or YYYY-MM-DD."},
                "status": {"enum": ["active", "inactive", "entered-in-error"]},
                "late_entry": {"$ref": "#/components/schemas/LateEntry"}
            }
        },
        "LateEntry": {
            "type": "object", "required": ["occurred_at", "source"], "additionalProperties": false,
            "description": "For an entry written after the care happened (CA-9). recorded_at stays the time of writing.",
            "properties": {
                "occurred_at": {"type": "string", "format": "date-time", "description": "When it happened: RFC 3339 with an offset, from 1900, not after the time of writing (5 minutes of skew allowed). Answered in UTC."},
                "source": {"enum": ["downtime", "retrospective"], "description": "downtime: written on paper during a downtime; retrospective: recorded later for another reason."}
            }
        },
        "StoredAllergy": {
            "type": "object",
            "required": ["id", "patient_id", "version", "author", "recorded_at", "allergy"],
            "properties": {
                "id": {"type": "string"}, "patient_id": {"type": "string"},
                "version": {"type": "integer"}, "author": {"type": "string"},
                "recorded_at": {"type": "string", "description": "UTC."},
                "allergy": {"$ref": "#/components/schemas/AllergyRecord"}
            }
        },
        "CreateAllergy": {
            "type": "object", "required": ["allergy"],
            "properties": {
                "allergy": {"$ref": "#/components/schemas/AllergyRecord"},
                "reason": {"type": ["string", "null"]}
            }
        },
        "UpdateAllergy": {
            "type": "object", "required": ["allergy", "expected_version"],
            "properties": {
                "allergy": {"$ref": "#/components/schemas/AllergyRecord"},
                "expected_version": {"type": "integer"},
                "reason": {"type": ["string", "null"]}
            }
        },
        "CreateAllergyStatement": {
            "type": "object", "required": ["none_known", "expected_version"],
            "description": "State, or withdraw, \"no known allergies\". Refused with 422 if an active allergy exists, or if there is no statement to withdraw.",
            "properties": {
                "none_known": {"type": "boolean", "description": "true states it; false withdraws an earlier statement."},
                "expected_version": {"type": "integer", "description": "The statement version last seen; 0 for none."},
                "reason": {"type": ["string", "null"]}
            }
        },
        "AllergyStatement": {
            "type": "object", "required": ["version", "author", "recorded_at", "no_known_allergies"],
            "properties": {
                "version": {"type": "integer", "description": "1 for the first statement."},
                "author": {"type": "string"},
                "recorded_at": {"type": "string", "description": "UTC."},
                "no_known_allergies": {"type": "boolean", "description": "false when the statement was withdrawn."}
            }
        },
        "AllergyList": {
            "type": "object", "required": ["allergies", "statement", "summary", "amendment_notices"],
            "description": "Every allergy in every status, the no-known-allergies statement, the banner summary and amendment notices by allergy id. The statement, summary and notices are described only as objects.",
            "properties": {
                "allergies": {"type": "array", "items": {"$ref": "#/components/schemas/StoredAllergy"}},
                "statement": {"type": ["object", "null"]},
                "summary": {"type": "object", "required": ["state"], "additionalProperties": true, "properties": {"state": {"type": "string"}}},
                "amendment_notices": {"type": "object"}
            }
        },
        "AllergyAsAt": {
            "type": "object",
            "required": ["id", "patient_id", "version", "author", "recorded_at", "allergy", "changed_since"],
            "properties": {
                "id": {"type": "string"}, "patient_id": {"type": "string"},
                "version": {"type": "integer"}, "author": {"type": "string"},
                "recorded_at": {"type": "string", "description": "UTC."},
                "allergy": {"$ref": "#/components/schemas/AllergyRecord"},
                "changed_since": {"type": "boolean", "description": "A later version exists: this is no longer what the record says."}
            }
        },
        "AllergiesAsAt": {
            "type": "object", "required": ["basis", "left_out", "as_at", "read_at", "allergies", "statement", "summary"],
            "description": "The allergies, the no-known-allergies statement and the banner summary as they stood at `as_at`. It is not the record as it stands now.",
            "properties": {
                "basis": {"const": crate::controllers::RECONSTRUCTION, "description": "Rebuilt from the versions that were stored. Not what anyone was shown: never use it to say what a clinician saw."},
                "left_out": {"type": "array", "items": {"enum": crate::controllers::LEFT_OUT}, "description": "What could have changed what was seen, and is not here."},
                "as_at": {"type": "string", "description": "UTC."},
                "read_at": {"type": "string", "description": "UTC."},
                "allergies": {"type": "array", "items": {"$ref": "#/components/schemas/AllergyAsAt"}},
                "statement": {"type": ["object", "null"]},
                "summary": {"type": "object", "required": ["state"], "additionalProperties": true, "properties": {"state": {"type": "string"}}}
            }
        }
    })
}

/// The list, as-at, version and write schemas of one kind of entry (`controllers/entries.rs`): `record` is the record's
/// schema, `stored` a stored version, and `list` the prefix of the rest.
fn entry_schemas(record: &str, stored: &str, list: &str) -> Value {
    let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
    let summary = json!({"type": "object", "required": ["state"], "additionalProperties": true,
        "description": "`not-recorded` is unknown, never none. With `partial`, entries may be withheld from this reader, and what one of them could change is `not-stated`.",
        "properties": {"state": {"type": "string"}, "partial": {"const": true}}});
    let completeness = json!({"enum": ["whole", "partial", "unstated"],
        "description": "`partial`: entries with a security label are withheld from this reader, `withheld` of them. `unstated`: this reader is not told whether any are. Only `whole` is all there is."});
    let withheld = json!({"type": "integer", "minimum": 1_u32, "description": "With `partial`: how many. Never which."});
    let labels = json!({"type": "array", "items": {"type": "string"}, "description": "The entry's security labels now, by code, whichever version this is."});
    let at = format!("{stored}AsAt");
    let mut out = json!({});
    crate::json::set(
        &mut out,
        stored,
        json!({
            "type": "object",
            "required": ["id", "patient_id", "version", "author", "recorded_at", "reason", "labels", "record"],
            "properties": {
                "id": {"type": "string"}, "patient_id": {"type": "string"},
                "version": {"type": "integer"}, "author": {"type": "string"},
                "recorded_at": {"type": "string", "description": "UTC."},
                "reason": {"type": ["string", "null"], "description": "Why this version was written; always there from version 2."},
                "labels": labels.clone(),
                "record": reference(record)
            }
        }),
    );
    crate::json::set(
        &mut out,
        &format!("Create{record}"),
        json!({
            "type": "object", "required": ["record"], "additionalProperties": false,
            "properties": {
                "record": reference(record),
                "reason": {"type": ["string", "null"], "maxLength": 500_u32}
            }
        }),
    );
    crate::json::set(
        &mut out,
        &format!("Update{record}"),
        json!({
            "type": "object", "required": ["record", "expected_version", "reason"], "additionalProperties": false,
            "properties": {
                "record": reference(record),
                "expected_version": {"type": "integer"},
                "reason": {"type": "string", "minLength": 1_u32, "maxLength": 500_u32}
            }
        }),
    );
    crate::json::set(
        &mut out,
        &format!("{list}List"),
        json!({
            "type": "object", "required": ["entries", "completeness", "summary"],
            "description": "Every entry in every status that this reader may see, oldest first.",
            "properties": {
                "entries": {"type": "array", "items": reference(stored)},
                "completeness": completeness.clone(),
                "withheld": withheld.clone(),
                "summary": summary.clone()
            }
        }),
    );
    crate::json::set(
        &mut out,
        &format!("{list}Versions"),
        json!({
            "type": "object", "required": ["versions"],
            "properties": {"versions": {"type": "array", "description": "Oldest first.", "items": reference(stored)}}
        }),
    );
    crate::json::set(
        &mut out,
        &at,
        json!({
            "type": "object",
            "required": ["id", "patient_id", "version", "author", "recorded_at", "reason", "labels", "record", "changed_since"],
            "properties": {
                "id": {"type": "string"}, "patient_id": {"type": "string"},
                "version": {"type": "integer"}, "author": {"type": "string"},
                "recorded_at": {"type": "string", "description": "UTC."},
                "reason": {"type": ["string", "null"]},
                "labels": labels,
                "record": reference(record),
                "changed_since": {"type": "boolean", "description": "A later version exists: this is no longer what the record says."}
            }
        }),
    );
    crate::json::set(
        &mut out,
        &format!("{list}AsAt"),
        json!({
            "type": "object", "required": ["basis", "left_out", "as_at", "read_at", "entries", "completeness", "summary"],
            "description": "The list as it stood at `as_at`. It is not the record as it stands now.",
            "properties": {
                "basis": {"const": crate::controllers::RECONSTRUCTION, "description": "Rebuilt from the versions that were stored. Not what anyone was shown: never use it to say what a clinician saw."},
                "left_out": {"type": "array", "items": {"enum": crate::controllers::LEFT_OUT}, "description": "What could have changed what was seen, and is not here."},
                "as_at": {"type": "string", "description": "UTC."},
                "read_at": {"type": "string", "description": "UTC."},
                "entries": {"type": "array", "items": reference(&at)},
                "completeness": completeness,
                "withheld": withheld,
                "summary": summary
            }
        }),
    );
    out
}

/// The labels of an entry, and a change to them (OQ-PI7).
fn label_schemas() -> Value {
    use crate::labelling::Basis;
    use crate::labelling::REASON_LIMIT;
    let codes: Vec<&str> = crate::policy::Label::ALL.iter().map(|l| l.code()).collect();
    let by_people: Vec<&str> = Basis::ALL
        .into_iter()
        .filter(|b| *b != Basis::Custody)
        .map(Basis::word)
        .collect();
    let reason = json!({"type": "string", "minLength": 1_u32, "maxLength": REASON_LIMIT});
    let change = |act: &str| {
        let mut out = json!({"type": "object", "additionalProperties": false, "required": ["act", "label", "basis"],
            "properties": {"act": {"const": act}, "label": {"enum": codes}, "basis": {"enum": by_people}}});
        if act == "lift" {
            crate::json::set(
                &mut out,
                "required",
                json!(["act", "label", "basis", "reason"]),
            );
            crate::json::set_at(&mut out, &["properties", "reason"], reason.clone());
        }
        out
    };
    json!({
        "LabelChange": {
            "description": "Add or lift a security label. A clinician who treats the patient adds one; another lifts it, with a reason.",
            "oneOf": [change("add"), change("lift")]
        },
        "LabelActs": {
            "type": "object", "required": ["acts"],
            "properties": {"acts": {"type": "array", "description": "Oldest first.", "items": {
                "type": "object", "required": ["seq", "recorded_at", "act", "label", "by", "basis"],
                "properties": {
                    "seq": {"type": "integer", "minimum": 1_u32},
                    "recorded_at": {"type": "string", "description": "UTC."},
                    "act": {"enum": ["added", "lifted"]},
                    "label": {"type": "string"},
                    "by": {"type": ["string", "null"], "description": "Null when the service added it."},
                    "basis": {"enum": Basis::ALL},
                    "reason": {"type": "string", "description": "Why it was lifted."}
                }
            }}}
        }
    })
}

/// A coded term as the problem list and relative history take it.
fn coding_schema() -> Value {
    json!({"type": "object", "required": ["system", "code"], "additionalProperties": false, "properties": {
        "system": {"type": "string", "maxLength": 200_u32, "description": "A URI; a SNOMED CT code is checked."},
        "code": {"type": "string", "maxLength": 64_u32}}})
}

/// The problem list (EH-1).
fn problem_schemas() -> Value {
    let mut out = entry_schemas("ProblemRecord", "StoredProblem", "Problem");
    crate::json::set(
        &mut out,
        "ProblemRecord",
        json!({
            "type": "object", "required": ["title", "certainty", "status"], "additionalProperties": false,
            "description": "One problem as recorded. It belongs to the patient, not to a visit. An absent optional field means not stated.",
            "properties": {
                "title": {"type": "string", "minLength": 1_u32, "maxLength": 200_u32, "description": "In words; required."},
                "coding": coding_schema(),
                "certainty": {"enum": ["unconfirmed", "provisional", "differential", "confirmed", "refuted"], "description": "How sure the author was; never assumed. A refuted problem cannot be active or in remission."},
                "status": {"enum": ["active", "remission", "inactive", "resolved", "entered-in-error"]},
                "severity": {"enum": ["mild", "moderate", "severe"]},
                "body_site": {"type": "string", "minLength": 1_u32, "maxLength": 200_u32},
                "onset": {"type": "string", "description": "YYYY, YYYY-MM or YYYY-MM-DD; not in the future."},
                "abated": {"type": "string", "description": "The same. Not for an active problem."},
                "due_to": {"type": "string", "description": "The id of the problem that causes this one, on the same patient's list. Never itself, directly or through others, and never one entered in error."}
            }
        }),
    );
    let ids = || json!({"type": "array", "items": {"type": "string"}});
    let causes = json!({
        "type": "object", "required": ["groups", "cause_not_on_list", "cause_refuted"], "additionalProperties": false,
        "description": "How the problems are joined by the causes people recorded. A problem in no group has no recorded link, which is not the same as no link.",
        "properties": {
            "groups": {"type": "array", "items": {"type": "object", "required": ["cause", "effects"], "additionalProperties": false,
                "properties": {"cause": {"type": "string", "description": "The problem at the top."}, "effects": ids()}}},
            "cause_not_on_list": {"type": "array", "items": {"type": "string"}, "description": "Their cause does not stand on this list, as after an unmerge."},
            "cause_refuted": {"type": "array", "items": {"type": "string"}, "description": "Their own cause is refuted: the reason recorded for them may no longer hold."}
        }
    });
    for list in ["ProblemList", "ProblemAsAt"] {
        let path = [list, "properties", "summary", "properties", "causes"];
        crate::json::set_at(&mut out, &path, causes.clone());
    }
    out
}

/// Relative history (EH-3).
fn relative_history_schemas() -> Value {
    use crate::relative_history as relative;
    let mut out = entry_schemas(
        "RelativeHistoryRecord",
        "StoredRelativeHistory",
        "RelativeHistory",
    );
    crate::json::set(
        &mut out,
        "RelativeHistoryRecord",
        json!({
            "type": "object", "additionalProperties": false,
            "required": ["genetic", "environment", "condition", "presence", "source", "status"],
            "description": "A finding about a relative, for an inherited or a shared risk. A relative is never named: there is no place for a name, a birth date or a note. The genetic, gestational and environment links are asked apart and none is guessed from another. A relative with none of the three is refused.",
            "properties": {
                "genetic": {"enum": relative::GeneticLink::ALL, "description": "How they share genes. `none` (adoptive, step, foster, a partner, a surrogate) is never counted towards inherited risk; `unknown` was asked."},
                "line": {"enum": relative::Line::ALL, "description": "Through which genetic parent. Required for genetic-parent, half-sibling, grandparent, aunt-uncle and cousin; refused for the rest."},
                "gestational": {"enum": relative::Gestational::ALL, "description": "Whether they carried the pregnancy the patient was born from. Required for a genetic-parent whose line is not paternal; refused for a twin, a child and a paternal genetic-parent."},
                "environment": {"enum": relative::Environment::ALL, "description": "When they lived in the same place, in the patient's life."},
                "sex": {"enum": relative::Sex::ALL, "description": "At birth, where an inheritance depends on it. Absent means not stated."},
                "member": {"type": "integer", "minimum": 1_u32, "maximum": 20_u32, "description": "Which one, when there are several. A number and never a name."},
                "condition": {"type": "string", "minLength": 1_u32, "maxLength": 120_u32},
                "coding": coding_schema(),
                "presence": {"enum": relative::Presence::ALL, "description": "`absent` and `unknown` are findings; an entry that is not there is neither."},
                "late_entry": {"$ref": "#/components/schemas/LateEntry"},
                "onset_age": {"type": "integer", "minimum": 0_u32, "maximum": 130_u32, "description": "Whole years. Only when they had it."},
                "source": {"enum": relative::Source::ALL},
                "status": {"enum": relative::Status::ALL}
            }
        }),
    );
    out
}

/// Compatibility typing (DM-1).
fn typing_schemas() -> Value {
    use crate::typing;
    let mut out = entry_schemas("TypingRecord", "StoredTyping", "Typing");
    let antibodies = |kind: &str| {
        json!({"type": "object", "additionalProperties": false, "required": ["kind", "result"], "properties": {
            "kind": {"const": kind}, "result": {"enum": typing::Detection::ALL},
            "specificities": {"type": "array", "maxItems": 100_u32, "items": {"type": "string", "minLength": 1_u32, "maxLength": 80_u32},
                "description": "As reported. Only when detected."}}})
    };
    crate::json::set(
        &mut out,
        "TypingRecord",
        json!({
            "type": "object", "additionalProperties": false,
            "required": ["finding", "laboratory", "sample", "collected_at", "status"],
            "description": "What a laboratory reported. It never says what a person's group is, and nothing matches two people: compatibility is decided by a transfusion or histocompatibility laboratory on its own samples.",
            "properties": {
                "finding": {"oneOf": [
                    {"type": "object", "additionalProperties": false, "required": ["kind", "group"], "properties": {
                        "kind": {"const": "abo"}, "group": {"enum": typing::Abo::ALL}}},
                    {"type": "object", "additionalProperties": false, "required": ["kind", "rhd"], "properties": {
                        "kind": {"const": "rhd"}, "rhd": {"enum": typing::RhD::ALL}}},
                    {"type": "object", "additionalProperties": false, "required": ["kind", "locus", "alleles", "release"], "properties": {
                        "kind": {"const": "hla"}, "locus": {"enum": typing::Locus::ALL},
                        "alleles": {"type": "array", "minItems": 1_u32, "maxItems": 2_u32, "items": {"type": "string"},
                            "description": "The fields without the gene (02:01). One is one seen, never two the same."},
                        "release": {"type": "string", "minLength": 1_u32, "maxLength": 80_u32, "description": "Of the HLA database the names are from."}}},
                    antibodies("red-cell-antibody"),
                    antibodies("hla-antibody"),
                    {"type": "object", "additionalProperties": false, "required": ["kind", "result"], "properties": {
                        "kind": {"const": "cmv-igg"}, "result": {"enum": typing::Detection::ALL}}}
                ]},
                "laboratory": {"type": "string", "minLength": 1_u32, "maxLength": 80_u32},
                "sample": {"type": "string", "minLength": 1_u32, "maxLength": 80_u32, "description": "The laboratory's number."},
                "collected_at": {"type": "string", "description": "RFC 3339; when the sample was taken. Two samples are separate only when these differ."},
                "status": {"enum": typing::Status::ALL}
            }
        }),
    );
    out
}

/// The schemas for referrals: the record, a stored version (with its `next` events), the send and step bodies, and the
/// list and history. The state and event words are checked against `State::ALL` and `Event::ALL` by a unit test.
fn referral_schemas() -> Value {
    json!({
        "ReferralRecord": {
            "type": "object", "required": ["recipient", "reason", "question", "priority"],
            "description": "The request. It does not change after it is made; the steps are in the versions.",
            "properties": {
                "recipient": {"type": "string", "description": "The service or clinician, as the referrer names it."},
                "reason": {"type": "string"},
                "question": {"type": "string"},
                "priority": {"enum": ["routine", "urgent", "asap", "stat"]},
                "external_ids": {"type": "array", "items": {"type": "object", "required": ["system", "value"], "properties": {
                    "system": {"type": "string"}, "value": {"type": "string"}}}},
                "replaces": {"type": "string", "description": "A redirected referral of this patient that this one replaces, once (RS-2); its suspicion is carried here."},
                "late_entry": {"$ref": "#/components/schemas/LateEntry"}
            }
        },
        "StoredReferral": {
            "type": "object",
            "required": ["id", "version", "author", "recorded_at", "patient_id", "state", "referral", "last_event", "next"],
            "description": "One version of a referral. States marked provisional in spec/interoperability/closed-loop-referral.md are information-requested, deferred and redirected.",
            "properties": {
                "id": {"type": "string"}, "version": {"type": "integer"},
                "author": {"type": "string", "description": "Who wrote this version."},
                "recorded_at": {"type": "string", "description": "UTC."},
                "patient_id": {"type": "string"},
                "state": {"enum": ["requested","accepted","declined","appointment-booked","no-show","interim-report","completed","cancel-requested","cancelled","information-requested","deferred","redirected"]},
                "referral": {"$ref": "#/components/schemas/ReferralRecord"},
                "last_event": {"type": "object", "description": "The event, who sent it, in which role, when, and the note. For a missed appointment also `missed`, the reason's code and its words as they were, for the care team and the patient and for no other reader; absent on one recorded before 2026-11-25, when none was asked for."},
                "next": {"type": "array", "description": "What the state table allows next; empty in an end state.", "items": {"type": "object", "required": ["event", "by", "needs_note"], "properties": {
                    "event": {"type": "string"}, "by": {"enum": ["referrer", "recipient"]}, "needs_note": {"type": "boolean"},
                    "reasons": {"type": "array", "maxItems": crate::missed::MOST, "description": "Only for record-no-show: the deployment's reasons, one of which must be given. `unknown` is always one.",
                        "items": {"type": "object", "required": ["code", "words"], "properties": {"code": {"type": "string"}, "words": {"type": "string"}}}}}}}
            }
        },
        "CreateReferral": {
            "type": "object", "required": ["referral"],
            "properties": {"referral": {"$ref": "#/components/schemas/ReferralRecord"}}
        },
        "ReferralEvent": {
            "type": "object", "required": ["event", "expected_version"],
            "description": "The next step. The sender of the referral acts as the referrer; any other subject with the permission acts as the recipient (OQ-PC2, assumed). Refused with 422 when the state table does not allow the event, the role is wrong, a needed note is missing, or a missed appointment has no reason or one that is not offered.",
            "properties": {
                "event": {"enum": ["accept","decline","book","record-no-show","interim-note","outcome","request-cancel","confirm-cancel","request-information","provide-information","defer","resume","redirect"]},
                "expected_version": {"type": "integer"},
                "note": {"type": ["string", "null"]},
                "reason": {"type": ["string", "null"], "maxLength": crate::missed::CODE_LIMIT, "description": "For record-no-show, why: a code of next[].reasons. Required for it, and refused for every other event."}
            }
        },
        "ReferralList": {
            "type": "object", "required": ["referrals"],
            "properties": {"referrals": {"type": "array", "items": {"$ref": "#/components/schemas/StoredReferral"}}}
        },
        "ReferralAsAt": {
            "type": "object", "required": ["id", "version", "author", "recorded_at", "patient_id", "state", "referral", "last_event", "changed_since", "from_merged_record"],
            "description": "A referral where it was then. It has no `next`: what may follow is decided by the referral as it stands now.",
            "properties": {
                "id": {"type": "string"}, "version": {"type": "integer"},
                "author": {"type": "string", "description": "Who wrote that version."},
                "recorded_at": {"type": "string", "description": "When that version was written, UTC."},
                "patient_id": {"type": "string"},
                "state": {"enum": ["requested","accepted","declined","appointment-booked","no-show","interim-report","completed","cancel-requested","cancelled","information-requested","deferred","redirected"]},
                "referral": {"$ref": "#/components/schemas/ReferralRecord"},
                "last_event": {"type": "object", "description": "What had happened last by then, as in StoredReferral; `missed` is for the same readers."},
                "changed_since": {"type": "boolean", "description": "A step has been taken since: this is no longer where the referral is."},
                "from_merged_record": {"type": "boolean", "description": "Made on a record that was merged into this one then."}
            }
        },
        "ReferralsAsAt": {
            "type": "object", "required": ["basis", "left_out", "as_at", "read_at", "referrals"],
            "description": "The referrals written by `as_at`, each where it was then. It is not the record as it stands now, and holds no suspicion.",
            "properties": {
                "basis": {"const": crate::controllers::RECONSTRUCTION, "description": "Rebuilt from the versions that were stored. Not what anyone was shown: never use it to say what a clinician saw."},
                "left_out": {"type": "array", "items": {"enum": crate::controllers::LEFT_OUT}, "description": "What could have changed what was seen, and is not here."},
                "as_at": {"type": "string", "description": "UTC."},
                "read_at": {"type": "string", "description": "UTC."},
                "referrals": {"type": "array", "items": {"$ref": "#/components/schemas/ReferralAsAt"}}
            }
        },
        "ReferralHistory": {
            "type": "object", "required": ["versions"],
            "properties": {"versions": {"type": "array", "items": {"$ref": "#/components/schemas/StoredReferral"}}}
        }
    })
}

/// The schemas for observations (vital signs): the record, the stored version, the create and update bodies, the list and
/// the version history.
fn observation_schemas() -> Value {
    json!({
        "ObservationRecord": {
            "type": "object", "required": ["code", "effective_at", "status"],
            "description": "A vital sign, or a pain score (LOINC 72514-3, a whole number from 0 to 10, unit {score}, with no range). A value needs a unit; no value needs an absent_reason; absence is never zero.",
            "properties": {
                "code": {"type": "string", "description": "LOINC."},
                "value": {"type": "number"},
                "unit": {"type": "string", "description": "UCUM; required with a value."},
                "absent_reason": {"enum": ["not-done", "declined", "failed", "unknown", "not-asked", "unable-to-self-report", "asleep"], "description": "The last three are for a pain score only; not-done, failed and unknown are not for one."},
                "range": {"type": "object", "properties": {"low": {"type": "number"}, "high": {"type": "number"}}, "description": "Either end may be absent (unbounded); inclusive."}, "critical": {"type": "object", "properties": {"low": {"type": "number"}, "high": {"type": "number"}}, "description": "Either end may be absent (unbounded); inclusive."},
                "reassesses": {"type": "object", "required": ["observation_id", "intervention_at"], "properties": {"observation_id": {"type": "string"}, "intervention_at": {"type": "string"}}, "description": "For a pain score taken after an intervention: the score before it (same scale, this patient, not entered in error) and when the intervention was (RFC 3339, between the two scores; stored and returned in UTC). The earlier score is not changed."},
                "effective_at": {"type": "string", "description": "RFC 3339; stored and returned in UTC."},
                "status": {"enum": ["final", "entered-in-error"]}
            }
        },
        "StoredObservation": {
            "type": "object",
            "required": ["id", "patient_id", "version", "author", "recorded_at", "site_zone", "code", "effective_at", "status", "flag"],
            "description": "The ObservationRecord fields sit beside these, not under a key.",
            "properties": {
                "id": {"type": "string"}, "patient_id": {"type": "string"},
                "version": {"type": "integer"}, "author": {"type": "string"},
                "recorded_at": {"type": "string"}, "site_zone": {"type": "string"},
                "flag": {"enum": ["critical-low", "low", "normal", "high", "critical-high", null],
                         "description": "Computed now; null when it cannot be said."},
                "code": {"type": "string"}, "value": {"type": "number"}, "unit": {"type": "string"},
                "absent_reason": {"enum": ["not-done", "declined", "failed", "unknown", "not-asked", "unable-to-self-report", "asleep"], "description": "The last three are for a pain score only; not-done, failed and unknown are not for one."},
                "range": {"type": "object", "properties": {"low": {"type": "number"}, "high": {"type": "number"}}, "description": "Either end may be absent (unbounded); inclusive."}, "critical": {"type": "object", "properties": {"low": {"type": "number"}, "high": {"type": "number"}}, "description": "Either end may be absent (unbounded); inclusive."},
                "reassesses": {"type": "object", "required": ["observation_id", "intervention_at"], "properties": {"observation_id": {"type": "string"}, "intervention_at": {"type": "string"}}, "description": "For a pain score taken after an intervention: the score before it (same scale, this patient, not entered in error) and when the intervention was (RFC 3339, between the two scores; stored and returned in UTC). The earlier score is not changed."},
                "effective_at": {"type": "string"},
                "status": {"enum": ["final", "entered-in-error"]}
            }
        },
        "CreateObservation": {
            "type": "object", "required": ["observation"],
            "properties": {
                "observation": {"$ref": "#/components/schemas/ObservationRecord"},
                "reason": {"type": ["string", "null"]}
            }
        },
        "UpdateObservation": {
            "type": "object", "required": ["observation", "expected_version"],
            "properties": {
                "observation": {"$ref": "#/components/schemas/ObservationRecord"},
                "expected_version": {"type": "integer"},
                "reason": {"type": ["string", "null"]}
            }
        },
        "ObservationList": {
            "type": "object", "required": ["observations", "amendment_notices"],
            "properties": {
                "observations": {"type": "array", "items": {"$ref": "#/components/schemas/StoredObservation"}},
                "amendment_notices": {"type": "object", "description": "By observation id; described only as an object."}
            }
        },
        "ObservationsAsAt": {
            "type": "object", "required": ["basis", "left_out", "as_at", "read_at", "observations"],
            "description": "The observations that had been written by `as_at`, as they stood then. A reading taken before and written down after is not here. It is not the record as it stands now.",
            "properties": {
                "basis": {"const": crate::controllers::RECONSTRUCTION, "description": "Rebuilt from the versions that were stored. Not what anyone was shown: never use it to say what a clinician saw."},
                "left_out": {"type": "array", "items": {"enum": crate::controllers::LEFT_OUT}, "description": "What could have changed what was seen, and is not here."},
                "as_at": {"type": "string", "description": "UTC."},
                "read_at": {"type": "string", "description": "UTC."},
                "observations": {"type": "array", "items": {"$ref": "#/components/schemas/ObservationAsAt"}}
            }
        },
        "Averages": {
            "type": "object",
            "required": ["rule", "min_days", "drop_first_day", "rule_source", "not_checked", "site_time_zone", "site_time_zone_set", "computed_at", "averages"],
            "description": "An average of the readings the caller named, under the rule the caller named (OM-10). The service chooses no reading: the record does not say where one was taken. It is computed now and not stored. Off unless the deployment sets EPR_CALCULATORS.",
            "properties": {
                "rule": {"type": "string", "description": "id@version."},
                "min_days": {"type": "integer", "description": "The fewest local days with a reading, the first included."},
                "drop_first_day": {"type": "boolean"},
                "rule_source": rule_source_schema(),
                "not_checked": {"type": "array", "items": {"enum": crate::controllers::AVERAGE_NOT_CHECKED}, "description": "What the record does not say about the readings, so nobody checked it."},
                "site_time_zone": {"type": "string", "description": "The zone the days are counted in."},
                "site_time_zone_set": {"type": "boolean", "description": "False when that zone is only the default."},
                "computed_at": {"type": "string", "description": "UTC."},
                "averages": {"type": "array", "items": {"$ref": "#/components/schemas/Average"}, "description": "One for each quantity the rule averages, also when no reading of it was named."}
            }
        },
        "Average": {
            "type": "object", "required": ["code", "value", "unit", "no_value", "days", "used", "dropped"],
            "properties": {
                "code": {"type": "string", "description": "LOINC."},
                "value": {"type": ["number", "null"], "description": "The mean, not rounded. Null with no_value; never zero for none."},
                "unit": {"type": "string", "description": "UCUM."},
                "no_value": {"enum": ["too-few-days", null], "description": "Why there is no value."},
                "days": {"type": "integer", "description": "Local days with a reading, the first included."},
                "used": {"type": "array", "items": {"$ref": "#/components/schemas/AverageInput"}},
                "dropped": {"type": "array", "items": {"$ref": "#/components/schemas/AverageDropped"}}
            }
        },
        "AverageInput": {
            "type": "object", "required": ["id", "version", "value", "effective_at"],
            "properties": {
                "id": {"type": "string"}, "version": {"type": "integer"},
                "value": {"type": ["number", "null"]}, "effective_at": {"type": "string", "description": "UTC."}
            }
        },
        "AverageDropped": {
            "type": "object", "required": ["id", "version", "value", "effective_at", "why"],
            "properties": {
                "id": {"type": "string"}, "version": {"type": "integer"},
                "value": {"type": ["number", "null"]}, "effective_at": {"type": "string", "description": "UTC."},
                "why": {"enum": ["missing", "not-finite", "time-not-readable", "first-day"], "description": "missing: it has no value, and is never counted as zero."}
            }
        },
        "ObservationVersions": {
            "type": "object", "required": ["versions"],
            "description": "Oldest first.",
            "properties": {"versions": {"type": "array", "items": {"$ref": "#/components/schemas/ObservationVersion"}}}
        }
    })
}

/// The suspicion read with the newest pathway versions (RS-8).
fn pathway_schemas() -> Value {
    json!({
        "SuspicionRead": {
            "description": "The history, and the newest version of every pathway (no patient data), for a screen that raises one.",
            "allOf": [{"$ref": "#/components/schemas/SuspicionHistory"}, {"type": "object", "required": ["pathways"], "properties": {
                "pathways": {"type": "array", "items": {"$ref": "#/components/schemas/SuspicionPathway"}}}}]
        },
        "SuspicionPathway": {
            "type": "object",
            "required": ["id", "version", "title", "sources", "source", "approved_by", "approved_on", "clock_from", "needs_agreement", "no_target_reason", "target", "band", "factor"],
            "description": "One pathway version from the pathway catalogue (`suspicion_pathways.toml`), as the file spells it (target, band, factor are lists).",
            "properties": {
                "id": {"type": "string"}, "version": {"type": "integer"}, "title": {"type": "string"},
                "sources": {"type": "array", "items": {"type": "string"}},
                "source": rule_source_schema(),
                "approved_by": {"type": "string", "description": "Empty: a draft."}, "approved_on": {"type": "string"},
                "clock_from": {"enum": ["point-of-suspicion", "referral-sent"]},
                "priority": {"enum": ["routine", "urgent", "asap", "stat"], "description": "Absent when the pathway has bands."},
                "needs_agreement": {"type": "boolean"},
                "instruction": {"type": "string"},
                "no_target_reason": {"type": "string"},
                "target": {"type": "array", "items": {"type": "object", "required": ["id", "text", "days"], "properties": {
                    "id": {"type": "string"}, "text": {"type": "string"}, "days": {"type": "integer"}}}},
                "band": {"type": "array", "items": {"type": "object", "required": ["id", "text", "priority", "needs_result", "target"], "properties": {
                    "id": {"type": "string"}, "text": {"type": "string"},
                    "priority": {"enum": ["routine", "urgent", "asap", "stat"]}, "needs_result": {"type": "boolean"},
                    "target": {"type": "array", "items": {"type": "object"}}}}},
                "factor": {"type": "array", "items": {"type": "object", "required": ["id", "text", "priority"], "properties": {
                    "id": {"type": "string"}, "text": {"type": "string"}, "priority": {"enum": ["routine", "urgent", "asap", "stat"]}}}},
                "subtypes": {"type": "object", "required": ["scheme", "title", "source", "required", "code"], "properties": {
                    "scheme": {"type": "string"}, "title": {"type": "string"}, "source": {"type": "string"}, "required": {"type": "boolean"},
                    "code": {"type": "array", "items": {"type": "object", "required": ["code", "name"], "properties": {
                        "code": {"type": "string"}, "name": {"type": "string"}}}}}}
            }
        }
    })
}

/// The schemas for a suspicion on a referral (RS-1) and its pathway plan (RS-6).
fn suspicion_schemas() -> Value {
    json!({
        "Suspicion": {
            "type": "object", "additionalProperties": false,
            "required": ["condition", "point_of_suspicion", "source", "by", "grounds", "patient_told", "pathway", "pathway_version"],
            "description": "What the referrer suspects, under a pathway version from the pathway catalogue (`suspicion_pathways.toml`). The whole suspicion is sent every time.",
            "properties": {
                "condition": {"type": "string", "maxLength": 200, "description": "The referrer's words, always kept."},
                "code": {"type": "object", "additionalProperties": false, "required": ["system", "code"], "properties": {
                    "system": {"type": "string"}, "code": {"type": "string"}, "display": {"type": "string"}}},
                "subtype": {"type": "object", "additionalProperties": false, "required": ["scheme", "code"],
                    "description": "From the pathway version's subtype list (a primary cancer site, a type of dementia): required where the list is, refused where there is none.",
                    "properties": {"scheme": {"type": "string"}, "code": {"type": "string"}}},
                "point_of_suspicion": {"type": "string", "description": "RFC 3339; not in the future (5 minutes' skew)."},
                "source": {"enum": ["clinician", "screening-programme", "result"]},
                "by": {"type": "string", "maxLength": 200},
                "grounds": {"type": "object", "additionalProperties": false, "required": ["kind", "detail"], "properties": {
                    "kind": {"enum": ["criterion", "result", "judgement"]},
                    "detail": {"type": "string", "maxLength": 500},
                    "result_id": {"type": "string", "description": "Required for kind result, and only then: a result on this patient's record."}}},
                "instruction": {"type": "string", "maxLength": 500},
                "patient_told": {"enum": ["told", "not-told"]},
                "pathway": {"type": "string"}, "pathway_version": {"type": "integer"},
                "band": {"type": "string", "description": "Required by a pathway with bands, refused by one without."},
                "factors": {"type": "array", "items": {"type": "string"}, "description": "The pathway's factors that apply."},
                "agreed": {"type": "boolean", "description": "Required by a pathway that needs the person's agreement, refused by one that does not."}
            }
        },
        "SuspicionPlan": {
            "type": "object",
            "required": ["pathway", "version", "title", "approved", "latest_version", "clock_from", "clock_start", "time_zone", "priority", "instruction", "targets", "no_target_reason", "subtype", "rule_source"],
            "description": "The pathway's priority and target due days for this suspicion, worked out when read. The PAS owns the reported clock.",
            "properties": {
                "pathway": {"type": "string"}, "version": {"type": "integer"}, "title": {"type": "string"},
                "approved": {"type": "boolean", "description": "false: a draft pathway."},
                "latest_version": {"type": "integer"},
                "clock_from": {"enum": ["point-of-suspicion", "referral-sent"]},
                "clock_start": {"type": "string"},
                "time_zone": {"type": "string", "description": "The site's IANA zone (EPR_SITE_TIME_ZONE): the due days are its days."},
                "priority": {"enum": ["routine", "urgent", "asap", "stat"]},
                "instruction": {"type": ["string", "null"]},
                "targets": {"type": "array", "items": {"type": "object", "required": ["id", "text", "days", "due_on", "overdue"], "properties": {
                    "id": {"type": "string"}, "text": {"type": "string"}, "days": {"type": "integer"},
                    "due_on": {"type": "string", "description": "YYYY-MM-DD, a day in the plan's time_zone."},
                    "overdue": {"type": "boolean"}}}},
                "no_target_reason": {"type": ["string", "null"]},
                "rule_source": approved_source_schema(),
                "subtype": {"description": "The subtype chosen, named from the pathway's list; null when none.",
                    "oneOf": [{"type": "object", "required": ["scheme", "title", "code", "name"], "properties": {
                        "scheme": {"type": "string"}, "title": {"type": "string"}, "code": {"type": "string"}, "name": {"type": "string"}}},
                        {"type": "null"}]}
            }
        },
        "StoredSuspicion": {
            "type": "object",
            "required": ["referral_id", "version", "patient_id", "author", "recorded_at", "reason", "changed", "suspicion", "plan", "carried_from"],
            "properties": {
                "referral_id": {"type": "string"}, "version": {"type": "integer"}, "patient_id": {"type": "string"},
                "author": {"type": "string"}, "recorded_at": {"type": "string"},
                "reason": {"type": ["string", "null"], "description": "Why it was amended; null on version 1."},
                "changed": {"type": "array", "items": {"type": "string"}, "description": "The fields this version changed."},
                "suspicion": {"$ref": "#/components/schemas/Suspicion"},
                "plan": {"$ref": "#/components/schemas/SuspicionPlan"},
                "carried_from": {"type": ["string", "null"], "description": "The redirected referral this suspicion was carried from, on version 1 of a replacement (RS-2)."}
            }
        },
        "SuspicionHistory": {
            "type": "object", "required": ["current", "versions", "open", "outcome", "outcomes_in_error"],
            "properties": {
                "current": {"oneOf": [{"$ref": "#/components/schemas/StoredSuspicion"}, {"type": "null"}]},
                "versions": {"type": "array", "items": {"$ref": "#/components/schemas/StoredSuspicion"}},
                "open": {"type": "boolean", "description": "A suspicion with no outcome."},
                "outcome": {"oneOf": [{"$ref": "#/components/schemas/StoredSuspicionOutcome"}, {"type": "null"}],
                    "description": "How it ended (RS-3). Once ended, each plan's overdue is judged at the outcome, not now."},
                "outcomes_in_error": {"type": "array", "description": "Earlier outcomes marked entered in error (RS-7), oldest first; kept, never removed.",
                    "items": {"type": "object", "required": ["outcome", "marked_by", "marked_at", "reason"], "properties": {
                        "outcome": {"$ref": "#/components/schemas/StoredSuspicionOutcome"},
                        "marked_by": {"type": "string"}, "marked_at": {"type": "string"}, "reason": {"type": "string"}}}}
            }
        },
        "SuspicionOutcome": {
            "type": "object", "additionalProperties": false, "required": ["kind", "detail"],
            "description": "How a suspicion ends. confirmed needs diagnosis; ruled-out needs by; only confirmed carries a diagnosis or code.",
            "properties": {
                "kind": {"enum": ["confirmed", "ruled-out", "withdrawn"]},
                "diagnosis": {"type": "string", "maxLength": 200},
                "code": {"type": "object", "additionalProperties": false, "required": ["system", "code"], "properties": {
                    "system": {"type": "string"}, "code": {"type": "string"}, "display": {"type": "string"}}},
                "by": {"type": "string", "maxLength": 200},
                "detail": {"type": "string", "maxLength": 500, "description": "What it rests on, or why it was withdrawn."}
            }
        },
        "StoredSuspicionOutcome": {
            "type": "object", "required": ["seq", "suspicion_version", "author", "recorded_at", "outcome"],
            "properties": {
                "seq": {"type": "integer", "description": "Its number among the suspicion's outcomes, from 1; named to mark it entered in error."},
                "suspicion_version": {"type": "integer"}, "author": {"type": "string"}, "recorded_at": {"type": "string"},
                "outcome": {"$ref": "#/components/schemas/SuspicionOutcome"}
            }
        },
        "MarkSuspicionOutcomeInError": {
            "type": "object", "additionalProperties": false, "required": ["seq", "reason"],
            "description": "Marks the current outcome entered in error (RS-7): the suspicion is open again and may be amended or given a new outcome.",
            "properties": {
                "seq": {"type": "integer", "description": "The current outcome's seq; anything else is a 409."},
                "reason": {"type": "string", "maxLength": 500}
            }
        },
        "EndSuspicion": {
            "type": "object", "additionalProperties": false, "required": ["outcome", "expected_version"],
            "properties": {
                "outcome": {"$ref": "#/components/schemas/SuspicionOutcome"},
                "expected_version": {"type": "integer"}
            }
        },
        "RaiseSuspicion": {
            "type": "object", "required": ["suspicion"], "additionalProperties": false,
            "properties": {"suspicion": {"$ref": "#/components/schemas/Suspicion"}}
        },
        "AmendSuspicion": {
            "type": "object", "required": ["suspicion", "expected_version", "reason"], "additionalProperties": false,
            "properties": {
                "suspicion": {"$ref": "#/components/schemas/Suspicion"},
                "expected_version": {"type": "integer"},
                "reason": {"type": "string", "maxLength": 500}
            }
        }
    })
}

/// The schemas for watch lists (WL-6).
fn watch_list_schemas() -> Value {
    json!({
        "NewWatchEntry": {
            "type": "object", "additionalProperties": false, "required": ["reason"],
            "properties": {
                "reason": {"type": "string", "maxLength": 500, "description": "Why the patient is on the list. Required."},
                "until": {"type": "string", "description": "The last day the entry holds, YYYY-MM-DD, today or later."},
                "late_entry": {"$ref": "#/components/schemas/LateEntry"}
            }
        },
        "AddWatchEntry": {
            "type": "object", "additionalProperties": false, "required": ["entry"],
            "properties": {"entry": {"$ref": "#/components/schemas/NewWatchEntry"}}
        },
        "EndWatchEntry": {
            "type": "object", "additionalProperties": false, "required": ["expected_version", "end_reason"],
            "properties": {
                "expected_version": {"type": "integer"},
                "end_reason": {"type": "string", "maxLength": 500}
            }
        },
        "WatchEntry": {
            "type": "object",
            "required": ["id", "version", "owner", "patient_id", "since", "recorded_at", "state", "reason", "until", "end_reason"],
            "properties": {
                "id": {"type": "string"}, "version": {"type": "integer"},
                "owner": {"type": "string", "description": "Whose list it is on."},
                "patient_id": {"type": "string"}, "since": {"type": "string"}, "recorded_at": {"type": "string"},
                "state": {"enum": ["active", "ended", "lapsed"], "description": "lapsed: the last day has passed; worked out when read."},
                "reason": {"type": "string"},
                "until": {"type": ["string", "null"]},
                "end_reason": {"type": ["string", "null"]},
                "late_entry": {"$ref": "#/components/schemas/LateEntry"}
            }
        },
        "WatchEntryList": {
            "type": "object", "required": ["entries"],
            "properties": {"entries": {"type": "array", "items": {"$ref": "#/components/schemas/WatchEntry"}}}
        },
        "OwnWatchList": {
            "type": "object", "required": ["items", "limit", "more", "lapsed", "lapsed_more"],
            "description": "The caller's own active entries, as pointers: no reason. `lapsed`: entries whose last day has passed and that the caller has not ended, oldest last day first.",
            "properties": {
                "items": {"type": "array", "items": {"type": "object", "required": ["id", "version", "patient_id", "since", "until", "drill"], "properties": {
                    "drill": {"type": "boolean", "description": "The patient is a drill or test record, not a real patient (EC-10)."},
                    "id": {"type": "string"}, "version": {"type": "integer"}, "patient_id": {"type": "string"},
                    "since": {"type": "string"}, "until": {"type": ["string", "null"]}}}},
                "limit": {"type": "integer"}, "more": {"type": "boolean"},
                "lapsed": {"type": "array", "items": {"type": "object", "required": ["id", "version", "patient_id", "since", "until", "drill"], "properties": {
                    "drill": {"type": "boolean", "description": "The patient is a drill or test record, not a real patient (EC-10)."},
                    "id": {"type": "string"}, "version": {"type": "integer"}, "patient_id": {"type": "string"},
                    "since": {"type": "string"}, "until": {"type": ["string", "null"]}}}},
                "lapsed_more": {"type": "boolean"}
            }
        }
    })
}

/// The schemas for integration tokens (TL-1). No schema ever holds a token's hash; only `IssuedToken` holds the token.
/// A print of a patient's page (OM-5).
fn print_schemas() -> Value {
    let page = json!({"enum": crate::controllers::prints::PAGES});
    json!({
        "Printed": {
            "type": "object", "required": ["page"], "additionalProperties": false,
            "description": "Which page of the patient's record is being printed. The browser prints whatever the answer; the screen says on the paper when it was not recorded.",
            "properties": {
                "page": page.clone(),
                "version": {"type": ["integer", "null"], "minimum": 1,
                    "description": "The version of the identity record the page was showing. The audit row keeps it beside the version current then. One the record has not reached is a 422."}
            }
        },
        "PrintedAnswer": {
            "type": "object", "required": ["page", "printed_at"],
            "description": "The print is in the audit log, and so in the patient's access log.",
            "properties": {"page": page, "printed_at": {"type": "string", "description": "UTC."}}
        }
    })
}

fn api_token_schemas() -> Value {
    let scope = json!({"enum": crate::api_tokens_store::scope_words()});
    let view = json!({
        "type": "object",
        "required": ["id", "version", "name", "description", "scopes", "expires_at", "expired", "revoked",
            "revoked_reason", "created_by", "created_at", "last_used_at"],
        "properties": {
            "id": {"type": "string", "description": "32 hex digits: the middle part of the token, which is not secret."},
            "version": {"type": "integer"}, "name": {"type": "string", "description": "Its audit agent, never reused."},
            "description": {"type": "string"},
            "scopes": {"type": "array", "items": scope.clone()},
            "expires_at": {"type": "string", "description": "UTC."},
            "expired": {"type": "boolean"}, "revoked": {"type": "boolean"},
            "revoked_reason": {"type": ["string", "null"]},
            "created_by": {"type": "string"}, "created_at": {"type": "string"},
            "last_used_at": {"type": ["string", "null"], "description": "At most a minute stale."}
        }
    });
    let mut issued = view.clone();
    crate::json::push_at(&mut issued, "required", json!("token"));
    crate::json::set_at(
        &mut issued,
        &["properties", "token"],
        json!({"type": "string",
        "description": "epr_<id>_<secret>. Shown once, in this answer only: it is not stored and cannot be read again."}),
    );
    crate::json::set(
        &mut issued,
        "description",
        json!("A token just issued. Keep the token now: it is not shown again."),
    );
    json!({
        "ApiToken": view,
        "IssuedToken": issued,
        "ApiTokenList": {
            "type": "object", "required": ["tokens", "scopes"],
            "properties": {
                "tokens": {"type": "array", "items": {"$ref": "#/components/schemas/ApiToken"}},
                "scopes": {"type": "array", "items": scope.clone(), "description": "Every scope a token may hold: what the integrator role may do."}
            }
        },
        "IssueToken": {
            "type": "object", "additionalProperties": false, "required": ["name", "scopes", "expires_in_days"],
            "properties": {
                "name": {"type": "string", "pattern": "^[a-z][a-z0-9-]{1,63}$"},
                "description": {"type": "string", "maxLength": 500},
                "scopes": {"type": "array", "minItems": 1, "maxItems": 16, "items": scope},
                "expires_in_days": {"type": "integer", "minimum": 1, "maximum": 365}
            }
        },
        "DescribeToken": {
            "type": "object", "additionalProperties": false, "required": ["expected_version", "description"],
            "properties": {"expected_version": {"type": "integer"}, "description": {"type": "string", "maxLength": 500}}
        },
        "RevokeToken": {
            "type": "object", "additionalProperties": false, "required": ["expected_version", "reason"],
            "properties": {"expected_version": {"type": "integer"}, "reason": {"type": "string", "maxLength": 500}}
        }
    })
}

/// The schemas for tasks from rules (TL-3).
fn task_schemas() -> Value {
    let event = json!({"enum": crate::task_rules::Event::ALL.map(crate::task_rules::Event::word)});
    let mut all = task_schema_list(&event);
    // A list item is a task and the day the reminder sender last reminded it.
    let mut item = all.get("Task").cloned().unwrap_or(Value::Null);
    crate::json::push_at(&mut item, "required", json!("reminded_on"));
    crate::json::push_at(&mut item, "required", json!("drill"));
    crate::json::set_at(
        &mut item,
        &["properties", "drill"],
        json!({"type": "boolean", "description": "The patient is a drill or test record, not a real patient (EC-10)."}),
    );
    crate::json::set_at(
        &mut item,
        &["properties", "reminded_on"],
        json!({"type": ["string", "null"],
        "description": "YYYY-MM-DD, the latest reminder sent (EPR_TASK_REMINDER_MINUTES); null when never reminded."}),
    );
    crate::json::push_at(&mut item, "required", json!("rule_source"));
    let mut source = approved_source_schema();
    crate::json::set(&mut source, "type", json!(["object", "null"]));
    crate::json::set(
        &mut source,
        "description",
        json!(
            "Where the rule version that made the task comes from (OM-1), as the rules now running give it. `not-known` is a value, shown as written. Null when the running rules do not hold that version."
        ),
    );
    crate::json::set_at(&mut item, &["properties", "rule_source"], source);
    crate::json::set(
        &mut item,
        "description",
        json!(
            "A task on a team's list, with the day it was last reminded, whether its patient is a drill, and where its rule comes from."
        ),
    );
    crate::json::set(&mut all, "TaskListItem", item);
    all
}

/// Where a rule comes from (OM-1), built apart to keep the dry run's schema within the macro's recursion limit.
fn rule_source_schema() -> Value {
    json!({"type": "object",
        "description": "Where the rule comes from (OM-1). Every attribute is given; `not-known` is a value, shown as written.",
        "required": ["author", "evidence", "evidence_on", "population", "limits", "predictive"],
        "properties": {
            "author": {"type": "string"}, "evidence": {"type": "string"},
            "evidence_on": {"type": "string", "description": "A YYYY-MM-DD day, or `not-known`."},
            "population": {"type": "string"}, "limits": {"type": "string"},
            "predictive": {"enum": ["yes", "no", "not-known"]}}})
}

/// [`rule_source_schema`] with the approval of that version, as `RuleSource` writes it.
fn approved_source_schema() -> Value {
    let mut source = rule_source_schema();
    for key in ["approved_by", "approved_on"] {
        crate::json::push_at(&mut source, "required", json!(key));
        crate::json::set_at(
            &mut source,
            &["properties", key],
            json!({"type": ["string", "null"], "description": "Null for a draft."}),
        );
    }
    source
}

/// The task schemas other than the list item, which [`task_schemas`] builds from `Task`.
fn task_schema_list(event: &Value) -> Value {
    let rule_source = rule_source_schema();
    json!({
        "ClosedTask": {
            "description": "The task as closed. For a patient who refuses disclosure to the caller, its id, version and status only: a refusal closes looking and not writing.",
            "anyOf": [
                {"$ref": "#/components/schemas/Task"},
                {"type": "object", "additionalProperties": false, "required": ["id", "version", "status"], "properties": {
                    "id": {"type": "string"}, "version": {"type": "integer"},
                    "status": {"type": "string", "enum": ["done", "cancelled"]}}}
            ]
        },
        "Task": {
            "type": "object",
            "required": ["id", "version", "patient_id", "rule", "rule_version", "team", "status", "title", "due_on",
                "reminders", "late_reminder", "source", "author", "recorded_at", "close_reason", "cancelled_by"],
            "description": "A task a rule made. A pointer: the title is the rule's own; open the record through the patient's routes.",
            "properties": {
                "id": {"type": "string"}, "version": {"type": "integer", "description": "1 as made; 2 once closed or cancelled."},
                "patient_id": {"type": "string"}, "rule": {"type": "string"}, "rule_version": {"type": "integer"},
                "team": {"type": "string", "description": "A role word: only those who hold it list or close the task."},
                "status": {"enum": ["open", "done", "cancelled"]},
                "title": {"type": "string"},
                "due_on": {"type": "string", "description": "YYYY-MM-DD, the site's day."},
                "reminders": {"type": "array", "items": {"type": "string"}},
                "late_reminder": {"enum": ["send-once", "skip"]},
                "source": {"type": "object", "required": ["kind", "id"], "properties": {
                    "kind": {"enum": ["result", "observation", "referral", "treatment-refusal"]}, "id": {"type": "string"},
                    "version": {"type": "integer", "description": "A result's version that raised the event. A signature of an earlier version does not meet this task. Absent for the others, and on a task made before this was kept."}}},
                "author": {"type": "string", "description": "rule:<id>@<version>, or the person who closed it."},
                "recorded_at": {"type": "string", "description": "UTC."},
                "close_reason": {"type": ["string", "null"]},
                "cancelled_by": {"type": ["string", "null"], "description": "event:<word>, or the person."}
            }
        },
        "TaskList": {
            "type": "object", "required": ["team", "items", "limit", "more", "site_time_zone"],
            "description": "A team's open tasks, due first, up to `limit`.",
            "properties": {
                "team": {"type": "string"},
                "items": {"type": "array", "items": {"$ref": "#/components/schemas/TaskListItem"}},
                "limit": {"type": "integer"},
                "more": {"type": "boolean", "description": "True when more are open than `limit` allowed: the list is cut short and the latest due are not shown."},
                "site_time_zone": {"type": "string"}
            }
        },
        "CloseTask": {
            "type": "object", "additionalProperties": false, "required": ["expected_version", "status", "reason"],
            "properties": {
                "expected_version": {"type": "integer"},
                "status": {"enum": ["done", "cancelled"]},
                "reason": {"type": "string", "maxLength": 500}
            }
        },
        "TaskDryRun": {
            "type": "object", "additionalProperties": false, "required": ["event"],
            "properties": {
                "event": event,
                "facts": {"type": "object", "additionalProperties": {"type": "string", "maxLength": 200},
                    "description": "Only facts the event carries: result events (filed, signed off, entered in error) `abnormal`, `test`; observation events `code`, `flag`; `referral-stepped` `state`, `priority`; `referral-closed` `state`; `treatment-refusal-doubted` `kind`, `withdrawal_heard`; `treatment-refusal-resolved` `kind`, `state`."},
                "day": {"type": "string", "description": "YYYY-MM-DD; today at the site when absent."}
            }
        },
        "TaskDryRunAnswer": {
            "type": "object", "required": ["event", "day", "planned", "site_time_zone", "site_holidays"],
            "description": "What the service's rules would make; nothing is written. Drafts are included with `approved: false`, and only approved rules make tasks.",
            "properties": {
                "event": event, "day": {"type": "string"},
                "planned": {"type": "array", "items": {"type": "object",
                    "required": ["rule", "version", "approved", "team", "title", "due_on", "reminders", "late_reminder", "cancel_on", "source"],
                    "properties": {
                        "rule": {"type": "string"}, "version": {"type": "integer"}, "approved": {"type": "boolean"},
                        "team": {"type": "string"}, "title": {"type": "string"}, "due_on": {"type": "string"},
                        "reminders": {"type": "array", "items": {"type": "string"}},
                        "late_reminder": {"enum": ["send-once", "skip"]},
                        "cancel_on": {"type": "array", "items": event},
                        "source": rule_source}}},
                "site_time_zone": {"type": "string"},
                "site_holidays": {"type": "integer", "description": "How many holidays EPR_SITE_HOLIDAYS lists."}
            }
        }
    })
}

/// The schemas for assessments under versioned forms (WL-3).
fn assessment_schemas() -> Value {
    json!({
        "AssessmentForm": {
            "type": "object", "required": ["id", "version", "title", "approved_by", "approved_on", "question"],
            "description": "One version of a form, from the form catalogue (`assessment_forms.toml`). Empty approver and day mean a draft.",
            "properties": {
                "id": {"type": "string"}, "version": {"type": "integer"}, "title": {"type": "string"},
                "approved_by": {"type": "string"}, "approved_on": {"type": "string"},
                "question": {"type": "array", "items": {
                    "type": "object", "required": ["id", "text", "kind"],
                    "properties": {
                        "id": {"type": "string"}, "text": {"type": "string"},
                        "kind": {"enum": ["yes-no", "choice"]},
                        "choices": {"type": "array", "items": {"type": "string"}}
                    }
                }}
            }
        },
        "AssessmentRecord": {
            "type": "object", "required": ["form", "form_version", "answers"], "additionalProperties": false,
            "properties": {
                "form": {"type": "string"}, "form_version": {"type": "integer"},
                "answers": {"type": "array", "items": {
                    "type": "object", "required": ["question"], "additionalProperties": false,
                    "description": "Every question once: a value (a boolean for yes-no, a listed string for a choice), or null with absent_reason.",
                    "properties": {
                        "question": {"type": "string"},
                        "value": {},
                        "absent_reason": {"type": ["string", "null"], "maxLength": 200}
                    }
                }},
                "late_entry": {"$ref": "#/components/schemas/LateEntry"}
            }
        },
        "CreateAssessment": {
            "type": "object", "required": ["assessment"], "additionalProperties": false,
            "properties": {"assessment": {"$ref": "#/components/schemas/AssessmentRecord"}}
        },
        "MarkAssessmentInError": {
            "type": "object", "required": ["expected_version", "reason"], "additionalProperties": false,
            "properties": {"expected_version": {"type": "integer"}, "reason": {"type": "string", "maxLength": 500}}
        },
        "StoredAssessment": {
            "type": "object", "required": ["id", "patient_id", "version", "author", "recorded_at", "form", "answers"],
            "description": "Its answers are never changed: one recorded by mistake is marked, stays in the list, and a correct one is recorded anew.",
            "properties": {
                "id": {"type": "string"}, "patient_id": {"type": "string"},
                "version": {"type": "integer", "description": "1 as recorded, 2 once marked entered in error."},
                "author": {"type": "string", "description": "Who recorded it, also once it is marked."}, "recorded_at": {"type": "string"},
                "entered_in_error": {"description": "Who said it was recorded by mistake, when and why; null for one that stands.", "oneOf": [
                    {"type": "object", "required": ["author", "recorded_at", "reason"], "properties": {
                        "author": {"type": "string"}, "recorded_at": {"type": "string"}, "reason": {"type": "string"}}},
                    {"type": "null"}]},
                "form": {
                    "type": "object",
                    "required": ["id", "version", "title", "approved", "approved_by", "approved_on", "latest_version"],
                    "description": "The form version the answers were given under, and the newest version.",
                    "properties": {
                        "id": {"type": "string"}, "version": {"type": "integer"}, "title": {"type": "string"},
                        "approved": {"type": "boolean"},
                        "approved_by": {"type": ["string", "null"]}, "approved_on": {"type": ["string", "null"]},
                        "latest_version": {"type": "integer"}
                    }
                },
                "answers": {"type": "array", "items": {
                    "type": "object", "required": ["question", "text", "value", "absent_reason"],
                    "properties": {
                        "question": {"type": "string"},
                        "text": {"type": "string", "description": "As that form version asked it."},
                        "value": {"type": ["boolean", "string", "null"], "description": "As the question takes it; null when not answered."},
                        "absent_reason": {"type": ["string", "null"]}
                    }
                }},
                "late_entry": {"oneOf": [{"$ref": "#/components/schemas/LateEntry"}, {"type": "null"}],
                    "description": "When it was really done, for one written down later (CA-9); null when written at the time. recorded_at stays the time of writing."}
            }
        },
        "AssessmentList": {
            "type": "object", "required": ["forms", "assessments"],
            "properties": {
                "forms": {"type": "array", "items": {"$ref": "#/components/schemas/AssessmentForm"}},
                "assessments": {"type": "array", "items": {"$ref": "#/components/schemas/StoredAssessment"}}
            }
        }
    })
}

/// The schemas for results and their sign-off (OR-4 first slice, WL-1).
fn result_schemas() -> Value {
    let record = json!({
        "type": "object", "required": ["test", "status", "issued"], "additionalProperties": false,
        "description": "One version of a result, as the reporting service sent it. Text fields at most 500 characters.",
        "properties": {
            "test": {"type": "string"},
            "value": {"type": ["string", "null"], "description": "As reported, text, so that \"<0.5\" survives."},
            "unit": {"type": ["string", "null"]},
            "reference_range": {"type": ["string", "null"]},
            "interpretation": {"enum": ["normal", "abnormal", "critical", null], "description": "Absent means the service said nothing, never normal."},
            "status": {"enum": ["preliminary", "final", "amended", "corrected", "entered-in-error"]},
            "issued": {"type": "string", "description": "RFC 3339."},
            "performer": {"type": ["string", "null"]}
        }
    });
    json!({
        "ResultRecord": record,
        "StoredResult": {
            "type": "object", "required": ["id", "patient_id", "version", "author", "recorded_at", "reason", "result"],
            "properties": {
                "id": {"type": "string"}, "patient_id": {"type": "string"},
                "version": {"type": "integer"}, "author": {"type": "string"},
                "recorded_at": {"type": "string"},
                "reason": {"type": ["string", "null"], "description": "Why it changed; null on a first version."},
                "result": {"$ref": "#/components/schemas/ResultRecord"}
            }
        },
        "ResultSignOff": {
            "type": "object", "required": ["id", "result_id", "version", "signed_by", "signed_at"],
            "properties": {
                "id": {"type": "string"}, "result_id": {"type": "string"},
                "version": {"type": "integer", "description": "The version that was signed off."},
                "signed_by": {"type": "string"}, "signed_at": {"type": "string"}
            }
        },
        "ResultView": {
            "type": "object", "required": ["current", "sign_off", "last_sign_off", "signed_version"],
            "properties": {
                "current": {"$ref": "#/components/schemas/StoredResult"},
                "sign_off": {"enum": ["unsigned", "signed", "changed-since-sign-off", "not-applicable"]},
                "last_sign_off": {"oneOf": [{"$ref": "#/components/schemas/ResultSignOff"}, {"type": "null"}]},
                "signed_version": {"oneOf": [{"$ref": "#/components/schemas/StoredResult"}, {"type": "null"}],
                                    "description": "When changed, or entered in error, since sign-off: the version that was signed, to show beside the current."}
            }
        },
        "ResultList": {
            "type": "object", "required": ["results"],
            "properties": {"results": {"type": "array", "items": {"$ref": "#/components/schemas/ResultView"}}}
        },
        "ResultAsAt": {
            "type": "object", "required": ["id", "patient_id", "version", "author", "recorded_at", "reason", "result", "sign_off", "last_sign_off", "changed_since", "from_merged_record"],
            "properties": {
                "id": {"type": "string"}, "patient_id": {"type": "string"},
                "version": {"type": "integer"}, "author": {"type": "string"},
                "recorded_at": {"type": "string", "description": "When that version was filed, UTC."},
                "reason": {"type": ["string", "null"], "description": "Why it changed; null on a first version."},
                "result": {"$ref": "#/components/schemas/ResultRecord"},
                "sign_off": {"enum": ["unsigned", "signed", "changed-since-sign-off", "not-applicable"], "description": "By the sign-offs made by then. One signed later is unsigned here."},
                "last_sign_off": {"oneOf": [{"$ref": "#/components/schemas/ResultSignOff"}, {"type": "null"}], "description": "The latest made by then, of any version."},
                "changed_since": {"type": "boolean", "description": "A later version exists: this is no longer what the record says."},
                "from_merged_record": {"type": "boolean", "description": "On a record that was merged into this one then."}
            }
        },
        "ResultsAsAt": {
            "type": "object", "required": ["basis", "left_out", "as_at", "read_at", "results"],
            "description": "The results that had been filed by `as_at`, as they stood then. It is not the record as it stands now, and says nothing of who had seen them.",
            "properties": {
                "basis": {"const": crate::controllers::RECONSTRUCTION, "description": "Rebuilt from the versions that were stored. Not what anyone was shown: never use it to say what a clinician saw."},
                "left_out": {"type": "array", "items": {"enum": crate::controllers::LEFT_OUT}, "description": "What could have changed what was seen, and is not here."},
                "as_at": {"type": "string", "description": "UTC."},
                "read_at": {"type": "string", "description": "UTC."},
                "results": {"type": "array", "items": {"$ref": "#/components/schemas/ResultAsAt"}}
            }
        },
        "CreateResult": {
            "type": "object", "required": ["result"], "additionalProperties": false,
            "properties": {"result": {"$ref": "#/components/schemas/ResultRecord"}}
        },
        "UpdateResult": {
            "type": "object", "required": ["result", "expected_version", "reason"], "additionalProperties": false,
            "properties": {
                "result": {"$ref": "#/components/schemas/ResultRecord"},
                "expected_version": {"type": "integer"},
                "reason": {"type": "string"}
            }
        },
        "SignOffResult": {
            "type": "object", "required": ["version"], "additionalProperties": false,
            "properties": {"version": {"type": "integer", "description": "The version the signer read; an older one is a 409."}}
        }
    })
}

/// The schemas for consents: the record with its provisions, the stored version, the create and update bodies and the list.
fn consent_schemas() -> Value {
    json!({
        "ConsentRecord": {
            "type": "object", "required": ["status"],
            "description": "A refusal of disclosure, or a permission: who may read what. Not a refusal of treatment, which is a TreatmentRefusalRecord. Provisions are required for a general consent and none for a national-data-opt-out. The opt-out is held by this service only; no national check is built.",
            "properties": {
                "kind": {"enum": ["general", "national-data-opt-out"]},
                "status": {"enum": ["active", "inactive", "entered-in-error"]},
                "provisions": {"type": "array", "items": {"type": "object", "required": ["effect"], "properties": {
                    "effect": {"enum": ["permit", "deny"]},
                    "actors": {"type": "array", "items": {"type": "string"}}, "purposes": {"type": "array", "items": {"type": "string"}}, "resources": {"type": "array", "items": {"type": "string"}}, "labels": {"type": "array", "items": {"type": "string"}},
                    "period": {"type": ["object", "null"], "properties": {"start": {"type": ["string", "null"]}, "end": {"type": ["string", "null"]}, "time_zone": {"type": ["string", "null"], "description": "The IANA name of the zone whose days they are, such as Pacific/Auckland, as the person recording them gave it. Required with a start or an end in a record that is in force; never filled in. Null with dates: recorded before it was asked, and the days are UTC's."}}, "description": "YYYY-MM-DD, both ends optional and inclusive, as days in time_zone."}}, "description": "An empty list means any."}},
                "period": {"type": ["object", "null"], "properties": {"start": {"type": ["string", "null"]}, "end": {"type": ["string", "null"]}, "time_zone": {"type": ["string", "null"], "description": "The IANA name of the zone whose days they are, such as Pacific/Auckland, as the person recording them gave it. Required with a start or an end in a record that is in force; never filled in. Null with dates: recorded before it was asked, and the days are UTC's."}}, "description": "YYYY-MM-DD, both ends optional and inclusive, as days in time_zone."},
                "in_emergency": {"enum": ["holds", "does-not-hold", "not-said"], "description": "For a refusal: whether the patient said it holds in an emergency (DR-2). Optional; not-said when absent, as for every record from before. Decides nothing yet: break-the-glass never lifts a refusal (OQ-PI8)."},
                "in_private": {"enum": ["yes", "no", "not-said"], "description": "For a refusal: whether it was made in private (DR-2). Optional; not-said when absent. Decides nothing."},
                "writing_explained": {"enum": ["yes", "no", "not-said"], "description": "For a refusal: whether the patient was told that it closes looking, and that staff who treat them can still write (DR-13). Optional; not-said when absent. Decides nothing."}
            }
        },
        "StoredConsent": {
            "type": "object", "required": ["id", "patient_id", "version", "author", "consent"],
            "properties": {
                "id": {"type": "string"}, "patient_id": {"type": "string"},
                "version": {"type": "integer"}, "author": {"type": "string"},
                "consent": {"$ref": "#/components/schemas/ConsentRecord"}
            }
        },
        "CreateConsent": {
            "type": "object", "required": ["consent"],
            "properties": {"consent": {"$ref": "#/components/schemas/ConsentRecord"}, "reason": {"type": ["string", "null"]}}
        },
        "UpdateConsent": {
            "type": "object", "required": ["consent", "expected_version"],
            "properties": {"consent": {"$ref": "#/components/schemas/ConsentRecord"},
                "expected_version": {"type": "integer"}, "reason": {"type": ["string", "null"]}}
        },
        "ConsentList": {
            "type": "object", "required": ["consents"],
            "properties": {"consents": {"type": "array", "items": {"$ref": "#/components/schemas/ListedConsent"}}}
        },
        "ListedConsent": {
            "type": "object", "required": ["id", "patient_id", "version", "author", "consent", "from_merged_record"],
            "properties": {
                "id": {"type": "string"}, "patient_id": {"type": "string"},
                "version": {"type": "integer"}, "author": {"type": "string"},
                "consent": {"$ref": "#/components/schemas/ConsentRecord"},
                "from_merged_record": {"type": "boolean", "description": "On another record of the same person, joined to this one by a merge. A change is sent to that record."}
            }
        }
    })
}

/// The schemas for refusals of treatment (RF-5): the record, the stored version, the bodies and the list with its summary.
/// This is not `ConsentRecord`, which is a refusal of disclosure.
fn treatment_refusal_schemas() -> Value {
    let known = json!({"enum": ["yes", "no", "not-known"]});
    json!({
        "TreatmentRefusalRecord": {
            "type": "object",
            "required": ["kind", "treatment", "if_life_at_risk", "form", "said_by", "identity", "state"],
            "description": "A refusal of treatment, as recorded. Not a refusal of disclosure, which is a ConsentRecord with a deny provision. Nothing here says whether a person may be treated or whether a refusal is valid; not known is always a value and never decides. Who said it is kept apart from whom it is about. A withdrawal that was heard is kept as heard and ends a refusal only where a rule in force says so: no rule is loaded, so it is recorded as doubted.",
            "properties": {
                "kind": {"enum": ["spoken-now", "advance", "order", "representative", "parent", "carried", "reported"]},
                "treatment": {"type": "string", "maxLength": 500, "description": "What is refused, in the person's words where they are known."},
                "coding": {"type": ["object", "null"], "description": "A code for it, if one was chosen. The words are what is shown."},
                "accepts": {"type": ["string", "null"], "maxLength": 500},
                "circumstances": {"type": ["string", "null"], "maxLength": 500},
                "if_life_at_risk": {"enum": ["yes", "no", "not-stated"]},
                "form": {"type": "object", "required": ["written", "signed", "witnessed", "seen"], "properties": {
                    "written": known, "signed": known, "witnessed": known,
                    "witnesses": {"type": ["integer", "null"], "minimum": 1},
                    "seen": {"enum": ["original", "copy", "not-seen"]},
                    "kept": {"type": ["string", "null"], "maxLength": 500}}},
                "made_on": {"type": ["string", "null"], "description": "YYYY, YYYY-MM or YYYY-MM-DD. Absent is not known."},
                "confirmed_on": {"type": ["string", "null"]},
                "said_by": {"enum": ["patient", "attorney", "guardian", "parent", "relative", "clinician", "other"]},
                "power_seen": {"enum": ["yes", "no", "not-known", null], "description": "Required for a representative or a parent, and refused otherwise."},
                "identity": {"enum": ["certain", "uncertain"], "description": "Whether the person it is recorded on is certainly the person it is about."},
                "state": {"enum": ["stands", "doubted", "withdrawn", "entered-in-error"]},
                "doubt": {"type": ["string", "null"], "maxLength": 500, "description": "Required when doubted."},
                "late_entry": {"$ref": "#/components/schemas/LateEntry"},
                "withdrawal": {"type": ["object", "null"], "required": ["how", "noticed_by", "at"], "properties": {
                    "how": {"enum": ["spoken", "written", "conduct"]},
                    "noticed_by": {"type": "string"}, "at": {"type": "string", "description": "RFC 3339."}}}
            }
        },
        "StoredTreatmentRefusal": {
            "type": "object", "required": ["id", "patient_id", "version", "author", "refusal"],
            "properties": {
                "id": {"type": "string"}, "patient_id": {"type": "string"},
                "version": {"type": "integer"}, "author": {"type": "string"},
                "refusal": {"$ref": "#/components/schemas/TreatmentRefusalRecord"}
            }
        },
        "CreateTreatmentRefusal": {
            "type": "object", "required": ["refusal"],
            "properties": {"refusal": {"$ref": "#/components/schemas/TreatmentRefusalRecord"}, "reason": {"type": ["string", "null"]}}
        },
        "UpdateTreatmentRefusal": {
            "type": "object", "required": ["refusal", "expected_version"],
            "properties": {"refusal": {"$ref": "#/components/schemas/TreatmentRefusalRecord"},
                "expected_version": {"type": "integer"}, "reason": {"type": ["string", "null"]}}
        },
        "TreatmentRefusalList": {
            "type": "object", "required": ["refusals", "summary"],
            "description": "Refusals recorded on the record and on records merged into it, with a summary. none-recorded is what this record knows and never none.",
            "properties": {
                "refusals": {"type": "array", "items": {"allOf": [{"$ref": "#/components/schemas/StoredTreatmentRefusal"}], "properties": {"from_merged_record": {"type": "boolean"}}, "required": ["from_merged_record"]}},
                "summary": {"type": "object", "required": ["state"], "properties": {
                    "state": {"enum": ["recorded", "all-withdrawn", "none-recorded"]},
                    "stands": {"type": "integer"}, "doubted": {"type": "integer"}, "identity_uncertain": {"type": "integer"},
                    "withdrawn": {"type": "integer"}}}
            }
        },
        "TreatmentRefusalAsAt": {
            "type": "object", "required": ["id", "patient_id", "version", "author", "refusal", "recorded_at", "changed_since", "from_merged_record"],
            "properties": {
                "id": {"type": "string"}, "patient_id": {"type": "string"},
                "version": {"type": "integer"}, "author": {"type": "string"},
                "refusal": {"$ref": "#/components/schemas/TreatmentRefusalRecord"},
                "recorded_at": {"type": "string", "description": "When that version was written, UTC."},
                "changed_since": {"type": "boolean", "description": "A later version exists: this is no longer what the record says."},
                "from_merged_record": {"type": "boolean", "description": "On a record that was merged into this one then."}
            }
        },
        "TreatmentRefusalsAsAt": {
            "type": "object", "required": ["basis", "left_out", "as_at", "read_at", "refusals", "summary"],
            "description": "The refusals of treatment and their summary as they stood at `as_at`. It is not the record as it stands now. none-recorded is what had been stored by then and never that nothing was refused.",
            "properties": {
                "basis": {"const": crate::controllers::RECONSTRUCTION, "description": "Rebuilt from the versions that were stored. Not what anyone was shown: never use it to say what a clinician saw."},
                "left_out": {"type": "array", "items": {"enum": crate::controllers::LEFT_OUT}, "description": "What could have changed what was seen, and is not here."},
                "as_at": {"type": "string", "description": "UTC."},
                "read_at": {"type": "string", "description": "UTC."},
                "refusals": {"type": "array", "items": {"$ref": "#/components/schemas/TreatmentRefusalAsAt"}},
                "summary": {"type": "object", "required": ["state"], "properties": {
                    "state": {"enum": ["recorded", "all-withdrawn", "none-recorded"]},
                    "stands": {"type": "integer"}, "doubted": {"type": "integer"}, "identity_uncertain": {"type": "integer"},
                    "withdrawn": {"type": "integer"}}}
            }
        }
    })
}

/// The schemas for who speaks for a person (RF-9).
fn speaker_schemas() -> Value {
    json!({
        "Speaker": {
            "type": "object", "required": ["role"],
            "description": "One person who speaks for someone who cannot, or the record that nobody does. A power nobody saw is not a power. Nothing here decides who wins.",
            "properties": {
                "role": {"enum": ["attorney", "guardian", "court", "parent", "relative", "nobody"], "description": "Each parent is an entry; a relative has no power."},
                "name": {"type": ["string", "null"], "maxLength": 500, "description": "Required, except for nobody, who has none."},
                "paper": {"enum": ["original", "copy", "register", "not-seen", null], "description": "Required for a role that can hold a power (not-seen is an answer), and refused otherwise."},
                "seen_by": {"type": ["string", "null"], "maxLength": 500, "description": "Who saw the paper and when; required when it was seen, and only then."},
                "covers": {"type": ["string", "null"], "maxLength": 500, "description": "What the power covers, as seen paper says."},
                "views": {"type": "array", "maxItems": 100, "items": {"type": "object", "required": ["about", "says"], "properties": {
                    "about": {"type": "string", "maxLength": 500}, "says": {"enum": ["agrees", "refuses", "undecided"]}}},
                    "description": "One view per decision."},
                "late_entry": {"$ref": "#/components/schemas/LateEntry"}
            }
        },
        "StoredSpeaker": {
            "type": "object", "required": ["id", "patient_id", "version", "author", "state", "reason", "speaker"],
            "properties": {
                "id": {"type": "string"}, "patient_id": {"type": "string"}, "version": {"type": "integer"},
                "author": {"type": "string"}, "state": {"enum": ["stands", "entered-in-error"]},
                "reason": {"type": ["string", "null"]}, "speaker": {"$ref": "#/components/schemas/Speaker"}
            }
        },
        "CreateSpeaker": {
            "type": "object", "required": ["speaker"],
            "properties": {"speaker": {"$ref": "#/components/schemas/Speaker"}, "reason": {"type": ["string", "null"]}}
        },
        "UpdateSpeaker": {
            "type": "object", "required": ["speaker", "expected_version"],
            "properties": {"speaker": {"$ref": "#/components/schemas/Speaker"}, "expected_version": {"type": "integer"},
                "state": {"enum": ["stands", "entered-in-error"], "description": "entered-in-error is a clinician's act, with a reason, and ends changes."},
                "reason": {"type": ["string", "null"]}}
        },
        "SpeakerList": {
            "type": "object", "required": ["speakers", "summary"],
            "properties": {
                "speakers": {"type": "array", "items": {"allOf": [{"$ref": "#/components/schemas/StoredSpeaker"}],
                    "required": ["from_merged_record"], "properties": {"from_merged_record": {"type": "boolean"}}}},
                "summary": {"type": "object",
                    "required": ["powers_seen", "claimed_not_seen", "without_power", "nobody_recorded", "contradicts", "powers_disagree"],
                    "description": "What the entries that stand amount to, by id. Nothing in it says who decides.",
                    "properties": {
                        "powers_seen": {"type": "array", "items": {"type": "string"}},
                        "claimed_not_seen": {"type": "array", "items": {"type": "string"}, "description": "Not a power."},
                        "without_power": {"type": "array", "items": {"type": "string"}},
                        "nobody_recorded": {"type": "boolean"},
                        "contradicts": {"type": "boolean", "description": "Nobody is recorded beside someone who speaks."},
                        "powers_disagree": {"type": "array", "items": {"type": "string"}, "description": "Decisions on which powers that were seen disagree."}}}
            }
        }
    })
}

/// The schemas for a declined refusal of disclosure (DR-10).
fn declined_refusal_schemas() -> Value {
    json!({
        "Declined": {
            "type": "object", "required": ["by", "ground", "because", "told_at", "told_how", "complain_to"],
            "description": "A refusal of disclosure that the organisation declined. Possible only where the tenant's pack allows it: never under strength binds (the default) and never with no pack (422). It decides nothing yet: the refusal still applies.",
            "properties": {
                "by": {"type": "string", "maxLength": 500, "description": "Who declined it, by name and role."},
                "ground": {"enum": ["law", "risk-to-another", "cannot-be-done-safely"]},
                "because": {"type": "string", "maxLength": 500, "description": "Why, in the words the patient was given."},
                "told_at": {"type": "string", "description": "When the patient was told (RFC 3339), not in the future."},
                "told_how": {"type": "string", "maxLength": 500},
                "complain_to": {"type": "string", "maxLength": 500, "description": "How they may complain, and to whom, as they were told."}
            }
        },
        "StoredDecline": {
            "type": "object", "required": ["id", "patient_id", "consent_id", "version", "author", "state", "reason", "pack_version", "declined"],
            "properties": {
                "id": {"type": "string"}, "patient_id": {"type": "string"},
                "consent_id": {"type": "string", "description": "The consent whose refusal was declined."},
                "version": {"type": "integer", "description": "1 when recorded; 2 when marked entered in error."},
                "author": {"type": "string"},
                "state": {"enum": ["recorded", "entered-in-error"]},
                "reason": {"type": ["string", "null"], "description": "Why it was marked entered in error."},
                "pack_version": {"type": "string", "description": "The version of the tenant's pack that allowed it."},
                "declined": {"$ref": "#/components/schemas/Declined"}
            }
        },
        "CreateDecline": {
            "type": "object", "required": ["consent_id", "declined"],
            "properties": {"consent_id": {"type": "string"}, "declined": {"$ref": "#/components/schemas/Declined"}}
        },
        "MarkDeclineInError": {
            "type": "object", "required": ["expected_version", "reason"],
            "properties": {"expected_version": {"type": "integer"}, "reason": {"type": "string", "maxLength": 500}}
        },
        "DeclineList": {
            "type": "object", "required": ["declines"],
            "properties": {
                "declines": {"type": "array", "items": {"allOf": [{"$ref": "#/components/schemas/StoredDecline"}],
                    "required": ["from_merged_record"],
                    "properties": {"from_merged_record": {"type": "boolean"}}}}
            }
        }
    })
}

/// The schemas for a disclosure to a body outside the organisation (OM-4, DR-9).
fn disclosure_schemas() -> Value {
    json!({
        "Disclosure": {
            "type": "object",
            "required": ["what", "to", "why", "basis", "compelled", "decided_by", "disclosed_at", "told"],
            "additionalProperties": false,
            "description": "What went to a body outside the organisation. told_at is given exactly when told is yes; not_told_because and review_on exactly when it is no or not-yet (422 otherwise).",
            "properties": {
                "what": {"type": "string", "maxLength": 500}, "to": {"type": "string", "maxLength": 500},
                "why": {"type": "string", "maxLength": 500},
                "basis": {"enum": ["consent", "law", "court-order", "vital-interests", "public-interest"]},
                "compelled": {"type": "boolean", "description": "Whether the law compelled it."},
                "decided_by": {"type": "string", "maxLength": 500},
                "disclosed_at": {"type": "string", "description": "RFC 3339, not in the future."},
                "told": {"enum": ["yes", "no", "not-yet"]},
                "told_at": {"type": ["string", "null"], "description": "RFC 3339, not in the future."},
                "not_told_because": {"type": ["string", "null"], "maxLength": 500},
                "review_on": {"type": ["string", "null"], "description": "YYYY-MM-DD: when to look at not telling again."}
            }
        },
        "StoredDisclosure": {
            "type": "object", "required": ["id", "patient_id", "version", "author", "state", "reason", "disclosure"],
            "properties": {
                "id": {"type": "string"}, "patient_id": {"type": "string"},
                "version": {"type": "integer", "description": "1 when recorded; one more for each later step."},
                "author": {"type": "string"},
                "state": {"enum": ["recorded", "entered-in-error"]},
                "reason": {"type": ["string", "null"], "description": "Why it was marked entered in error."},
                "disclosure": {"$ref": "#/components/schemas/Disclosure"}
            }
        },
        "RecordDisclosure": {
            "type": "object", "required": ["disclosure"],
            "properties": {"disclosure": {"$ref": "#/components/schemas/Disclosure"}}
        },
        "DisclosureTold": {
            "type": "object", "required": ["expected_version", "told_at"],
            "properties": {"expected_version": {"type": "integer"}, "told_at": {"type": "string", "description": "RFC 3339."}}
        },
        "MarkDisclosureInError": {
            "type": "object", "required": ["expected_version", "reason"],
            "properties": {"expected_version": {"type": "integer"}, "reason": {"type": "string", "maxLength": 500}}
        },
        "DisclosureList": {
            "type": "object", "required": ["disclosures"],
            "description": "A patient's own list holds only the disclosures they were told about, and none marked entered in error.",
            "properties": {
                "disclosures": {"type": "array", "items": {"allOf": [{"$ref": "#/components/schemas/StoredDisclosure"}],
                    "required": ["from_merged_record"],
                    "properties": {"from_merged_record": {"type": "boolean"}}}}
            }
        }
    })
}

/// The schemas for implantable devices (OM-8).
fn implant_schemas() -> Value {
    json!({
        "Implant": {
            "type": "object", "required": ["device", "site", "mri", "source"], "additionalProperties": false,
            "description": "An implantable device. implanted_on or implanted_on_not_known_because, exactly one; mri_conditions exactly when mri is conditional (422 otherwise). Days are YYYY-MM-DD, not in the future; removed_on not before implanted_on.",
            "properties": {
                "device": {"type": "string", "maxLength": 500}, "udi": {"type": ["string", "null"], "maxLength": 200},
                "site": {"type": "string", "maxLength": 500},
                "implanted_on": {"type": ["string", "null"]},
                "implanted_on_not_known_because": {"type": ["string", "null"], "maxLength": 500},
                "removed_on": {"type": ["string", "null"]},
                "mri": {"enum": ["safe", "conditional", "unsafe", "not-known"], "description": "As recorded (ASTM F2503 terms); never inferred."},
                "mri_conditions": {"type": ["string", "null"], "maxLength": 500},
                "source": {"type": "string", "maxLength": 500, "description": "Where this is known from."}
            }
        },
        "StoredImplant": {
            "type": "object", "required": ["id", "patient_id", "version", "author", "state", "reason", "implant"],
            "properties": {
                "id": {"type": "string"}, "patient_id": {"type": "string"}, "version": {"type": "integer"},
                "author": {"type": "string"}, "state": {"enum": ["stands", "entered-in-error"]},
                "reason": {"type": ["string", "null"]}, "implant": {"$ref": "#/components/schemas/Implant"}
            }
        },
        "CreateImplant": {
            "type": "object", "required": ["implant"],
            "properties": {"implant": {"$ref": "#/components/schemas/Implant"}, "reason": {"type": ["string", "null"]}}
        },
        "UpdateImplant": {
            "type": "object", "required": ["implant", "expected_version"],
            "properties": {"implant": {"$ref": "#/components/schemas/Implant"}, "expected_version": {"type": "integer"},
                "state": {"enum": ["stands", "entered-in-error"], "description": "entered-in-error is a clinician's act, with a reason, and ends changes."},
                "reason": {"type": ["string", "null"]}}
        },
        "ImplantList": {
            "type": "object", "required": ["implants", "summary"],
            "properties": {
                "implants": {"type": "array", "items": {"allOf": [{"$ref": "#/components/schemas/StoredImplant"}],
                    "required": ["from_merged_record"], "properties": {"from_merged_record": {"type": "boolean"}}}},
                "summary": {"type": "object",
                    "required": ["state", "in_place", "mri_unsafe_in_place", "mri_not_known_in_place"],
                    "description": "What the implants that stand amount to, by id. none-recorded is not none. It decides nothing about a scan.",
                    "properties": {
                        "state": {"enum": ["none-recorded", "recorded"]},
                        "in_place": {"type": "array", "items": {"type": "string"}},
                        "mri_unsafe_in_place": {"type": "array", "items": {"type": "string"}},
                        "mri_not_known_in_place": {"type": "array", "items": {"type": "string"}}}}
            }
        },
        "ImplantAsAt": {
            "type": "object", "required": ["id", "patient_id", "version", "author", "state", "reason", "implant", "recorded_at", "changed_since", "from_merged_record"],
            "properties": {
                "id": {"type": "string"}, "patient_id": {"type": "string"}, "version": {"type": "integer"},
                "author": {"type": "string"}, "state": {"enum": ["stands", "entered-in-error"]},
                "reason": {"type": ["string", "null"]}, "implant": {"$ref": "#/components/schemas/Implant"},
                "recorded_at": {"type": "string", "description": "When that version was written, UTC."},
                "changed_since": {"type": "boolean", "description": "A later version exists: this is no longer what the record says."},
                "from_merged_record": {"type": "boolean", "description": "On a record that was merged into this one then."}
            }
        },
        "ImplantsAsAt": {
            "type": "object", "required": ["basis", "left_out", "as_at", "read_at", "implants", "summary"],
            "description": "The implants and what they amounted to as they stood at `as_at`. It is not the record as it stands now, and decides nothing about a scan.",
            "properties": {
                "basis": {"const": crate::controllers::RECONSTRUCTION, "description": "Rebuilt from the versions that were stored. Not what anyone was shown: never use it to say what a clinician saw."},
                "left_out": {"type": "array", "items": {"enum": crate::controllers::LEFT_OUT}, "description": "What could have changed what was seen, and is not here."},
                "as_at": {"type": "string", "description": "UTC."},
                "read_at": {"type": "string", "description": "UTC."},
                "implants": {"type": "array", "items": {"$ref": "#/components/schemas/ImplantAsAt"}},
                "summary": {"type": "object",
                    "required": ["state", "in_place", "mri_unsafe_in_place", "mri_not_known_in_place"],
                    "description": "What the implants that stand amount to, by id. none-recorded is not none. It decides nothing about a scan.",
                    "properties": {
                        "state": {"enum": ["none-recorded", "recorded"]},
                        "in_place": {"type": "array", "items": {"type": "string"}},
                        "mri_unsafe_in_place": {"type": "array", "items": {"type": "string"}},
                        "mri_not_known_in_place": {"type": "array", "items": {"type": "string"}}}}
            }
        }
    })
}

/// The schemas for records of asking a person now, and of leaving against advice (RF-10).
fn asking_now_schemas() -> Value {
    let known = json!({"enum": ["yes", "no", "not-known"]});
    json!({
        "Asked": {
            "type": "object",
            "required": ["offered", "explained", "told_may_change_mind", "in_private", "written", "signed", "witnessed", "at", "by"],
            "description": "One time of asking a person now, or of their leaving against advice: what was offered and explained, how, what they refused and accepted. Never changed; not known is a value and never counts as done. Nothing here decides whether a refusal stands.",
            "properties": {
                "offered": {"type": "string", "maxLength": 500},
                "explained": {"type": "object", "required": ["risks", "benefits", "alternatives"], "properties": {
                    "risks": known, "benefits": known, "alternatives": known,
                    "language": {"type": ["string", "null"], "maxLength": 500},
                    "helped_by": {"type": ["string", "null"], "maxLength": 500, "description": "Who helped: an interpreter, a supporter, by role."}}},
                "refused": {"type": ["string", "null"], "maxLength": 500, "description": "What they refused; required with leaving_against_advice. One of refused and accepted is required."},
                "accepted": {"type": ["string", "null"], "maxLength": 500},
                "told_may_change_mind": known,
                "in_private": known,
                "with_whom": {"type": ["string", "null"], "maxLength": 500, "description": "Who else was there, by role, when it was not in private."},
                "leaving_against_advice": {"type": "boolean", "description": "They left, or are leaving, against advice (EC-6)."},
                "written": known, "signed": known, "witnessed": known,
                "at": {"type": "string", "description": "RFC 3339, not in the future."},
                "by": {"type": "string", "maxLength": 500, "description": "Who asked, in words: a name and a role."}
            }
        },
        "StoredAsked": {
            "type": "object", "required": ["id", "patient_id", "version", "author", "state", "reason", "asked"],
            "properties": {
                "id": {"type": "string"}, "patient_id": {"type": "string"},
                "version": {"type": "integer", "description": "1 when recorded; 2 when marked entered in error."},
                "author": {"type": "string"},
                "state": {"enum": ["recorded", "entered-in-error"]},
                "reason": {"type": ["string", "null"], "description": "Why it was marked entered in error."},
                "asked": {"$ref": "#/components/schemas/Asked"}
            }
        },
        "CreateAsked": {
            "type": "object", "required": ["asked"],
            "properties": {"asked": {"$ref": "#/components/schemas/Asked"}}
        },
        "MarkAskedInError": {
            "type": "object", "required": ["expected_version", "reason"],
            "properties": {"expected_version": {"type": "integer"}, "reason": {"type": "string", "maxLength": 500}}
        },
        "AskedList": {
            "type": "object", "required": ["records", "left_against_advice"],
            "description": "Every record on the patient record and on records merged into it, newest first, as made.",
            "properties": {
                "records": {"type": "array", "items": {"allOf": [{"$ref": "#/components/schemas/StoredAsked"}],
                    "required": ["from_merged_record", "pack_gaps"],
                    "properties": {"from_merged_record": {"type": "boolean"},
                        "pack_gaps": {"type": ["array", "null"], "items": {"type": "string"},
                            "description": "What the pack's `refusal-record` rule asks for that this record does not show as done, in the pack's words. Null with no pack in force; empty when nothing is missing or the pack has no such rule."}}}},
                "left_against_advice": {"type": "integer", "description": "How many that stand say the person left against advice."},
                "pack": {"type": ["object", "null"],
                    "description": "The place's pack of refusal rules in force (RF-3, `EPR_REFUSAL_RULES_FILE`): its place, the day the law was read, who reviewed it and whether that review stands. Null when no pack is in force: no file is no rule.",
                    "required": ["id", "place", "law_as_of", "review"],
                    "properties": {"id": {"type": "string"}, "place": {"type": "string"}, "law_as_of": {"type": "string"},
                        "lawyer": {"type": "string"}, "clinician": {"type": "string"}, "reviewed_on": {"type": "string"},
                        "review_due": {"type": "string"}, "review": {"enum": ["unreviewed", "lapsed", "current"]}}}
            }
        }
    })
}

/// The schemas for judgements of whether a person can make one decision now (RF-8): the judgement, the stored version,
/// the bodies and the list.
fn decision_ability_schemas() -> Value {
    let known = json!({"enum": ["yes", "no", "not-known"]});
    json!({
        "Judgement": {
            "type": "object",
            "required": ["about", "at", "conscious", "communicates", "decides", "because", "by"],
            "description": "One person's judgement of whether a person can make one decision, at one time. No score and no verdict: nothing in the service answers whether a person has capacity, and a judgement is never copied forward or changed.",
            "properties": {
                "about": {"type": "string", "maxLength": 500, "description": "The decision, in words."},
                "at": {"type": "string", "description": "When it was made (RFC 3339), not in the future."},
                "conscious": known,
                "communicates": {"enum": ["speaks", "other-means", "no", "not-known"], "description": "other-means (writing, a board, blinking) is not no."},
                "decides": {"enum": ["can", "cannot", "not-known"], "description": "What the judge concluded about this one decision, now."},
                "help_given": {"type": "array", "maxItems": 7, "items": {"enum": ["interpreter", "communication-aid", "time", "place", "supporter", "information", "other"]}, "description": "What help was given first. Empty is none recorded, never none needed."},
                "help_words": {"type": ["string", "null"], "maxLength": 500, "description": "Required when help_given holds other."},
                "because": {"type": "string", "maxLength": 500},
                "by": {"type": "string", "maxLength": 500, "description": "Who judged, in words: a name and a role."}
            }
        },
        "StoredJudgement": {
            "type": "object", "required": ["id", "patient_id", "version", "author", "state", "reason", "judgement"],
            "properties": {
                "id": {"type": "string"}, "patient_id": {"type": "string"},
                "version": {"type": "integer", "description": "1 when recorded; 2 when marked entered in error."},
                "author": {"type": "string"},
                "state": {"enum": ["recorded", "entered-in-error"]},
                "reason": {"type": ["string", "null"], "description": "Why it was marked entered in error."},
                "judgement": {"$ref": "#/components/schemas/Judgement"}
            }
        },
        "CreateJudgement": {
            "type": "object", "required": ["judgement"],
            "properties": {"judgement": {"$ref": "#/components/schemas/Judgement"}}
        },
        "MarkJudgementInError": {
            "type": "object", "required": ["expected_version", "reason"],
            "properties": {"expected_version": {"type": "integer"}, "reason": {"type": "string", "maxLength": 500}}
        },
        "JudgementList": {
            "type": "object", "required": ["judgements", "disputed"],
            "description": "Every judgement on the record and on records merged into it, newest first, as made.",
            "properties": {
                "judgements": {"type": "array", "items": {"allOf": [{"$ref": "#/components/schemas/StoredJudgement"}],
                    "required": ["age_minutes", "gaps", "from_merged_record"],
                    "properties": {
                        "age_minutes": {"type": ["integer", "null"], "description": "Whole minutes since it was made: a judgement goes out of date by its age."},
                        "gaps": {"type": "array", "maxItems": 3, "items": {"type": "string"}, "description": "What it does not record. Not a verdict."},
                        "from_merged_record": {"type": "boolean"}}}},
                "disputed": {"type": "array", "items": {"type": "string"}, "description": "The decisions on which the latest views of two people differ."}
            }
        }
    })
}

/// The schemas for care relationships: the record (with a proxy's terms), the stored version, the bodies and the list.
fn relationship_schemas() -> Value {
    json!({
        "RelationshipRecord": {
            "type": "object", "required": ["subject", "kind", "status"],
            "description": "Who may treat or act for a patient. proxy is required for kind proxy and refused for every other kind.",
            "properties": {
                "subject": {"type": "string", "description": "The token sub of the person."},
                "kind": {"enum": ["care-team", "active-encounter", "self", "proxy"]},
                "status": {"enum": ["active", "ended"]},
                "period": {"type": ["object", "null"], "properties": {"start": {"type": ["string", "null"]}, "end": {"type": ["string", "null"]}, "time_zone": {"type": ["string", "null"], "description": "The IANA name of the zone whose days they are, such as Pacific/Auckland, as the person recording them gave it. Required with a start or an end in a record that is in force; never filled in. Null with dates: recorded before it was asked, and the days are UTC's."}}, "description": "YYYY-MM-DD, both ends optional and inclusive, as days in time_zone."},
                "proxy": {"type": ["object", "null"], "required": ["basis", "scopes", "expires_at"], "properties": {
                    "basis": {"enum": ["parental-responsibility", "power-of-attorney", "deputyship", "patient-request"]},
                    "scopes": {"type": "array", "items": {"enum": ["identity", "allergies", "photo", "access-log", "adjustments"]}},
                    "expires_at": {"type": "integer", "description": "Unix seconds."}}}
            }
        },
        "StoredRelationship": {
            "type": "object", "required": ["id", "patient_id", "version", "author", "relationship"],
            "properties": {
                "id": {"type": "string"}, "patient_id": {"type": "string"},
                "version": {"type": "integer"}, "author": {"type": "string"},
                "relationship": {"$ref": "#/components/schemas/RelationshipRecord"}
            }
        },
        "CreateRelationship": {
            "type": "object", "required": ["relationship"],
            "properties": {"relationship": {"$ref": "#/components/schemas/RelationshipRecord"},
                "reason": {"type": ["string", "null"], "description": "Required for self or proxy: how identity was checked. Without it a new self or proxy relationship is a 422."}}
        },
        "UpdateRelationship": {
            "type": "object", "required": ["relationship", "expected_version"],
            "properties": {"relationship": {"$ref": "#/components/schemas/RelationshipRecord"},
                "expected_version": {"type": "integer"}, "reason": {"type": ["string", "null"], "description": "Required when a self or proxy relationship stays active (422 without it): a change to its terms says how identity or authority was checked, as granting it does. Not needed to end one."}}
        },
        "RelationshipList": {
            "type": "object", "required": ["relationships"],
            "properties": {"relationships": {"type": "array", "items": {"$ref": "#/components/schemas/StoredRelationship"}}}
        }
    })
}

/// The schemas for amendment requests: the create body, the step body, the view with its notice and due time, and the list.
fn amendment_schemas() -> Value {
    json!({
        "CreateAmendment": {
            "type": "object", "required": ["kind", "target_id", "version", "text"],
            "description": "A patient asks for a record to be corrected. Who asks is the token, never the body.",
            "properties": {
                "kind": {"enum": ["Observation", "AllergyIntolerance"]},
                "target_id": {"type": "string"},
                "version": {"type": "integer", "description": "The version the patient read."},
                "text": {"type": "string", "description": "What should change, in the patient's words."}
            }
        },
        "UpdateAmendment": {
            "type": "object", "required": ["expected_version", "step"],
            "description": "One step. accept, deny, apply and extend need the clinician role; withdraw and disagree need the patient role. Each step carries its own fields: accept and extend a reason; deny a ground and a reason; apply a version; disagree a statement; withdraw none.",
            "additionalProperties": true,
            "properties": {
                "expected_version": {"type": "integer"},
                "step": {"enum": ["accept", "deny", "apply", "extend", "withdraw", "disagree"]},
                "reason": {"type": "string"},
                "ground": {"enum": ["not-ours", "accurate-and-complete", "not-available-to-requester", "other"]},
                "version": {"type": "integer"},
                "statement": {"type": "string"}
            }
        },
        "AmendmentView": {
            "type": "object",
            "required": ["id", "patient_id", "version", "author", "recorded_at", "request", "notice", "due", "overdue"],
            "properties": {
                "id": {"type": "string"}, "patient_id": {"type": "string"},
                "version": {"type": "integer"}, "author": {"type": "string"},
                "recorded_at": {"type": "string"},
                "request": {"type": "object", "required": ["target", "requester", "text", "received_at", "extension", "state"],
                    "properties": {
                        "target": {"type": "object", "required": ["kind", "id", "version"], "properties": {
                            "kind": {"type": "string"}, "id": {"type": "string"}, "version": {"type": "integer"}}},
                        "requester": {"type": "string"},
                        "text": {"type": "string"},
                        "received_at": {"type": "string"},
                        "extension": {"type": ["string", "null"], "description": "The written reason for the one extension, once taken."},
                        "state": {"type": "object", "required": ["state"], "additionalProperties": true,
                            "description": "Tagged by state; accepted, applied and denied carry their own fields.",
                            "properties": {"state": {"enum": ["requested", "accepted", "applied", "denied", "withdrawn"]}}}
                    }},
                "notice": {"type": ["object", "null"], "required": ["notice"], "additionalProperties": true,
                    "description": "What a reader of the record must be told; null when there is nothing to tell (seen after a withdrawal).",
                    "properties": {"notice": {"enum": ["pending", "amended", "refused"]}}},
                "due": {"type": "string", "description": "When a decision is due (RFC 3339)."},
                "overdue": {"type": "boolean"}
            }
        },
        "AmendmentList": {
            "type": "object", "required": ["amendments"],
            "properties": {"amendments": {"type": "array", "items": {"$ref": "#/components/schemas/AmendmentView"}}}
        },
        "DeathOccurred": {
            "type": "object", "required": ["kind"],
            "description": "When the person died (`known`, with `at`), or why that is not known (`not-known`, with `reason`).",
            "properties": {
                "kind": {"enum": ["known", "not-known"]},
                "at": {"type": "string", "description": "`YYYY`, `YYYY-MM`, `YYYY-MM-DD` or an RFC 3339 instant."},
                "reason": {"type": "string"}
            }
        },
        "ReportDeath": {
            "type": "object", "required": ["source", "occurred", "reason"], "additionalProperties": false,
            "properties": {
                "source": {"enum": ["registrar", "national-demographics", "hospital", "general-practice", "care-home", "coroner", "family-member", "other-system"]},
                "occurred": {"$ref": "#/components/schemas/DeathOccurred"},
                "reason": {"type": "string"}
            }
        },
        "StepDeathAssertion": {
            "type": "object", "required": ["expected_version", "to", "reason"], "additionalProperties": false,
            "properties": {
                "expected_version": {"type": "integer"},
                "to": {"enum": ["verified", "certified", "registered", "withdrawn-in-error"], "description": "Withdrawal needs the clinician role."},
                "reason": {"type": "string"}
            }
        },
        "DeathAssertion": {
            "type": "object", "required": ["id", "patient_id", "version", "author", "recorded_at", "assertion"],
            "properties": {
                "id": {"type": "string"},
                "patient_id": {"type": "string"},
                "version": {"type": "integer"},
                "author": {"type": "string"},
                "recorded_at": {"type": "string"},
                "assertion": {
                    "type": "object", "required": ["source", "reported_by", "occurred", "status", "reason"],
                    "properties": {
                        "source": {"type": "string"},
                        "reported_by": {"type": "object", "required": ["kind", "id"],
                            "properties": {"kind": {"enum": ["person", "feed"]}, "id": {"type": "string"}}},
                        "occurred": {"$ref": "#/components/schemas/DeathOccurred"},
                        "status": {"enum": ["reported", "verified", "certified", "registered", "withdrawn-in-error"]},
                        "reason": {"type": "string"}
                    }
                }
            }
        },
        "DeathAssertionList": {
            "type": "object", "required": ["assertions"],
            "properties": {"assertions": {"type": "array", "items": {"$ref": "#/components/schemas/DeathAssertion"}}}
        },
        "DeathAnswer": {
            "type": "object", "required": ["answer", "holds_contact"],
            "description": "`not-known-to-have-died` never means the person is known to be living.",
            "properties": {
                "answer": {"enum": ["not-known-to-have-died", "asserted"]},
                "status": {"enum": ["reported", "verified", "certified", "registered"]},
                "confirmed": {"type": "boolean"},
                "occurred": {"type": ["string", "null"]},
                "dates_differ": {"type": "boolean"},
                "holds_contact": {"type": "boolean"}
            }
        },
        "RecordAdjustment": {
            "type": "object", "required": ["code", "reason"], "additionalProperties": false,
            "properties": {
                "code": {"type": "string", "description": "A code from the service's catalogue of adjustments."},
                "note": {"type": ["string", "null"], "maxLength": 200, "description": "A short note. `interpreter-spoken` needs the language here."},
                "review_by": {"type": ["string", "null"], "description": "`YYYY-MM-DD`, today or later."},
                "reason": {"type": "string"},
                "late_entry": {"$ref": "#/components/schemas/LateEntry"}
            }
        },
        "ChangeAdjustment": {
            "type": "object", "required": ["expected_version", "action", "reason"], "additionalProperties": false,
            "properties": {
                "expected_version": {"type": "integer"},
                "action": {"enum": ["review", "end"], "description": "`end` is final."},
                "review_by": {"type": ["string", "null"], "description": "For a review, the next date, `YYYY-MM-DD`."},
                "reason": {"type": "string"}
            }
        },
        "Adjustment": {
            "type": "object",
            "required": ["id", "patient_id", "version", "author", "recorded_at", "adjustment", "category", "display", "overdue"],
            "properties": {
                "id": {"type": "string"},
                "patient_id": {"type": "string"},
                "version": {"type": "integer"},
                "author": {"type": "string"},
                "recorded_at": {"type": "string"},
                "adjustment": {
                    "type": "object", "required": ["code", "note", "status", "review_by", "reason"],
                    "properties": {
                        "code": {"type": "string"},
                        "note": {"type": ["string", "null"]},
                        "status": {"enum": ["active", "ended"]},
                        "review_by": {"type": ["string", "null"]},
                        "reason": {"type": "string"},
                        "late_entry": {"$ref": "#/components/schemas/LateEntry"}
                    }
                },
                "category": {"type": "string"},
                "display": {"type": "string"},
                "overdue": {"type": "boolean", "description": "The date to check it with the person has passed."}
            }
        },
        "AdjustmentList": {
            "type": "object", "required": ["adjustments"],
            "properties": {"adjustments": {"type": "array", "items": {"$ref": "#/components/schemas/Adjustment"}}}
        },
        "AdjustmentAsAt": {
            "type": "object",
            "required": ["id", "patient_id", "version", "author", "recorded_at", "adjustment", "category", "display", "overdue", "changed_since", "from_merged_record"],
            "properties": {
                "id": {"type": "string"},
                "patient_id": {"type": "string"},
                "version": {"type": "integer"},
                "author": {"type": "string"},
                "recorded_at": {"type": "string"},
                "adjustment": {
                    "type": "object", "required": ["code", "note", "status", "review_by", "reason"],
                    "properties": {
                        "code": {"type": "string"},
                        "note": {"type": ["string", "null"]},
                        "status": {"enum": ["active", "ended"]},
                        "review_by": {"type": ["string", "null"]},
                        "reason": {"type": "string"},
                        "late_entry": {"$ref": "#/components/schemas/LateEntry"}
                    }
                },
                "category": {"type": "string"},
                "display": {"type": "string"},
                "overdue": {"type": "boolean", "description": "The date to check it with the person has passed."},
                "changed_since": {"type": "boolean", "description": "A later version exists: this is no longer what the record says."},
                "from_merged_record": {"type": "boolean", "description": "On a record that was merged into this one then."}
            }
        },
        "AdjustmentsAsAt": {
            "type": "object", "required": ["basis", "left_out", "as_at", "read_at", "adjustments"],
            "description": "The adjustments as they stood at `as_at`. It is not the record as it stands now. overdue is whether the date had passed then.",
            "properties": {
                "basis": {"const": crate::controllers::RECONSTRUCTION, "description": "Rebuilt from the versions that were stored. Not what anyone was shown: never use it to say what a clinician saw."},
                "left_out": {"type": "array", "items": {"enum": crate::controllers::LEFT_OUT}, "description": "What could have changed what was seen, and is not here."},
                "as_at": {"type": "string", "description": "UTC."},
                "read_at": {"type": "string", "description": "UTC."},
                "adjustments": {"type": "array", "items": {"$ref": "#/components/schemas/AdjustmentAsAt"}}
            }
        }
    })
}

/// The schemas for the hazard register: a hazard with its controls and evidence, the stored version, the create and step
/// bodies and the list.
fn hazard_schemas() -> Value {
    let evidence = json!({"type": "array", "maxItems": 20_u32, "items": {"$ref": "#/components/schemas/HazardEvidence"}});
    json!({
        "CreateHazard": {
            "type": "object", "required": ["title", "severity", "likelihood"],
            "description": "Raise a hazard. Refused (422) if the title is blank or longer than 200 characters, or a rating is outside 1 to 5.",
            "properties": {
                "title": {"type": "string", "maxLength": 200},
                "severity": {"type": "integer", "minimum": 1, "maximum": 5, "description": "Before controls."},
                "likelihood": {"type": "integer", "minimum": 1, "maximum": 5, "description": "Before controls."}
            }
        },
        "UpdateHazard": {
            "type": "object", "required": ["expected_version", "event"],
            "description": "One step on a hazard, on the version last seen. `control` needs `text`; `retire` needs `evidence` and `note` and is refused with 403 unless the token holds the clinical-safety-officer role (the body never says who); `reopen` needs `reason`. Other fields for the event are refused.",
            "properties": {
                "expected_version": {"type": "integer"},
                "event": {"enum": ["control", "retire", "reopen"]},
                "text": {"type": "string", "maxLength": 2000, "description": "For control."},
                "evidence": evidence,
                "note": {"type": "string", "maxLength": 2000, "description": "For retire."},
                "reason": {"type": "string", "maxLength": 2000, "description": "For reopen."}
            }
        },
        "HazardEvidence": {
            "type": "object", "required": ["kind", "reference", "taken_at", "sha256"],
            "properties": {
                "kind": {"enum": ["removal-change", "test-run", "review-record", "census"]},
                "reference": {"type": "string"},
                "taken_at": {"type": "string", "description": "UTC; not in the future."},
                "sha256": {"type": "string", "description": "64 lowercase hex digits."}
            }
        },
        "HazardControl": {
            "type": "object", "required": ["by", "text"],
            "properties": {"by": {"type": "string"}, "text": {"type": "string"}}
        },
        "Hazard": {
            "type": "object",
            "required": ["title", "severity", "likelihood", "state", "raised_by", "controls", "evidence", "retired_by", "note", "reopened"],
            "properties": {
                "title": {"type": "string"},
                "severity": {"type": "integer"}, "likelihood": {"type": "integer"},
                "state": {"enum": ["open", "retired"]},
                "raised_by": {"type": "string"},
                "controls": {"type": "array", "items": {"$ref": "#/components/schemas/HazardControl"}},
                "evidence": {"type": "array", "items": {"$ref": "#/components/schemas/HazardEvidence"}},
                "retired_by": {"type": ["string", "null"]},
                "note": {"type": ["string", "null"]},
                "reopened": {"type": "integer", "description": "How many times it was reopened."}
            }
        },
        "StoredHazard": {
            "type": "object", "required": ["id", "version", "author", "recorded_at", "hazard"],
            "properties": {
                "id": {"type": "string"},
                "version": {"type": "integer", "description": "1 for the hazard as raised."},
                "author": {"type": "string"},
                "recorded_at": {"type": "string", "description": "UTC."},
                "hazard": {"$ref": "#/components/schemas/Hazard"}
            }
        },
        "HazardList": {
            "type": "object", "required": ["hazards"],
            "properties": {"hazards": {"type": "array", "description": "Newest first.", "items": {"$ref": "#/components/schemas/StoredHazard"}}}
        }
    })
}

const AUDIT_CRITERIA: &[&str] = &[
    "agent",
    "patient",
    "action",
    "outcome",
    "purpose",
    "break_glass",
    "from",
    "to",
    "after",
    "through",
    "before",
];

/// The schemas for the feed-refusal queue: an entry, its resolution, the resolve body, the list and the count.
fn feed_schemas() -> Value {
    json!({
        "FeedDryRunRequest": {
            "type": "object", "required": ["message"],
            "description": "An HL7 v2 message to try against the feed, keeping nothing (IH-11). Segments separated by \\r or line breaks; at most 1 MiB.",
            "properties": {"message": {"type": "string"}}
        },
        "FeedDryRun": {
            "type": "object", "required": ["would", "reasons", "warnings", "acknowledgement", "feed", "feed_configured"],
            "description": "What the message would do through the listening feed's rules, in a transaction that was rolled back.",
            "properties": {
                "would": {"type": "string", "enum": ["created", "updated", "unchanged", "refused", "retry", "not-hl7"]},
                "reasons": {"type": "array", "items": {"type": "string"}, "description": "Why, when refused; never a message value."},
                "warnings": {"type": "integer", "description": "How many warnings the reader had; their words name fields and are not shown."},
                "acknowledgement": {"type": ["string", "null"], "description": "The ER7 acknowledgement the feed would send, or null when there is nobody to answer."},
                "feed": {"type": "string", "description": "The feed whose rules were used."},
                "feed_configured": {"type": "boolean", "description": "False when the listener is off and the defaults were used."}
            }
        },
        "ResolveFeedRefusal": {
            "type": "object", "required": ["outcome", "reason"],
            "description": "Close a refused feed message. The reason (1 to 500 characters) is required; a refusal already closed is a 409.",
            "properties": {
                "outcome": {"enum": ["handled", "dismissed"], "description": "handled: the cause was fixed or the content entered another way. dismissed: it needs nothing done."},
                "reason": {"type": "string", "maxLength": 500}
            }
        },
        "FeedResolution": {
            "type": ["object", "null"], "description": "Null while the refusal is open.",
            "required": ["resolved_by", "resolved_at", "outcome", "reason"],
            "properties": {
                "resolved_by": {"type": "string"},
                "resolved_at": {"type": "string", "description": "UTC."},
                "outcome": {"enum": ["handled", "dismissed"]},
                "reason": {"type": "string"}
            }
        },
        "FeedRefusal": {
            "type": "object",
            "required": ["id", "received_at", "agent", "peer", "event", "control_id", "kind", "reasons", "resolution"],
            "description": "One message the feed refused. `message`, the text as received, is present only when one refusal is read, never in a listing.",
            "properties": {
                "id": {"type": "string"},
                "received_at": {"type": "string", "description": "UTC."},
                "agent": {"type": "string", "description": "The feed's audit agent."},
                "peer": {"type": ["string", "null"], "description": "The sender's address."},
                "event": {"type": "string", "description": "The HL7 event such as A08, or ?."},
                "control_id": {"type": "string", "description": "A keyed fingerprint of the sending feed and its message control id (MSH-10), or ?; never the id itself, which is in the stored message (IH-3). Entries from before 2026-11-17 hold the plain id."},
                "kind": {"enum": ["unsupported", "conflict"]},
                "reasons": {"type": "array", "items": {"type": "string"}, "description": "In words; names no patient data."},
                "message": {"type": "string"},
                "resolution": {"$ref": "#/components/schemas/FeedResolution"}
            }
        },
        "FeedRefusalList": {
            "type": "object", "required": ["refusals", "limit", "more", "site_time_zone"],
            "description": "Open refusals, up to `limit`.",
            "properties": {
                "refusals": {"type": "array", "items": {"$ref": "#/components/schemas/FeedRefusal"}},
                "limit": {"type": "integer"}, "more": {"type": "boolean", "description": "True when more entries are waiting than `limit` allowed: the list is cut short and the newest are not shown."},
                "site_time_zone": {"type": "string"}
            }
        },
        "FeedRefusalCount": {
            "type": "object", "required": ["open"],
            "properties": {"open": {"type": "integer"}}
        },
        "FeedHealth": {
            "type": "object", "required": ["feeds", "site_time_zone"],
            "description": "Each configured HL7 feed judged now (IH-8). Empty when the listener is off.",
            "properties": {
                "feeds": {"type": "array", "items": {
                    "type": "object",
                    "required": ["sender", "state", "window", "reasons", "since", "last_message_at", "refusals_last_hour", "open_refusals", "thresholds"],
                    "properties": {
                        "sender": {"type": "string", "description": "The feed's configured agent (EPR_MLLP_AGENT)."},
                        "state": {"type": "string", "enum": ["unknown", "healthy", "warning", "critical"], "description": "No data is unknown, never healthy."},
                        "window": {"type": "string", "enum": ["day", "evening", "weekend"]},
                        "reasons": {"type": "array", "items": {"type": "string"}},
                        "since": {"type": ["string", "null"], "format": "date-time", "description": "When this state began, from the last stored change; null when none matches."},
                        "last_message_at": {"type": ["string", "null"], "format": "date-time"},
                        "refusals_last_hour": {"type": "integer"},
                        "open_refusals": {"type": "integer"},
                        "thresholds": {"type": "object", "required": ["silence_day", "silence_evening", "silence_weekend", "refusals_warning", "refusals_critical"],
                            "properties": {
                                "silence_day": {"type": "integer"}, "silence_evening": {"type": "integer"}, "silence_weekend": {"type": "integer"},
                                "refusals_warning": {"type": "integer"}, "refusals_critical": {"type": "integer"}
                            }}
                    }
                }},
                "site_time_zone": {"type": "string"}
            }
        }
    })
}

/// The schemas for inbound referral messages and the unmatched queue: the message, its result, the entry, the clear body,
/// the list and the count.
fn referral_queue_schemas() -> Value {
    json!({
        "ReferralMessage": {
            "type": "object", "required": ["message"],
            "description": "An inbound referral message (an outcome, a decline, an interim note). It moves the referral it names, or is queued for a person; it is never dropped and never matched by patient and date. 200 either way.",
            "properties": {
                "referral_ref": {"type": ["string", "null"], "description": "The referral id as the sender wrote it. Absent or blank is queued as no-id."},
                "event": {"type": ["string", "null"], "description": "A recipient event word such as outcome, decline or interim-note."},
                "note": {"type": ["string", "null"], "description": "Needed by the events that need one."},
                "message": {"type": "string", "description": "The message as received; required, cut at 1 MiB."}
            }
        },
        "ReferralMessageResult": {
            "type": "object", "required": ["result"],
            "description": "moved: the referral and its new version and state. queued: the queue id and why. The message is not repeated.",
            "properties": {
                "result": {"enum": ["moved", "queued"]},
                "referral": {"type": "string"}, "version": {"type": "integer"}, "state": {"type": "string"},
                "queue_id": {"type": "string"},
                "kind": {"enum": ["no-id", "unknown-id", "refused-by-table"]}
            }
        },
        "ClearReferralEntry": {
            "type": "object", "required": ["how", "reason"],
            "description": "Clear a queued message. matched needs referral_id and records the link without changing the referral; dismissed names none. The reason (1 to 500 characters) is required; an entry already cleared is a 409.",
            "properties": {
                "how": {"enum": ["matched", "dismissed"]},
                "referral_id": {"type": ["string", "null"]},
                "reason": {"type": "string", "maxLength": 500}
            }
        },
        "ReferralQueueEntry": {
            "type": "object",
            "required": ["id", "received_at", "agent", "kind", "referral_ref", "event", "reasons", "cleared"],
            "description": "One message that did not match. `note` and `message`, as received, are present only when one entry is read, never in a listing or after a write.",
            "properties": {
                "id": {"type": "string"}, "received_at": {"type": "string", "description": "UTC."},
                "agent": {"type": "string"},
                "kind": {"enum": ["no-id", "unknown-id", "refused-by-table"]},
                "referral_ref": {"type": ["string", "null"]}, "event": {"type": ["string", "null"]},
                "reasons": {"type": "array", "items": {"type": "string"}, "description": "In words; names no patient data."},
                "note": {"type": "string"}, "message": {"type": "string"},
                "cleared": {"type": ["object", "null"], "description": "Null while open.", "required": ["cleared_by", "cleared_at", "how", "referral_id", "reason"],
                    "properties": {
                        "cleared_by": {"type": "string"}, "cleared_at": {"type": "string", "description": "UTC."},
                        "how": {"enum": ["matched", "dismissed"]}, "referral_id": {"type": ["string", "null"]},
                        "reason": {"type": "string"}}}
            }
        },
        "ReferralQueueList": {
            "type": "object", "required": ["entries", "limit", "more", "site_time_zone"],
            "description": "Open entries, up to `limit`.",
            "properties": {
                "entries": {"type": "array", "items": {"$ref": "#/components/schemas/ReferralQueueEntry"}},
                "limit": {"type": "integer"}, "more": {"type": "boolean", "description": "True when more entries are waiting than `limit` allowed: the list is cut short and the newest are not shown."}, "site_time_zone": {"type": "string"}
            }
        },
        "ReferralQueueCount": {
            "type": "object", "required": ["open"],
            "properties": {"open": {"type": "integer"}}
        },
        "AggregateReport": {
            "type": "object", "required": ["measures", "suppressed_below", "rounded_to"],
            "description": "Anonymous counts across the whole application (AR-1), for the aggregate-reporter role under the reporting purpose. A count from 1 to suppressed_below less one is null with a reason; any other is rounded to the nearest rounded_to. Never a patient, record or audit row.",
            "properties": {
                "measures": {"type": "array", "items": {
                    "type": "object", "required": ["name", "value"],
                    "properties": {
                        "name": {"type": "string"},
                        "value": {"type": ["integer", "null"], "description": "Null when suppressed."},
                        "reason": {"type": "string", "description": "Present when value is null."}
                    }
                }},
                "suppressed_below": {"type": "integer"},
                "rounded_to": {"type": "integer"}
            }
        },
        "DeathReportItem": {
            "type": "object", "required": ["assertion_id", "patient_id", "version", "reported_at", "drill"],
            "description": "A report of a death that waits for a person. A pointer: no reason, source, reporter or date; a clinician or nurse reads those through the patient's route.",
            "properties": {
                "assertion_id": {"type": "string"},
                "patient_id": {"type": "string", "description": "The record to open: the surviving record, if the report was made on one merged away."},
                "version": {"type": "integer"},
                "reported_at": {"type": "string", "description": "UTC."},
                "drill": {"type": "boolean", "description": "The patient is a drill or test record, not a real patient (EC-10)."}
            }
        },
        "DeathReportList": {
            "type": "object", "required": ["items", "limit", "more", "accountable_role", "site_time_zone"],
            "description": "Every report still at `reported`, oldest first, up to `limit`. The same for everyone who may read it.",
            "properties": {
                "items": {"type": "array", "items": {"$ref": "#/components/schemas/DeathReportItem"}},
                "limit": {"type": "integer"},
                "more": {"type": "boolean", "description": "True when more are waiting than `limit` allowed: the list is cut short and the newest are not shown."},
                "accountable_role": {"enum": ["on-duty-clinician"], "description": "The role accountable for what waits here. It names no person: the service does not know who holds it now."},
                "site_time_zone": {"type": "string"}
            }
        },
        "OverdueReviewItem": {
            "type": "object", "required": ["adjustment_id", "patient_id", "version", "review_by", "contact_held", "drill"],
            "description": "A need whose date to check it with the person has passed. A pointer: no code, note or reason; open the patient for those.",
            "properties": {
                "adjustment_id": {"type": "string"},
                "patient_id": {"type": "string", "description": "The record to open: the surviving record, if the need was recorded on one merged away."},
                "version": {"type": "integer"},
                "review_by": {"type": "string", "description": "`YYYY-MM-DD`, the day that has passed."},
                "contact_held": {"type": "boolean", "description": "A report of this person's death stands, confirmed or not, so nobody should contact them to check."},
                "drill": {"type": "boolean", "description": "The patient is a drill or test record, not a real patient (EC-10)."}
            }
        },
        "OverdueReviewList": {
            "type": "object", "required": ["items", "limit", "more", "accountable_role"],
            "description": "Every active need whose date has passed, oldest date first, up to `limit`. The day is worked out in UTC.",
            "properties": {
                "items": {"type": "array", "items": {"$ref": "#/components/schemas/OverdueReviewItem"}},
                "limit": {"type": "integer"},
                "more": {"type": "boolean", "description": "True when more are overdue than `limit` allowed: the list is cut short and the most recent dates are not shown."},
                "accountable_role": {"enum": ["on-duty-clinician"], "description": "The role that owns this list. It names no person: the rota belongs to workforce planning."}
            }
        },
        "DisclosureReviewItem": {
            "type": "object", "required": ["disclosure_id", "patient_id", "version", "review_on", "told", "drill"],
            "description": "One disclosure outside the patient was not told of, whose day to look again has come (OM-4). A pointer: no words of what went, to whom or why; open the disclosure through the patient's route.",
            "properties": {
                "disclosure_id": {"type": "string"},
                "patient_id": {"type": "string", "description": "The record to open: the surviving record if it was recorded on one merged away."},
                "version": {"type": "integer", "description": "The version a step would be taken on."},
                "review_on": {"type": "string", "description": "YYYY-MM-DD: today or before, in UTC."},
                "told": {"enum": ["no", "not-yet"]},
                "drill": {"type": "boolean", "description": "The patient is a drill or test record, not a real patient (EC-10)."}
            }
        },
        "DisclosureReviewList": {
            "type": "object", "required": ["items", "limit", "more"],
            "description": "Every disclosure not told whose day to look again is today or before, oldest day first, up to `limit`. The day is worked out in UTC.",
            "properties": {
                "items": {"type": "array", "items": {"$ref": "#/components/schemas/DisclosureReviewItem"}},
                "limit": {"type": "integer"},
                "more": {"type": "boolean", "description": "True when more are due than `limit` allowed: the list is cut short and the most recent days are not shown."}
            }
        },
        "ReferralWorklistItem": {
            "type": "object", "required": ["referral_id", "patient_id", "version", "state", "why", "recorded_at", "waiting_since", "drill"],
            "description": "One referral the caller sent that waits for them. A pointer: no recipient, reason, question or note; open the referral through the patient's route.",
            "properties": {
                "referral_id": {"type": "string"}, "patient_id": {"type": "string"},
                "version": {"type": "integer", "description": "The version that waits; acknowledge this one."},
                "state": {"enum": ["requested", "accepted", "declined", "appointment-booked", "no-show", "interim-report", "completed", "cancel-requested", "cancelled", "information-requested", "deferred", "redirected"], "description": "cancelled only with open-suspicion. cancel-requested only with no-response: nobody has confirmed the cancellation, so it still stands (PC-4)."},
                "why": {"enum": ["reply", "no-response", "no-outcome", "open-suspicion"], "description": "reply: acknowledge it. no-response and no-outcome are timeouts (PC-3): they cannot be acknowledged and leave when the referral moves. open-suspicion: the referral has ended but its suspicion has no outcome (RS-3); it cannot be acknowledged and leaves when an outcome is recorded."},
                "recorded_at": {"type": "string", "description": "When that version was written, UTC."},
                "waiting_since": {"type": "string", "description": "When the wait counts from, UTC: recorded_at, or for a request typed later, when it was made (CA-9)."},
                "drill": {"type": "boolean", "description": "The patient is a drill or test record, not a real patient (EC-10)."}
            }
        },
        "ReferralWorklistList": {
            "type": "object", "required": ["items", "limit", "more", "untimed", "site_time_zone"],
            "description": "The caller's waiting referrals, oldest first, up to `limit`. `untimed` names the priorities for which no timeout is configured (OQ-PC3): a referral of that priority never goes quiet on this list.",
            "properties": {
                "items": {"type": "array", "items": {"$ref": "#/components/schemas/ReferralWorklistItem"}},
                "limit": {"type": "integer"},
                "more": {"type": "boolean", "description": "True when more are waiting than `limit` allowed: the list is cut short and the newest are not shown."},
                "untimed": {"type": "object", "required": ["no_response", "no_outcome"], "properties": {
                    "no_response": {"type": "array", "items": {"enum": ["routine", "urgent", "asap", "stat"]}},
                    "no_outcome": {"type": "array", "items": {"enum": ["routine", "urgent", "asap", "stat"]}}}},
                "site_time_zone": {"type": "string"}
            }
        },
        "AcknowledgeReferral": {
            "type": "object", "required": ["version"],
            "description": "The referrer has seen this version. Anything but the current version is a 409; so is a repeat. A referral the caller did not send is a 404.",
            "properties": {"version": {"type": "integer"}}
        },
        "ReferralAcknowledged": {
            "type": "object", "required": ["referral", "version", "acknowledged"],
            "properties": {"referral": {"type": "string"}, "version": {"type": "integer"}, "acknowledged": {"type": "boolean"}}
        }
    })
}

/// The schemas for `/api/me`: the caller's own records and the access-log page.
fn me_schemas() -> Value {
    json!({
        "OwnRecord": {
            "type": "object", "required": ["relationship", "patient", "photo_version"],
            "description": "One record the caller is, or is a proxy for.",
            "properties": {
                "relationship": {"enum": ["self", "proxy"]},
                "patient": {"$ref": "#/components/schemas/Stored"},
                "photo_version": {"type": ["integer", "null"], "description": "Null when there is no photo or it was withdrawn."}
            }
        },
        "OwnRecordList": {
            "type": "object", "required": ["records"],
            "description": "Only records the full record-level decision allows; a refused one is left out (and the refusal audited).",
            "properties": {"records": {"type": "array", "items": {"$ref": "#/components/schemas/OwnRecord"}}}
        },
        "AccessLogEntry": {
            "type": "object",
            "required": ["id", "at", "by", "roles", "organisations", "did", "what", "refused", "purpose", "break_glass"],
            "description": "One access in words a patient can read. A staff identifier is never in it.",
            "properties": {
                "id": {"type": "integer"},
                "at": {"type": "string", "description": "UTC."},
                "by": {"enum": ["you", "staff"]},
                "roles": {"type": "array", "items": {"type": "string"}, "description": "Empty for `you` and for rows older than role recording."},
                "organisations": {"type": "array", "items": {"type": "string"}},
                "did": {"enum": ["was refused access to", "created", "viewed", "changed", "removed", "used"]},
                "what": {"enum": ["consent choices", "care relationships", "identity record", "record"]},
                "refused": {"type": "boolean"},
                "purpose": {"type": ["string", "null"]},
                "break_glass": {"type": "boolean"}
            }
        },
        "AccessLogPage": {
            "type": "object", "required": ["entries", "next"],
            "description": "Newest first, 50 a page. `next` is the `before` for the older page, or null.",
            "properties": {
                "entries": {"type": "array", "items": {"$ref": "#/components/schemas/AccessLogEntry"}},
                "next": {"type": ["integer", "null"]}
            }
        }
    })
}

/// The schemas for the audit routes: a row, a search page, the chain head and the three verify answers (intact, broken,
/// unchecked).
fn audit_schemas() -> Value {
    json!({
        "AuditRow": {
            "type": "object",
            "required": ["id", "at", "action", "outcome", "agent", "patient", "resource", "purpose", "break_glass", "network_address", "detail"],
            "description": "One audit row as an auditor sees it. A search leaves the digests out; an export adds `digest` and `prev_digest` so the chain can be re-verified elsewhere.",
            "properties": {
                "id": {"type": "integer"},
                "at": {"type": "string", "description": "UTC, with microseconds."},
                "action": {"enum": ["C", "R", "U", "D", "E"]},
                "outcome": {"enum": [0, 4, 8, 12]},
                "agent": {"type": "string", "description": "The token sub."},
                "patient": {"type": ["string", "null"], "description": "Patient/<id> when the access named one."},
                "resource": {"type": ["string", "null"]},
                "purpose": {"type": ["string", "null"]},
                "break_glass": {"type": "boolean"},
                "network_address": {"type": ["string", "null"]},
                "detail": {"type": ["object", "null"], "additionalProperties": true, "description": "Structured detail; never demographics or consent content."},
                "digest": {"type": "string"},
                "prev_digest": {"type": "string"}
            }
        },
        "AuditSearch": {
            "type": "object", "required": ["events", "next"],
            "description": "Up to one page, newest first. `next` is the `before` for the following page, or null at the end.",
            "properties": {
                "events": {"type": "array", "items": {"$ref": "#/components/schemas/AuditRow"}},
                "next": {"type": ["integer", "null"]}
            }
        },
        "AuditHead": {
            "type": ["object", "null"],
            "description": "The chain's head: publish it where the database's owner cannot write, and pass it back as a checkpoint.",
            "required": ["id", "digest"],
            "properties": {"id": {"type": "integer"}, "digest": {"type": "string"}}
        },
        "AuditVerified": {
            "type": "object",
            "required": ["intact", "rows", "archive_rows", "keyed", "head", "checkpoint_confirmed", "assurance"],
            "description": "200: the chain checked out. `assurance` says in words what that does and does not prove.",
            "properties": {
                "intact": {"enum": [true]},
                "rows": {"type": "integer"}, "archive_rows": {"type": "integer"},
                "keyed": {"type": "boolean"},
                "head": {"$ref": "#/components/schemas/AuditHead"},
                "checkpoint_confirmed": {"type": "boolean"},
                "assurance": {"type": "string"}
            }
        },
        "AuditBroken": {
            "type": "object", "required": ["intact", "first_broken_id", "reason", "keyed", "assurance"],
            "description": "409: a row was found altered. A monitor that reads only the status still notices.",
            "properties": {
                "intact": {"enum": [false]},
                "first_broken_id": {"type": "integer"},
                "reason": {"type": "string"},
                "keyed": {"type": "boolean"}, "assurance": {"type": "string"}
            }
        },
        "AuditUnchecked": {
            "type": "object",
            "required": ["intact", "tampering_found", "error", "rows", "unchecked", "first_unchecked_id", "causes", "keyed", "head", "assurance"],
            "description": "424: nothing was found wrong, but some rows could not be checked because this service does not hold the key that made their digest. A key problem, not evidence of tampering.",
            "properties": {
                "intact": {"enum": [false]}, "tampering_found": {"enum": [false]},
                "error": {"enum": ["key-not-held"]},
                "rows": {"type": "integer"}, "unchecked": {"type": "integer"},
                "first_unchecked_id": {"type": "integer"},
                "causes": {"type": "array", "items": {"type": "string"}},
                "keyed": {"type": "boolean"},
                "head": {"$ref": "#/components/schemas/AuditHead"},
                "assurance": {"type": "string"}
            }
        }
    })
}

/// The schemas for break-the-glass: the declaration, the review body and the review, the grant, the review list and the
/// count.
fn break_glass_schemas() -> Value {
    let mut all = json!({
        "OpenBreakGlass": {
            "type": "object", "required": ["reason", "emergency"],
            "description": "Declare an emergency to read a record without a relationship. The reason and the answers are required; a blank reason, or an answer that does not fit, is refused (422). Asking again while a grant is open answers 200 with the same grant, answers included, and does not extend it.",
            "properties": {"reason": {"type": "string"}, "emergency": {"$ref": "#/components/schemas/BreakGlassEmergency"}}
        },
        "BreakGlassEmergency": {
            "type": "object", "required": ["threat", "time_to_harm", "can_be_asked"],
            "description": "What the person who opens break-the-glass says (RF-6, PI-10): each answer is their word, and not-known is an answer. Nothing is worked out from a diagnosis, an age or the reason. What a grant lifts does not depend on these yet (OQ-PI8).",
            "properties": {
                "threat": {"enum": ["life", "limb", "neither", "not-known"], "description": "What is at risk if nobody reads the record now."},
                "time_to_harm": {"enum": ["minutes", "hours", "days", "not-known"], "description": "How soon harm would come."},
                "can_be_asked": {"enum": ["yes", "no", "not-known"], "description": "Whether the patient can be asked now."},
                "asked_and_said": {"type": ["string", "null"], "maxLength": 500_i32, "description": "What the patient said. Required when they can be asked, and refused otherwise."}
            }
        },
        "ReviewBreakGlass": {
            "type": "object", "required": ["outcome", "note"],
            "description": "Someone else's verdict on a grant. The note is required. A grant already reviewed is a 409.",
            "properties": {
                "outcome": {"enum": ["appropriate", "inappropriate"]},
                "note": {"type": "string"},
                "answers": {"$ref": "#/components/schemas/BreakGlassReviewAnswers"}
            }
        },
        "BreakGlassReviewAnswers": {
            "type": "object", "required": ["necessary", "minimum_data", "patient_told"], "additionalProperties": false,
            "description": "What the reviewer says about the access (EC-11): all three, and not-known is an answer. They do not decide the verdict. Left out of a review, it is kept as not asked.",
            "properties": {
                "necessary": {"enum": ["yes", "no", "not-known"], "description": "Whether the access was necessary."},
                "minimum_data": {"enum": ["yes", "no", "not-known"], "description": "Whether only what was needed was read."},
                "patient_told": {"enum": ["yes", "no", "not-known"], "description": "Whether the patient has been told."}
            }
        },
        "BreakGlassReview": {
            "type": ["object", "null"], "description": "Null until someone reviews the grant.",
            "required": ["reviewed_by", "reviewed_at", "outcome", "note", "answers"],
            "properties": {
                "reviewed_by": {"type": "string"},
                "reviewed_at": {"type": "string", "description": "UTC."},
                "outcome": {"enum": ["appropriate", "inappropriate"]},
                "note": {"type": "string"},
                "answers": {"oneOf": [{"$ref": "#/components/schemas/BreakGlassReviewAnswers"}, {"type": "null"}], "description": "Null when none were given: not asked, never no."}
            }
        },
        "BreakGlassGrant": {
            "type": "object",
            "required": ["id", "patient_id", "subject", "reason", "emergency", "granted_at", "expires_at", "review", "overdue"],
            "properties": {
                "id": {"type": "string"},
                "patient_id": {"type": "string"},
                "subject": {"type": "string", "description": "The token subject who opened it."},
                "reason": {"type": "string"},
                "emergency": {"oneOf": [{"$ref": "#/components/schemas/BreakGlassEmergency"}, {"type": "null"}], "description": "Null for a grant opened before the answers were asked: not asked, never no emergency."},
                "granted_at": {"type": "string", "description": "UTC."},
                "expires_at": {"type": "string", "description": "UTC. A review that found the grant inappropriate ended it sooner."},
                "review": {"$ref": "#/components/schemas/BreakGlassReview"},
                "overdue": {"type": "boolean", "description": "Unreviewed for longer than the review window; never true once reviewed."}
            }
        },
        "BreakGlassList": {
            "type": "object", "required": ["grants", "limit", "more", "site_time_zone"],
            "description": "Unreviewed grants, oldest first, up to `limit`.",
            "properties": {
                "grants": {"type": "array", "items": {"$ref": "#/components/schemas/BreakGlassListItem"}},
                "limit": {"type": "integer"},
                "more": {"type": "boolean", "description": "True when more grants are waiting than `limit` allowed: the list is cut short and the newest are not shown."},
                "site_time_zone": {"type": "string", "description": "How the site reads times, for the review screen."}
            }
        },
        "BreakGlassCount": {
            "type": "object", "required": ["unreviewed", "overdue"],
            "properties": {"unreviewed": {"type": "integer"}, "overdue": {"type": "integer"}}
        }
    });
    // A list item is a grant and whether its patient is a drill.
    let mut item = all.get("BreakGlassGrant").cloned().unwrap_or(Value::Null);
    crate::json::push_at(&mut item, "required", json!("drill"));
    crate::json::set_at(
        &mut item,
        &["properties", "drill"],
        json!({"type": "boolean", "description": "The patient is a drill or test record, not a real patient (EC-10)."}),
    );
    crate::json::set(&mut all, "BreakGlassListItem", item);
    all
}

/// The schemas for merge and unmerge: the request, a link and the list of links.
fn link_schemas() -> Value {
    json!({
        "LinkRequest": {
            "type": "object", "required": ["source", "reason"],
            "description": "Merge, or unmerge, another record with the one in the path (which survives). The reason is the provenance of the change and is required. A refusal is a 422 ErrorList that may also carry `refusal` (a stable code), `refusal_into` and `conflict_codes`.",
            "properties": {
                "source": {"type": "string", "description": "The record merged away, or to be separated again."},
                "reason": {"type": "string"},
                "refusals_seen": {"type": "array", "items": {"type": "string"}, "description": "The ids of the refusals of treatment that a person looked at (RF-5). A merge needs every refusal of the record merged away, and an unmerge every refusal recorded since the merge on the record named in the path or on any record it is merged into; one not named is a 422 with refusal `refusals_not_seen` and the ids in `refusals_unseen`. The ids say that a refusal exists and nothing of what it refuses."}
            }
        },
        "PatientLink": {
            "type": "object",
            "required": ["id", "version", "author", "reason", "source", "target", "status", "match_score", "match_decision", "recorded_at"],
            "properties": {
                "id": {"type": "string"},
                "version": {"type": "integer", "description": "1 when merged; 2 when unmerged."},
                "author": {"type": "string"},
                "reason": {"type": "string"},
                "source": {"type": "string", "description": "The record merged away."},
                "target": {"type": "string", "description": "The record that survives."},
                "status": {"type": "string", "description": "active or reversed."},
                "match_score": {"type": ["number", "null"], "description": "The matcher's score at merge time, if computed."},
                "match_decision": {"type": ["string", "null"], "description": "auto_link or review, if computed."},
                "recorded_at": {"type": "string", "description": "UTC."}
            }
        },
        "PatientLinkList": {
            "type": "object", "required": ["links"],
            "properties": {"links": {"type": "array", "items": {"$ref": "#/components/schemas/PatientLink"}}}
        },
        "PatientLinkClashReport": {
            "type": "object", "required": ["clashes", "groups", "limit", "next"],
            "description": "Merged groups that hold two different verified national identifiers (CQ-46): a merge or an edit that would make one is refused, so these were joined earlier or under older matching rules. Record ids and codes only, never an identifier. It changes nothing: a person separates the records or corrects the identifier.",
            "properties": {
                "clashes": {"type": "array", "items": {
                    "type": "object", "required": ["survivor", "records", "conflict_codes"],
                    "properties": {
                        "survivor": {"type": "string", "description": "The record the group is read through."},
                        "records": {"type": "array", "minItems": 2, "maxItems": 2, "items": {"type": "string"}, "description": "The two records whose identifiers differ."},
                        "conflict_codes": {"type": "array", "items": {"type": "object", "required": ["code"], "properties": {"code": {"type": "string"}}}}
                    }
                }},
                "groups": {"type": "integer", "description": "How many merged groups this call looked at."},
                "limit": {"type": "integer", "description": "The most groups one call looks at."},
                "next": {"type": ["string", "null"], "description": "Pass as `after` to look at the groups this call did not reach; null when every group has been looked at."}
            }
        }
    })
}

/// Every body schema the service describes, joined from the parts above in order (a name used by two parts would
/// replace the earlier one), plus `ObservationVersion`, a `StoredObservation` with the reason beside it.
fn patient_schemas() -> Value {
    let mut all = Map::new();
    for part in [
        me_schemas(),
        feed_schemas(),
        referral_queue_schemas(),
        audit_schemas(),
        break_glass_schemas(),
        hazard_schemas(),
        link_schemas(),
        amendment_schemas(),
        identity_schemas(),
        allergy_schemas(),
        label_schemas(),
        problem_schemas(),
        relative_history_schemas(),
        typing_schemas(),
        referral_schemas(),
        observation_schemas(),
        result_schemas(),
        assessment_schemas(),
        suspicion_schemas(),
        pathway_schemas(),
        watch_list_schemas(),
        task_schemas(),
        print_schemas(),
        api_token_schemas(),
        consent_schemas(),
        treatment_refusal_schemas(),
        decision_ability_schemas(),
        asking_now_schemas(),
        declined_refusal_schemas(),
        disclosure_schemas(),
        implant_schemas(),
        speaker_schemas(),
        relationship_schemas(),
    ] {
        all.extend(
            part.as_object()
                .into_iter()
                .flatten()
                .map(|(k, v)| (k.clone(), v.clone())),
        );
    }
    // The codes are returned only for a new merge. The link store has no historical codes.
    let mut merged = all.get("PatientLink").cloned().unwrap_or(Value::Null);
    crate::json::set_at(
        &mut merged,
        &["properties", "conflict_codes"],
        json!({
            "type": "array",
            "description": "The matcher's conflict codes for this merge, empty if it found none. A review can have a score of 1.0.",
            "items": {"type": "object", "required": ["code"], "properties": {"code": {"type": "string"}}}
        }),
    );
    crate::json::push_at(&mut merged, "required", json!("conflict_codes"));
    all.insert("MergeResponse".into(), merged);
    // A version is a StoredObservation with the reason it was written beside it.
    let mut version = all.get("StoredObservation").cloned().unwrap_or(Value::Null);
    crate::json::set_at(
        &mut version,
        &["properties", "reason"],
        json!({"type": ["string", "null"]}),
    );
    crate::json::push_at(&mut version, "required", json!("reason"));
    crate::json::set(
        &mut version,
        "description",
        json!("A StoredObservation plus the reason this version was written."),
    );
    all.insert("ObservationVersion".into(), version);
    // And one as it stood at a past time says two things more.
    let mut then = all.get("StoredObservation").cloned().unwrap_or(Value::Null);
    for (name, said) in [
        (
            "changed_since",
            "A later version exists: this is no longer what the record says.",
        ),
        (
            "from_merged_record",
            "On a record that was merged into this one then.",
        ),
    ] {
        crate::json::set_at(
            &mut then,
            &["properties", name],
            json!({"type": "boolean", "description": said}),
        );
        crate::json::push_at(&mut then, "required", json!(name));
    }
    crate::json::set(
        &mut then,
        "description",
        json!(
            "A StoredObservation as it stood at a past time. The flag is worked out now, from the value and range of then."
        ),
    );
    all.insert("ObservationAsAt".into(), then);
    Value::Object(all)
}

/// `(method, path, request schema, success status, success schema, 409 schema)` for the routes
/// whose bodies are described; an empty 409 schema means the route has none. Each also answers 422
/// with `ErrorList`.
const BODIES: &[(&str, &str, &str, &str, &str, &str)] = &[
    (
        "POST",
        "/api/patients",
        "CreatePatient",
        "201",
        "Stored",
        "DuplicateConflict",
    ),
    (
        "PUT",
        "/api/patients/{id}",
        "UpdatePatient",
        "200",
        "Stored",
        "VersionConflict",
    ),
    (
        "POST",
        "/api/patients/{id}/allergies",
        "CreateAllergy",
        "201",
        "StoredAllergy",
        "",
    ),
    (
        "PUT",
        "/api/patients/{id}/allergies/{allergy_id}",
        "UpdateAllergy",
        "200",
        "StoredAllergy",
        "VersionConflict",
    ),
    (
        "PUT",
        "/api/patients/{id}/allergy-statement",
        "CreateAllergyStatement",
        "200",
        "AllergyStatement",
        "VersionConflict",
    ),
    (
        "POST",
        "/api/patients/{id}/problems",
        "CreateProblemRecord",
        "201",
        "StoredProblem",
        "",
    ),
    (
        "PUT",
        "/api/patients/{id}/problems/{problem_id}",
        "UpdateProblemRecord",
        "200",
        "StoredProblem",
        "VersionConflict",
    ),
    (
        "POST",
        "/api/patients/{id}/problems/{problem_id}/labels",
        "LabelChange",
        "200",
        "LabelChange",
        "Error",
    ),
    (
        "POST",
        "/api/patients/{id}/relative-history",
        "CreateRelativeHistoryRecord",
        "201",
        "StoredRelativeHistory",
        "",
    ),
    (
        "PUT",
        "/api/patients/{id}/relative-history/{entry_id}",
        "UpdateRelativeHistoryRecord",
        "200",
        "StoredRelativeHistory",
        "VersionConflict",
    ),
    (
        "POST",
        "/api/patients/{id}/relative-history/{entry_id}/labels",
        "LabelChange",
        "200",
        "LabelChange",
        "Error",
    ),
    (
        "POST",
        "/api/patients/{id}/compatibility-typing",
        "CreateTypingRecord",
        "201",
        "StoredTyping",
        "",
    ),
    (
        "PUT",
        "/api/patients/{id}/compatibility-typing/{typing_id}",
        "UpdateTypingRecord",
        "200",
        "StoredTyping",
        "VersionConflict",
    ),
    (
        "POST",
        "/api/patients/{id}/compatibility-typing/{typing_id}/labels",
        "LabelChange",
        "200",
        "LabelChange",
        "Error",
    ),
    (
        "POST",
        "/api/patients/{id}/referrals",
        "CreateReferral",
        "201",
        "StoredReferral",
        "",
    ),
    (
        "POST",
        "/api/patients/{id}/referrals/{referral_id}/events",
        "ReferralEvent",
        "200",
        "StoredReferral",
        "VersionConflict",
    ),
    (
        "POST",
        "/api/patients/{id}/referrals/{referral_id}/suspicion",
        "RaiseSuspicion",
        "201",
        "StoredSuspicion",
        "VersionConflict",
    ),
    (
        "PUT",
        "/api/patients/{id}/referrals/{referral_id}/suspicion",
        "AmendSuspicion",
        "200",
        "StoredSuspicion",
        "VersionConflict",
    ),
    (
        "POST",
        "/api/patients/{id}/referrals/{referral_id}/suspicion/outcome",
        "EndSuspicion",
        "201",
        "SuspicionHistory",
        "VersionConflict",
    ),
    (
        "POST",
        "/api/patients/{id}/referrals/{referral_id}/suspicion/outcome/entered-in-error",
        "MarkSuspicionOutcomeInError",
        "200",
        "SuspicionHistory",
        "VersionConflict",
    ),
    (
        "POST",
        "/api/patients/{id}/watch-list",
        "AddWatchEntry",
        "201",
        "WatchEntry",
        "VersionConflict",
    ),
    (
        "PUT",
        "/api/patients/{id}/watch-list/{entry_id}",
        "EndWatchEntry",
        "200",
        "WatchEntry",
        "VersionConflict",
    ),
    (
        "POST",
        "/api/patients/{id}/observations",
        "CreateObservation",
        "201",
        "StoredObservation",
        "",
    ),
    (
        "PUT",
        "/api/patients/{id}/observations/{observation_id}",
        "UpdateObservation",
        "200",
        "StoredObservation",
        "VersionConflict",
    ),
    (
        "POST",
        "/api/patients/{id}/assessments",
        "CreateAssessment",
        "201",
        "StoredAssessment",
        "",
    ),
    (
        "POST",
        "/api/patients/{id}/assessments/{assessment_id}/entered-in-error",
        "MarkAssessmentInError",
        "200",
        "StoredAssessment",
        "VersionConflict",
    ),
    (
        "POST",
        "/api/patients/{id}/results",
        "CreateResult",
        "201",
        "StoredResult",
        "",
    ),
    (
        "PUT",
        "/api/patients/{id}/results/{result_id}",
        "UpdateResult",
        "200",
        "StoredResult",
        "VersionConflict",
    ),
    (
        "POST",
        "/api/patients/{id}/results/{result_id}/sign-off",
        "SignOffResult",
        "201",
        "ResultSignOff",
        "VersionConflict",
    ),
    (
        "POST",
        "/api/patients/{id}/consents",
        "CreateConsent",
        "201",
        "StoredConsent",
        "",
    ),
    (
        "PUT",
        "/api/patients/{id}/consents/{consent_id}",
        "UpdateConsent",
        "200",
        "StoredConsent",
        "VersionConflict",
    ),
    (
        "POST",
        "/api/patients/{id}/speakers",
        "CreateSpeaker",
        "201",
        "StoredSpeaker",
        "",
    ),
    (
        "PUT",
        "/api/patients/{id}/speakers/{speaker_id}",
        "UpdateSpeaker",
        "200",
        "StoredSpeaker",
        "VersionConflict",
    ),
    (
        "POST",
        "/api/patients/{id}/implants",
        "CreateImplant",
        "201",
        "StoredImplant",
        "",
    ),
    (
        "PUT",
        "/api/patients/{id}/implants/{implant_id}",
        "UpdateImplant",
        "200",
        "StoredImplant",
        "VersionConflict",
    ),
    (
        "POST",
        "/api/patients/{id}/declined-refusals",
        "CreateDecline",
        "201",
        "StoredDecline",
        "",
    ),
    (
        "POST",
        "/api/patients/{id}/declined-refusals/{decline_id}/entered-in-error",
        "MarkDeclineInError",
        "200",
        "StoredDecline",
        "VersionConflict",
    ),
    (
        "POST",
        "/api/patients/{id}/disclosures",
        "RecordDisclosure",
        "201",
        "StoredDisclosure",
        "",
    ),
    (
        "POST",
        "/api/patients/{id}/disclosures/{disclosure_id}/told",
        "DisclosureTold",
        "200",
        "StoredDisclosure",
        "VersionConflict",
    ),
    (
        "POST",
        "/api/patients/{id}/disclosures/{disclosure_id}/entered-in-error",
        "MarkDisclosureInError",
        "200",
        "StoredDisclosure",
        "VersionConflict",
    ),
    (
        "POST",
        "/api/patients/{id}/asking-now",
        "CreateAsked",
        "201",
        "StoredAsked",
        "",
    ),
    (
        "POST",
        "/api/patients/{id}/asking-now/{record_id}/entered-in-error",
        "MarkAskedInError",
        "200",
        "StoredAsked",
        "VersionConflict",
    ),
    (
        "POST",
        "/api/patients/{id}/decision-ability",
        "CreateJudgement",
        "201",
        "StoredJudgement",
        "",
    ),
    (
        "POST",
        "/api/patients/{id}/decision-ability/{judgement_id}/entered-in-error",
        "MarkJudgementInError",
        "200",
        "StoredJudgement",
        "VersionConflict",
    ),
    (
        "POST",
        "/api/patients/{id}/treatment-refusals",
        "CreateTreatmentRefusal",
        "201",
        "StoredTreatmentRefusal",
        "",
    ),
    (
        "PUT",
        "/api/patients/{id}/treatment-refusals/{refusal_id}",
        "UpdateTreatmentRefusal",
        "200",
        "StoredTreatmentRefusal",
        "VersionConflict",
    ),
    (
        "POST",
        "/api/patients/{id}/relationships",
        "CreateRelationship",
        "201",
        "StoredRelationship",
        "",
    ),
    (
        "PUT",
        "/api/patients/{id}/relationships/{relationship_id}",
        "UpdateRelationship",
        "200",
        "StoredRelationship",
        "VersionConflict",
    ),
    (
        "POST",
        "/api/patients/{id}/break-glass",
        "OpenBreakGlass",
        "201",
        "BreakGlassGrant",
        "",
    ),
    (
        "POST",
        "/api/break-glass/reviews/{id}",
        "ReviewBreakGlass",
        "200",
        "BreakGlassGrant",
        "Error",
    ),
    (
        "POST",
        "/api/feed/refusals/{id}/resolve",
        "ResolveFeedRefusal",
        "200",
        "FeedRefusal",
        "Error",
    ),
    (
        "POST",
        "/api/feed/dry-run",
        "FeedDryRunRequest",
        "200",
        "FeedDryRun",
        "Error",
    ),
    (
        "POST",
        "/api/referral-messages",
        "ReferralMessage",
        "200",
        "ReferralMessageResult",
        "Error",
    ),
    (
        "POST",
        "/api/referrals/{referral_id}/acknowledge",
        "AcknowledgeReferral",
        "200",
        "ReferralAcknowledged",
        "Error",
    ),
    (
        "POST",
        "/api/tasks/{task_id}/close",
        "CloseTask",
        "200",
        "ClosedTask",
        "Error",
    ),
    (
        "POST",
        "/api/tasks/dry-run",
        "TaskDryRun",
        "200",
        "TaskDryRunAnswer",
        "",
    ),
    (
        "POST",
        "/api/tokens",
        "IssueToken",
        "201",
        "IssuedToken",
        "Error",
    ),
    (
        "POST",
        "/api/tokens/{token_id}/description",
        "DescribeToken",
        "200",
        "ApiToken",
        "Error",
    ),
    (
        "POST",
        "/api/tokens/{token_id}/revoke",
        "RevokeToken",
        "200",
        "ApiToken",
        "Error",
    ),
    (
        "POST",
        "/api/referral-queue/{id}/clear",
        "ClearReferralEntry",
        "200",
        "ReferralQueueEntry",
        "Error",
    ),
    (
        "POST",
        "/api/hazards",
        "CreateHazard",
        "201",
        "StoredHazard",
        "",
    ),
    (
        "PUT",
        "/api/hazards/{hazard_id}",
        "UpdateHazard",
        "200",
        "StoredHazard",
        "VersionConflict",
    ),
    (
        "POST",
        "/api/patients/{id}/merge",
        "LinkRequest",
        "201",
        "MergeResponse",
        "",
    ),
    (
        "POST",
        "/api/patients/{id}/unmerge",
        "LinkRequest",
        "200",
        "PatientLink",
        "",
    ),
    (
        "POST",
        "/api/patients/{id}/adjustments",
        "RecordAdjustment",
        "201",
        "Adjustment",
        "",
    ),
    (
        "PUT",
        "/api/patients/{id}/adjustments/{adjustment_id}",
        "ChangeAdjustment",
        "200",
        "Adjustment",
        "VersionConflict",
    ),
    (
        "POST",
        "/api/patients/{id}/printed",
        "Printed",
        "201",
        "PrintedAnswer",
        "",
    ),
    (
        "POST",
        "/api/patients/{id}/death/assertions",
        "ReportDeath",
        "201",
        "DeathAssertion",
        "",
    ),
    (
        "PUT",
        "/api/patients/{id}/death/assertions/{assertion_id}",
        "StepDeathAssertion",
        "200",
        "DeathAssertion",
        "VersionConflict",
    ),
    (
        "POST",
        "/api/patients/{id}/amendments",
        "CreateAmendment",
        "201",
        "AmendmentView",
        "",
    ),
    (
        "PUT",
        "/api/patients/{id}/amendments/{amendment_id}",
        "UpdateAmendment",
        "200",
        "AmendmentView",
        "VersionConflict",
    ),
];

/// `(method, path, success schema, query parameters)` for the described reads.
const READS: &[(&str, &str, &str, &[&str])] = &[
    ("GET", "/api/patients/{id}", "PatientView", &[]),
    ("GET", "/api/patients/{id}/allergies", "AllergyList", &[]),
    (
        "GET",
        "/api/patients/{id}/allergies/as-at",
        "AllergiesAsAt",
        &["time"],
    ),
    ("GET", "/api/patients/{id}/problems", "ProblemList", &[]),
    (
        "GET",
        "/api/patients/{id}/problems/as-at",
        "ProblemAsAt",
        &["time"],
    ),
    (
        "GET",
        "/api/patients/{id}/problems/{problem_id}/versions",
        "ProblemVersions",
        &[],
    ),
    (
        "GET",
        "/api/patients/{id}/problems/{problem_id}/labels",
        "LabelActs",
        &[],
    ),
    (
        "GET",
        "/api/patients/{id}/relative-history",
        "RelativeHistoryList",
        &[],
    ),
    (
        "GET",
        "/api/patients/{id}/relative-history/as-at",
        "RelativeHistoryAsAt",
        &["time"],
    ),
    (
        "GET",
        "/api/patients/{id}/relative-history/{entry_id}/versions",
        "RelativeHistoryVersions",
        &[],
    ),
    (
        "GET",
        "/api/patients/{id}/relative-history/{entry_id}/labels",
        "LabelActs",
        &[],
    ),
    (
        "GET",
        "/api/patients/{id}/compatibility-typing",
        "TypingList",
        &[],
    ),
    (
        "GET",
        "/api/patients/{id}/compatibility-typing/as-at",
        "TypingAsAt",
        &["time"],
    ),
    (
        "GET",
        "/api/patients/{id}/compatibility-typing/{typing_id}/versions",
        "TypingVersions",
        &[],
    ),
    (
        "GET",
        "/api/patients/{id}/compatibility-typing/{typing_id}/labels",
        "LabelActs",
        &[],
    ),
    ("GET", "/api/patients/{id}/referrals", "ReferralList", &[]),
    (
        "GET",
        "/api/patients/{id}/referrals/as-at",
        "ReferralsAsAt",
        &["time"],
    ),
    (
        "GET",
        "/api/patients/{id}/referrals/{referral_id}",
        "ReferralHistory",
        &[],
    ),
    ("GET", "/api/patients/{id}/consents", "ConsentList", &[]),
    (
        "GET",
        "/api/patients/{id}/treatment-refusals",
        "TreatmentRefusalList",
        &[],
    ),
    (
        "GET",
        "/api/patients/{id}/treatment-refusals/as-at",
        "TreatmentRefusalsAsAt",
        &["time"],
    ),
    (
        "GET",
        "/api/patients/{id}/decision-ability",
        "JudgementList",
        &[],
    ),
    ("GET", "/api/patients/{id}/asking-now", "AskedList", &[]),
    (
        "GET",
        "/api/patients/{id}/declined-refusals",
        "DeclineList",
        &[],
    ),
    (
        "GET",
        "/api/patients/{id}/disclosures",
        "DisclosureList",
        &[],
    ),
    ("GET", "/api/patients/{id}/speakers", "SpeakerList", &[]),
    ("GET", "/api/patients/{id}/implants", "ImplantList", &[]),
    (
        "GET",
        "/api/patients/{id}/implants/as-at",
        "ImplantsAsAt",
        &["time"],
    ),
    ("GET", "/api/patients/{id}/amendments", "AmendmentList", &[]),
    (
        "GET",
        "/api/patients/{id}/adjustments",
        "AdjustmentList",
        &[],
    ),
    (
        "GET",
        "/api/patients/{id}/adjustments/as-at",
        "AdjustmentsAsAt",
        &["time"],
    ),
    ("GET", "/api/patients/{id}/death", "DeathAnswer", &[]),
    (
        "GET",
        "/api/patients/{id}/death/assertions",
        "DeathAssertionList",
        &[],
    ),
    ("GET", "/api/patients/{id}/links", "PatientLinkList", &[]),
    (
        "GET",
        "/api/patient-links/clashes",
        "PatientLinkClashReport",
        &["after"],
    ),
    ("GET", "/api/hazards", "HazardList", &[]),
    ("GET", "/api/me/patients", "OwnRecordList", &[]),
    (
        "GET",
        "/api/me/patients/{id}/access-log",
        "AccessLogPage",
        &["before", "from", "to", "by", "refused", "purpose", "format"],
    ),
    ("GET", "/api/feed/refusals", "FeedRefusalList", &[]),
    ("GET", "/api/feed/refusals/count", "FeedRefusalCount", &[]),
    ("GET", "/api/feed/health", "FeedHealth", &[]),
    ("GET", "/api/feed/refusals/{id}", "FeedRefusal", &[]),
    ("GET", "/api/referral-queue", "ReferralQueueList", &[]),
    (
        "GET",
        "/api/referral-queue/count",
        "ReferralQueueCount",
        &[],
    ),
    ("GET", "/api/referral-queue/{id}", "ReferralQueueEntry", &[]),
    ("GET", "/api/death-reports", "DeathReportList", &[]),
    ("GET", "/api/death-reports/count", "ReferralQueueCount", &[]),
    ("GET", "/api/aggregates", "AggregateReport", &[]),
    (
        "GET",
        "/api/disclosure-reviews",
        "DisclosureReviewList",
        &[],
    ),
    (
        "GET",
        "/api/disclosure-reviews/count",
        "ReferralQueueCount",
        &[],
    ),
    ("GET", "/api/overdue-reviews", "OverdueReviewList", &[]),
    (
        "GET",
        "/api/overdue-reviews/count",
        "ReferralQueueCount",
        &[],
    ),
    (
        "GET",
        "/api/referrals/worklist",
        "ReferralWorklistList",
        &[],
    ),
    ("GET", "/api/watch-list", "OwnWatchList", &[]),
    ("GET", "/api/tasks", "TaskList", &["team"]),
    ("GET", "/api/tokens", "ApiTokenList", &[]),
    (
        "GET",
        "/api/patients/{id}/watch-list",
        "WatchEntryList",
        &[],
    ),
    (
        "GET",
        "/api/referrals/worklist/count",
        "ReferralQueueCount",
        &[],
    ),
    (
        "GET",
        "/api/audit",
        "AuditSearch",
        &[
            "agent",
            "patient",
            "action",
            "outcome",
            "purpose",
            "break_glass",
            "from",
            "to",
            "after",
            "through",
            "before",
        ],
    ),
    ("GET", "/api/break-glass/reviews", "BreakGlassList", &[]),
    (
        "GET",
        "/api/break-glass/reviews/count",
        "BreakGlassCount",
        &[],
    ),
    (
        "GET",
        "/api/patients/{id}/relationships",
        "RelationshipList",
        &[],
    ),
    (
        "GET",
        "/api/patients/{id}/observations",
        "ObservationList",
        &[],
    ),
    (
        "GET",
        "/api/patients/{id}/observations/as-at",
        "ObservationsAsAt",
        &["time"],
    ),
    (
        "GET",
        "/api/patients/{id}/observations/average",
        "Averages",
        &["rule", "readings"],
    ),
    (
        "GET",
        "/api/patients/{id}/referrals/{referral_id}/suspicion",
        "SuspicionRead",
        &[],
    ),
    ("GET", "/api/patients/{id}/results", "ResultList", &[]),
    (
        "GET",
        "/api/patients/{id}/results/as-at",
        "ResultsAsAt",
        &["time"],
    ),
    (
        "GET",
        "/api/patients/{id}/assessments",
        "AssessmentList",
        &[],
    ),
    (
        "GET",
        "/api/patients/{id}/observations/{observation_id}/versions",
        "ObservationVersions",
        &[],
    ),
    (
        "GET",
        "/api/patients",
        "PatientSearchResults",
        &[
            "family",
            "birth_date",
            "identifier",
            "drill",
            "limit",
            "cursor",
        ],
    ),
];

/// The error schemas, matching `api_error.rs`.
fn error_schemas() -> Value {
    json!({
        "Error": problem_schema(
            "api_error.rs: RFC 9457; `detail` is fixed wording, and extra fields such as current_version or break_glass_offer may follow.",
            &[],
            &json!({}),
        ),
        "ErrorList": problem_schema(
            "422: the record was refused, one line per reason in `errors`.",
            &["errors"],
            &json!({"errors": {"type": "array", "items": {"type": "string"}}}),
        ),
        "OperationOutcome": {
            "type": "object", "required": ["resourceType", "issue"],
            "properties": {
                "resourceType": {"const": "OperationOutcome"},
                "issue": {"type": "array", "items": {"type": "object"}}
            },
            "additionalProperties": true
        }
    })
}

/// The error schemas together with the body schemas: the document's `components.schemas`.
fn all_schemas() -> Value {
    let mut all = error_schemas();
    crate::json::extend(&mut all, &patient_schemas());
    crate::data_dictionary::describe(&mut all);
    all
}

/// Give every array schema an explicit maximum. Smaller, field-specific maxima written into a
/// schema (for example token scopes and hazard evidence) are kept.
fn state_array_limits(value: &mut Value) {
    match value {
        Value::Object(map) => {
            let is_array = map.get("type").is_some_and(|kind| {
                kind.as_str() == Some("array")
                    || kind
                        .as_array()
                        .is_some_and(|kinds| kinds.iter().any(|kind| kind == "array"))
            });
            if is_array {
                map.entry("maxItems".to_string())
                    .or_insert_with(|| json!(crate::list_limits::MAX_ITEMS));
            }
            map.values_mut().for_each(state_array_limits);
        }
        Value::Array(items) => items.iter_mut().for_each(state_array_limits),
        _ => {}
    }
}

/// The audit export is a file and the verify answer has three shapes by status, so neither fits the
/// tables above. Search gets its 400 here.
fn audit_operation(
    method: &str,
    path: &str,
    op: &mut Map<String, Value>,
    responses: &mut Map<String, Value>,
) {
    match (method, path) {
        ("GET", "/api/audit") => {
            responses.insert(
                "400".into(),
                body_ref("A criterion that is refused: a date or instant that does not parse, or a value of the wrong type (outcome or before not a number, break_glass not true or false). Always the JSON `Error`.", "Error"),
            );
        }
        ("GET", "/api/audit/export") => {
            let mut parameters = Vec::new();
            parameters.push(json!({"name": "format", "in": "query", "required": false,
                "description": "csv (the default) or ndjson.", "schema": {"enum": ["csv", "ndjson"]}}));
            for name in AUDIT_CRITERIA {
                let schema = match *name {
                    "break_glass" => json!({"type": "boolean"}),
                    "outcome" | "before" => json!({"type": "integer"}),
                    _ => json!({"type": "string"}),
                };
                parameters.push(
                    json!({"name": name, "in": "query", "required": false, "schema": schema}),
                );
            }
            op.insert("parameters".into(), Value::Array(parameters));
            let file = json!({"schema": {"type": "string"}});
            responses.insert(
                "200".into(),
                json!({"description": "The rows with their digests, as an attachment. The export is itself audited. Up to 10000 rows; when there are more, `x-next-before` is the `before` for the next file.",
                       "headers": {"x-next-before": {"schema": {"type": "integer"}}},
                       "content": {"text/csv": file.clone(), "application/x-ndjson": file}}),
            );
            responses.insert(
                "400".into(),
                body_ref(
                    "A criterion that does not parse, or a format that is neither.",
                    "Error",
                ),
            );
        }
        ("GET", "/api/audit/verify") => {
            op.insert(
                "parameters".into(),
                json!([
                    {"name": "checkpoint_id", "in": "query", "required": false, "schema": {"type": "integer"},
                     "description": "The head id from an earlier answer; give both checkpoint parts or neither."},
                    {"name": "checkpoint_digest", "in": "query", "required": false, "schema": {"type": "string"}}
                ]),
            );
            responses.insert(
                "200".into(),
                body_ref("The chain is intact.", "AuditVerified"),
            );
            responses.insert(
                "400".into(),
                body_ref("Only one of the two checkpoint parts was given.", "Error"),
            );
            responses.insert(
                "409".into(),
                body_ref("A row was found altered.", "AuditBroken"),
            );
            responses.insert(
                "424".into(),
                body_ref(
                    "Not fully checked: a key is missing. Not evidence of tampering.",
                    "AuditUnchecked",
                ),
            );
        }
        _ => {}
    }
}

/// The photo routes carry image bytes and query parameters, not a JSON body, so the tables above
/// cannot describe them. `GET` answers the image; `PUT` takes one; `POST …/withdraw` takes none.
fn photo_operation(
    method: &str,
    path: &str,
    op: &mut Map<String, Value>,
    responses: &mut Map<String, Value>,
) {
    if path != "/api/patients/{id}/photo" && path != "/api/patients/{id}/photo/withdraw" {
        return;
    }
    if method == "GET" {
        let image = json!({"schema": {"type": "string", "format": "binary"}});
        responses.insert(
            "200".into(),
            json!({"description": "The current photo, never cached (private, no-store).",
                   "content": {"image/png": image.clone(), "image/jpeg": image}}),
        );
        responses.insert(
            "404".into(),
            body_ref(
                "No such patient, or no photo (none stored, or withdrawn).",
                "Error",
            ),
        );
        return;
    }
    let mut parameters = op
        .get("parameters")
        .and_then(Value::as_array)
        .map_or_else(Vec::new, Clone::clone);
    parameters.push(json!({"name": "expected_version", "in": "query", "required": true,
        "description": "The photo version last seen; 0 when there is none. Without it the answer is 400.",
        "schema": {"type": "integer"}}));
    parameters.push(
        json!({"name": "reason", "in": "query", "required": false, "schema": {"type": "string"}}),
    );
    op.insert("parameters".into(), Value::Array(parameters));
    if method == "PUT" {
        let image = json!({"schema": {"type": "string", "format": "binary"}});
        op.insert(
            "requestBody".into(),
            json!({"required": true, "content": {"image/png": image.clone(), "image/jpeg": image}}),
        );
    }
    responses.insert(
        "200".into(),
        body_ref("The new photo version.", "PhotoVersion"),
    );
    responses.insert(
        "400".into(),
        body_ref("expected_version was not given.", "Error"),
    );
    responses.insert(
        "409".into(),
        body_ref("A stale expected_version.", "VersionConflict"),
    );
    responses.insert("422".into(), body_ref("The file was refused (not a PNG or JPEG, or too large), or there was no photo to withdraw.", "ErrorList"));
}

/// The document for the given routes. Pure, so a test can plant a route and see it appear.
#[must_use]
pub fn document_for(served: &[(String, String)]) -> Value {
    let mut paths: Map<String, Value> = Map::new();
    for (method, path) in served {
        let public = auth::is_public_path(path);
        let mut op = Map::new();
        op.insert("operationId".into(), json!(operation_id(method, path)));
        op.insert("summary".into(), json!(format!("{method} {path}")));
        op.insert("tags".into(), json!([tag(path)]));
        let params = path_parameters(path);
        if !params.is_empty() {
            op.insert("parameters".into(), Value::Array(params));
        }
        let mut responses = Map::new();
        responses.insert(
            "default".into(),
            json!({"description": "Bodies are not described in this document; see spec/09-api-surface.md."}),
        );
        if public {
            op.insert("security".into(), json!([]));
            op.insert("x-epr-public".into(), json!(true));
        } else {
            op.insert("security".into(), json!([{"bearerAuth": []}]));
            let error = error_ref(path);
            responses.insert(
                "401".into(),
                json!({"description": "No valid token.", "content": {error.0: {"schema": error.1.clone()}}}),
            );
            responses.insert(
                "403".into(),
                json!({"description": "The policy engine refused the request; the refusal is audited.",
                       "content": {error.0: {"schema": error.1}}}),
            );
            let m = axum::http::Method::from_bytes(method.as_bytes());
            if let Some((_, req)) = m.ok().and_then(|m| routes::lookup(&m, path)) {
                op.insert("x-epr-resource".into(), json!(resource_name(req.resource)));
                op.insert("x-epr-action".into(), json!(format!("{:?}", req.action)));
            }
        }
        if let Some((_, _, request, status, success, conflict)) =
            BODIES.iter().find(|(m, p, ..)| m == method && p == path)
        {
            op.insert(
                "requestBody".into(),
                json!({"required": true, "content": {"application/json": {
                    "schema": {"$ref": format!("#/components/schemas/{request}")}}}}),
            );
            if !conflict.is_empty() {
                responses.insert(
                    "409".into(),
                    body_ref("A likely duplicate or a stale expected_version.", conflict),
                );
            }
            responses.insert(
                "422".into(),
                body_ref("The record was refused, one line per reason.", "ErrorList"),
            );
            responses.insert(
                (*status).into(),
                json!({"description": "The stored record.", "content": {"application/json": {
                    "schema": {"$ref": format!("#/components/schemas/{success}")}}}}),
            );
        }
        if let Some((_, _, success, query)) =
            READS.iter().find(|(m, p, ..)| m == method && p == path)
        {
            responses.insert(
                "200".into(),
                json!({"description": "OK.", "content": {"application/json": {
                    "schema": {"$ref": format!("#/components/schemas/{success}")}}}}),
            );
            let mut parameters = op
                .get("parameters")
                .and_then(Value::as_array)
                .map_or_else(Vec::new, Clone::clone);
            for name in *query {
                let schema = match *name {
                    "drill" | "break_glass" | "refused" => json!({"type": "boolean"}),
                    "outcome" | "before" | "checkpoint_id" => json!({"type": "integer"}),
                    _ => json!({"type": "string"}),
                };
                // A read as at a time (EH-2) has no default: now would pass for an answer about the past.
                let required = matches!(*name, "time" | "rule" | "readings");
                if *name == "readings" {
                    responses.insert(
                        "404".into(),
                        body_ref("No such patient, or calculated values are switched off on this service (EPR_CALCULATORS); the detail says which.", "Error"),
                    );
                    responses.insert(
                        "400".into(),
                        body_ref("rule is not the id of an averaging rule, or readings is missing, names something that is not an id, names one twice, or names more than 100.", "Error"),
                    );
                    responses.insert(
                        "422".into(),
                        body_ref("A reading named is not this patient's, was entered in error, or is not a quantity the rule averages: one line for each.", "ErrorList"),
                    );
                }
                if *name == "time" {
                    responses.insert(
                        "400".into(),
                        body_ref("time is missing, is not an RFC 3339 time with an offset or Z, or is in the future.", "Error"),
                    );
                }
                parameters.push(
                    json!({"name": name, "in": "query", "required": required, "schema": schema}),
                );
            }
            if !parameters.is_empty() {
                op.insert("parameters".into(), Value::Array(parameters));
            }
        }
        if method == "GET" && path == "/api/me/patients/{id}/access-log" {
            responses.insert(
                "400".into(),
                body_ref("A filter the log does not understand: by is not you or staff, purpose is not a purpose-of-use code, format is not csv, or a date does not parse.", "Error"),
            );
            if let Some(ok) = responses.get_mut("200").and_then(Value::as_object_mut)
                && let Some(content) = ok.get_mut("content").and_then(Value::as_object_mut)
            {
                content.insert("text/csv".into(), json!({"schema": {"type": "string"}}));
                ok.insert("description".into(), json!("The JSON page, or with `format=csv` an attachment of up to 1000 rows (`x-next-before` is the `before` for the next file)."));
                ok.insert(
                    "headers".into(),
                    json!({"x-next-before": {"schema": {"type": "integer"}}}),
                );
            }
        }
        if method == "GET" && path == "/_dependencies" {
            responses.insert(
                "200".into(),
                body_ref("Always 200: it reports and refuses nothing, so a stopped key service never takes the API out of service. One answer is reused for 5 seconds. `checked` is what this deployment configures; a key service is asked by opening a connection, so it shows that it is listening and no more.", "DependencyReport"),
            );
        }
        if method == "GET" && path == "/metrics" {
            responses.insert(
                "200".into(),
                json!({"description": "The process counters in the Prometheus text format. Public, like the health probes; only when `EPR_METRICS` is on.",
                       "content": {"text/plain; version=0.0.4; charset=utf-8": {"schema": {"type": "string"}}}}),
            );
            responses.insert(
                "404".into(),
                json!({"description": "Metrics are off (`EPR_METRICS` is not set). The body is empty."}),
            );
            responses.insert(
                "500".into(),
                json!({"description": "A count no longer fits 64 bits (not reachable in practice: it takes 2^64 events). The text names the metric and shows no number, and the answer stays 500 until the process restarts, since the counts would be wrong (RCA-NONE-4)."}),
            );
        }
        photo_operation(method, path, &mut op, &mut responses);
        audit_operation(method, path, &mut op, &mut responses);
        // Asking again for a grant that is open answers 200 with the same grant.
        if path == "/api/patients/{id}/break-glass" && method == "POST" {
            responses.insert(
                "200".into(),
                json!({"description": "A grant is already open; it is returned and not extended.",
                       "content": {"application/json": {"schema": {"$ref": "#/components/schemas/BreakGlassGrant"}}}}),
            );
        }
        if method
            .parse::<axum::http::Method>()
            .is_ok_and(|m| crate::idempotency::covered(&m, path))
        {
            let mut parameters = op
                .get("parameters")
                .and_then(Value::as_array)
                .map_or_else(Vec::new, Clone::clone);
            parameters.push(json!({
                "name": "Idempotency-Key", "in": "header", "required": false,
                "description": "1 to 128 letters, digits or . _ : -. A retry with the same key and the same request returns the first answer (header `Idempotent-Replayed: true`) and writes nothing; the same key for a different request is a 422; a key whose first request is unfinished is a 409. Only a success is kept; keys expire after 24 hours.",
                "schema": {"type": "string", "minLength": 1_u32, "maxLength": 128_u32, "pattern": "^[A-Za-z0-9._:-]+$"}
            }));
            op.insert("parameters".into(), Value::Array(parameters));
        }
        op.insert("responses".into(), Value::Object(responses));
        if let Value::Object(methods) = paths
            .entry(path.clone())
            .or_insert_with(|| Value::Object(Map::new()))
        {
            methods.insert(method.to_ascii_lowercase(), Value::Object(op));
        }
    }
    let mut document = json!({
        "openapi": "3.1.0",
        "info": {
            "title": "Electronic Patient Record service",
            "version": env!("CARGO_PKG_VERSION"),
            "description": "NOT FOR CLINICAL USE. An inventory of the served routes with their authentication and policy requirements, derived from the code. Only error bodies are described; request bodies and success responses are not. The API is versioned by the Accepts-version header; no path carries a version segment.",
            "x-epr-derived-from": ["controllers::all_routes", "routes::TABLE"]
        },
        "paths": paths,
        "components": {
            "securitySchemes": {"bearerAuth": {"type": "http", "scheme": "bearer"}},
            "schemas": all_schemas()
        }
    });
    state_array_limits(&mut document);
    state_versions(&mut document);
    state_unseen(&mut document);
    document
}

/// PR-6: an optional `If-Match` on each route whose body takes `expected_version`, and the `ETag` its answer and the
/// one versioned read carry. The routes come from the document itself, as `rest_versions` reads them.
fn state_versions(document: &mut Value) {
    let (writes, reads) = crate::rest_versions::from_document(document);
    let etag = json!({
        "description": "The record's version as a weak tag, W/\"<version>\" (PR-6).",
        "schema": {"type": "string"}
    });
    let read_etag = json!({
        "description": "W/\"<version>-<digest>\": the record's version and a digest of this whole answer, which says more than the version (merge status, the photo). A stale If-None-Match is a 200; If-Match on a change takes this tag, and only its version counts (PR-6, H-105).",
        "schema": {"type": "string"}
    });
    let if_match = json!({
        "name": "If-Match", "in": "header", "required": false,
        "description": "W/\"<version>\" or \"<version>\" (or a read's W/\"<version>-<digest>\", whose version alone counts): the version this change is made from, in place of the body's expected_version. A stale one is 409; one that disagrees with the body, or is not a whole version from 1, is 422 (PR-6).",
        "schema": {"type": "string", "maxLength": 32_u32}
    });
    let Some(paths) = document.get_mut("paths").and_then(Value::as_object_mut) else {
        return;
    };
    for (method, path) in writes.iter().chain(reads.iter()) {
        let Some(op) = paths
            .get_mut(path)
            .and_then(|ops| ops.get_mut(method.as_str().to_ascii_lowercase()))
            .and_then(Value::as_object_mut)
        else {
            continue;
        };
        if writes.iter().any(|(m, p)| m == method && p == path)
            && let Some(params) = op
                .entry("parameters")
                .or_insert_with(|| json!([]))
                .as_array_mut()
            && !params
                .iter()
                .any(|p| p.get("name") == Some(&json!("If-Match")))
        {
            params.push(if_match.clone());
        }
        if let Some(ok) = op
            .get_mut("responses")
            .and_then(|r| r.get_mut("200"))
            .and_then(Value::as_object_mut)
        {
            let headers = ok.entry("headers").or_insert_with(|| json!({}));
            let is_read = reads.iter().any(|(m, p)| m == method && p == path);
            crate::json::set(
                headers,
                "ETag",
                if is_read {
                    read_etag.clone()
                } else {
                    etag.clone()
                },
            );
        }
    }
}

/// Say on every entry that has an id, a version and an author that a read may mark it as written unseen (H-108): one layer
/// adds it to them all (`written_unseen.rs`).
fn state_unseen(document: &mut Value) {
    let said = json!({"const": true, "description": "In a read: this version was written by somebody whose reading the patient's refusal of disclosure closed, so it may repeat or contradict what is there. Absent otherwise."});
    let Some(schemas) = document
        .pointer_mut("/components/schemas")
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    for schema in schemas.values_mut() {
        if let Some(properties) = schema.get_mut("properties").and_then(Value::as_object_mut)
            && ["id", "version", "author"]
                .iter()
                .all(|p| properties.contains_key(*p))
        {
            properties.insert(crate::written_unseen::FIELD.into(), said.clone());
        }
    }
}

/// The document for the routes this build serves.
#[must_use]
pub fn document() -> Value {
    document_for(&served())
}

/// The document as committed: pretty JSON with a final newline.
#[must_use]
pub fn rendered() -> String {
    let mut text = serde_json::to_string_pretty(&document()).unwrap_or_default();
    text.push('\n');
    text
}

/// `GET /api/openapi.json`: the document this module builds.
async fn serve() -> Response {
    Json(document()).into_response()
}

/// The route.
#[must_use]
pub fn routes() -> Routes {
    Routes::new().add("/api/openapi.json", get(serve))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api_error::ApiError;

    fn required(name: &str) -> Vec<String> {
        error_schemas()[name]["required"]
            .as_array()
            .expect("required list")
            .iter()
            .map(|v| v.as_str().expect("key").to_string())
            .collect()
    }

    fn serialised(e: &ApiError) -> Value {
        serde_json::to_value(e.problem()).unwrap()
    }

    #[test]
    fn real_error_bodies_carry_the_keys_the_schemas_require() {
        let plain = serialised(&ApiError::forbidden().with("break_glass_offer", true));
        for key in required("Error") {
            assert!(plain.get(&key).is_some(), "Error body lacks {key}");
        }
        let list = serialised(&ApiError::invalid(vec!["x".into()]));
        for key in required("ErrorList") {
            assert!(list.get(&key).is_some(), "ErrorList body lacks {key}");
        }
    }

    #[test]
    fn every_error_response_points_at_a_schema_that_exists() {
        let doc = document();
        let schemas = doc["components"]["schemas"].as_object().expect("schemas");
        let mut seen = 0;
        for (_, methods) in doc["paths"].as_object().expect("paths") {
            for (_, op) in methods.as_object().expect("methods") {
                for code in ["401", "403"] {
                    let Some(r) = op["responses"].get(code) else {
                        continue;
                    };
                    let reference = r["content"]
                        .as_object()
                        .and_then(|c| c.values().next())
                        .and_then(|m| m["schema"]["$ref"].as_str())
                        .expect("a $ref");
                    let name = reference.rsplit('/').next().unwrap();
                    assert!(schemas.contains_key(name), "{reference} is not defined");
                    seen += 1;
                }
            }
        }
        assert!(seen > 0);
    }

    fn properties(name: &str) -> std::collections::BTreeSet<String> {
        patient_schemas()[name]["properties"]
            .as_object()
            .expect("properties")
            .keys()
            .cloned()
            .collect()
    }

    fn keys(value: &Value) -> std::collections::BTreeSet<String> {
        value
            .as_object()
            .expect("an object")
            .keys()
            .cloned()
            .collect()
    }

    fn full_patient() -> electronic_patient_record_matcher::Patient {
        use electronic_patient_record_matcher::{
            Address, AdministrativeSex, HumanName, Identifier, Patient, Telecom,
        };
        Patient {
            death_date: None,
            id: Some("i".into()),
            names: vec![HumanName {
                family: Some("f".into()),
                given: vec!["g".into()],
            }],
            birth_date: Some("2000".into()),
            sex: Some(AdministrativeSex::Other),
            identifiers: vec![Identifier {
                system: "s".into(),
                value: "v".into(),
            }],
            addresses: vec![Address {
                postal_code: Some("p".into()),
            }],
            telecom: vec![Telecom {
                system: "s".into(),
                value: "v".into(),
            }],
            temporary_identity: true,
        }
    }

    #[test]
    fn the_patient_schemas_name_exactly_the_fields_the_types_serialise() {
        let patient = serde_json::to_value(full_patient()).unwrap();
        assert_eq!(keys(&patient), properties("Patient"));
        let schema = patient_schemas();
        let inner = |field: &str, of: &str| -> std::collections::BTreeSet<String> {
            schema["Patient"]["properties"][field]["items"][of]
                .as_object()
                .expect("item properties")
                .keys()
                .cloned()
                .collect()
        };
        assert_eq!(keys(&patient["names"][0]), inner("names", "properties"));
        assert_eq!(
            keys(&patient["addresses"][0]),
            inner("addresses", "properties")
        );
        assert_eq!(
            keys(&patient["identifiers"][0]),
            inner("identifiers", "properties")
        );
        assert_eq!(keys(&patient["telecom"][0]), inner("telecom", "properties"));

        let stored = serde_json::to_value(crate::patients_store::Stored {
            id: "x".into(),
            version: 1,
            author: "a".into(),
            patient: full_patient(),
            drill: false,
        })
        .unwrap();
        assert_eq!(keys(&stored), properties("Stored"));
    }

    #[test]
    fn the_request_schemas_name_exactly_the_fields_the_handlers_read() {
        use crate::controllers::patients::{CreateRequest, UpdateRequest};
        let create: CreateRequest = serde_json::from_value(serde_json::json!({
            "patient": {}, "reason": "r", "override_reason": "o", "drill": true
        }))
        .unwrap();
        assert!(create.drill);
        let update: UpdateRequest = serde_json::from_value(serde_json::json!({
            "patient": {}, "expected_version": 1, "reason": "r"
        }))
        .unwrap();
        assert_eq!(update.expected_version, 1);
        // The required keys are the ones the types cannot default.
        assert!(serde_json::from_value::<CreateRequest>(serde_json::json!({})).is_err());
        assert!(
            serde_json::from_value::<UpdateRequest>(serde_json::json!({"patient": {}})).is_err()
        );
        let schema = patient_schemas();
        assert_eq!(
            schema["CreatePatient"]["required"],
            serde_json::json!(["patient"])
        );
        assert_eq!(
            schema["UpdatePatient"]["required"],
            serde_json::json!(["patient", "expected_version"])
        );
        assert_eq!(
            properties("CreatePatient"),
            ["patient", "reason", "override_reason", "drill"]
                .map(String::from)
                .into()
        );
        assert_eq!(
            properties("UpdatePatient"),
            ["patient", "expected_version", "reason"]
                .map(String::from)
                .into()
        );
    }

    #[test]
    fn the_conflict_schemas_match_what_the_service_sends() {
        let version = serialised(&ApiError::from(
            &crate::patients_store::StoreError::Conflict { current: 3 },
        ));
        let schema = patient_schemas();
        for key in schema["VersionConflict"]["required"].as_array().unwrap() {
            assert!(version.get(key.as_str().unwrap()).is_some(), "lacks {key}");
        }
        let duplicate = serialised(
            &ApiError::conflict("possible duplicate")
                .with("candidates", serde_json::json!([]))
                .with("candidates_cut", false),
        );
        for key in schema["DuplicateConflict"]["required"].as_array().unwrap() {
            assert!(
                duplicate.get(key.as_str().unwrap()).is_some(),
                "lacks {key}"
            );
        }
    }

    #[test]
    fn the_read_schemas_name_exactly_the_fields_the_service_sends() {
        use crate::controllers::patients::PatientView;
        use crate::patients_store::{SEARCH_LIMIT, Search, Stored};
        let stored = Stored {
            id: "x".into(),
            version: 1,
            author: "a".into(),
            patient: full_patient(),
            drill: false,
        };
        let view = serde_json::to_value(PatientView {
            stored: stored.clone(),
            photo_version: Some(1),
            photo_record_version: Some(1),
            replaced_by: Some("y".into()),
            replaces: vec!["z".into()],
            merges: vec![crate::links::DirectLink {
                source: "z".into(),
                target: "x".into(),
            }],
            site_time_zone: "UTC".into(),
            site_time_zone_set: false,
        })
        .unwrap();
        assert_eq!(keys(&view), properties("PatientView"));
        let results = serde_json::json!({"results": [stored], "limit": SEARCH_LIMIT});
        assert_eq!(keys(&results), properties("PatientSearchResults"));
        // Every documented query parameter is one `Search` reads, and each is accepted.
        let (_, _, _, query) = READS.iter().find(|r| r.1 == "/api/patients").unwrap();
        let all: serde_json::Map<String, Value> = query
            .iter()
            .map(|k| {
                (
                    (*k).to_string(),
                    if *k == "drill" {
                        true.into()
                    } else {
                        "v".into()
                    },
                )
            })
            .collect();
        let parsed: Search = serde_json::from_value(Value::Object(all)).unwrap();
        assert!(parsed.drill && parsed.family.is_some() && parsed.birth_date.is_some());
        assert!(parsed.identifier.is_some());
    }

    #[test]
    fn the_referral_queue_schemas_match_the_types() {
        use crate::referral_unmatched::{Cleared, Entry};
        let schema = patient_schemas();
        let entry = Entry {
            id: "i".into(),
            received_at: "t".into(),
            agent: "a".into(),
            kind: "no-id".into(),
            referral_ref: Some("r".into()),
            event: Some("e".into()),
            reasons: vec!["w".into()],
            note: Some("n".into()),
            message: Some("m".into()),
            cleared: Some(Cleared {
                cleared_by: "c".into(),
                cleared_at: "t".into(),
                how: "matched".into(),
                referral_id: Some("r".into()),
                reason: "w".into(),
            }),
        };
        let value = serde_json::to_value(&entry).unwrap();
        assert_eq!(keys(&value), properties("ReferralQueueEntry"));
        assert_eq!(
            keys(&value["cleared"]),
            schema["ReferralQueueEntry"]["properties"]["cleared"]["properties"]
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect()
        );
    }

    #[test]
    fn the_worklist_schema_matches_the_type_and_names_every_waiting_state() {
        use crate::referral::State;
        use crate::referral_worklist::{ATTENTION, AWAITING_OUTCOME, AWAITING_RESPONSE, Item, Why};
        let schema = patient_schemas();
        let item = Item {
            referral_id: "r".into(),
            patient_id: "p".into(),
            version: 2,
            state: State::Declined,
            why: Why::Reply,
            recorded_at: "t".into(),
            waiting_since: "t".into(),
        };
        assert_eq!(
            keys(
                &serde_json::to_value(crate::patients_store::Marked {
                    entry: item,
                    drill: false
                })
                .unwrap()
            ),
            properties("ReferralWorklistItem")
        );
        let listed: Vec<String> = schema["ReferralWorklistItem"]["properties"]["state"]["enum"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
        // The states a worklist item can be in: those that wait for the sender, those timed for an answer
        // (`requested`, `cancel-requested`), those timed for an outcome, and any that ended with its suspicion open (RS-3).
        let mut real: Vec<String> = ATTENTION.iter().map(|s| s.as_str().to_string()).collect();
        real.extend(AWAITING_RESPONSE.iter().map(|s| s.as_str().to_string()));
        real.extend(AWAITING_OUTCOME.iter().map(|s| s.as_str().to_string()));
        let ended = State::ALL.into_iter().filter(|s| s.is_end());
        real.extend(ended.map(|s| s.as_str().to_string()));
        let (mut listed, mut real) = (listed, real);
        listed.sort();
        listed.dedup();
        real.sort();
        real.dedup();
        assert_eq!(listed, real);
    }

    #[test]
    fn the_referral_schemas_match_the_types() {
        use crate::referral::{Event, State};
        use crate::referrals_store::{ExternalId, Priority, Referral};
        let schema = patient_schemas();
        let record = Referral {
            recipient: "r".into(),
            reason: "r".into(),
            question: "q".into(),
            priority: Priority::Stat,
            external_ids: vec![ExternalId {
                system: "s".into(),
                value: "v".into(),
            }],
            replaces: Some("x".into()),
            late_entry: Some(crate::late_entry::LateEntry {
                occurred_at: "2026-12-13T09:30:00.000000Z".into(),
                source: crate::late_entry::LateSource::Downtime,
            }),
        };
        let value = serde_json::to_value(&record).unwrap();
        assert_eq!(keys(&value), properties("ReferralRecord"));
        let words = |schema: &Value| -> Vec<String> {
            schema["enum"]
                .as_array()
                .unwrap()
                .iter()
                .map(|w| w.as_str().unwrap().to_string())
                .collect()
        };
        assert_eq!(
            words(&schema["ReferralAsAt"]["properties"]["state"]),
            words(&schema["StoredReferral"]["properties"]["state"]),
            "the past read names the same states"
        );
        assert_eq!(
            words(&schema["StoredReferral"]["properties"]["state"]),
            State::ALL.map(|s| s.as_str().to_string())
        );
        assert_eq!(
            words(&schema["ReferralEvent"]["properties"]["event"]),
            Event::ALL.map(|e| e.as_str().to_string())
        );
        assert_eq!(
            words(&schema["ReferralRecord"]["properties"]["priority"]),
            [
                Priority::Routine,
                Priority::Urgent,
                Priority::Asap,
                Priority::Stat
            ]
            .map(|p| serde_json::to_value(p)
                .unwrap()
                .as_str()
                .unwrap()
                .to_string())
        );
    }

    #[test]
    fn the_allergy_schemas_match_the_types() {
        use crate::allergies::{
            AllergyRecord, Category, Coding, Criticality, Status, StoredAllergy,
        };
        let schema = patient_schemas();
        let record = AllergyRecord {
            substance: "s".into(),
            coding: Some(Coding {
                system: "u".into(),
                code: "c".into(),
            }),
            category: Some(Category::Food),
            criticality: Some(Criticality::UnableToAssess),
            reaction: Some("r".into()),
            onset: Some("2000".into()),
            status: Status::EnteredInError,
            late_entry: Some(crate::late_entry::LateEntry {
                occurred_at: "2026-12-13T09:30:00.000000Z".into(),
                source: crate::late_entry::LateSource::Downtime,
            }),
        };
        let value = serde_json::to_value(&record).unwrap();
        assert_eq!(keys(&value), properties("AllergyRecord"));
        assert_eq!(
            keys(&value["late_entry"]),
            schema["LateEntry"]["properties"]
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect()
        );
        assert_eq!(
            keys(&value["coding"]),
            schema["AllergyRecord"]["properties"]["coding"]["properties"]
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect()
        );
        // The enum words are the ones serde writes, variant by variant.
        let words = |name: &str| -> Vec<Value> {
            schema["AllergyRecord"]["properties"][name]["enum"]
                .as_array()
                .unwrap()
                .clone()
        };
        let said = |v: &[Value]| v.to_vec();
        assert_eq!(
            words("category"),
            said(
                &[
                    Category::Food,
                    Category::Medication,
                    Category::Environment,
                    Category::Biologic
                ]
                .map(|c| serde_json::to_value(c).unwrap())
            )
        );
        assert_eq!(
            words("criticality"),
            said(
                &[
                    Criticality::Low,
                    Criticality::High,
                    Criticality::UnableToAssess
                ]
                .map(|c| serde_json::to_value(c).unwrap())
            )
        );
        assert_eq!(
            words("status"),
            said(
                &[Status::Active, Status::Inactive, Status::EnteredInError]
                    .map(|c| serde_json::to_value(c).unwrap())
            )
        );
        // A bare record omits what was not stated, and still has the required keys.
        let bare = serde_json::to_value(AllergyRecord {
            substance: "s".into(),
            coding: None,
            category: None,
            criticality: None,
            reaction: None,
            onset: None,
            status: Status::Active,
            late_entry: None,
        })
        .unwrap();
        for key in schema["AllergyRecord"]["required"].as_array().unwrap() {
            assert!(bare.get(key.as_str().unwrap()).is_some());
        }
        let stored = serde_json::to_value(StoredAllergy {
            id: "i".into(),
            patient_id: "p".into(),
            version: 1,
            author: "a".into(),
            recorded_at: "t".into(),
            allergy: record,
        })
        .unwrap();
        assert_eq!(keys(&stored), properties("StoredAllergy"));
        let create: crate::controllers::allergies::CreateRequest =
            serde_json::from_value(serde_json::json!({"allergy": bare, "reason": "r"})).unwrap();
        assert!(create.reason.is_some());
        assert!(
            serde_json::from_value::<crate::controllers::allergies::UpdateRequest>(
                serde_json::json!({"allergy": bare})
            )
            .is_err()
        );
    }

    #[test]
    fn the_photo_routes_are_described_as_images_with_a_required_version() {
        let doc = document();
        let put = &doc["paths"]["/api/patients/{id}/photo"]["put"];
        assert!(put["requestBody"]["content"]["image/png"].is_object());
        assert!(put["requestBody"]["content"]["image/jpeg"].is_object());
        let version = put["parameters"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "expected_version")
            .expect("expected_version is a parameter");
        assert_eq!(version["required"], true);
        assert!(doc["paths"]["/api/patients/{id}/photo"]["get"]["responses"]["200"]["content"]["image/png"].is_object());
        let withdraw = &doc["paths"]["/api/patients/{id}/photo/withdraw"]["post"];
        assert!(withdraw.get("requestBody").is_none());
        assert_eq!(
            withdraw["responses"]["200"]["content"]["application/json"]["schema"]["$ref"],
            "#/components/schemas/PhotoVersion"
        );
    }

    #[test]
    fn the_problem_and_relative_history_schemas_match_the_types() {
        use crate::coding::Coding;
        use crate::controllers::entries::{
            CreateRequest, EntriesAsAt, EntryList, UpdateRequest, VersionList,
        };
        use crate::entries_store::{Stored, StoredAt};
        use crate::problem;
        use crate::relative_history as relative;
        fn check<R: crate::entries_store::Entry>(record: R, name: &str, stored: &str, list: &str) {
            let schema = patient_schemas();
            let value = serde_json::to_value(&record).unwrap();
            assert_eq!(keys(&value), properties(name));
            for key in schema[name]["required"].as_array().unwrap() {
                assert!(value.get(key.as_str().unwrap()).is_some(), "{name} {key}");
            }
            let kept = Stored {
                id: "i".into(),
                patient_id: "p".into(),
                version: 1,
                author: "a".into(),
                recorded_at: "t".into(),
                reason: None,
                labels: vec!["R".into()],
                record,
            };
            let at = StoredAt {
                stored: kept.clone(),
                changed_since: true,
            };
            assert_eq!(
                keys(&serde_json::to_value(&kept).unwrap()),
                properties(stored)
            );
            assert_eq!(
                keys(&serde_json::to_value(&at).unwrap()),
                properties(&format!("{stored}AsAt"))
            );
            let summary = serde_json::json!({ "state": "not-recorded" });
            assert_eq!(
                keys(
                    &serde_json::to_value(EntryList {
                        entries: vec![kept.clone()],
                        completeness: crate::masking::Completeness::Partial { withheld: 1 },
                        summary: summary.clone()
                    })
                    .unwrap()
                ),
                properties(&format!("{list}List"))
            );
            assert_eq!(
                keys(
                    &serde_json::to_value(EntriesAsAt {
                        basis: crate::controllers::RECONSTRUCTION,
                        left_out: crate::controllers::LEFT_OUT,
                        as_at: "t".into(),
                        read_at: "t".into(),
                        entries: vec![at],
                        completeness: crate::masking::Completeness::Partial { withheld: 1 },
                        summary
                    })
                    .unwrap()
                ),
                properties(&format!("{list}AsAt"))
            );
            assert_eq!(
                keys(
                    &serde_json::to_value(VersionList {
                        versions: vec![kept]
                    })
                    .unwrap()
                ),
                properties(&format!("{list}Versions"))
            );
            assert!(
                serde_json::from_value::<CreateRequest<R>>(serde_json::json!({"record": value}))
                    .is_ok()
            );
            assert!(
                serde_json::from_value::<UpdateRequest<R>>(serde_json::json!({"record": value}))
                    .is_err(),
                "a change names the version it was made from"
            );
        }
        let coding = Coding {
            system: "urn:x".into(),
            code: "1".into(),
        };
        check(
            problem::ProblemRecord {
                title: "t".into(),
                coding: Some(coding.clone()),
                certainty: problem::Certainty::Confirmed,
                status: problem::Status::Resolved,
                severity: Some(problem::Severity::Mild),
                body_site: Some("b".into()),
                onset: Some("2020".into()),
                abated: Some("2021".into()),
                due_to: Some("id".into()),
            },
            "ProblemRecord",
            "StoredProblem",
            "Problem",
        );
        check(
            relative::RelativeHistoryRecord {
                genetic: relative::GeneticLink::GeneticParent,
                line: Some(relative::Line::Maternal),
                gestational: Some(relative::Gestational::Yes),
                environment: relative::Environment::Childhood,
                sex: Some(relative::Sex::Female),
                member: Some(1),
                condition: "c".into(),
                coding: Some(coding),
                presence: relative::Presence::Present,
                onset_age: Some(40),
                source: relative::Source::Patient,
                status: relative::Status::Recorded,
                late_entry: Some(crate::late_entry::LateEntry {
                    occurred_at: "2026-12-13T09:30:00.000000Z".into(),
                    source: crate::late_entry::LateSource::Downtime,
                }),
            },
            "RelativeHistoryRecord",
            "StoredRelativeHistory",
            "RelativeHistory",
        );
        check(
            crate::typing::TypingRecord {
                finding: crate::typing::Finding::Abo {
                    group: crate::typing::Abo::O,
                },
                laboratory: "l".into(),
                sample: "s".into(),
                collected_at: "t".into(),
                status: crate::typing::Status::Reported,
            },
            "TypingRecord",
            "StoredTyping",
            "Typing",
        );
        assert_eq!(
            patient_schemas()["TypingRecord"]["properties"]["laboratory"]["maxLength"],
            crate::typing::TEXT_LIMIT
        );
        // The words are the ones serde writes, and the limits are the rules' own.
        let schema = patient_schemas();
        let words = |name: &str, field: &str| schema[name]["properties"][field]["enum"].clone();
        assert_eq!(
            words("ProblemRecord", "status"),
            serde_json::json!(problem::Status::ALL)
        );
        assert_eq!(
            words("ProblemRecord", "certainty"),
            serde_json::json!(problem::Certainty::ALL)
        );
        assert_eq!(
            words("ProblemRecord", "severity"),
            serde_json::json!(problem::Severity::ALL)
        );
        let limit =
            |name: &str, field: &str, key: &str| schema[name]["properties"][field][key].clone();
        assert_eq!(
            limit("ProblemRecord", "title", "maxLength"),
            problem::TITLE_LIMIT
        );
        assert_eq!(
            limit("ProblemRecord", "body_site", "maxLength"),
            problem::SITE_LIMIT
        );
        assert_eq!(
            limit("RelativeHistoryRecord", "condition", "maxLength"),
            relative::CONDITION_LIMIT
        );
        assert_eq!(
            limit("RelativeHistoryRecord", "onset_age", "maximum"),
            relative::AGE_LIMIT
        );
        assert_eq!(
            limit("RelativeHistoryRecord", "member", "maximum"),
            relative::MEMBER_LIMIT
        );
        assert_eq!(
            limit("CreateProblemRecord", "reason", "maxLength"),
            crate::entries_store::REASON_LIMIT
        );
    }

    #[test]
    fn a_read_as_at_a_time_requires_the_time() {
        let doc = document();
        for path in [
            "/api/patients/{id}/allergies/as-at",
            "/api/patients/{id}/problems/as-at",
            "/api/patients/{id}/relative-history/as-at",
            "/api/patients/{id}/compatibility-typing/as-at",
            "/api/patients/{id}/treatment-refusals/as-at",
            "/api/patients/{id}/implants/as-at",
            "/api/patients/{id}/adjustments/as-at",
            "/api/patients/{id}/observations/as-at",
            "/api/patients/{id}/results/as-at",
            "/api/patients/{id}/referrals/as-at",
        ] {
            let get = &doc["paths"][path]["get"];
            let time = get["parameters"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["name"] == "time")
                .expect("time is a parameter");
            assert_eq!(time["required"], true, "{path}");
            assert!(get["responses"]["400"].is_object(), "{path}");
        }
    }

    #[test]
    fn the_allergy_statement_schemas_match_the_types() {
        use crate::allergies::Assertion;
        let value = serde_json::to_value(Assertion {
            version: 1,
            author: "a".into(),
            recorded_at: "t".into(),
            no_known_allergies: true,
        })
        .unwrap();
        assert_eq!(keys(&value), properties("AllergyStatement"));
        let schema = patient_schemas();
        let request = &schema["CreateAllergyStatement"];
        let mut required: Vec<_> = request["required"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
        required.sort();
        assert_eq!(required, ["expected_version", "none_known"]);
        let parsed: crate::controllers::allergies::StatementRequest =
            serde_json::from_value(serde_json::json!({"none_known": true, "expected_version": 0}))
                .unwrap();
        assert!(parsed.none_known && parsed.reason.is_none());
        assert!(
            serde_json::from_value::<crate::controllers::allergies::StatementRequest>(
                serde_json::json!({"none_known": true})
            )
            .is_err()
        );
    }

    #[test]
    fn the_allergy_list_schema_names_the_fields_the_handler_sends() {
        use crate::allergies::Summary;
        use crate::controllers::allergies::AllergyList;
        let list = serde_json::to_value(AllergyList {
            allergies: vec![],
            statement: None,
            summary: Summary::Active { items: vec![] },
            amendment_notices: std::collections::BTreeMap::new(),
        })
        .unwrap();
        assert_eq!(keys(&list), properties("AllergyList"));
        assert_eq!(list["summary"]["state"], "active");
        assert!(list["statement"].is_null());
    }

    #[test]
    fn the_adjustments_as_at_schema_names_the_fields_the_handler_sends() {
        use crate::controllers::adjustments::{AdjustmentsAsAt, ListedAt};
        let then = crate::adjustments_store::AdjustmentAt {
            stored: crate::adjustments_store::StoredAdjustment {
                id: "a".into(),
                patient_id: "p".into(),
                version: 1,
                author: "a".into(),
                recorded_at: "t".into(),
                adjustment: serde_json::from_value(serde_json::json!({
                    "code": "braille", "note": null, "status": "active", "review_by": null, "reason": "r"
                }))
                .unwrap(),
                category: "communication".into(),
                display: "Braille".into(),
                overdue: false,
            },
            changed_since: false,
        };
        let past = serde_json::to_value(AdjustmentsAsAt {
            basis: crate::controllers::RECONSTRUCTION,
            left_out: crate::controllers::LEFT_OUT,
            as_at: "t".into(),
            read_at: "t".into(),
            adjustments: vec![ListedAt {
                then,
                from_merged_record: false,
            }],
        })
        .unwrap();
        assert_eq!(keys(&past), properties("AdjustmentsAsAt"));
        assert_eq!(keys(&past["adjustments"][0]), properties("AdjustmentAsAt"));
    }

    #[test]
    fn the_referrals_as_at_schema_names_the_fields_the_handler_sends() {
        use crate::controllers::referrals::{ListedAt, ReferralsAsAt};
        let then = crate::referrals_store::ReferralAt {
            id: "r".into(),
            version: 1,
            author: "a".into(),
            recorded_at: "t".into(),
            patient_id: "p".into(),
            state: crate::referral::State::Requested,
            referral: serde_json::from_value(serde_json::json!({
                "recipient": "Clinic", "reason": "r", "question": "q", "priority": "routine"
            }))
            .unwrap(),
            last_event: serde_json::json!({}),
            changed_since: false,
        };
        let past = serde_json::to_value(ReferralsAsAt {
            basis: crate::controllers::RECONSTRUCTION,
            left_out: crate::controllers::LEFT_OUT,
            as_at: "t".into(),
            read_at: "t".into(),
            referrals: vec![ListedAt {
                then,
                from_merged_record: false,
            }],
        })
        .unwrap();
        assert_eq!(keys(&past), properties("ReferralsAsAt"));
        assert_eq!(keys(&past["referrals"][0]), properties("ReferralAsAt"));
    }

    #[test]
    fn the_results_as_at_schema_names_the_fields_the_handler_sends() {
        use crate::controllers::results::{ListedAt, ResultsAsAt};
        let then = crate::results_store::ResultAt {
            stored: crate::results_store::StoredResult {
                id: "r".into(),
                patient_id: "p".into(),
                version: 1,
                author: "a".into(),
                recorded_at: "t".into(),
                reason: None,
                result: serde_json::from_value(serde_json::json!({
                    "test": "Serum potassium", "status": "final", "issued": "2026-11-09T09:00:00Z"
                }))
                .unwrap(),
            },
            sign_off: crate::results::SignOff::Unsigned,
            last_sign_off: None,
            changed_since: false,
        };
        let past = serde_json::to_value(ResultsAsAt {
            basis: crate::controllers::RECONSTRUCTION,
            left_out: crate::controllers::LEFT_OUT,
            as_at: "t".into(),
            read_at: "t".into(),
            results: vec![ListedAt {
                then,
                from_merged_record: false,
            }],
        })
        .unwrap();
        assert_eq!(keys(&past), properties("ResultsAsAt"));
        assert_eq!(keys(&past["results"][0]), properties("ResultAsAt"));
    }

    #[test]
    fn the_implants_as_at_schema_names_the_fields_the_handler_sends() {
        use crate::controllers::implants::{ImplantsAsAt, ListedAt};
        let then = crate::implants_store::ImplantAt {
            stored: crate::implants_store::StoredImplant {
                id: "i".into(),
                patient_id: "p".into(),
                version: 1,
                author: "a".into(),
                state: crate::implants_store::State::Stands,
                reason: None,
                implant: serde_json::from_value(serde_json::json!({
                    "device": "d", "site": "s", "implanted_on": "2024-03-14", "mri": "not-known", "source": "s"
                }))
                .unwrap(),
            },
            recorded_at: "t".into(),
            changed_since: false,
        };
        let past = serde_json::to_value(ImplantsAsAt {
            basis: crate::controllers::RECONSTRUCTION,
            left_out: crate::controllers::LEFT_OUT,
            as_at: "t".into(),
            read_at: "t".into(),
            implants: vec![ListedAt {
                then,
                from_merged_record: false,
            }],
            summary: serde_json::Value::Null,
        })
        .unwrap();
        assert_eq!(keys(&past), properties("ImplantsAsAt"));
        assert_eq!(keys(&past["implants"][0]), properties("ImplantAsAt"));
    }

    #[test]
    fn the_allergies_as_at_schema_names_the_fields_the_handler_sends() {
        use crate::allergies::{AllergyAt, AllergyRecord, Status, StoredAllergy, Summary};
        let at = AllergyAt {
            stored: StoredAllergy {
                id: "i".into(),
                patient_id: "p".into(),
                version: 1,
                author: "a".into(),
                recorded_at: "t".into(),
                allergy: AllergyRecord {
                    substance: "s".into(),
                    coding: None,
                    category: None,
                    criticality: None,
                    reaction: None,
                    onset: None,
                    status: Status::Active,
                    late_entry: None,
                },
            },
            changed_since: false,
        };
        assert_eq!(
            keys(&serde_json::to_value(&at).unwrap()),
            properties("AllergyAsAt")
        );
        let list = crate::controllers::allergies::AllergiesAsAt {
            basis: crate::controllers::RECONSTRUCTION,
            left_out: crate::controllers::LEFT_OUT,
            as_at: "t".into(),
            read_at: "t".into(),
            allergies: vec![at],
            statement: None,
            summary: Summary::NotRecorded,
        };
        assert_eq!(
            keys(&serde_json::to_value(&list).unwrap()),
            properties("AllergiesAsAt")
        );
    }

    #[test]
    fn the_observation_schemas_match_the_types() {
        use crate::controllers::observations::{
            ListedAt, ObservationList, ObservationsAsAt, VersionList,
        };
        use crate::observations::{AbsentReason, Flag, Range};
        use crate::observations_store::{
            ObservationRecord, ObservationVersion, Reassessment, Status, StoredObservation,
        };
        let schema = patient_schemas();
        let record = ObservationRecord {
            code: "8867-4".into(),
            value: Some(1.0),
            unit: Some("/min".into()),
            absent_reason: Some(AbsentReason::NotDone),
            range: Some(Range {
                low: Some(1.0),
                high: Some(2.0),
            }),
            critical: Some(Range {
                low: Some(0.0),
                high: Some(3.0),
            }),
            reassesses: Some(Reassessment {
                observation_id: "o0".into(),
                intervention_at: "2026-01-01T00:00:00Z".into(),
            }),
            effective_at: "2026-01-01T00:00:00Z".into(),
            status: Status::EnteredInError,
        };
        let value = serde_json::to_value(&record).unwrap();
        assert_eq!(keys(&value), properties("ObservationRecord"));
        let range_props: std::collections::BTreeSet<String> =
            schema["ObservationRecord"]["properties"]["range"]["properties"]
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect();
        assert_eq!(keys(&value["range"]), range_props);
        let words = |schema_name: &str, field: &str| -> Vec<Value> {
            schema[schema_name]["properties"][field]["enum"]
                .as_array()
                .unwrap()
                .clone()
        };
        let said = |v: Vec<Value>| v;
        assert_eq!(
            words("ObservationRecord", "absent_reason"),
            said(
                [
                    AbsentReason::NotDone,
                    AbsentReason::Declined,
                    AbsentReason::Failed,
                    AbsentReason::Unknown,
                    AbsentReason::NotAsked,
                    AbsentReason::UnableToSelfReport,
                    AbsentReason::Asleep
                ]
                .map(|r| serde_json::to_value(r).unwrap())
                .to_vec()
            )
        );
        assert_eq!(
            words("ObservationRecord", "status"),
            said(
                [Status::Final, Status::EnteredInError]
                    .map(|r| serde_json::to_value(r).unwrap())
                    .to_vec()
            )
        );
        let mut flags: Vec<Value> = [
            Flag::CriticalLow,
            Flag::Low,
            Flag::Normal,
            Flag::High,
            Flag::CriticalHigh,
        ]
        .map(|f| serde_json::to_value(f).unwrap())
        .to_vec();
        flags.push(Value::Null);
        assert_eq!(words("StoredObservation", "flag"), flags);

        let stored = StoredObservation {
            id: "i".into(),
            patient_id: "p".into(),
            version: 1,
            author: "a".into(),
            recorded_at: "t".into(),
            site_zone: "UTC".into(),
            record,
            flag: Some(Flag::Normal),
        };
        let flat = serde_json::to_value(&stored).unwrap();
        assert_eq!(keys(&flat), properties("StoredObservation"));
        let list = serde_json::to_value(ObservationList {
            observations: vec![stored.clone()],
            amendment_notices: std::collections::BTreeMap::new(),
        })
        .unwrap();
        assert_eq!(keys(&list), properties("ObservationList"));
        let past = serde_json::to_value(ObservationsAsAt {
            basis: crate::controllers::RECONSTRUCTION,
            left_out: crate::controllers::LEFT_OUT,
            as_at: "t".into(),
            read_at: "t".into(),
            observations: vec![ListedAt {
                then: crate::observations_store::ObservationAt {
                    stored: stored.clone(),
                    changed_since: false,
                },
                from_merged_record: false,
            }],
        })
        .unwrap();
        assert_eq!(keys(&past), properties("ObservationsAsAt"));
        assert_eq!(
            keys(&past["observations"][0]),
            properties("ObservationAsAt")
        );
        let versions = serde_json::to_value(VersionList {
            versions: vec![ObservationVersion {
                reason: None,
                stored,
            }],
        })
        .unwrap();
        assert_eq!(keys(&versions), properties("ObservationVersions"));
        let version = &versions["versions"][0];
        assert!(version.get("reason").is_some());
        // The version item is a StoredObservation plus `reason`.
        assert_eq!(keys(version), properties("ObservationVersion"));
    }

    fn nested(name: &str, field: &str) -> std::collections::BTreeSet<String> {
        patient_schemas()[name]["properties"][field]["properties"]
            .as_object()
            .expect("nested properties")
            .keys()
            .cloned()
            .collect()
    }

    fn enum_words(schema: &Value) -> Vec<Value> {
        schema["enum"].as_array().expect("an enum").clone()
    }

    fn said<T: serde::Serialize>(all: &[T]) -> Vec<Value> {
        all.iter()
            .map(|v| serde_json::to_value(v).unwrap())
            .collect()
    }

    #[test]
    fn every_record_that_takes_a_late_entry_says_so_in_its_schema() {
        use crate::late_entry::{WhenItHappened, when_it_happened};
        use crate::policy::Resource;
        // CA-9: the request body each one is written with.
        let body = |r: Resource| match r {
            Resource::AllergyIntolerance => "AllergyRecord",
            Resource::TreatmentRefusal => "TreatmentRefusalRecord",
            Resource::Adjustment => "RecordAdjustment",
            Resource::QuestionnaireResponse => "AssessmentRecord",
            Resource::RelativeHistory => "RelativeHistoryRecord",
            Resource::Speakers => "Speaker",
            Resource::WatchList => "NewWatchEntry",
            Resource::Referral => "ReferralRecord",
            other => panic!(
                "{} takes a late entry: name its request schema here",
                other.name()
            ),
        };
        let (patients, assessments, speakers, watch) = (
            patient_schemas(),
            assessment_schemas(),
            speaker_schemas(),
            watch_list_schemas(),
        );
        let schema = |name: &str| {
            patients
                .get(name)
                .or_else(|| assessments.get(name))
                .or_else(|| speakers.get(name))
                .or_else(|| watch.get(name))
                .cloned()
                .unwrap_or(Value::Null)
        };
        let mut seen = 0;
        for r in Resource::ALL {
            if when_it_happened(r) == WhenItHappened::LateEntry {
                assert_eq!(
                    schema(body(r))["properties"]["late_entry"]["$ref"],
                    "#/components/schemas/LateEntry",
                    "{}",
                    r.name()
                );
                seen += 1;
            }
        }
        assert_eq!(seen, 8);
    }

    #[test]
    fn the_treatment_refusal_schemas_match_the_types() {
        use crate::controllers::treatment_refusals::{CreateRequest, Listed, UpdateRequest};
        use crate::treatment_refusal::{
            Form, How, IdentityOf, Kind, Known, LifeAtRisk, RefusalRecord, Seen, Speaker, State,
            Summary, Withdrawal,
        };
        use crate::treatment_refusals_store::StoredRefusal;
        let schema = patient_schemas();
        // Every optional field filled, so that every key the type can write is compared.
        let record = RefusalRecord {
            kind: Kind::Representative,
            treatment: "blood".into(),
            coding: None,
            accepts: Some("albumin".into()),
            circumstances: Some("surgery".into()),
            if_life_at_risk: LifeAtRisk::Yes,
            form: Form {
                written: Known::Yes,
                signed: Known::Yes,
                witnessed: Known::Yes,
                witnesses: Some(2),
                seen: Seen::Original,
                kept: Some("the ward safe".into()),
            },
            made_on: Some("2026".into()),
            confirmed_on: Some("2026-02".into()),
            said_by: Speaker::Attorney,
            power_seen: Some(Known::Yes),
            identity: IdentityOf::Certain,
            state: State::Doubted,
            doubt: Some("d".into()),
            withdrawal: Some(Withdrawal {
                how: How::Written,
                noticed_by: "n".into(),
                at: "2026-01-01T00:00:00Z".into(),
            }),
            late_entry: Some(crate::late_entry::LateEntry {
                occurred_at: "2026-12-13T09:30:00.000000Z".into(),
                source: crate::late_entry::LateSource::Retrospective,
            }),
        };
        let mut value = serde_json::to_value(&record).unwrap();
        // `coding` is skipped when absent; the schema states it.
        value["coding"] = Value::Null;
        assert_eq!(keys(&value), properties("TreatmentRefusalRecord"));
        let props = &schema["TreatmentRefusalRecord"]["properties"];
        let inner = |field: &str| -> std::collections::BTreeSet<String> {
            props[field]["properties"]
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect()
        };
        assert_eq!(keys(&value["form"]), inner("form"));
        assert_eq!(keys(&value["withdrawal"]), inner("withdrawal"));
        assert_eq!(enum_words(&props["kind"]), said(&Kind::ALL));
        assert_eq!(enum_words(&props["state"]), said(&State::ALL));
        assert_eq!(enum_words(&props["identity"]), said(&IdentityOf::ALL));
        let stored = StoredRefusal {
            id: "r".into(),
            patient_id: "p".into(),
            version: 1,
            author: "a".into(),
            refusal: record.clone(),
        };
        assert_eq!(
            keys(&serde_json::to_value(&stored).unwrap()),
            properties("StoredTreatmentRefusal")
        );
        let listed = serde_json::to_value(Listed {
            stored: &stored,
            from_merged_record: false,
        })
        .unwrap();
        let mut item = properties("StoredTreatmentRefusal");
        item.insert("from_merged_record".into());
        assert_eq!(keys(&listed), item);
        let past = crate::controllers::treatment_refusals::RefusalsAsAt {
            basis: crate::controllers::RECONSTRUCTION,
            left_out: crate::controllers::LEFT_OUT,
            as_at: "t".into(),
            read_at: "t".into(),
            refusals: vec![crate::controllers::treatment_refusals::ListedAt {
                then: crate::treatment_refusals_store::RefusalAt {
                    stored: stored.clone(),
                    recorded_at: "t".into(),
                    changed_since: false,
                },
                from_merged_record: false,
            }],
            summary: Summary::NoneRecorded,
        };
        let past = serde_json::to_value(past).unwrap();
        assert_eq!(keys(&past), properties("TreatmentRefusalsAsAt"));
        assert_eq!(
            keys(&past["refusals"][0]),
            properties("TreatmentRefusalAsAt")
        );
        // Each summary state the schema names is one the type writes, with its counts.
        let summary = &schema["TreatmentRefusalList"]["properties"]["summary"]["properties"];
        let counts: std::collections::BTreeSet<String> =
            summary.as_object().unwrap().keys().cloned().collect();
        let mut written = std::collections::BTreeSet::new();
        for s in [
            Summary::Recorded {
                stands: 1,
                doubted: 0,
                identity_uncertain: 0,
            },
            Summary::AllWithdrawn { withdrawn: 1 },
            Summary::NoneRecorded,
        ] {
            written.extend(keys(&serde_json::to_value(s).unwrap()));
        }
        assert_eq!(written, counts);
        assert!(
            serde_json::from_value::<CreateRequest>(
                serde_json::json!({ "refusal": serde_json::to_value(&record).unwrap() })
            )
            .is_ok()
        );
        assert!(
            serde_json::from_value::<UpdateRequest>(
                serde_json::json!({ "refusal": serde_json::to_value(&record).unwrap() })
            )
            .is_err(),
            "an update without expected_version is refused"
        );
    }

    /// RF-2: the API says which refusal it means. The words that could mean either are not used, and each record says which
    /// it is and which it is not.
    #[test]
    fn the_api_says_which_refusal_and_never_a_refusal_of_consent() {
        let text = document().to_string().to_lowercase();
        for ambiguous in [
            "refusal of consent",
            "consent refusal",
            "refused consent",
            "refuses consent",
        ] {
            assert!(
                !text.contains(ambiguous),
                "the API says {ambiguous:?}: say which refusal"
            );
        }
        let schema = patient_schemas();
        let said = |name: &str| {
            schema[name]["description"]
                .as_str()
                .expect("a description")
                .to_lowercase()
        };
        assert!(said("ConsentRecord").contains("refusal of disclosure"));
        assert!(said("ConsentRecord").contains("not a refusal of treatment"));
        assert!(said("TreatmentRefusalRecord").contains("refusal of treatment"));
        assert!(said("TreatmentRefusalRecord").contains("not a refusal of disclosure"));
    }

    #[test]
    fn the_consent_schemas_match_the_types() {
        use crate::consent::{ConsentRecord, Effect, Kind, Period, Provision, Status};
        use crate::consents_store::StoredConsent;
        let schema = patient_schemas();
        let period = Period {
            start: Some("2026-01-01".into()),
            end: None,
            time_zone: Some("Europe/London".into()),
        };
        let record = ConsentRecord {
            kind: Kind::General,
            status: Status::Active,
            provisions: vec![Provision {
                effect: Effect::Deny,
                actors: vec![],
                purposes: vec![],
                resources: vec![],
                labels: vec![],
                period: Some(period.clone()),
            }],
            period: Some(period),
            in_emergency: crate::consent::InEmergency::Holds,
            in_private: crate::consent::InPrivate::NotSaid,
            writing_explained: crate::consent::WritingExplained::Yes,
        };
        let value = serde_json::to_value(&record).unwrap();
        assert_eq!(keys(&value), properties("ConsentRecord"));
        let props = &schema["ConsentRecord"]["properties"];
        use crate::consent::{InEmergency, InPrivate};
        assert_eq!(
            enum_words(&props["in_emergency"]),
            said(&[
                InEmergency::Holds,
                InEmergency::DoesNotHold,
                InEmergency::NotSaid
            ])
        );
        assert_eq!(
            enum_words(&props["in_private"]),
            said(&[InPrivate::Yes, InPrivate::No, InPrivate::NotSaid])
        );
        use crate::consent::WritingExplained;
        assert_eq!(
            enum_words(&props["writing_explained"]),
            said(&[
                WritingExplained::Yes,
                WritingExplained::No,
                WritingExplained::NotSaid
            ])
        );
        let provision = &schema["ConsentRecord"]["properties"]["provisions"]["items"];
        let provision_keys: std::collections::BTreeSet<String> = provision["properties"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        assert_eq!(keys(&value["provisions"][0]), provision_keys);
        let period_keys: std::collections::BTreeSet<String> = schema["ConsentRecord"]["properties"]
            ["period"]["properties"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        assert_eq!(keys(&value["period"]), period_keys);
        let props = &schema["ConsentRecord"]["properties"];
        assert_eq!(
            enum_words(&props["kind"]),
            said(&[Kind::General, Kind::NationalDataOptOut])
        );
        assert_eq!(
            enum_words(&props["status"]),
            said(&[Status::Active, Status::Inactive, Status::EnteredInError])
        );
        assert_eq!(
            enum_words(&provision["properties"]["effect"]),
            said(&[Effect::Permit, Effect::Deny])
        );
        let stored = StoredConsent {
            id: "i".into(),
            patient_id: "p".into(),
            version: 1,
            author: "a".into(),
            consent: record,
        };
        assert_eq!(
            keys(&serde_json::to_value(&stored).unwrap()),
            properties("StoredConsent")
        );
        let listed = serde_json::to_value(crate::controllers::consents::Listed {
            stored,
            from_merged_record: false,
        })
        .unwrap();
        assert_eq!(keys(&listed), properties("ListedConsent"));
        let list = serde_json::json!({"consents": [listed]});
        assert_eq!(keys(&list), properties("ConsentList"));
        use crate::controllers::consents::{CreateRequest, UpdateRequest};
        let body = serde_json::json!({"status": "active"});
        assert!(
            serde_json::from_value::<CreateRequest>(
                serde_json::json!({"consent": body, "reason": "r"})
            )
            .is_ok()
        );
        assert!(
            serde_json::from_value::<UpdateRequest>(serde_json::json!({"consent": body})).is_err()
        );
    }

    #[test]
    fn the_relationship_schemas_match_the_types() {
        use crate::consent::Period;
        use crate::proxy::{Basis, Scope, Terms};
        use crate::relationships::{Kind, RelationshipRecord, Status, StoredRelationship};
        let schema = patient_schemas();
        let record = RelationshipRecord {
            subject: "s".into(),
            kind: Kind::Proxy,
            status: Status::Active,
            period: Some(Period {
                start: None,
                end: None,
                time_zone: Some("Europe/London".into()),
            }),
            proxy: Some(Terms {
                basis: Basis::PatientRequest,
                scopes: [Scope::Identity].into(),
                expires_at: 1,
            }),
        };
        let value = serde_json::to_value(&record).unwrap();
        assert_eq!(keys(&value), properties("RelationshipRecord"));
        assert_eq!(keys(&value["proxy"]), nested("RelationshipRecord", "proxy"));
        let props = &schema["RelationshipRecord"]["properties"];
        assert_eq!(
            enum_words(&props["kind"]),
            said(&[
                Kind::CareTeam,
                Kind::ActiveEncounter,
                Kind::SelfPatient,
                Kind::Proxy
            ])
        );
        assert_eq!(
            enum_words(&props["status"]),
            said(&[Status::Active, Status::Ended])
        );
        assert_eq!(
            enum_words(&props["proxy"]["properties"]["basis"]),
            said(&[
                Basis::ParentalResponsibility,
                Basis::PowerOfAttorney,
                Basis::Deputyship,
                Basis::PatientRequest
            ])
        );
        assert_eq!(
            enum_words(&props["proxy"]["properties"]["scopes"]["items"]),
            said(&[
                Scope::Identity,
                Scope::Allergies,
                Scope::Photo,
                Scope::AccessLog,
                Scope::Adjustments
            ])
        );
        let stored = serde_json::to_value(StoredRelationship {
            id: "i".into(),
            patient_id: "p".into(),
            version: 1,
            author: "a".into(),
            relationship: record,
        })
        .unwrap();
        assert_eq!(keys(&stored), properties("StoredRelationship"));
        assert_eq!(
            keys(&serde_json::json!({"relationships": [stored]})),
            properties("RelationshipList")
        );
    }

    #[test]
    fn every_request_schema_is_used_by_a_request_body_and_every_named_schema_exists() {
        let doc = document();
        let schemas = doc["components"]["schemas"].as_object().expect("schemas");
        let text = doc["paths"].to_string();
        for name in schemas.keys() {
            if name.starts_with("Create") || name.starts_with("Update") {
                assert!(
                    text.contains(&format!("#/components/schemas/{name}\"")),
                    "{name} is defined but no operation uses it"
                );
            }
        }
        for (_, _, request, _, success, conflict) in BODIES {
            for name in [request, success, conflict] {
                assert!(
                    name.is_empty() || schemas.contains_key(*name),
                    "{name} is not defined"
                );
            }
        }
        for (_, _, success, _) in READS {
            assert!(schemas.contains_key(*success), "{success} is not defined");
        }
    }

    #[test]
    fn every_post_under_api_takes_the_idempotency_key_the_middleware_reads() {
        let doc = document();
        let mut posts = 0;
        for (path, item) in doc["paths"].as_object().unwrap() {
            let Some(op) = item.get("post") else { continue };
            if !path.starts_with("/api/") {
                continue;
            }
            if crate::idempotency::ASKED_EACH_TIME.contains(&path.as_str())
                || crate::idempotency::SHOWN_ONCE.contains(&path.as_str())
            {
                assert!(
                    op.get("parameters")
                        .and_then(Value::as_array)
                        .is_none_or(|p| p.iter().all(|p| p["name"] != "Idempotency-Key")),
                    "{path} shows a secret once, or an answer that holds only for now, so it takes no Idempotency-Key"
                );
                continue;
            }
            posts += 1;
            let param = op["parameters"]
                .as_array()
                .and_then(|p| p.iter().find(|p| p["in"] == "header"))
                .unwrap_or_else(|| panic!("{path} has no header parameter"));
            assert_eq!(
                param["name"].as_str().unwrap().to_ascii_lowercase(),
                crate::idempotency::HEADER
            );
            assert_eq!(param["required"], false);
            // The documented pattern is the one the middleware enforces.
            let pattern = param["schema"]["pattern"].as_str().unwrap();
            assert_eq!(pattern, "^[A-Za-z0-9._:-]+$");
            assert_eq!(param["schema"]["maxLength"], 128);
        }
        assert!(posts >= 10, "only {posts} POST routes under /api");
    }

    #[test]
    fn the_metrics_route_is_described_with_the_content_type_it_sends() {
        let doc = document();
        let ok = &doc["paths"]["/metrics"]["get"]["responses"]["200"]["content"];
        let sent = crate::metrics::response(true);
        let sent = sent.headers()["content-type"].to_str().unwrap().to_string();
        assert!(ok.get(&sent).is_some(), "the document lacks {sent}");
        assert_eq!(
            crate::metrics::response(false).status(),
            axum::http::StatusCode::NOT_FOUND
        );
        assert!(
            doc["paths"]["/metrics"]["get"]["responses"]["404"]
                .get("content")
                .is_none()
        );
    }

    #[test]
    fn the_me_schemas_match_the_types() {
        use crate::audit::PatientLogRow;
        let row = |agent: &str, outcome: i16| PatientLogRow {
            id: 1,
            at: "t".into(),
            action: "R".into(),
            outcome,
            agent: agent.into(),
            resource: Some("Patient".into()),
            purpose: None,
            break_glass: false,
            roles: vec!["clinician".into()],
            organisations: vec![],
        };
        let schema = patient_schemas();
        let words = |v: &Value| -> Vec<String> {
            v["enum"]
                .as_array()
                .unwrap()
                .iter()
                .map(|w| w.as_str().unwrap().to_string())
                .collect()
        };
        for (r, caller) in [
            (row("me", 0), "me"),
            (row("them", 0), "me"),
            (row("them", 4), "me"),
        ] {
            let e = crate::controllers::me::entry(&r, caller);
            assert_eq!(keys(&e), properties("AccessLogEntry"));
            for (field, name) in [("by", "by"), ("did", "did"), ("what", "what")] {
                let w = e[field].as_str().unwrap().to_string();
                assert!(
                    words(&schema["AccessLogEntry"]["properties"][name]).contains(&w),
                    "{field} {w} is not in the schema"
                );
            }
        }
        for kind in [
            crate::relationships::Kind::SelfPatient,
            crate::relationships::Kind::Proxy,
        ] {
            assert!(
                words(&schema["OwnRecord"]["properties"]["relationship"])
                    .contains(&kind.as_str().to_string())
            );
        }
    }

    #[test]
    fn the_feed_schemas_match_the_types() {
        use crate::feed_queue::{Entry, Kind, Outcome, Resolution};
        let entry = |message: Option<String>, resolution: Option<Resolution>| Entry {
            id: "i".into(),
            received_at: "t".into(),
            agent: "feed".into(),
            peer: None,
            event: "A08".into(),
            control_id: "1".into(),
            kind: "unsupported".into(),
            reasons: vec!["r".into()],
            message,
            resolution,
        };
        let resolution = Resolution {
            resolved_by: "a".into(),
            resolved_at: "t".into(),
            outcome: "handled".into(),
            reason: "r".into(),
        };
        let listed = serde_json::to_value(entry(None, None)).unwrap();
        assert!(
            listed["resolution"].is_null(),
            "open means a null resolution, not a missing key"
        );
        let mut without = properties("FeedRefusal");
        without.remove("message");
        assert_eq!(keys(&listed), without);
        let read = serde_json::to_value(entry(Some("m".into()), Some(resolution))).unwrap();
        assert_eq!(keys(&read), properties("FeedRefusal"));
        assert_eq!(keys(&read["resolution"]), properties("FeedResolution"));
        let schema = patient_schemas();
        let words = |v: &Value| v["enum"].as_array().unwrap().clone();
        assert_eq!(
            words(&schema["ResolveFeedRefusal"]["properties"]["outcome"]),
            [Outcome::Handled, Outcome::Dismissed]
                .map(|o| serde_json::to_value(o).unwrap())
                .to_vec()
        );
        assert_eq!(
            words(&schema["FeedRefusal"]["properties"]["kind"]),
            [Kind::Unsupported, Kind::Conflict]
                .map(|k| serde_json::to_value(k).unwrap())
                .to_vec()
        );
        assert!(
            serde_json::from_value::<crate::controllers::feed::ResolveRequest>(
                serde_json::json!({"outcome": "dismissed", "reason": "r"})
            )
            .is_ok()
        );
    }

    #[test]
    fn the_audit_schemas_match_the_types() {
        use crate::audit::{Action, AuditRow};
        let row = |digest: Option<String>| AuditRow {
            id: 1,
            at: "t".into(),
            action: "R".into(),
            outcome: 0,
            agent: "a".into(),
            patient: None,
            resource: None,
            purpose: None,
            break_glass: false,
            network_address: None,
            detail: None,
            prev_digest: digest.clone(),
            digest,
        };
        // A search leaves the digests out; absent evidence is still a null key, not a missing one.
        let search = serde_json::to_value(row(None)).unwrap();
        let export = serde_json::to_value(row(Some("d".into()))).unwrap();
        let all = properties("AuditRow");
        let mut without: std::collections::BTreeSet<String> = all.clone();
        without.remove("digest");
        without.remove("prev_digest");
        assert_eq!(keys(&search), without);
        assert_eq!(keys(&export), all);
        let schema = patient_schemas();
        let _ = &schema;
        let doc = all_schemas();
        let words: Vec<String> = doc["AuditRow"]["properties"]["action"]["enum"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| w.as_str().unwrap().to_string())
            .collect();
        let said: Vec<String> = [
            Action::Create,
            Action::Read,
            Action::Update,
            Action::Delete,
            Action::Execute,
        ]
        .iter()
        .map(|a| a.code().to_string())
        .collect();
        assert_eq!(words, said);
        // Every criterion the search takes is a documented query parameter.
        let (_, _, _, query) = READS.iter().find(|r| r.1 == "/api/audit").unwrap();
        assert_eq!(*query, AUDIT_CRITERIA);
    }

    #[test]
    fn the_break_glass_schemas_match_the_types() {
        use crate::break_glass::{Grant, Outcome, Review};
        let review = Review {
            reviewed_by: "a".into(),
            reviewed_at: "t".into(),
            outcome: "appropriate".into(),
            note: "n".into(),
            answers: Some(crate::emergency::ReviewAnswers {
                necessary: crate::emergency::Answer::Yes,
                minimum_data: crate::emergency::Answer::NotKnown,
                patient_told: crate::emergency::Answer::No,
            }),
        };
        let grant = |review| Grant {
            id: "i".into(),
            patient_id: "p".into(),
            subject: "s".into(),
            reason: "r".into(),
            emergency: None,
            granted_at: "t".into(),
            expires_at: "t".into(),
            expires_unix: 0,
            review,
            overdue: false,
        };
        let open = serde_json::to_value(grant(None)).unwrap();
        assert_eq!(keys(&open), properties("BreakGlassGrant"));
        assert!(
            open["review"].is_null(),
            "an unreviewed grant has a null review"
        );
        let reviewed = serde_json::to_value(grant(Some(review))).unwrap();
        assert_eq!(keys(&reviewed["review"]), properties("BreakGlassReview"));
        let schema = patient_schemas();
        assert_eq!(
            schema["ReviewBreakGlass"]["properties"]["outcome"]["enum"]
                .as_array()
                .unwrap()
                .clone(),
            [Outcome::Appropriate, Outcome::Inappropriate]
                .map(|o| serde_json::to_value(o).unwrap())
                .to_vec()
        );
        assert!(
            serde_json::from_value::<crate::controllers::break_glass::ReviewRequest>(
                serde_json::json!({"outcome": "appropriate", "note": "n"})
            )
            .is_ok()
        );
        assert!(
            serde_json::from_value::<crate::controllers::break_glass::OpenRequest>(
                serde_json::json!({})
            )
            .is_err()
        );
    }

    #[test]
    fn the_hazard_schemas_match_the_types() {
        use crate::hazard::{Control, Evidence, EvidenceKind, Hazard, State};
        let evidence = Evidence {
            kind: EvidenceKind::ReviewRecord,
            reference: "r".into(),
            taken_at: jiff::Timestamp::now(),
            sha256: "0".repeat(64),
        };
        let hazard = Hazard {
            title: "t".into(),
            severity: 1,
            likelihood: 1,
            state: State::Retired,
            raised_by: "a".into(),
            controls: vec![Control {
                by: "a".into(),
                text: "t".into(),
            }],
            evidence: vec![evidence.clone()],
            retired_by: None,
            note: None,
            reopened: 0,
        };
        let value = serde_json::to_value(&hazard).unwrap();
        assert_eq!(keys(&value), properties("Hazard"));
        assert_eq!(keys(&value["controls"][0]), properties("HazardControl"));
        assert_eq!(keys(&value["evidence"][0]), properties("HazardEvidence"));
        let stored = serde_json::to_value(crate::hazard_store::StoredHazard {
            id: "i".into(),
            version: 1,
            author: "a".into(),
            recorded_at: "t".into(),
            hazard,
        })
        .unwrap();
        assert_eq!(keys(&stored), properties("StoredHazard"));
        // The words are the ones serde writes, variant by variant.
        let schema = patient_schemas();
        let words = |v: &Value| v["enum"].as_array().unwrap().clone();
        assert_eq!(
            words(&schema["HazardEvidence"]["properties"]["kind"]),
            [
                EvidenceKind::RemovalChange,
                EvidenceKind::TestRun,
                EvidenceKind::ReviewRecord,
                EvidenceKind::Census
            ]
            .map(|k| serde_json::to_value(k).unwrap())
            .to_vec()
        );
        assert_eq!(
            words(&schema["Hazard"]["properties"]["state"]),
            [State::Open, State::Retired]
                .map(|k| serde_json::to_value(k).unwrap())
                .to_vec()
        );
        // Each event parses with exactly the fields the schema names for it.
        use crate::controllers::hazards::UpdateRequest;
        for body in [
            serde_json::json!({"expected_version": 1, "event": "control", "text": "t"}),
            serde_json::json!({"expected_version": 1, "event": "reopen", "reason": "r"}),
            serde_json::json!({"expected_version": 1, "event": "retire", "note": "n",
                "evidence": [serde_json::to_value(&evidence).unwrap()]}),
        ] {
            assert!(
                serde_json::from_value::<UpdateRequest>(body.clone()).is_ok(),
                "{body}"
            );
            for key in keys(&body) {
                assert!(properties("UpdateHazard").contains(&key), "{key}");
            }
        }
        assert_eq!(
            words(&schema["UpdateHazard"]["properties"]["event"]),
            ["control", "retire", "reopen"]
                .map(|w| serde_json::json!(w))
                .to_vec()
        );
    }

    #[test]
    fn the_link_schemas_match_the_types() {
        let value = serde_json::to_value(crate::links::StoredLink {
            id: "i".into(),
            version: 1,
            author: "a".into(),
            reason: "r".into(),
            source: "s".into(),
            target: "t".into(),
            status: "active".into(),
            match_score: None,
            match_decision: None,
            recorded_at: "t".into(),
        })
        .unwrap();
        // Absent evidence is null, not a missing key, so a null score still has its key.
        assert_eq!(keys(&value), properties("PatientLink"));
        let schema = patient_schemas();
        let mut merged = properties("PatientLink");
        merged.insert("conflict_codes".to_string());
        assert_eq!(properties("MergeResponse"), merged);
        assert!(
            schema["MergeResponse"]["required"]
                .as_array()
                .unwrap()
                .contains(&json!("conflict_codes"))
        );
        let mut required: Vec<_> = schema["PatientLink"]["required"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
        required.sort();
        assert_eq!(
            required
                .into_iter()
                .collect::<std::collections::BTreeSet<_>>(),
            properties("PatientLink")
        );
        assert!(
            serde_json::from_value::<crate::controllers::links::LinkRequest>(
                serde_json::json!({"source": "x", "reason": "y"})
            )
            .is_ok()
        );
        for missing in [
            serde_json::json!({"source": "x"}),
            serde_json::json!({"reason": "y"}),
        ] {
            assert!(
                serde_json::from_value::<crate::controllers::links::LinkRequest>(missing).is_err()
            );
        }
    }

    #[test]
    fn the_amendment_schemas_match_the_types() {
        use crate::amendment::{Ground, Notice, State};
        use crate::controllers::amendments::{CreateRequest, UpdateRequest};
        let schema = patient_schemas();
        let props = &schema["AmendmentView"]["properties"];
        assert_eq!(
            enum_words(&props["request"]["properties"]["state"]["properties"]["state"]),
            ["requested", "accepted", "applied", "denied", "withdrawn"]
                .map(Value::from)
                .to_vec()
        );
        // The tags are the ones serde writes.
        let tag = |state: State| serde_json::to_value(state).unwrap()["state"].clone();
        assert_eq!(tag(State::Requested), "requested");
        assert_eq!(tag(State::Applied { version: 2 }), "applied");
        assert_eq!(tag(State::Withdrawn), "withdrawn");
        assert_eq!(
            tag(State::Accepted {
                by: "b".into(),
                reason: "r".into()
            }),
            "accepted"
        );
        assert_eq!(
            tag(State::Denied {
                by: "b".into(),
                ground: Ground::Other,
                reason: "r".into(),
                disagreement: None
            }),
            "denied"
        );
        let notice = |n: Notice| serde_json::to_value(n).unwrap()["notice"].clone();
        assert_eq!(notice(Notice::Pending), "pending");
        assert_eq!(notice(Notice::Amended { version: 2 }), "amended");
        assert_eq!(
            notice(Notice::Refused {
                ground: Ground::Other,
                disagreement: None
            }),
            "refused"
        );
        assert_eq!(
            enum_words(&props["notice"]["properties"]["notice"]),
            ["pending", "amended", "refused"].map(Value::from).to_vec()
        );
        let grounds = [
            Ground::NotOurs,
            Ground::AccurateAndComplete,
            Ground::NotAvailableToRequester,
            Ground::Other,
        ];
        assert_eq!(
            enum_words(&schema["UpdateAmendment"]["properties"]["ground"]),
            said(&grounds)
        );
        // Every step word is accepted by the real request type, and the create keys are required.
        for step in ["accept", "deny", "apply", "extend", "withdraw", "disagree"] {
            let body = serde_json::json!({"expected_version": 1, "step": step, "reason": "r",
                "ground": "other", "version": 2, "statement": "s"});
            assert!(
                serde_json::from_value::<UpdateRequest>(body).is_ok(),
                "{step}"
            );
        }
        assert!(enum_words(&schema["UpdateAmendment"]["properties"]["step"]).len() == 6);
        for key in schema["CreateAmendment"]["required"].as_array().unwrap() {
            let mut body = serde_json::json!({"kind": "Observation", "target_id": "t", "version": 1, "text": "x"});
            body.as_object_mut().unwrap().remove(key.as_str().unwrap());
            assert!(
                serde_json::from_value::<CreateRequest>(body).is_err(),
                "{key} is required"
            );
        }
    }
}
