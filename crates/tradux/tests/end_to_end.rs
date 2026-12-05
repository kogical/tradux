//! End-to-end multi-crate and cross-medium integration tests through the
//! `tradux` facade.
#![cfg(feature = "full")]

use tradux::AnonymizePolicy;
use tradux::ConversionOptions;
use tradux::Encoder;
use tradux::Media;
use tradux::MetadataCategory;
use tradux::Result;
use tradux::Tradux;
use tradux_archives::tar_fmt::TarEncoder;
use tradux_audio::midi::MidiEncoder;
use tradux_core::Archive;
use tradux_core::ArchiveEntry;
use tradux_core::Image;
use tradux_core::MidiEvent;
use tradux_core::MidiTrack;
use tradux_core::SymbolicAudio;
use tradux_core::TimedMidiEvent;
use tradux_images::png::PngEncoder;

const MINIMAL_BDF: &str = "\
STARTFONT 2.1
FONT -Tradux-TestSans-Regular-R-Normal--16-160-75-75-C-80-ISO10646-1
SIZE 16 75 75
FONTBOUNDINGBOX 8 16 0 -3
STARTPROPERTIES 4
FAMILY_NAME \"TestSans\"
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

fn sample_png_bytes() -> Result<Vec<u8>> {
    let mut pixels = Vec::with_capacity(8 * 8 * 4);
    for y in 0u8..8 {
        for x in 0u8..8 {
            pixels.extend_from_slice(&[x.saturating_mul(32), y.saturating_mul(32), 180, 255]);
        }
    }
    let mut media = Media::image(Image::from_rgba8(8, 8, pixels));
    media
        .metadata_mut()
        .insert_text("Author", MetadataCategory::Pii, "Alice");
    let mut png = Vec::new();
    PngEncoder.encode(&media, &mut png)?;
    Ok(png)
}

fn sample_midi_bytes() -> Result<Vec<u8>> {
    let mut track = MidiTrack::new();
    track.events.push(TimedMidiEvent::new(
        0,
        MidiEvent::Tempo {
            microseconds_per_beat: 500_000,
        },
    ));
    track.events.push(TimedMidiEvent::new(
        0,
        MidiEvent::NoteOn {
            channel: 0,
            key: 60,
            velocity: 100,
        },
    ));
    track.events.push(TimedMidiEvent::new(
        240,
        MidiEvent::NoteOff {
            channel: 0,
            key: 60,
            velocity: 0,
        },
    ));
    let symbolic = SymbolicAudio::new(480, vec![track]);

    let mut midi = Vec::new();
    MidiEncoder.encode(&Media::symbolic_audio(symbolic), &mut midi)?;
    Ok(midi)
}

fn sample_tar_bytes() -> Result<Vec<u8>> {
    let archive = Archive::new(vec![
        ArchiveEntry::file("hello.txt", b"hello from tradux".to_vec()),
        ArchiveEntry::file("nested/data.txt", b"second entry".to_vec()),
    ]);

    let mut tar = Vec::new();
    TarEncoder.encode(&Media::archive(archive), &mut tar)?;
    Ok(tar)
}

#[test]
fn full_registry_registers_all_m1_through_m6_formats() {
    let tradux = Tradux::new();
    let count = tradux.registry().formats().count();
    assert_eq!(count, 89, "expected all 89 M1-M6 formats to be registered");
}

#[test]
fn data_chain_json_yaml_cbor_json() -> Result<()> {
    let tradux = Tradux::new();
    let input = br#"{"project":"tradux","pure_rust":true,"milestones":6}"#;

    let (yaml, _) = tradux.convert_bytes("json", "yaml", input)?;
    let (cbor, _) = tradux.convert_bytes("yaml", "cbor", &yaml)?;
    let (json_back, _) = tradux.convert_bytes("cbor", "json", &cbor)?;

    let text = std::str::from_utf8(&json_back).expect("JSON output is UTF-8");
    assert!(text.contains("tradux"));
    assert!(text.contains("true"));
    assert!(text.contains('6'));
    Ok(())
}

#[test]
fn image_chain_png_qoi_webp() -> Result<()> {
    let tradux = Tradux::new();
    let png = sample_png_bytes()?;

    let (qoi, _) = tradux.convert_bytes("png", "qoi", &png)?;
    assert!(qoi.starts_with(b"qoif"));

    let (webp, _) = tradux.convert_bytes("qoi", "webp", &qoi)?;
    assert!(webp.starts_with(b"RIFF"));
    assert_eq!(&webp[8..12], b"WEBP");
    Ok(())
}

#[test]
fn cross_medium_midi_wav_png() -> Result<()> {
    let tradux = Tradux::new();
    let midi = sample_midi_bytes()?;

    let (wav, _) = tradux.convert_bytes("midi", "wav", &midi)?;
    assert!(wav.starts_with(b"RIFF"));
    assert_eq!(&wav[8..12], b"WAVE");

    let (png, _) = tradux.convert_bytes("wav", "png", &wav)?;
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
    Ok(())
}

