//! Smoke tests exercising `tradux-code` decoders on malformed and edge-case inputs.

#![cfg(feature = "all")]

use std::io::Cursor;

use tradux_code::WasmDecoder;
use tradux_code::WatDecoder;
use tradux_core::Decoder;

#[test]
fn fuzz_smoke_decoders_never_panic() {
    let inputs: &[&[u8]] = &[
        b"",
        b"\0",
        b"\0asm",
        b"\0asm\x01\x00\x00\x00",
        b"\0asm\x01\x00\x00\x00\x01\x00\xff\xff\xff\xff",
        b"(module",
        b"(module (func (result i32) i32.const 42))",
        b"\xff\xfe\xfd\x00\x01\x02",
        b";; comment only",
    ];

    for input in inputs {
        let _ = WatDecoder.decode(&mut Cursor::new(*input));
        let _ = WasmDecoder.decode(&mut Cursor::new(*input));
    }
}
