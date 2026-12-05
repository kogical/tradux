#![no_main]

use std::io::Cursor;

use libfuzzer_sys::fuzz_target;
use tradux_audio::MidiDecoder;
use tradux_core::Decoder;

fuzz_target!(|data: &[u8]| {
    let mut cursor = Cursor::new(data);
    let _ = MidiDecoder::new().decode(&mut cursor);
});
