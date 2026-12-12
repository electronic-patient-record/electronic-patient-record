//! FHIR R4 `Patient` JSON as a client could send it: reading it into the identity record must not panic.
#![no_main]

use electronic_patient_record::interop::fhir_patient::from_fhir_json;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = from_fhir_json(text);
    }
});
