#![no_main]

use std::io::Cursor;

use libfuzzer_sys::fuzz_target;
use tradux_code::WatDecoder;
use tradux_core::Decoder;

fuzz_target!(|data: &[u8]| {
    let _ = WatDecoder.decode(&mut Cursor::new(data));
});
