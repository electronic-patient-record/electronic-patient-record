//! Explainable patient identity matching for a master patient index.
//!
//! Pure library: no IO, no clocks, no randomness. `compare` is symmetric and
//! total, and every result carries a per-field breakdown, so a reviewer can see
//! why two records were or were not linked. Missing evidence is `None`, never
//! zero, and it blocks an automatic link rather than counting as agreement.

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

pub mod engine;
pub mod ihi;
pub mod messages;
pub mod national_number;
pub mod normalize;
pub mod patient;

pub use engine::{
    ConfigError, ConflictCode, Decision, FieldScore, GuardField, MatchConfig, MatchResult,
    MatchingEngine, Weights,
};
pub use ihi::{IHI_SYSTEM, is_valid_ihi};
pub use national_number::{
    NATIONAL_NUMBER_SYSTEM, is_placeholder_national_number, is_valid_national_number,
};
pub use patient::{Address, AdministrativeSex, HumanName, Identifier, Patient, Telecom};
