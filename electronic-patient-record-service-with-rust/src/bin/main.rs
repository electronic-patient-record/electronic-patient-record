//! `electronic-patient-record` binary entrypoint.

#![forbid(unsafe_code)]
#![deny(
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
    clippy::allow_attributes_without_reason
)]

use electronic_patient_record::app::App;

/// Run the command line for this application: `start`, `db migrate` and the rest.
#[tokio::main]
async fn main() -> axa::Result<()> {
    App::run(axa::cli::parse(
        env!("CARGO_PKG_NAME"),
        env!("CARGO_PKG_VERSION"),
        env!("CARGO_PKG_DESCRIPTION"),
    ))
    .await
}
