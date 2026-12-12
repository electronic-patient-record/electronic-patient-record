//! A TCP byte stream as the MLLP listener reads it: taking frames must not panic, must end, and every frame is no
//! longer than the limit, holds no start-of-block byte, and shortens what is left.
#![no_main]

use electronic_patient_record::mllp::{VT, take_frame};
use libfuzzer_sys::fuzz_target;

const MAX: usize = 4096;

fuzz_target!(|data: &[u8]| {
    let mut buf = data.to_vec();
    loop {
        let before = buf.len();
        match take_frame(&mut buf, MAX) {
            Ok(Some(frame)) => {
                assert!(
                    frame.len() <= MAX,
                    "a frame of {} bytes passed a limit of {MAX}",
                    frame.len()
                );
                assert!(!frame.contains(&VT), "a frame holds a start-of-block byte");
                assert!(
                    buf.len() < before,
                    "a frame was taken and nothing was consumed"
                );
            }
            Ok(None) | Err(_) => break,
        }
    }
});