#[test]
fn cross_medium_tar_json_markdown_pdf() -> Result<()> {
    let tradux = Tradux::new();
    let tar = sample_tar_bytes()?;

    let (json, _) = tradux.convert_bytes("tar", "json", &tar)?;
    let json_text = std::str::from_utf8(&json).expect("JSON output is UTF-8");
    assert!(json_text.contains("hello.txt"));

    let (markdown, _) = tradux.convert_bytes("json", "markdown", &json)?;
    let md_text = std::str::from_utf8(&markdown).expect("Markdown output is UTF-8");
    assert!(md_text.contains("hello.txt"));

    let (pdf, _) = tradux.convert_bytes("markdown", "pdf", &markdown)?;
    assert!(pdf.starts_with(b"%PDF-"));
    Ok(())
}

#[test]
fn cross_medium_font_ttf_to_png() -> Result<()> {
    let tradux = Tradux::new();
    let (ttf, _) = tradux.convert_bytes("bdf", "ttf", MINIMAL_BDF.as_bytes())?;
    let (png, _) = tradux.convert_bytes("ttf", "png", &ttf)?;
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
    Ok(())
}

#[test]
fn code_wat_wasm_roundtrip_and_markdown() -> Result<()> {
    let tradux = Tradux::new();
    let wat = b"(module (func (export \"add\") (param i32 i32) (result i32) local.get 0 local.get 1 i32.add))";

    let (wasm, _) = tradux.convert_bytes("wat", "wasm", wat)?;
    assert!(wasm.starts_with(b"\0asm"));

    let (wat_back, _) = tradux.convert_bytes("wasm", "wat", &wasm)?;
    let wat_text = std::str::from_utf8(&wat_back).expect("WAT output is UTF-8");
    assert!(wat_text.contains("i32.add"));

    let (md, _) = tradux.convert_bytes("wat", "markdown", wat)?;
    let md_text = std::str::from_utf8(&md).expect("Markdown output is UTF-8");
    assert!(md_text.contains("i32.add"));
    Ok(())
}

#[test]
fn spreadsheet_csv_xlsx_ods_json() -> Result<()> {
    let tradux = Tradux::new();
    let csv = b"name,score\nalice,42\nbob,99\n";

    let (xlsx, _) = tradux.convert_bytes("csv", "xlsx", csv)?;
    assert!(xlsx.starts_with(b"PK\x03\x04"));

    let (ods, _) = tradux.convert_bytes("xlsx", "ods", &xlsx)?;
    assert!(ods.starts_with(b"PK\x03\x04"));

    let (json, _) = tradux.convert_bytes("ods", "json", &ods)?;
    let json_text = std::str::from_utf8(&json).expect("JSON output is UTF-8");
    assert!(json_text.contains("alice"));
    assert!(json_text.contains("99"));
    Ok(())
}

#[test]
fn models3d_and_niche_chains() -> Result<()> {
    let tradux = Tradux::new();

    let off = b"OFF\n3 1 0\n0 0 0\n1 0 0\n0 1 0\n3 0 1 2\n";
    let (obj, _) = tradux.convert_bytes("off", "obj", off)?;
    let (stl, _) = tradux.convert_bytes("obj", "stl", &obj)?;
    let (ply, _) = tradux.convert_bytes("stl", "ply", &stl)?;
    assert!(ply.starts_with(b"ply"));

    let ini = b"[app]\nname = tradux\n";
    let (toml_bytes, _) = tradux.convert_bytes("ini", "toml", ini)?;
    let toml_text = std::str::from_utf8(&toml_bytes).expect("TOML output is UTF-8");
    assert!(toml_text.contains("tradux"));
    Ok(())
}

#[test]
fn anonymization_strips_pii_across_media() -> Result<()> {
    let tradux = Tradux::new();
    let png = sample_png_bytes()?;
    let options = ConversionOptions::new().with_anonymize(AnonymizePolicy::pii());

    let (webp, report) = tradux.convert_bytes_with_options("png", "webp", &png, &options)?;
    assert!(webp.starts_with(b"RIFF"));
    assert_eq!(&webp[8..12], b"WEBP");
    assert!(report.stripped_metadata_entries >= 1);
    Ok(())
}

#[tokio::test(flavor = "current_thread")]
async fn async_facade_converts_real_formats() -> Result<()> {
    let tradux = Tradux::new();
    let input: &[u8] = br#"{"greeting":"hello"}"#;
    let mut output = Vec::new();

    let report = tradux.convert("json", "yaml", input, &mut output).await?;
    assert_eq!(report.attempts, 1);
    let yaml_text = std::str::from_utf8(&output).expect("YAML output is UTF-8");
    assert!(yaml_text.contains("greeting"));
    assert!(yaml_text.contains("hello"));
    Ok(())
}
