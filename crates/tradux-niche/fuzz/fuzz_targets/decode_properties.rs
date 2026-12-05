#![no_main]

use std::io::Cursor;

use libfuzzer_sys::fuzz_target;
use tradux_core::Decoder as _;
use tradux_niche::properties::PropertiesDecoder;

fuzz_target!(|data: &[u8]| {
    let _ = PropertiesDecoder::new().decode(&mut Cursor::new(data));
});
