//! Differential tests against public specification wire vectors and edge-case
//! behaviour across all M1 data formats.

#![cfg(feature = "all")]

use std::io::Cursor;

use tradux_core::DataValue;
use tradux_core::Decoder as _;
use tradux_core::Encoder as _;
use tradux_core::Error;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::Metadata;
use tradux_data::bson::BsonDecoder;
use tradux_data::bson::BsonEncoder;
use tradux_data::cbor::CborDecoder;
use tradux_data::cbor::CborEncoder;
use tradux_data::csv::CsvDecoder;
use tradux_data::csv::CsvEncoder;
use tradux_data::json::JsonDecoder;
use tradux_data::json::JsonEncoder;
use tradux_data::msgpack::MsgpackDecoder;
use tradux_data::msgpack::MsgpackEncoder;
use tradux_data::nbt::NbtDecoder;
use tradux_data::nbt::NbtEncoder;
use tradux_data::plist::PlistDecoder;
use tradux_data::plist::PlistEncoder;
use tradux_data::toml::TomlDecoder;
use tradux_data::toml::TomlEncoder;
use tradux_data::yaml::YamlDecoder;
use tradux_data::yaml::YamlEncoder;

#[test]
fn cbor_rfc8949_appendix_a_vectors() {
    // RFC 8949 Appendix A: {"a": 1, "b": [2, 3]} -> a2 61 61 01 61 62 82 02 03
    let wire: &[u8] = &[0xa2, 0x61, 0x61, 0x01, 0x61, 0x62, 0x82, 0x02, 0x03];
    let mut cursor = Cursor::new(wire);
    let media = CborDecoder.decode(&mut cursor).expect("decode CBOR vector");
    let expected = Media::data(DataValue::Map(vec![
        (DataValue::String("a".to_owned()), DataValue::Int(1)),
        (
            DataValue::String("b".to_owned()),
            DataValue::Array(vec![DataValue::Int(2), DataValue::Int(3)]),
        ),
    ]));
    assert_eq!(media, expected);

    let mut encoded = Vec::new();
    CborEncoder
        .encode(&media, &mut encoded)
        .expect("encode CBOR vector");
    assert_eq!(encoded, wire);
}

#[test]
fn msgpack_spec_wire_vector() {
    // MessagePack spec example: {"compact": true, "schema": 0}
    // 0x82 (fixmap 2)
    // 0xa7 "compact" 0xc3 (true)
    // 0xa6 "schema"  0x00 (0)
    let wire: &[u8] = &[
        0x82, 0xa7, b'c', b'o', b'm', b'p', b'a', b'c', b't', 0xc3, 0xa6, b's', b'c', b'h', b'e',
        b'm', b'a', 0x00,
    ];
    let mut cursor = Cursor::new(wire);
    let media = MsgpackDecoder
        .decode(&mut cursor)
        .expect("decode MessagePack vector");
    let expected = Media::data(DataValue::Map(vec![
        (
            DataValue::String("compact".to_owned()),
            DataValue::Bool(true),
        ),
        (DataValue::String("schema".to_owned()), DataValue::Int(0)),
    ]));
    assert_eq!(media, expected);

    let mut encoded = Vec::new();
    MsgpackEncoder
        .encode(&media, &mut encoded)
        .expect("encode MessagePack vector");
    assert_eq!(encoded, wire);
}

#[test]
fn bson_spec_hello_world_wire_vector() {
    // BSON Spec v1.1 example: {"hello": "world"}
    // \x16\x00\x00\x00 (length 22)
    // \x02 hello\x00 \x06\x00\x00\x00 world\x00
    // \x00 (document terminator)
    let wire: &[u8] = b"\x16\x00\x00\x00\x02hello\x00\x06\x00\x00\x00world\x00\x00";
    let mut cursor = Cursor::new(wire);
    let media = BsonDecoder.decode(&mut cursor).expect("decode BSON vector");
    let expected = Media::data(DataValue::Map(vec![(
        DataValue::String("hello".to_owned()),
        DataValue::String("world".to_owned()),
    )]));
    assert_eq!(media, expected);

    let mut encoded = Vec::new();
    BsonEncoder
        .encode(&media, &mut encoded)
        .expect("encode BSON vector");
    assert_eq!(encoded, wire);
}

