#![no_main]

use std::io::Cursor;

use libfuzzer_sys::fuzz_target;
use tradux_core::Decoder;
use tradux_fonts::ttf::TtfDecoder;

fuzz_target!(|data: &[u8]| {
    let mut cursor = Cursor::new(data);
    let _ = TtfDecoder.decode(&mut cursor);
});
