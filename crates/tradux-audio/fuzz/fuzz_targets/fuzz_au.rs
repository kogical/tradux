#![no_main]

use std::io::Cursor;

use libfuzzer_sys::fuzz_target;
use tradux_audio::AuDecoder;
use tradux_core::Decoder;

fuzz_target!(|data: &[u8]| {
    let mut cursor = Cursor::new(data);
    let _ = AuDecoder::new().decode(&mut cursor);
});