#[test]
fn nbt_spec_hello_world_wire_vector() {
    // Minecraft NBT spec example: root compound "" containing TAG_String "name" = "Bananrama"
    // 0x0a (TAG_Compound), 0x00 0x00 (empty root name)
    //   0x08 (TAG_String), 0x00 0x04 "name", 0x00 0x09 "Bananrama"
    // 0x00 (TAG_End)
    let mut wire = Vec::new();
    wire.extend_from_slice(&[0x0a, 0x00, 0x00]);
    wire.extend_from_slice(&[0x08, 0x00, 0x04]);
    wire.extend_from_slice(b"name");
    wire.extend_from_slice(&[0x00, 0x09]);
    wire.extend_from_slice(b"Bananrama");
    wire.push(0x00);

    let mut cursor = Cursor::new(wire.as_slice());
    let media = NbtDecoder.decode(&mut cursor).expect("decode NBT vector");
    let expected = Media::data(DataValue::Map(vec![(
        DataValue::String("name".to_owned()),
        DataValue::String("Bananrama".to_owned()),
    )]));
    assert_eq!(media, expected);

    let mut encoded = Vec::new();
    NbtEncoder
        .encode(&media, &mut encoded)
        .expect("encode NBT vector");
    assert_eq!(encoded, wire);
}

#[test]
fn csv_rfc4180_quoted_fields_and_commas() {
    let input = b"id,note\n1,\"hello, world\"\n2,\"quoted \"\"text\"\"\"\n";
    let mut cursor = Cursor::new(input.as_slice());
    let media = CsvDecoder.decode(&mut cursor).expect("decode CSV");
    let expected = Media::data(DataValue::Array(vec![
        DataValue::Map(vec![
            (
                DataValue::String("id".to_owned()),
                DataValue::String("1".to_owned()),
            ),
            (
                DataValue::String("note".to_owned()),
                DataValue::String("hello, world".to_owned()),
            ),
        ]),
        DataValue::Map(vec![
            (
                DataValue::String("id".to_owned()),
                DataValue::String("2".to_owned()),
            ),
            (
                DataValue::String("note".to_owned()),
                DataValue::String("quoted \"text\"".to_owned()),
            ),
        ]),
    ]));
    assert_eq!(media, expected);
    assert!(CsvEncoder.lossiness(&media).is_lossless());

    let mut out = Vec::new();
    CsvEncoder.encode(&media, &mut out).expect("encode CSV");
    assert_eq!(out, input);
}

#[test]
fn non_string_keys_preserved_in_cbor_msgpack_yaml_and_declared_lossy_in_json() {
    let value = Media::data(DataValue::Map(vec![
        (DataValue::Int(1), DataValue::String("one".to_owned())),
        (DataValue::Bool(true), DataValue::String("yes".to_owned())),
    ]));

    // CBOR preserves arbitrary keys losslessly.
    assert!(CborEncoder.lossiness(&value).is_lossless());
    let mut cbor_bytes = Vec::new();
    CborEncoder
        .encode(&value, &mut cbor_bytes)
        .expect("encode cbor");
    assert_eq!(
        CborDecoder
            .decode(&mut Cursor::new(cbor_bytes.as_slice()))
            .expect("decode cbor"),
        value
    );

    // MessagePack preserves arbitrary keys losslessly.
    assert!(MsgpackEncoder.lossiness(&value).is_lossless());
    let mut mp_bytes = Vec::new();
    MsgpackEncoder
        .encode(&value, &mut mp_bytes)
        .expect("encode msgpack");
    assert_eq!(
        MsgpackDecoder
            .decode(&mut Cursor::new(mp_bytes.as_slice()))
            .expect("decode msgpack"),
        value
    );

    // YAML preserves arbitrary keys losslessly.
    assert!(YamlEncoder.lossiness(&value).is_lossless());
    let mut yaml_bytes = Vec::new();
    YamlEncoder
        .encode(&value, &mut yaml_bytes)
        .expect("encode yaml");
    assert_eq!(
        YamlDecoder
            .decode(&mut Cursor::new(yaml_bytes.as_slice()))
            .expect("decode yaml"),
        value
    );

    // JSON declares lossiness for non-string keys and still encodes cleanly.
    assert!(!JsonEncoder.lossiness(&value).is_lossless());
    let mut json_bytes = Vec::new();
    JsonEncoder
        .encode(&value, &mut json_bytes)
        .expect("encode json");
    let decoded_json = JsonDecoder
        .decode(&mut Cursor::new(json_bytes.as_slice()))
        .expect("decode json");
    assert_eq!(
        decoded_json,
        Media::data(DataValue::Map(vec![
            (
                DataValue::String("1".to_owned()),
                DataValue::String("one".to_owned()),
            ),
            (
                DataValue::String("true".to_owned()),
                DataValue::String("yes".to_owned()),
            ),
        ]))
    );
}

