//! Round-trip `A -> B -> A` matrix tests, format edge-case tests, and decoder
//! fuzz-smoke tests for `tradux-niche`.

#![cfg(feature = "all")]

use std::io::Cursor;

use tradux_core::ChannelLayout;
use tradux_core::Code;
use tradux_core::ConversionGraph;
use tradux_core::DataValue;
use tradux_core::Decoder as _;
use tradux_core::Encoder as _;
use tradux_core::FormatId;
use tradux_core::Image;
use tradux_core::ImageFrame;
use tradux_core::Media;
use tradux_core::Mesh;
use tradux_core::Mesh3d;
use tradux_core::PixelData;
use tradux_core::Registry;
use tradux_niche::bencode::BencodeDecoder;
use tradux_niche::bencode::BencodeEncoder;
use tradux_niche::dotenv::DotenvDecoder;
use tradux_niche::dotenv::DotenvEncoder;
use tradux_niche::ihex::IhexDecoder;
use tradux_niche::ihex::IhexEncoder;
use tradux_niche::ini::IniDecoder;
use tradux_niche::ini::IniEncoder;
use tradux_niche::properties::PropertiesDecoder;
use tradux_niche::properties::PropertiesEncoder;
use tradux_niche::sexp::SexpDecoder;
use tradux_niche::srec::SrecDecoder;
use tradux_niche::srec::SrecEncoder;
use tradux_niche::vox::VoxDecoder;
use tradux_niche::vox::VoxEncoder;
use tradux_niche::xbm::XbmDecoder;
use tradux_niche::xbm::XbmEncoder;
use tradux_test_harness::MatrixRunner;
use tradux_test_harness::RoundTripClass;
use tradux_test_harness::Sample;

const PROVENANCE: &str = "self-generated, MIT OR Apache-2.0";

fn sample_vox_bytes() -> Vec<u8> {
    let voxels: &[(u8, u8, u8, u8)] = &[(0, 0, 0, 1), (1, 0, 0, 1), (0, 1, 0, 2), (0, 0, 1, 2)];
    let mut children = Vec::new();
    // SIZE (2x2x2)
    children.extend_from_slice(b"SIZE");
    children.extend_from_slice(&12_u32.to_le_bytes());
    children.extend_from_slice(&0_u32.to_le_bytes());
    children.extend_from_slice(&2_u32.to_le_bytes());
    children.extend_from_slice(&2_u32.to_le_bytes());
    children.extend_from_slice(&2_u32.to_le_bytes());

    // XYZI
    let count = u32::try_from(voxels.len()).expect("fits in u32");
    children.extend_from_slice(b"XYZI");
    children.extend_from_slice(&(4 + count * 4).to_le_bytes());
    children.extend_from_slice(&0_u32.to_le_bytes());
    children.extend_from_slice(&count.to_le_bytes());
    for &(x, y, z, c) in voxels {
        children.extend_from_slice(&[x, y, z, c]);
    }

    // RGBA (color 1 = red, color 2 = blue)
    children.extend_from_slice(b"RGBA");
    children.extend_from_slice(&1024_u32.to_le_bytes());
    children.extend_from_slice(&0_u32.to_le_bytes());
    children.extend_from_slice(&[255, 0, 0, 255]);
    children.extend_from_slice(&[0, 128, 255, 255]);
    children.resize(children.len() + 254 * 4, 0);

    let mut out = Vec::new();
    out.extend_from_slice(b"VOX ");
    out.extend_from_slice(&150_u32.to_le_bytes());
    out.extend_from_slice(b"MAIN");
    out.extend_from_slice(&0_u32.to_le_bytes());
    out.extend_from_slice(
        &u32::try_from(children.len())
            .expect("fits in u32")
            .to_le_bytes(),
    );
    out.extend_from_slice(&children);
    out
}

fn sample_ini_bytes() -> Vec<u8> {
    b"app = tradux\nversion = 1\n\n[database]\nhost = localhost\nport = 5432\n\n[server]\nworkers = 4\n"
        .to_vec()
}

