//! Fuzz-style malformed-input smoke tests ensuring no decoder panics on
//! truncated, corrupt, or adversarial byte sequences.

#![cfg(feature = "all")]

use std::io::Cursor;

use tradux_core::Decoder;
use tradux_data::bson::BsonDecoder;
use tradux_data::cbor::CborDecoder;
use tradux_data::csv::CsvDecoder;
use tradux_data::json::JsonDecoder;
use tradux_data::msgpack::MsgpackDecoder;
use tradux_data::nbt::NbtDecoder;
use tradux_data::plist::PlistDecoder;
use tradux_data::toml::TomlDecoder;
use tradux_data::yaml::YamlDecoder;

const ADVERSARIAL_INPUTS: &[&[u8]] = &[
    b"",
    b"\x00",
    b"\xff\xfe\xfd\xfc",
    b"{",
    b"[1, 2, ",
    b"\"unterminated",
    b"a: [1, 2\n  b: *missing_alias",
    b"[table\nkey = ",
    b"\x05\x00\x00\x00\x00",
    b"\xff\xff\xff\xff\x00",
    b"\xbf\x61a",
    b"\xde\xff\xff",
    b"\"unclosed,quote\n1,2",
    b"<?xml version=\"1.0\"?><plist><dict><key>a</key>",
    b"bplist00\xff\xff\xff",
    b"\x0a\x00\x00\x08\xff\xff",
    b"\x0a\x00\x00\x09\x0a\x00\x00\x00\x05",
];

#[test]
fn decoders_never_panic_on_malformed_inputs() {
    let decoders: [&dyn Decoder; 9] = [
        &JsonDecoder,
        &YamlDecoder,
        &TomlDecoder,
        &BsonDecoder,
        &CborDecoder,
        &MsgpackDecoder,
        &CsvDecoder,
        &PlistDecoder,
        &NbtDecoder,
    ];

    for decoder in decoders {
        for input in ADVERSARIAL_INPUTS {
            let mut cursor = Cursor::new(*input);
            let _ = decoder.decode(&mut cursor);
        }
    }
}
