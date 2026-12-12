//! An HL7 v2 message as a sender could send it: reading the patient and building the acknowledgement must not panic,
//! and the acknowledgement's note is one line of at most `MSA_TEXT_MAX` characters.
#![no_main]

use electronic_patient_record::interop::hl7_adt::{
    MSA_TEXT_MAX, acknowledgement, message_time, msa_text, patient_from_adt,
};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let outcome = patient_from_adt(text);
    if let Some(ack) = acknowledgement(text, &outcome, "ACK00001", "20261212000000") {
        assert!(
            ack.starts_with("MSH"),
            "an acknowledgement that is not a message: {ack:?}"
        );
    }
    let note = msa_text(text);
    assert!(note.chars().count() <= MSA_TEXT_MAX);
    assert!(!note.contains(['\r', '\n', '\t']));
    let _ = message_time(text);
});