fn sample_properties_bytes() -> Vec<u8> {
    b"app.name=tradux\napp.greeting=hello\\nworld\napp.path=C:\\\\tmp\n".to_vec()
}

fn sample_dotenv_bytes() -> Vec<u8> {
    b"APP_ENV=production\nAPP_GREETING=\"hello world\"\nAPP_PORT=8080\n".to_vec()
}

fn sample_bencode_bytes() -> Vec<u8> {
    b"d4:info5:hello4:listli1ei2e2:oke6:numberi42ee".to_vec()
}

fn sample_sexp_bytes() -> Vec<u8> {
    b"(#map (\"flag\" #t) (\"nothing\" nil) (\"count\" 42) (\"ratio\" 3.5) (\"raw\" #u8(1 2 255)) (\"items\" (\"a\" \"b\")))\n"
        .to_vec()
}

fn sample_xbm_bytes() -> Vec<u8> {
    b"#define image_width 8\n#define image_height 4\nstatic unsigned char image_bits[] = {\n   0xaa, 0x55, 0xf0, 0x0f\n};\n"
        .to_vec()
}

fn sample_ihex_bytes() -> Vec<u8> {
    // 16 bytes: 0x00..=0x0F at 0x0000, then 4 bytes: DE AD BE EF at 0x0010.
    let payload: Vec<u8> = (0_u8..16).chain([0xDE, 0xAD, 0xBE, 0xEF]).collect();
    let media = Media::code(Code::from_binary("ihex", payload));
    let mut buf = Vec::new();
    IhexEncoder::new().encode(&media, &mut buf).ok();
    buf
}

fn sample_srec_bytes() -> Vec<u8> {
    let payload: Vec<u8> = (0_u8..16).chain([0xCA, 0xFE, 0xBA, 0xBE]).collect();
    let media = Media::code(Code::from_binary("srec", payload));
    let mut buf = Vec::new();
    SrecEncoder::new().encode(&media, &mut buf).ok();
    buf
}

fn build_graph() -> ConversionGraph {
    let mut registry = Registry::new();
    tradux_niche::register_all(&mut registry);
    ConversionGraph::new(registry)
}

#[test]
fn round_trip_matrix_all_niche_formats() {
    let graph = build_graph();
    let runner = MatrixRunner::new(&graph);

    let samples = vec![
        Sample::new("tiny-l-shape", "vox", sample_vox_bytes(), PROVENANCE),
        Sample::new("basic-config", "ini", sample_ini_bytes(), PROVENANCE),
        Sample::new(
            "java-props",
            "properties",
            sample_properties_bytes(),
            PROVENANCE,
        ),
        Sample::new("env-vars", "dotenv", sample_dotenv_bytes(), PROVENANCE),
        Sample::new(
            "torrent-dict",
            "bencode",
            sample_bencode_bytes(),
            PROVENANCE,
        ),
        Sample::new("rich-sexp", "sexp", sample_sexp_bytes(), PROVENANCE),
        Sample::new("checker-8x4", "xbm", sample_xbm_bytes(), PROVENANCE),
        Sample::new("firmware-20b", "ihex", sample_ihex_bytes(), PROVENANCE),
        Sample::new("firmware-20b", "srec", sample_srec_bytes(), PROVENANCE),
    ];

    let targets: Vec<FormatId> = [
        "vox",
        "ini",
        "properties",
        "dotenv",
        "bencode",
        "sexp",
        "xbm",
        "ihex",
        "srec",
    ]
    .into_iter()
    .map(FormatId::new)
    .collect();

    let report = runner.run_matrix(&samples, &targets);
    assert!(!report.entries.is_empty(), "matrix should have entries");

    if let Some(failure) = report.failures().next() {
        panic!(
            "matrix failure: {} -> {} -> {} ({}): {:?}",
            failure.from, failure.via, failure.from, failure.sample, failure.detail
        );
    }
    assert!(report.all_passed());

    let find = |from: &str, via: &str| {
        report
            .entries
            .iter()
            .find(|e| e.from.as_str() == from && e.via.as_str() == via)
            .map(|e| e.class)
    };

    // Lossless firmware cross-format round-trips must be ByteIdentical.
    assert_eq!(find("ihex", "srec"), Some(RoundTripClass::ByteIdentical));
    assert_eq!(find("srec", "ihex"), Some(RoundTripClass::ByteIdentical));

    // Self round-trips on canonical fixtures must be ByteIdentical.
    assert_eq!(find("xbm", "xbm"), Some(RoundTripClass::ByteIdentical));
    assert_eq!(find("sexp", "sexp"), Some(RoundTripClass::ByteIdentical));
    assert_eq!(
        find("bencode", "bencode"),
        Some(RoundTripClass::ByteIdentical)
    );
    assert_eq!(find("ini", "ini"), Some(RoundTripClass::ByteIdentical));
    assert_eq!(
        find("properties", "properties"),
        Some(RoundTripClass::ByteIdentical)
    );
    assert_eq!(
        find("dotenv", "dotenv"),
        Some(RoundTripClass::ByteIdentical)
    );

    // Data formats through lossless S-Expression must be ByteIdentical.
    assert_eq!(find("bencode", "sexp"), Some(RoundTripClass::ByteIdentical));
    assert_eq!(find("ini", "sexp"), Some(RoundTripClass::ByteIdentical));
    assert_eq!(
        find("properties", "sexp"),
        Some(RoundTripClass::ByteIdentical)
    );
    assert_eq!(find("dotenv", "sexp"), Some(RoundTripClass::ByteIdentical));
}

