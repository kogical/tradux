#![no_main]

use std::io::Cursor;

use libfuzzer_sys::fuzz_target;
use tradux_core::Decoder as _;
use tradux_niche::bencode::BencodeDecoder;

fuzz_target!(|data: &[u8]| {
    let _ = BencodeDecoder::new().decode(&mut Cursor::new(data));
});
