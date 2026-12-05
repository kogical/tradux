//! Full `A -> B -> A` round-trip matrix test across all M1 data formats.

#![cfg(feature = "all")]

use std::fs;
use std::io::Cursor;
use std::path::PathBuf;

use tradux_core::ConversionGraph;
use tradux_core::DataValue;
use tradux_core::Decoder as _;
use tradux_core::Encoder as _;
use tradux_core::FormatId;
use tradux_core::Media;
use tradux_core::Registry;
use tradux_data::bson::BsonEncoder;
use tradux_data::cbor::CborEncoder;
use tradux_data::msgpack::MsgpackEncoder;
use tradux_data::nbt::NbtEncoder;
use tradux_test_harness::MatrixReport;
use tradux_test_harness::MatrixRunner;
use tradux_test_harness::RoundTripClass;
use tradux_test_harness::Sample;

const ALL_FORMATS: &[&str] = &[
    "json", "yaml", "toml", "bson", "cbor", "msgpack", "csv", "plist", "nbt",
];

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures")
}

fn baseline_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("matrix_baseline.md")
}

fn build_graph() -> ConversionGraph {
    let mut registry = Registry::new();
    tradux_data::register_all(&mut registry);
    ConversionGraph::new(registry)
}

fn load_samples() -> Vec<Sample> {
    let dir = fixtures_dir();
    let files = [
        ("sample", "json", "sample.json"),
        ("sample", "yaml", "sample.yaml"),
        ("sample", "toml", "sample.toml"),
        ("sample", "bson", "sample.bson"),
        ("sample", "cbor", "sample.cbor"),
        ("sample", "msgpack", "sample.msgpack"),
        ("sample", "csv", "sample.csv"),
        ("sample", "plist", "sample.plist"),
        ("sample", "nbt", "sample.nbt"),
    ];

    files
        .into_iter()
        .map(|(name, fmt, filename)| {
            let path = dir.join(filename);
            let bytes = fs::read(&path)
                .unwrap_or_else(|err| panic!("failed to read fixture {}: {err}", path.display()));
            Sample::new(name, fmt, bytes, "self-generated, MIT OR Apache-2.0")
        })
        .collect()
}

fn all_targets() -> Vec<FormatId> {
    ALL_FORMATS.iter().map(|&id| FormatId::new(id)).collect()
}

#[test]
fn m1_data_round_trip_matrix_matches_baseline() {
    let graph = build_graph();
    let runner = MatrixRunner::new(&graph);
    let samples = load_samples();
    let targets = all_targets();

    let report = runner.run_matrix(&samples, &targets);
    assert_eq!(
        report.entries.len(),
        ALL_FORMATS.len() * ALL_FORMATS.len(),
        "expected full 9x9 matrix"
    );

    if !report.all_passed() {
        let failures: Vec<String> = report
            .failures()
            .map(|entry| {
                format!(
                    "{} -> {} -> {} ({}): {:?}",
                    entry.from, entry.via, entry.from, entry.sample, entry.detail
                )
            })
            .collect();
        panic!("matrix had failures:\n{}", failures.join("\n"));
    }

    let baseline_md =
        fs::read_to_string(baseline_path()).expect("committed tests/matrix_baseline.md must exist");
    let baseline = MatrixReport::parse_markdown(&baseline_md)
        .expect("committed matrix_baseline.md must parse cleanly");

    if let Err(regressions) = report.check_against_baseline(&baseline) {
        let formatted: Vec<String> = regressions.iter().map(ToString::to_string).collect();
        panic!("matrix regressions detected:\n{}", formatted.join("\n"));
    }

    // Verify self-round-trips (A -> A -> A) are ByteIdentical or FixedPoint.
    for entry in &report.entries {
        if entry.from == entry.via {
            assert!(
                matches!(
                    entry.class,
                    RoundTripClass::ByteIdentical | RoundTripClass::FixedPoint
                ),
                "self round-trip {} -> {} should be ByteIdentical or FixedPoint, got {}",
                entry.from,
                entry.via,
                entry.class
            );
        }
    }
}

#[test]
#[ignore = "run manually to regenerate binary fixtures and baseline report"]
fn regenerate_binary_fixtures_and_baseline() {
    let dir = fixtures_dir();
    let json_bytes = fs::read(dir.join("sample.json")).expect("read sample.json");
    let mut cursor = Cursor::new(json_bytes.as_slice());
    let media = tradux_data::json::JsonDecoder
        .decode(&mut cursor)
        .expect("decode sample.json");

    let mut bson_out = Vec::new();
    BsonEncoder
        .encode(&media, &mut bson_out)
        .expect("encode sample.bson");
    fs::write(dir.join("sample.bson"), &bson_out).expect("write sample.bson");

    let mut cbor_out = Vec::new();
    CborEncoder
        .encode(&media, &mut cbor_out)
        .expect("encode sample.cbor");
    fs::write(dir.join("sample.cbor"), &cbor_out).expect("write sample.cbor");

    let mut msgpack_out = Vec::new();
    MsgpackEncoder
        .encode(&media, &mut msgpack_out)
        .expect("encode sample.msgpack");
    fs::write(dir.join("sample.msgpack"), &msgpack_out).expect("write sample.msgpack");

    let nbt_media = Media::data(DataValue::Map(vec![
        (
            DataValue::String("name".to_owned()),
            DataValue::String("tradux".to_owned()),
        ),
        (DataValue::String("version".to_owned()), DataValue::Int(1)),
        (
            DataValue::String("pi".to_owned()),
            #[expect(
                clippy::approx_constant,
                reason = "matches decimal literal in sample fixtures"
            )]
            DataValue::Float(3.14159),
        ),
        (
            DataValue::String("tags".to_owned()),
            DataValue::Array(vec![
                DataValue::String("rust".to_owned()),
                DataValue::String("wasm".to_owned()),
                DataValue::String("data".to_owned()),
            ]),
        ),
        (
            DataValue::String("meta".to_owned()),
            DataValue::Map(vec![
                (
                    DataValue::String("author".to_owned()),
                    DataValue::String("tradux".to_owned()),
                ),
                (DataValue::String("year".to_owned()), DataValue::Int(2026)),
            ]),
        ),
    ]));
    let mut nbt_out = Vec::new();
    NbtEncoder
        .encode(&nbt_media, &mut nbt_out)
        .expect("encode sample.nbt");
    fs::write(dir.join("sample.nbt"), &nbt_out).expect("write sample.nbt");

    let graph = build_graph();
    let runner = MatrixRunner::new(&graph);
    let report = runner.run_matrix(&load_samples(), &all_targets());
    fs::write(baseline_path(), report.to_markdown()).expect("write matrix_baseline.md");
}