#[test]
fn ihex_and_srec_preserve_exact_binary_and_extended_addresses() {
    // 70 KiB payload exercises Intel HEX 0x04 extended linear address and SREC S2/S8.
    let payload: Vec<u8> = (0..70_000_u32).map(|i| (i % 251) as u8).collect();
    let media = Media::code(Code::from_binary("raw", payload.clone()));

    let mut hex_bytes = Vec::new();
    IhexEncoder::new()
        .encode(&media, &mut hex_bytes)
        .expect("ihex encode");
    let decoded_hex = IhexDecoder::new()
        .decode(&mut Cursor::new(&hex_bytes))
        .expect("ihex decode");
    let Media::Code { code: hex_code, .. } = decoded_hex else {
        panic!("expected Media::Code");
    };
    assert_eq!(hex_code.binary.as_deref(), Some(payload.as_slice()));
    assert_ne!(hex_code.source, "");

    let mut srec_bytes = Vec::new();
    SrecEncoder::new()
        .encode(&Media::code(hex_code), &mut srec_bytes)
        .expect("srec encode");
    let decoded_srec = SrecDecoder::new()
        .decode(&mut Cursor::new(&srec_bytes))
        .expect("srec decode");
    let Media::Code {
        code: srec_code, ..
    } = decoded_srec
    else {
        panic!("expected Media::Code");
    };
    assert_eq!(srec_code.binary.as_deref(), Some(payload.as_slice()));
    assert_ne!(srec_code.source, "");
}

#[test]
fn vox_face_culling_and_arbitrary_mesh_encode() {
    let raw = sample_vox_bytes();
    let decoded = VoxDecoder::new()
        .decode(&mut Cursor::new(&raw))
        .expect("vox decode");
    let Media::Mesh3d { scene, .. } = &decoded else {
        panic!("expected Media::Mesh3d");
    };
    // 4 voxels in an L-shape have 3 shared internal faces -> 24 - 6 = 18 visible faces = 36 triangles.
    let total_tris: usize = scene.meshes.iter().map(|m| m.indices.len() / 3).sum();
    assert_eq!(total_tris, 36);
    assert_eq!(scene.materials.len(), 2);

    // Encode an arbitrary triangle mesh and verify lossiness is declared.
    let tri_mesh = Mesh::new(
        vec![[0.0, 0.0, 0.0], [3.0, 0.0, 0.0], [0.0, 3.0, 0.0]],
        vec![0, 1, 2],
    );
    let arbitrary = Media::mesh3d(Mesh3d::new(vec![tri_mesh], Vec::new()));
    let enc = VoxEncoder::new();
    assert!(!enc.lossiness(&arbitrary).is_lossless());
    let mut out = Vec::new();
    enc.encode(&arbitrary, &mut out).expect("vox encode");
    let redecoded = VoxDecoder::new()
        .decode(&mut Cursor::new(&out))
        .expect("vox redecode");
    let Media::Mesh3d {
        scene: re_scene, ..
    } = redecoded
    else {
        panic!("expected Media::Mesh3d");
    };
    assert_ne!(re_scene.meshes.len(), 0);
}

