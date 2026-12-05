#![no_main]

use std::io::Cursor;

use libfuzzer_sys::fuzz_target;
use tradux_audio::AiffDecoder;
use tradux_core::Decoder;

fuzz_target!(|data: &[u8]| {
    let mut cursor = Cursor::new(data);
    let _ = AiffDecoder::new().decode(&mut cursor);
});
