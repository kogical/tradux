#![no_main]

use std::io::Cursor;

use libfuzzer_sys::fuzz_target;
use tradux_code::WasmDecoder;
use tradux_core::Decoder;

fuzz_target!(|data: &[u8]| {
    let _ = WasmDecoder.decode(&mut Cursor::new(data));
});
