//! Electronic patient record domain rules: what the record allows, refuses and works out, with no database and no
//! web. Policy and consent decide who may see what; the referral, pathway and suspicion rules say what happens
//! next; observations, results, problems, relative history, adjustments, amendments, deaths and assessments say what a valid
//! entry is; the
//! hazard register's rules say who may retire a hazard. Each rule is a plain function of its inputs, so it is tested
//! without Postgres and built once for every edit to a route or a store.
//!
//! The service (`electronic-patient-record`) stores, serves and audits; it re-exports each module here under its
//! old path, so `electronic_patient_record::consent` and this crate's `consent` are one module.

#![forbid(unsafe_code)]
#![deny(missing_docs)]
// Production code denies the arithmetic, conversion and allow-attribute lints of spec/rust-checked-arithmetic
// (RCA-ENF-1); unit tests (`cfg(test)`) may use plain operators (RCA-SCOPE-4). Keeping these in the crate root
// rather than CLI `-D` flags lets `cargo clippy --all-targets` and `cargo clippy --lib --bins` share one Cargo
// fingerprint cache instead of invalidating each other on every run (LC-26).
#![cfg_attr(
    not(test),
    deny(
        clippy::arithmetic_side_effects,
        clippy::integer_division,
        clippy::modulo_arithmetic,
        clippy::default_numeric_fallback,
        clippy::as_conversions,
        clippy::cast_lossless,
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss,
        clippy::checked_conversions,
        clippy::lossy_float_literal,
        clippy::float_cmp,
        clippy::string_slice,
        clippy::allow_attributes,
        clippy::allow_attributes_without_reason,
    )
)]

pub mod adjustments;
pub mod aggregates;
pub mod amendment;
pub mod asking_now;
pub mod assessments;
pub mod clock;
pub mod coding;
pub mod consent;
pub mod dates;
pub mod death;
pub mod decision_ability;
pub mod declined_refusal;
pub mod derived_average;
pub mod disclosure;
pub mod disclosure_rules;
pub mod emergency;
pub mod gate;
pub mod hazard;
pub mod ids;
pub mod implant;
pub mod labelling;
pub mod late_entry;
pub mod link_token;
pub mod masking;
pub mod metric_registry;
pub mod missed;
pub mod observations;
pub mod order;
pub mod packs;
pub mod page;
pub mod pas_suspicion;
pub mod pathways;
pub mod permission;
pub mod policy;
pub mod privacy;
pub mod problem;
pub mod proxy;
pub mod referral;
pub mod refusal_rules;
pub mod relative_history;
pub mod results;
pub mod role_views;
pub mod site;
pub mod source_attributes;
pub mod suspicion;
pub mod task_rules;
pub mod treatment_refusal;
pub mod typing;
pub mod watch_list;
pub mod who_speaks;
