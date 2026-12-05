#![no_main]

use std::io::Cursor;

use libfuzzer_sys::fuzz_target;
use tradux_core::Decoder as _;
use tradux_niche::ihex::IhexDecoder;

fuzz_target!(|data: &[u8]| {
    let _ = IhexDecoder::new().decode(&mut Cursor::new(data));
});