#[test]
fn binary_bytes_preserved_across_binary_formats_and_declared_lossy_in_text() {
    let value = Media::data(DataValue::Map(vec![(
        DataValue::String("payload".to_owned()),
        DataValue::Bytes(vec![0x00, 0x7f, 0x80, 0xff]),
    )]));

    for (enc, dec) in [
        (
            &BsonEncoder as &dyn tradux_core::Encoder,
            &BsonDecoder as &dyn tradux_core::Decoder,
        ),
        (&CborEncoder, &CborDecoder),
        (&MsgpackEncoder, &MsgpackDecoder),
        (&PlistEncoder, &PlistDecoder),
    ] {
        assert!(enc.lossiness(&value).is_lossless());
        let mut buf = Vec::new();
        enc.encode(&value, &mut buf).expect("encode binary");
        let rt = dec
            .decode(&mut Cursor::new(buf.as_slice()))
            .expect("decode binary");
        assert_eq!(rt, value);
    }

    assert!(!JsonEncoder.lossiness(&value).is_lossless());
    assert!(!YamlEncoder.lossiness(&value).is_lossless());
    assert!(!TomlEncoder.lossiness(&value).is_lossless());
}

#[test]
fn nbt_heterogeneous_list_declares_lossiness_and_encodes_cleanly() {
    let value = Media::data(DataValue::Map(vec![(
        DataValue::String("mixed".to_owned()),
        DataValue::Array(vec![DataValue::Int(1), DataValue::String("two".to_owned())]),
    )]));

    assert!(!NbtEncoder.lossiness(&value).is_lossless());
    let mut buf = Vec::new();
    NbtEncoder.encode(&value, &mut buf).expect("encode NBT");
    let decoded = NbtDecoder
        .decode(&mut Cursor::new(buf.as_slice()))
        .expect("decode NBT");
    assert!(matches!(decoded, Media::Data { .. }));
}

#[test]
fn non_map_root_wrapping_declares_lossiness_for_toml_bson_nbt() {
    let value = Media::data(DataValue::Array(vec![DataValue::Int(1), DataValue::Int(2)]));

    for (enc, dec) in [
        (
            &TomlEncoder as &dyn tradux_core::Encoder,
            &TomlDecoder as &dyn tradux_core::Decoder,
        ),
        (&BsonEncoder, &BsonDecoder),
        (&NbtEncoder, &NbtDecoder),
    ] {
        assert!(!enc.lossiness(&value).is_lossless());
        let mut buf = Vec::new();
        enc.encode(&value, &mut buf).expect("encode wrapped root");
        let decoded = dec
            .decode(&mut Cursor::new(buf.as_slice()))
            .expect("decode wrapped root");
        assert_eq!(
            decoded,
            Media::data(DataValue::Map(vec![(
                DataValue::String("root".to_owned()),
                DataValue::Array(vec![DataValue::Int(1), DataValue::Int(2)]),
            )]))
        );
    }
}

#[test]
fn incompatible_medium_returns_error() {
    let opaque = Media::Opaque {
        medium: "custom",
        payload: vec![1, 2, 3],
        metadata: Metadata::new(),
    };
    let encoders: [&dyn tradux_core::Encoder; 9] = [
        &JsonEncoder,
        &YamlEncoder,
        &TomlEncoder,
        &BsonEncoder,
        &CborEncoder,
        &MsgpackEncoder,
        &CsvEncoder,
        &PlistEncoder,
        &NbtEncoder,
    ];
    for enc in encoders {
        let mut out = Vec::new();
        let err = enc
            .encode(&opaque, &mut out)
            .expect_err("opaque medium must fail");
        assert!(
            matches!(
                err,
                Error::IncompatibleMedium {
                    expected: Medium::Data,
                    actual: Medium::Other("custom")
                }
            ),
            "unexpected error for {}: {err}",
            enc.format().id
        );
    }
}
