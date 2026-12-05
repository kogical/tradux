//! Round-trip `A -> B -> A` matrix, metadata, and fuzz-smoke tests for `tradux-fonts`.
#![cfg(feature = "all")]

use std::io::Cursor;

use tradux_core::ConversionGraph;
use tradux_core::Decoder;
use tradux_core::Encoder;
use tradux_core::FontFormat;
use tradux_core::FormatId;
use tradux_core::Media;
use tradux_core::Registry;
use tradux_fonts::bdf::BdfDecoder;
use tradux_fonts::otf::OtfDecoder;
use tradux_fonts::register_all;
use tradux_fonts::ttf::TtfDecoder;
use tradux_fonts::ttf::TtfEncoder;
use tradux_fonts::woff::WoffDecoder;
use tradux_fonts::woff::WoffEncoder;
use tradux_fonts::woff2::Woff2Decoder;
use tradux_fonts::woff2::Woff2Encoder;
use tradux_test_harness::MatrixReport;
use tradux_test_harness::MatrixRunner;
use tradux_test_harness::RoundTripClass;
use tradux_test_harness::Sample;

const MINIMAL_BDF: &str = "\
STARTFONT 2.1
FONT -Tradux-PixelSans-Regular-R-Normal--16-160-75-75-C-80-ISO10646-1
SIZE 16 75 75
FONTBOUNDINGBOX 8 16 0 -3
STARTPROPERTIES 4
FAMILY_NAME \"PixelSans\"
WEIGHT_NAME \"Regular\"
FONT_ASCENT 13
FONT_DESCENT 3
ENDPROPERTIES
CHARS 3
STARTCHAR space
ENCODING 32
SWIDTH 500 0
DWIDTH 8 0
BBX 0 0 0 0
BITMAP
ENDCHAR
STARTCHAR A
ENCODING 65
SWIDTH 500 0
DWIDTH 8 0
BBX 6 8 1 0
BITMAP
3C
66
66
7E
66
66
66
00
ENDCHAR
STARTCHAR B
ENCODING 66
SWIDTH 500 0
DWIDTH 8 0
BBX 6 8 1 0
BITMAP
7C
66
66
7C
66
66
7C
00
ENDCHAR
ENDFONT
";

struct FontFixtures {
    ttf: Vec<u8>,
    otf: Vec<u8>,
    woff_one: Vec<u8>,
    woff_two: Vec<u8>,
    bdf: Vec<u8>,
}

fn build_fixtures() -> FontFixtures {
    // 1. Minimal BDF fixture (self-generated, MIT OR Apache-2.0).
    let bdf = MINIMAL_BDF.as_bytes().to_vec();

    // 2. Self-generated valid minimal SFNT/TTF fixture (with valid table checksums and head checkSumAdjustment).
    let mut cursor = Cursor::new(&bdf);
    let media = BdfDecoder
        .decode(&mut cursor)
        .expect("minimal BDF fixture must decode");

    let mut ttf = Vec::new();
    TtfEncoder
        .encode(&media, &mut ttf)
        .expect("TTF encode must succeed");

    // 3. OpenType SFNT fixture.
    let otf = ttf.clone();

    // 4. WOFF 1.0 fixture.
    let mut woff_one = Vec::new();
    WoffEncoder
        .encode(&media, &mut woff_one)
        .expect("WOFF 1.0 encode must succeed");

    // 5. WOFF 2.0 fixture.
    let mut woff_two = Vec::new();
    Woff2Encoder
        .encode(&media, &mut woff_two)
        .expect("WOFF 2.0 encode must succeed");

    FontFixtures {
        ttf,
        otf,
        woff_one,
        woff_two,
        bdf,
    }
}

#[test]
fn font_metadata_extraction_across_all_formats() {
    let fixtures = build_fixtures();

    let cases: [(&dyn Decoder, &[u8], Option<FontFormat>); 5] = [
        (&TtfDecoder, &fixtures.ttf, Some(FontFormat::TrueType)),
        (&OtfDecoder, &fixtures.otf, Some(FontFormat::OpenType)),
        (&WoffDecoder, &fixtures.woff_one, Some(FontFormat::Woff)),
        (&Woff2Decoder, &fixtures.woff_two, Some(FontFormat::Woff2)),
        (&BdfDecoder, &fixtures.bdf, None),
    ];

    for (decoder, bytes, expected_hint) in cases {
        let mut cursor = Cursor::new(bytes);
        let media = decoder
            .decode(&mut cursor)
            .expect("fixture decode must succeed");
        let Media::Font { font, .. } = media else {
            panic!("expected Media::Font");
        };
        assert_eq!(font.family.as_deref(), Some("PixelSans"));
        assert_eq!(font.subfamily.as_deref(), Some("Regular"));
        assert_eq!(font.units_per_em, Some(992));
        assert_eq!(font.glyph_count, Some(4));
        assert_eq!(font.format_hint, expected_hint);
        assert_ne!(font.raw_sfnt.len(), 0);
    }
}

