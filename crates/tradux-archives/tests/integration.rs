#![cfg(feature = "all")]
//! Integration, round-trip matrix, anonymisation, and robustness tests for
//! `tradux-archives`.

use std::io::Cursor;

use tradux_archives::register_all;
use tradux_core::AnonymizePolicy;
use tradux_core::Archive;
use tradux_core::ArchiveEntry;
use tradux_core::ArchiveEntryKind;
use tradux_core::ConversionGraph;
use tradux_core::Decoder;
use tradux_core::FormatId;
use tradux_core::Media;
use tradux_core::Registry;
use tradux_test_harness::MatrixRunner;
use tradux_test_harness::RoundTripClass;
use tradux_test_harness::Sample;

const PROVENANCE: &str = "self-generated, MIT OR Apache-2.0";

fn build_registry() -> Registry {
    let mut registry = Registry::new();
    register_all(&mut registry);
    registry
}

fn encode_archive(graph: &ConversionGraph, target: &str, archive: &Archive) -> Vec<u8> {
    let encoder = graph
        .registry()
        .encoders()
        .iter()
        .find(|enc| enc.format().id.as_str() == target)
        .expect("encoder must be registered");
    let media = Media::archive(archive.clone());
    let mut out = Vec::new();
    encoder
        .encode(&media, &mut out)
        .expect("fixture encoding must succeed");
    out
}

fn decode_archive(graph: &ConversionGraph, format: &str, bytes: &[u8]) -> Archive {
    let decoder = graph
        .registry()
        .decoders()
        .iter()
        .find(|dec| dec.format().id.as_str() == format)
        .expect("decoder must be registered");
    let mut cursor = Cursor::new(bytes);
    let media = decoder
        .decode(&mut cursor)
        .expect("fixture decoding must succeed");
    match media {
        Media::Archive { archive, .. } => archive,
        other => panic!("expected Archive media, got {other:?}"),
    }
}

/// Build a self-generated multi-entry archive with files, directory, symlink,
/// and POSIX metadata (even DOS-compatible timestamp `1_700_000_000`).
fn multi_entry_fixture() -> Archive {
    let mut readme = ArchiveEntry::file("docs/readme.txt", b"Hello from Tradux archives!\n");
    readme.mode = Some(0o644);
    readme.mtime = Some(1_700_000_000);
    readme.uid = Some(1000);
    readme.gid = Some(1000);
    readme.uname = Some("alice".to_owned());
    readme.gname = Some("staff".to_owned());

    let mut dir = ArchiveEntry::directory("docs");
    dir.mode = Some(0o755);
    dir.mtime = Some(1_700_000_000);

    let mut link = ArchiveEntry::symlink("latest.txt", "docs/readme.txt");
    link.mode = Some(0o777);
    link.mtime = Some(1_700_000_000);

    let mut binary = ArchiveEntry::file("bin/payload.bin", (0_u8..=255_u8).collect::<Vec<u8>>());
    binary.mode = Some(0o755);
    binary.mtime = Some(1_700_000_000);

    Archive::new(vec![dir, readme, binary, link])
}

/// Build a canonical single-file archive with entry name `"data"` and no
/// extra metadata so single-stream codecs can round-trip losslessly.
fn single_stream_fixture() -> Archive {
    Archive::new(vec![ArchiveEntry::file(
        "data",
        b"The quick brown fox jumps over the lazy dog. ".repeat(16),
    )])
}

/// Build a minimal valid LZH level-0 (`-lh0-` stored) archive from the public
/// LHA header specification (clean-room).
fn build_minimal_lzh_lh0(filename: &str, payload: &[u8]) -> Vec<u8> {
    // CRC-16/ARC (reflected polynomial 0xA001) used by LZH headers.
    let mut crc = 0_u16;
    for &byte in payload {
        crc ^= u16::from(byte);
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xA001;
            } else {
                crc >>= 1;
            }
        }
    }

    let name_bytes = filename.as_bytes();
    let mut header_body = Vec::new();
    header_body.extend_from_slice(b"-lh0-");
    let size_u32 = u32::try_from(payload.len()).expect("fixture fits in u32");
    header_body.extend_from_slice(&size_u32.to_le_bytes()); // compressed size
    header_body.extend_from_slice(&size_u32.to_le_bytes()); // original size
    header_body.extend_from_slice(&0_u32.to_le_bytes()); // MS-DOS timestamp
    header_body.push(0x20); // MS-DOS attribute
    header_body.push(0x00); // header level 0
    header_body.push(u8::try_from(name_bytes.len()).expect("short filename"));
    header_body.extend_from_slice(name_bytes);
    header_body.extend_from_slice(&crc.to_le_bytes());

    let checksum = header_body.iter().fold(0_u8, |acc, &b| acc.wrapping_add(b));
    let header_len = u8::try_from(header_body.len()).expect("short header");

    let mut out = Vec::new();
    out.push(header_len);
    out.push(checksum);
    out.extend_from_slice(&header_body);
    out.extend_from_slice(payload);
    out.push(0x00); // end-of-archive marker
    out
}