#[test]
fn xbm_lossiness_declarations() {
    let enc = XbmEncoder::new();

    // Pure 1-bit Gray U8 is lossless.
    let mono = Media::image(Image::from_frame(
        ImageFrame::new(2, 2, PixelData::U8(vec![0, 255, 255, 0])),
        ChannelLayout::Gray,
    ));
    assert!(enc.lossiness(&mono).is_lossless());

    // Grayscale with mid-tone is lossy.
    let gray = Media::image(Image::from_frame(
        ImageFrame::new(2, 2, PixelData::U8(vec![0, 127, 200, 255])),
        ChannelLayout::Gray,
    ));
    assert!(!enc.lossiness(&gray).is_lossless());

    // RGBA image is lossy.
    let rgba = Media::image(Image::from_rgba8(1, 1, vec![255, 0, 0, 128]));
    assert!(!enc.lossiness(&rgba).is_lossless());
}

#[test]
fn data_lossiness_declarations() {
    let rich = Media::data(DataValue::map([
        (DataValue::String("z".into()), DataValue::Float(1.5)),
        (DataValue::String("a".into()), DataValue::Bool(true)),
        (DataValue::String("n".into()), DataValue::Null),
    ]));
    assert!(!IniEncoder::new().lossiness(&rich).is_lossless());
    assert!(!PropertiesEncoder::new().lossiness(&rich).is_lossless());
    assert!(!DotenvEncoder::new().lossiness(&rich).is_lossless());
    assert!(!BencodeEncoder::new().lossiness(&rich).is_lossless());
}

#[test]
fn fuzz_smoke_all_decoders_never_panic() {
    let adversarial_inputs: &[&[u8]] = &[
        b"",
        b"\x00\x01\x02\xff\xfe",
        b"VOX \x96\x00\x00\x00MAIN\x00\x00\x00\x00\xff\xff\xff\xff",
        b"VOX \x96\x00\x00\x00MAIN\x00\x00\x00\x00\x0c\x00\x00\x00SIZE\xff\xff\xff\xff\x00\x00\x00\x00",
        b"[unterminated\n=nokey\nkey = \"unclosed",
        b"key=\\u12\nkey2=\\uZZZZ\nback\\\\\\",
        b"export =bad\nA=\"unclosed\nB='unclosed\nNOEQUALS",
        b"d999999999999999:abc",
        b"i-0ei00ellddddddddddddddddddddddddddddddddddddd",
        b"(((((((((((((((((((((((((((((((((((((((((((((((((",
        b"#u8(999) #unknown (#map (1 2 3))",
        b"#define a_width 999999\n#define a_height 999999\nstatic char a_bits[] = { 0xZZ };",
        b":00000001FE\n:ZZ\n:02000004FFFFFC\n:04FFFF0001020304EE\n:00000001FF",
        b"S103000000\nS309FFFFFFFF0102030400\nS9030000FC",
    ];

    for input in adversarial_inputs {
        let _ = VoxDecoder::new().decode(&mut Cursor::new(*input));
        let _ = IniDecoder::new().decode(&mut Cursor::new(*input));
        let _ = PropertiesDecoder::new().decode(&mut Cursor::new(*input));
        let _ = DotenvDecoder::new().decode(&mut Cursor::new(*input));
        let _ = BencodeDecoder::new().decode(&mut Cursor::new(*input));
        let _ = SexpDecoder::new().decode(&mut Cursor::new(*input));
        let _ = XbmDecoder::new().decode(&mut Cursor::new(*input));
        let _ = IhexDecoder::new().decode(&mut Cursor::new(*input));
        let _ = SrecDecoder::new().decode(&mut Cursor::new(*input));
    }
}