#[test]
fn registry_and_format_info_lookup() {
    let mut registry = Registry::new();
    register_all(&mut registry);

    assert_eq!(
        registry.format_by_extension("ttf").map(|f| f.id.as_str()),
        Some("ttf")
    );
    assert_eq!(
        registry.format_by_extension("otf").map(|f| f.id.as_str()),
        Some("otf")
    );
    assert_eq!(
        registry.format_by_extension("woff").map(|f| f.id.as_str()),
        Some("woff")
    );
    assert_eq!(
        registry.format_by_extension("woff2").map(|f| f.id.as_str()),
        Some("woff2")
    );
    assert_eq!(
        registry.format_by_extension("bdf").map(|f| f.id.as_str()),
        Some("bdf")
    );

    assert_eq!(
        registry.format_by_mime("font/ttf").map(|f| f.id.as_str()),
        Some("ttf")
    );
    assert_eq!(
        registry.format_by_mime("font/otf").map(|f| f.id.as_str()),
        Some("otf")
    );
    assert_eq!(
        registry.format_by_mime("font/woff").map(|f| f.id.as_str()),
        Some("woff")
    );
    assert_eq!(
        registry.format_by_mime("font/woff2").map(|f| f.id.as_str()),
        Some("woff2")
    );
    assert_eq!(
        registry
            .format_by_mime("application/x-font-bdf")
            .map(|f| f.id.as_str()),
        Some("bdf")
    );
}

#[test]
fn round_trip_matrix_all_font_formats() {
    let fixtures = build_fixtures();

    let mut registry = Registry::new();
    register_all(&mut registry);
    let graph = ConversionGraph::new(registry);
    let runner = MatrixRunner::new(&graph);

    let samples = vec![
        Sample::new(
            "minimal_ttf",
            "ttf",
            fixtures.ttf,
            "self-generated, MIT OR Apache-2.0",
        ),
        Sample::new(
            "minimal_otf",
            "otf",
            fixtures.otf,
            "self-generated, MIT OR Apache-2.0",
        ),
        Sample::new(
            "minimal_woff",
            "woff",
            fixtures.woff_one,
            "self-generated, MIT OR Apache-2.0",
        ),
        Sample::new(
            "minimal_woff2",
            "woff2",
            fixtures.woff_two,
            "self-generated, MIT OR Apache-2.0",
        ),
        Sample::new(
            "minimal_bdf",
            "bdf",
            fixtures.bdf,
            "self-generated, MIT OR Apache-2.0",
        ),
    ];

    let targets: Vec<FormatId> = ["ttf", "otf", "woff", "woff2", "bdf"]
        .into_iter()
        .map(FormatId::new)
        .collect();

    let report = runner.run_matrix(&samples, &targets);
    assert_eq!(report.entries.len(), 25);

    let failures: Vec<_> = report.failures().collect();
    assert!(failures.is_empty(), "matrix had failures:\n{failures:#?}");

    let baseline = MatrixReport::parse_markdown(include_str!("matrix_baseline.md"))
        .expect("committed matrix_baseline.md must parse");
    report
        .check_against_baseline(&baseline)
        .expect("matrix must not regress against committed baseline");

    // Verify all 16 lossless SFNT/WOFF1/WOFF2 pairs achieve ByteIdentical.
    for entry in &report.entries {
        if matches!(entry.from.as_str(), "ttf" | "otf" | "woff" | "woff2")
            && matches!(entry.via.as_str(), "ttf" | "otf" | "woff" | "woff2")
        {
            assert_eq!(
                entry.class,
                RoundTripClass::ByteIdentical,
                "expected byte-identical for {} -> {} -> {}, got {:?}",
                entry.from,
                entry.via,
                entry.from,
                entry.class
            );
        }
    }
}

#[test]
fn fuzz_smoke_decoders_never_panic() {
    let fixtures = build_fixtures();

    let mut inputs: Vec<Vec<u8>> = vec![
        Vec::new(),
        vec![0u8],
        vec![0u8; 4],
        vec![0u8; 12],
        vec![0xFFu8; 64],
        b"not a font at all".to_vec(),
        b"wOFF".to_vec(),
        b"wOF2".to_vec(),
        b"OTTO\x00\x01\x00\x00\x00\x00\x00\x00".to_vec(),
        b"STARTFONT 2.1\n".to_vec(),
        b"STARTFONT 2.1\nSTARTCHAR A\nBBX 9999 9999 0 0\nBITMAP\nZZ\nENDCHAR\nENDFONT\n".to_vec(),
    ];

    // Add truncated and bit-flipped variants of every valid fixture.
    for fixture in [
        &fixtures.ttf,
        &fixtures.otf,
        &fixtures.woff_one,
        &fixtures.woff_two,
        &fixtures.bdf,
    ] {
        for cut in [1usize, 4, 12, 44, fixture.len() / 2] {
            if cut < fixture.len() {
                inputs.push(fixture[..cut].to_vec());
            }
        }
        let mut flipped = fixture.clone();
        if let Some(b) = flipped.get_mut(8) {
            *b ^= 0xFF;
        }
        inputs.push(flipped);
    }

    let decoders: [&dyn Decoder; 5] = [
        &TtfDecoder,
        &OtfDecoder,
        &WoffDecoder,
        &Woff2Decoder,
        &BdfDecoder,
    ];

    for decoder in decoders {
        for input in &inputs {
            let mut cursor = Cursor::new(input.as_slice());
            let _ = decoder.decode(&mut cursor);
        }
    }
}