#[test]
fn register_all_populates_all_18_formats() {
    let registry = build_registry();
    assert_eq!(registry.formats().count(), 18);
    assert_eq!(registry.decoders().len(), 18);
    assert_eq!(registry.encoders().len(), 17);
}

#[test]
fn round_trip_matrix_all_archive_and_compression_formats() {
    let registry = build_registry();
    let graph = ConversionGraph::new(registry);
    let runner = MatrixRunner::new(&graph);

    let multi = multi_entry_fixture();
    let single = single_stream_fixture();

    let multi_formats = [
        "tar", "tar-gz", "tar-bz2", "tar-xz", "tar-zst", "zip", "7z", "cpio", "ar",
    ];
    let stream_formats = [
        "gzip", "zlib", "bzip2", "xz", "lzma", "zstd", "brotli", "lz4",
    ];

    let mut samples = Vec::new();
    for fmt in multi_formats {
        samples.push(Sample::new(
            "multi",
            fmt,
            encode_archive(&graph, fmt, &multi),
            PROVENANCE,
        ));
    }
    for fmt in stream_formats {
        samples.push(Sample::new(
            "stream",
            fmt,
            encode_archive(&graph, fmt, &single),
            PROVENANCE,
        ));
    }

    let targets: Vec<FormatId> = multi_formats
        .iter()
        .chain(stream_formats.iter())
        .map(|&id| FormatId::new(id))
        .collect();

    let report = runner.run_matrix(&samples, &targets);
    assert!(
        !report.entries.is_empty(),
        "matrix must evaluate format pairs"
    );

    if let Some(failure) = report.failures().next() {
        panic!(
            "matrix failure for {} -> {} -> {} ({}): {:?}",
            failure.from, failure.via, failure.from, failure.sample, failure.detail
        );
    }
    assert!(report.all_passed());

    // Spot-check strong lossless classes:
    // 1. tar -> tar-gz -> tar must be ByteIdentical or FixedPoint
    let tar_via_tgz = report
        .entries
        .iter()
        .find(|e| e.from.as_str() == "tar" && e.via.as_str() == "tar-gz")
        .expect("tar -> tar-gz entry present");
    assert!(
        matches!(
            tar_via_tgz.class,
            RoundTripClass::ByteIdentical | RoundTripClass::FixedPoint
        ),
        "expected ByteIdentical/FixedPoint for tar -> tar-gz -> tar, got {:?}",
        tar_via_tgz.class
    );

    // 2. zstd -> brotli -> zstd on single-stream fixture must be ByteIdentical or FixedPoint
    let zstd_via_br = report
        .entries
        .iter()
        .find(|e| e.from.as_str() == "zstd" && e.via.as_str() == "brotli")
        .expect("zstd -> brotli entry present");
    assert!(
        matches!(
            zstd_via_br.class,
            RoundTripClass::ByteIdentical | RoundTripClass::FixedPoint
        ),
        "expected ByteIdentical/FixedPoint for zstd -> brotli -> zstd, got {:?}",
        zstd_via_br.class
    );

    // 3. tar -> gzip -> tar on multi-entry fixture must declare loss
    let multi_via_gzip = report
        .entries
        .iter()
        .find(|e| e.from.as_str() == "tar" && e.via.as_str() == "gzip")
        .expect("tar -> gzip entry present");
    assert_eq!(multi_via_gzip.class, RoundTripClass::DeclaredLoss);

    // Report rendering must be deterministic
    let rendered = report.to_markdown();
    assert!(rendered.contains("| From | Via | Sample | Class |"));
}

#[test]
fn anonymization_strips_pii_before_encoding() {
    let registry = build_registry();
    let graph = ConversionGraph::new(registry);

    let mut file = ArchiveEntry::file("secret.txt", b"confidential payload");
    file.mode = Some(0o600);
    file.mtime = Some(1_700_000_000);
    file.uid = Some(501);
    file.gid = Some(20);
    file.uname = Some("jdoe".to_owned());
    file.gname = Some("staff".to_owned());

    let mut media = Media::archive(Archive::new(vec![file]));
    let stripped = media.anonymize(&AnonymizePolicy::pii());
    assert_eq!(stripped, 5);

    let Media::Archive { archive, .. } = media else {
        panic!("expected archive");
    };

    for fmt in [
        "tar", "tar-gz", "tar-bz2", "tar-xz", "tar-zst", "zip", "7z", "cpio", "ar", "gzip",
    ] {
        let encoded = encode_archive(&graph, fmt, &archive);
        let decoded = decode_archive(&graph, fmt, &encoded);
        assert_eq!(decoded.entries.len(), 1, "format `{fmt}` entry count");
        let entry = &decoded.entries[0];
        assert_eq!(entry.data, b"confidential payload");
        assert_eq!(entry.uid, None, "format `{fmt}` leaked uid");
        assert_eq!(entry.gid, None, "format `{fmt}` leaked gid");
        assert_eq!(entry.uname, None, "format `{fmt}` leaked uname");
        assert_eq!(entry.gname, None, "format `{fmt}` leaked gname");
        assert_eq!(entry.mtime, None, "format `{fmt}` leaked mtime");
    }
}

