#![no_main]

use std::io::Cursor;

use libfuzzer_sys::fuzz_target;
use tradux_core::Decoder;
use tradux_fonts::woff::WoffDecoder;

fuzz_target!(|data: &[u8]| {
    let mut cursor = Cursor::new(data);
    let _ = WoffDecoder.decode(&mut cursor);
});
