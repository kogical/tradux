#![no_main]

use std::io::Cursor;

use libfuzzer_sys::fuzz_target;
use tradux_core::Decoder as _;
use tradux_niche::xbm::XbmDecoder;

fuzz_target!(|data: &[u8]| {
    let _ = XbmDecoder::new().decode(&mut Cursor::new(data));
});