#[test]
fn lzh_decode_and_convert_to_tar() {
    let registry = build_registry();
    let graph = ConversionGraph::new(registry);

    let lzh_bytes = build_minimal_lzh_lh0("hello.txt", b"Hello from LZH!");
    let decoded = decode_archive(&graph, "lzh", &lzh_bytes);
    assert_eq!(decoded.entries.len(), 1);
    assert_eq!(decoded.entries[0].path, "hello.txt");
    assert_eq!(decoded.entries[0].kind, ArchiveEntryKind::File);
    assert_eq!(decoded.entries[0].data, b"Hello from LZH!");

    // Convert LZH -> TAR through the real ConversionGraph
    let mut src = Cursor::new(lzh_bytes);
    let mut tar_out = Vec::new();
    graph
        .convert(
            &FormatId::new("lzh"),
            &FormatId::new("tar"),
            &mut src,
            &mut tar_out,
        )
        .expect("lzh -> tar conversion must succeed");

    let from_tar = decode_archive(&graph, "tar", &tar_out);
    assert_eq!(from_tar.entries.len(), 1);
    assert_eq!(from_tar.entries[0].path, "hello.txt");
    assert_eq!(from_tar.entries[0].data, b"Hello from LZH!");
}

#[test]
fn cpio_crc_variant_decodes_and_detects_corruption() {
    let registry = build_registry();
    let graph = ConversionGraph::new(registry);

    let payload = b"cpio crc payload";
    let checksum: u32 = payload
        .iter()
        .fold(0_u32, |acc, &b| acc.wrapping_add(u32::from(b)));

    let mut raw = Vec::new();
    let name = b"crc.txt\0";
    let header = format!(
        "070702{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}",
        1_u32,
        0o100_644_u32,
        0_u32,
        0_u32,
        1_u32,
        0_u32,
        payload.len(),
        0_u32,
        0_u32,
        0_u32,
        0_u32,
        name.len(),
        checksum
    );
    raw.extend_from_slice(header.as_bytes());
    raw.extend_from_slice(name);
    while raw.len() % 4 != 0 {
        raw.push(0);
    }
    raw.extend_from_slice(payload);
    while raw.len() % 4 != 0 {
        raw.push(0);
    }
    let trailer = b"TRAILER!!!\0";
    let trailer_hdr = format!(
        "070702{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}",
        0_u32,
        0_u32,
        0_u32,
        0_u32,
        1_u32,
        0_u32,
        0_u32,
        0_u32,
        0_u32,
        0_u32,
        0_u32,
        trailer.len(),
        0_u32
    );
    raw.extend_from_slice(trailer_hdr.as_bytes());
    raw.extend_from_slice(trailer);
    while raw.len() % 4 != 0 {
        raw.push(0);
    }

    let decoded = decode_archive(&graph, "cpio", &raw);
    assert_eq!(decoded.entries.len(), 1);
    assert_eq!(decoded.entries[0].path, "crc.txt");
    assert_eq!(decoded.entries[0].data, payload);

    // Flip one byte in the payload -> CRC mismatch error
    let mut corrupted = raw;
    corrupted[120] ^= 0xFF;
    let cpio_dec = tradux_archives::cpio_fmt::CpioDecoder;
    assert!(cpio_dec.decode(&mut Cursor::new(corrupted)).is_err());
}

#[test]
fn ar_bsd_long_names_decode() {
    let mut raw = Vec::new();
    raw.extend_from_slice(b"!<arch>\n");
    let long_name = b"very/long/bsd/filename.txt\0\0";
    let payload = b"bsd ar payload";
    let total_size = long_name.len() + payload.len();
    let ident = format!("#1/{}", long_name.len());
    let header = format!(
        "{ident:<16}{:<12}{:<6}{:<6}{:<8o}{total_size:<10}`\n",
        0_u64, 0_u64, 0_u64, 0o644_u32
    );
    raw.extend_from_slice(header.as_bytes());
    raw.extend_from_slice(long_name);
    raw.extend_from_slice(payload);
    if total_size % 2 == 1 {
        raw.push(b'\n');
    }

    let decoder = tradux_archives::ar_fmt::ArDecoder;
    let media = decoder
        .decode(&mut Cursor::new(raw))
        .expect("BSD ar must decode");
    let Media::Archive { archive, .. } = media else {
        panic!("expected archive");
    };
    assert_eq!(archive.entries.len(), 1);
    assert_eq!(archive.entries[0].path, "very/long/bsd/filename.txt");
    assert_eq!(archive.entries[0].data, payload);
}

#[test]
fn decoders_reject_corrupt_inputs_without_panicking() {
    let registry = build_registry();
    let garbage: &[&[u8]] = &[
        b"",
        b"not a valid archive at all",
        &[0xFF; 64],
        b"070701FFFFFFFF",
        b"!<arch>\ntruncated",
    ];

    for decoder in registry.decoders() {
        for &input in garbage {
            let mut cursor = Cursor::new(input);
            // Must never panic; may return Ok (e.g., empty tar) or Err.
            let _ = decoder.decode(&mut cursor);
        }
    }
}
