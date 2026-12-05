//! Round-trip and matrix tests for `tradux-code` (WAT and WASM).

#![cfg(feature = "all")]

use std::io::Cursor;

use tradux_code::WasmDecoder;
use tradux_code::WasmEncoder;
use tradux_code::WatDecoder;
use tradux_code::WatEncoder;
use tradux_code::register_all;
use tradux_core::Code;
use tradux_core::ConversionGraph;
use tradux_core::DataValue;
use tradux_core::Decoder;
use tradux_core::Encoder;
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::Media;
use tradux_core::Registry;
use tradux_test_harness::MatrixRunner;
use tradux_test_harness::RoundTripClass;
use tradux_test_harness::Sample;

const COMMENTED_WAT: &str = r#";; Simple adder module
(module
  (func (export "add") (param i32 i32) (result i32)
    local.get 0
    local.get 1
    i32.add)
)
"#;

fn build_graph() -> ConversionGraph {
    let mut registry = Registry::new();
    register_all(&mut registry);
    ConversionGraph::new(registry)
}

#[test]
fn round_trip_matrix_wat_and_wasm() {
    let graph = build_graph();

    // Generate canonical WASM and canonical WAT from the self-generated fixture.
    let mut wasm_bytes = Vec::new();
    let _ = graph
        .convert(
            &FormatId::new("wat"),
            &FormatId::new("wasm"),
            &mut Cursor::new(COMMENTED_WAT.as_bytes()),
            &mut wasm_bytes,
        )
        .expect("WAT to WASM conversion succeeds");

    let mut canonical_wat = Vec::new();
    let _ = graph
        .convert(
            &FormatId::new("wasm"),
            &FormatId::new("wat"),
            &mut Cursor::new(&wasm_bytes),
            &mut canonical_wat,
        )
        .expect("WASM to canonical WAT conversion succeeds");

    let samples = vec![
        Sample::new(
            "add_canonical",
            "wat",
            canonical_wat,
            "self-generated, MIT OR Apache-2.0",
        ),
        Sample::new(
            "add_commented",
            "wat",
            COMMENTED_WAT.as_bytes().to_vec(),
            "self-generated, MIT OR Apache-2.0",
        ),
        Sample::new(
            "add_binary",
            "wasm",
            wasm_bytes,
            "self-generated, MIT OR Apache-2.0",
        ),
    ];

    let targets = vec![FormatId::new("wat"), FormatId::new("wasm")];
    let runner = MatrixRunner::new(&graph);
    let report = runner.run_matrix(&samples, &targets);

    assert!(
        report.all_passed(),
        "matrix failures: {:?}",
        report.failures().collect::<Vec<_>>()
    );

    let baseline_md = include_str!("matrix_baseline.md");
    assert_eq!(report.to_markdown(), baseline_md);
    let baseline = tradux_test_harness::MatrixReport::parse_markdown(baseline_md)
        .expect("parse matrix baseline");
    report
        .check_against_baseline(&baseline)
        .expect("no matrix regressions");

    // Check specific expected classes.
    for entry in &report.entries {
        match (
            entry.from.as_str(),
            entry.via.as_str(),
            entry.sample.as_str(),
        ) {
            ("wasm", "wat" | "wasm", "add_binary")
            | ("wat", "wat" | "wasm", "add_canonical")
            | ("wat", "wat", "add_commented") => {
                assert_eq!(
                    entry.class,
                    RoundTripClass::ByteIdentical,
                    "expected ByteIdentical for {entry:?}"
                );
            }
            ("wat", "wasm", "add_commented") => {
                assert_eq!(
                    entry.class,
                    RoundTripClass::DeclaredLoss,
                    "expected DeclaredLoss for commented WAT via WASM: {entry:?}"
                );
            }
            _ => panic!("unexpected matrix entry: {entry:?}"),
        }
    }
}

#[test]
fn empty_module_round_trip() {
    let graph = build_graph();
    let empty_wasm: &[u8] = b"\0asm\x01\x00\x00\x00";

    let mut wat_out = Vec::new();
    let _ = graph
        .convert(
            &FormatId::new("wasm"),
            &FormatId::new("wat"),
            &mut Cursor::new(empty_wasm),
            &mut wat_out,
        )
        .expect("empty wasm -> wat");

    let mut wasm_out = Vec::new();
    let _ = graph
        .convert(
            &FormatId::new("wat"),
            &FormatId::new("wasm"),
            &mut Cursor::new(&wat_out),
            &mut wasm_out,
        )
        .expect("empty wat -> wasm");

    assert_eq!(wasm_out, empty_wasm);
}

#[test]
fn encode_from_source_only_and_binary_only() {
    let code_src = Media::code(Code::from_source("wat", "(module)"));
    let mut wasm_out = Vec::new();
    WasmEncoder
        .encode(&code_src, &mut wasm_out)
        .expect("WasmEncoder compiles WAT source");
    assert_eq!(wasm_out, b"\0asm\x01\x00\x00\x00");

    let code_bin = Media::code(Code::from_binary("wasm", wasm_out));
    let mut wat_out = Vec::new();
    WatEncoder
        .encode(&code_bin, &mut wat_out)
        .expect("WatEncoder disassembles WASM binary");
    let text = String::from_utf8(wat_out).expect("valid UTF-8");
    assert!(text.contains("(module"));
}

#[test]
fn error_handling() {
    assert!(matches!(
        WatDecoder.decode(&mut Cursor::new(b"\xff\xfe")),
        Err(Error::Decode { .. })
    ));
    assert!(matches!(
        WatDecoder.decode(&mut Cursor::new(b"(module (invalid))")),
        Err(Error::Decode { .. })
    ));
    assert!(matches!(
        WasmDecoder.decode(&mut Cursor::new(b"not wasm")),
        Err(Error::Decode { .. })
    ));
    assert!(matches!(
        WasmDecoder.decode(&mut Cursor::new(b"\0asm\x01\x00\x00\x00\x99\xff")),
        Err(Error::Decode { .. })
    ));

    let wrong_media = Media::data(DataValue::Null);
    assert!(matches!(
        WatEncoder.encode(&wrong_media, &mut Vec::new()),
        Err(Error::IncompatibleMedium { .. })
    ));
    assert!(matches!(
        WasmEncoder.encode(&wrong_media, &mut Vec::new()),
        Err(Error::IncompatibleMedium { .. })
    ));
}
