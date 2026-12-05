#![no_main]

use std::io::Cursor;

use libfuzzer_sys::fuzz_target;
use tradux_core::Decoder as _;

fuzz_target!(|data: &[u8]| {
    let _ = tradux_images::jpeg::JpegDecoder.decode(&mut Cursor::new(data));
});
