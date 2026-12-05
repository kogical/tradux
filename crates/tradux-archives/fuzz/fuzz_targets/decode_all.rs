#![no_main]

use std::io::Cursor;

use libfuzzer_sys::fuzz_target;
use tradux_archives::register_all;
use tradux_core::Registry;

fuzz_target!(|data: &[u8]| {
    let mut registry = Registry::new();
    register_all(&mut registry);
    for decoder in registry.decoders() {
        let mut cursor = Cursor::new(data);
        let _ = decoder.decode(&mut cursor);
    }
});
