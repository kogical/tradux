//! Unit and multi-hop [`ConversionGraph`] integration tests for `tradux-adapters`.
#![cfg(feature = "all")]

use std::io;
use std::io::Cursor;

use tradux_adapters::ArchiveToDataAdapter;
use tradux_adapters::AudioToImageAdapter;
use tradux_adapters::CodeToDocumentAdapter;
use tradux_adapters::DataToDocumentAdapter;
use tradux_adapters::DataToSpreadsheetAdapter;
use tradux_adapters::FontToImageAdapter;
use tradux_adapters::ImageToDocumentAdapter;
use tradux_adapters::SpreadsheetToDataAdapter;
use tradux_adapters::SpreadsheetToDocumentAdapter;
use tradux_adapters::register_all;
use tradux_core::Adapter;
use tradux_core::Alignment;
use tradux_core::Archive;
use tradux_core::ArchiveEntry;
use tradux_core::Audio;
use tradux_core::Block;
use tradux_core::CellValue;
use tradux_core::Code;
use tradux_core::ConversionGraph;
use tradux_core::Cost;
use tradux_core::DataValue;
use tradux_core::Decoder;
use tradux_core::Encoder;
use tradux_core::Error;
use tradux_core::Font;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Image;
use tradux_core::Inline;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::MidiEvent;
use tradux_core::MidiTrack;
use tradux_core::PlanStep;
use tradux_core::ReadSeek;
use tradux_core::Registry;
use tradux_core::Sheet;
use tradux_core::Spreadsheet;
use tradux_core::SymbolicAudio;
use tradux_core::TimedMidiEvent;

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

fn sample_ttf_bytes() -> Vec<u8> {
    let mut cursor = Cursor::new(MINIMAL_BDF.as_bytes());
    let media = tradux_fonts::bdf::BdfDecoder
        .decode(&mut cursor)
        .expect("minimal BDF must decode");
    let mut ttf = Vec::new();
    tradux_fonts::ttf::TtfEncoder
        .encode(&media, &mut ttf)
        .expect("TTF encode must succeed");
    ttf
}

// ---------------------------------------------------------------------------
// Lightweight test codecs for multi-hop graph verification
// ---------------------------------------------------------------------------

#[derive(Debug)]
struct DocumentSummaryEncoder {
    info: FormatInfo,
}

impl DocumentSummaryEncoder {
    fn new() -> Self {
        Self {
            info: FormatInfo {
                id: FormatId::new("doc-summary"),
                name: "Document Summary",
                medium: Medium::Document,
                extensions: &["docsum"],
                mime_types: &["text/plain"],
                lossless: false,
            },
        }
    }
}

impl Encoder for DocumentSummaryEncoder {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> tradux_core::Result<()> {
        let Media::Document { document, .. } = media else {
            return Err(Error::IncompatibleMedium {
                expected: Medium::Document,
                actual: media.medium(),
            });
        };
        for block in &document.blocks {
            match block {
                Block::Heading { level, content } => {
                    writeln!(dst, "H{level}: {}", flatten_inlines(content))?;
                }
                Block::Paragraph(content) => {
                    writeln!(dst, "P: {}", flatten_inlines(content))?;
                }
                Block::CodeBlock { language, code } => {
                    writeln!(dst, "CODE({}):\n{code}", language.as_deref().unwrap_or(""))?;
                }
                Block::Table { headers, rows, .. } => {
                    let hdr: Vec<String> = headers.iter().map(|c| flatten_inlines(c)).collect();
                    writeln!(dst, "TABLE_HDR: {}", hdr.join("|"))?;
                    for row in rows {
                        let cells: Vec<String> = row.iter().map(|c| flatten_inlines(c)).collect();
                        writeln!(dst, "TABLE_ROW: {}", cells.join("|"))?;
                    }
                }
                _ => {
                    writeln!(dst, "BLOCK")?;
                }
            }
        }
        Ok(())
    }
}

fn flatten_inlines(inlines: &[Inline]) -> String {
    let mut out = String::new();
    for inline in inlines {
        match inline {
            Inline::Text(t) | Inline::Code(t) => out.push_str(t),
            Inline::Emphasis(inner) | Inline::Strong(inner) | Inline::Strikethrough(inner) => {
                out.push_str(&flatten_inlines(inner));
            }
            _ => {}
        }
    }
    out
}

#[derive(Debug)]
struct ImageDimEncoder {
    info: FormatInfo,
}

impl ImageDimEncoder {
    fn new() -> Self {
        Self {
            info: FormatInfo {
                id: FormatId::new("img-dim"),
                name: "Image Dimensions",
                medium: Medium::Image,
                extensions: &["imgdim"],
                mime_types: &["text/plain"],
                lossless: false,
            },
        }
    }
}

impl Encoder for ImageDimEncoder {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> tradux_core::Result<()> {
        let Media::Image { image, .. } = media else {
            return Err(Error::IncompatibleMedium {
                expected: Medium::Image,
                actual: media.medium(),
            });
        };
        let bytes = image.to_rgba8().unwrap_or_default();
        write!(dst, "{}x{}:{}", image.width, image.height, bytes.len())?;
        Ok(())
    }
}

#[derive(Debug)]
struct MockImageDecoder {
    info: FormatInfo,
}

impl MockImageDecoder {
    fn new() -> Self {
        Self {
            info: FormatInfo {
                id: FormatId::new("mock-img"),
                name: "Mock Image",
                medium: Medium::Image,
                extensions: &["mimg"],
                mime_types: &["application/octet-stream"],
                lossless: true,
            },
        }
    }
}

impl Decoder for MockImageDecoder {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> tradux_core::Result<Media> {
        let mut buf = Vec::new();
        src.read_to_end(&mut buf)?;
        // Build a 4x2 horizontal luminance gradient: black -> white.
        let mut pixels = Vec::with_capacity(4 * 2 * 4);
        for _y in 0..2 {
            for x in 0..4_u8 {
                let v = x * 85;
                pixels.extend_from_slice(&[v, v, v, 255]);
            }
        }
        Ok(Media::image(Image::from_rgba8(4, 2, pixels)))
    }
}

#[derive(Debug)]
struct MockSpreadsheetDecoder {
    info: FormatInfo,
}

impl MockSpreadsheetDecoder {
    fn new() -> Self {
        Self {
            info: FormatInfo {
                id: FormatId::new("mock-sheet"),
                name: "Mock Sheet",
                medium: Medium::Spreadsheet,
                extensions: &["msheet"],
                mime_types: &["application/octet-stream"],
                lossless: true,
            },
        }
    }
}

impl Decoder for MockSpreadsheetDecoder {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn decode(&self, _src: &mut dyn ReadSeek) -> tradux_core::Result<Media> {
        let sheet = Sheet::new(
            "Budget",
            vec![
                vec![
                    CellValue::String("Item".to_owned()),
                    CellValue::String("Amount".to_owned()),
                ],
                vec![CellValue::String("Books".to_owned()), CellValue::Int(42)],
                vec![
                    CellValue::String("Coffee".to_owned()),
                    CellValue::Float(12.5),
                ],
            ],
        );
        Ok(Media::spreadsheet(Spreadsheet::new(vec![sheet])))
    }
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[test]
fn register_all_registers_all_nine_adapters() {
    let mut registry = Registry::new();
    register_all(&mut registry);
    assert_eq!(registry.adapters().len(), 9);
    for adapter in registry.adapters() {
        assert!(adapter.cost() >= Cost::CROSS_MEDIUM);
    }
}

#[test]
fn data_and_spreadsheet_round_trip_single_sheet() {
    let input = DataValue::Array(vec![
        DataValue::map([
            (
                DataValue::String("name".to_owned()),
                DataValue::String("Alice".to_owned()),
            ),
            (DataValue::String("age".to_owned()), DataValue::Int(30)),
            (
                DataValue::String("active".to_owned()),
                DataValue::Bool(true),
            ),
        ]),
        DataValue::map([
            (
                DataValue::String("name".to_owned()),
                DataValue::String("Bob".to_owned()),
            ),
            (DataValue::String("age".to_owned()), DataValue::Int(25)),
            (
                DataValue::String("active".to_owned()),
                DataValue::Bool(false),
            ),
        ]),
    ]);

    let mut media = Media::data(input.clone());
    media.metadata_mut().insert("source", "unit-test");

    let to_sheet = DataToSpreadsheetAdapter::new();
    assert!(!to_sheet.lossiness(&media).is_lossless());
    let sheet_media = to_sheet.adapt(media).expect("data -> spreadsheet");
    assert_eq!(sheet_media.metadata().get_text("source"), Some("unit-test"));

    let to_data = SpreadsheetToDataAdapter::new();
    let back = to_data.adapt(sheet_media).expect("spreadsheet -> data");
    assert_eq!(back.metadata().get_text("source"), Some("unit-test"));

    let Media::Data { value, .. } = back else {
        panic!("expected Media::Data");
    };
    assert_eq!(value, input);
}

#[test]
fn data_and_spreadsheet_round_trip_multi_sheet() {
    let input = DataValue::map([
        (
            DataValue::String("Users".to_owned()),
            DataValue::Array(vec![DataValue::map([(
                DataValue::String("id".to_owned()),
                DataValue::Int(1),
            )])]),
        ),
        (
            DataValue::String("Items".to_owned()),
            DataValue::Array(vec![DataValue::map([(
                DataValue::String("sku".to_owned()),
                DataValue::String("A1".to_owned()),
            )])]),
        ),
    ]);

    let sheet_media = DataToSpreadsheetAdapter::new()
        .adapt(Media::data(input.clone()))
        .expect("multi-sheet data -> spreadsheet");

    let Media::Spreadsheet {
        ref spreadsheet, ..
    } = sheet_media
    else {
        panic!("expected Media::Spreadsheet");
    };
    assert_eq!(spreadsheet.sheets.len(), 2);
    assert_eq!(spreadsheet.sheets[0].name, "Users");
    assert_eq!(spreadsheet.sheets[1].name, "Items");

    let back = SpreadsheetToDataAdapter::new()
        .adapt(sheet_media)
        .expect("multi-sheet spreadsheet -> data");
    let Media::Data { value, .. } = back else {
        panic!("expected Media::Data");
    };
    assert_eq!(value, input);
}

#[test]
fn spreadsheet_to_data_handles_formulas_and_no_headers() {
    let sheet = Sheet::new(
        "Calc",
        vec![
            vec![CellValue::Int(10), CellValue::Int(20)],
            vec![
                CellValue::Formula {
                    expression: "=A1+B1".to_owned(),
                    cached: Some(Box::new(CellValue::Int(30))),
                },
                CellValue::Formula {
                    expression: "=A1*2".to_owned(),
                    cached: None,
                },
            ],
        ],
    );
    let media = Media::spreadsheet(Spreadsheet::new(vec![sheet]));
    let adapter = SpreadsheetToDataAdapter::new().with_first_row_as_headers(false);
    let loss = adapter.lossiness(&media);
    assert!(loss.reasons().iter().any(|r| r.contains("formula")));

    let out = adapter.adapt(media).expect("spreadsheet -> data");
    let Media::Data { value, .. } = out else {
        panic!("expected Media::Data");
    };
    assert_eq!(
        value,
        DataValue::Array(vec![
            DataValue::Array(vec![DataValue::Int(10), DataValue::Int(20)]),
            DataValue::Array(vec![
                DataValue::Int(30),
                DataValue::String("=A1*2".to_owned()),
            ]),
        ])
    );
}

#[test]
fn data_to_document_renders_tables_headings_and_lists() {
    let data = DataValue::map([
        (
            DataValue::String("title".to_owned()),
            DataValue::String("Report".to_owned()),
        ),
        (
            DataValue::String("tags".to_owned()),
            DataValue::Array(vec![
                DataValue::String("rust".to_owned()),
                DataValue::String("wasm".to_owned()),
            ]),
        ),
        (
            DataValue::String("records".to_owned()),
            DataValue::Array(vec![DataValue::map([
                (
                    DataValue::String("k".to_owned()),
                    DataValue::String("v".to_owned()),
                ),
                (DataValue::String("n".to_owned()), DataValue::Int(7)),
            ])]),
        ),
    ]);

    let out = DataToDocumentAdapter::new()
        .adapt(Media::data(data))
        .expect("data -> document");
    let Media::Document { document, .. } = out else {
        panic!("expected Media::Document");
    };

    assert!(
        document
            .blocks
            .iter()
            .any(|b| matches!(b, Block::Table { .. }))
    );
    assert!(
        document
            .blocks
            .iter()
            .any(|b| matches!(b, Block::Heading { level: 1, .. }))
    );
    assert!(
        document
            .blocks
            .iter()
            .any(|b| matches!(b, Block::List { .. }))
    );
}

#[test]
fn spreadsheet_to_document_infers_numeric_alignment_and_headings() {
    let sheet = Sheet::new(
        "Sales",
        vec![
            vec![
                CellValue::String("Product".to_owned()),
                CellValue::String("Qty".to_owned()),
            ],
            vec![CellValue::String("Widget".to_owned()), CellValue::Int(12)],
            vec![CellValue::String("Gadget".to_owned()), CellValue::Int(5)],
        ],
    );
    let out = SpreadsheetToDocumentAdapter::new()
        .adapt(Media::spreadsheet(Spreadsheet::new(vec![sheet])))
        .expect("spreadsheet -> document");
    let Media::Document { document, .. } = out else {
        panic!("expected Media::Document");
    };
    assert_eq!(document.title.as_deref(), Some("Sales"));
    assert_eq!(document.blocks.len(), 2);
    assert!(matches!(
        &document.blocks[0],
        Block::Heading { level: 2, .. }
    ));
    let Block::Table {
        headers,
        alignments,
        rows,
    } = &document.blocks[1]
    else {
        panic!("expected Block::Table");
    };
    assert_eq!(headers.len(), 2);
    assert_eq!(alignments, &[Alignment::Left, Alignment::Right]);
    assert_eq!(rows.len(), 2);
}

#[test]
fn archive_to_data_emits_entry_manifest() {
    let mut file_entry = ArchiveEntry::file("src/main.rs", b"fn main() {}".to_vec());
    file_entry.mode = Some(0o644);
    file_entry.mtime = Some(1_700_000_000);
    let dir_entry = ArchiveEntry::directory("src/");
    let link_entry = ArchiveEntry::symlink("latest", "src/main.rs");

    let archive = Archive::new(vec![dir_entry, file_entry, link_entry]);
    let out = ArchiveToDataAdapter::new()
        .adapt(Media::archive(archive))
        .expect("archive -> data");

    let Media::Data {
        value: DataValue::Array(items),
        ..
    } = out
    else {
        panic!("expected DataValue::Array");
    };
    assert_eq!(items.len(), 3);
    assert_eq!(
        items[0].get(&DataValue::String("kind".to_owned())),
        Some(&DataValue::String("directory".to_owned()))
    );
    assert_eq!(
        items[1].get(&DataValue::String("size".to_owned())),
        Some(&DataValue::Int(12))
    );
    assert_eq!(
        items[1].get(&DataValue::String("mode".to_owned())),
        Some(&DataValue::Int(0o644))
    );
    assert_eq!(
        items[2].get(&DataValue::String("link_target".to_owned())),
        Some(&DataValue::String("src/main.rs".to_owned()))
    );
}

#[test]
fn audio_to_image_renders_stereo_waveform_and_rejects_zero_dims() {
    let samples_l: Vec<f32> = (0_u16..1024).map(|i| (f32::from(i) * 0.05).sin()).collect();
    let samples_r: Vec<f32> = (0_u16..1024)
        .map(|i| (f32::from(i) * 0.05).cos() * 0.5)
        .collect();
    let audio = Audio::new(44_100, vec![samples_l, samples_r]);

    let adapter = AudioToImageAdapter::new().with_dimensions(320, 120);
    let out = adapter.adapt(Media::audio(audio)).expect("audio -> image");

    let Media::Image { image, .. } = out else {
        panic!("expected Media::Image");
    };
    assert_eq!(image.width, 320);
    assert_eq!(image.height, 120);
    let rgba = image.to_rgba8().expect("rgba8");
    assert_eq!(rgba.len(), 320 * 120 * 4);
    // Waveform cyan pixels must be present.
    assert!(rgba.as_chunks::<4>().0.contains(&[56, 189, 248, 255]));

    let bad = AudioToImageAdapter::new().with_dimensions(0, 100);
    assert!(matches!(
        bad.adapt(Media::audio(Audio::new(44_100, vec![]))),
        Err(Error::Adapt { .. })
    ));
}

#[test]
fn font_to_image_rasterises_minimal_ttf_specimen() {
    let ttf = sample_ttf_bytes();
    let mut font = Font::new(ttf);
    font.family = Some("TestSans".to_owned());
    font.subfamily = Some("Regular".to_owned());

    let adapter = FontToImageAdapter::new()
        .with_text("AB\nBA")
        .with_font_size(24.0);
    let out = adapter.adapt(Media::font(font)).expect("font -> image");
    let Media::Image { image, .. } = out else {
        panic!("expected Media::Image");
    };
    assert!(image.width >= 64);
    assert!(image.height >= 64);

    let rgba = image.to_rgba8().expect("rgba8");
    // Verify at least one non-white foreground glyph pixel was drawn.
    assert!(
        rgba.as_chunks::<4>()
            .0
            .iter()
            .any(|px| *px != [255, 255, 255, 255])
    );

    // Empty SFNT payload must fail cleanly with Error::Adapt.
    assert!(matches!(
        adapter.adapt(Media::font(Font::new(Vec::new()))),
        Err(Error::Adapt { .. })
    ));
}

#[test]
fn image_to_document_renders_ascii_gradient() {
    let mut pixels = Vec::with_capacity(10 * 4 * 4);
    for _y in 0..4 {
        for x in 0..10_u8 {
            let v = x * 28;
            pixels.extend_from_slice(&[v, v, v, 255]);
        }
    }
    let image = Image::from_rgba8(10, 4, pixels);
    let adapter = ImageToDocumentAdapter::new().with_columns(10);
    let out = adapter
        .adapt(Media::image(image))
        .expect("image -> document");

    let Media::Document { document, .. } = out else {
        panic!("expected Media::Document");
    };
    let Block::CodeBlock { language, code } = &document.blocks[0] else {
        panic!("expected Block::CodeBlock");
    };
    assert_eq!(language.as_deref(), Some("text"));
    let first_line = code.lines().next().expect("at least one line");
    assert_eq!(first_line.chars().count(), 10);
    assert_eq!(first_line.chars().next(), Some(' '));
    assert_eq!(first_line.chars().last(), Some('@'));
}

#[test]
fn code_to_document_handles_source_and_binary_hexdump() {
    let src_code = Code::from_source("wat", "(module)");
    let out = CodeToDocumentAdapter::new()
        .adapt(Media::code(src_code))
        .expect("code -> document");
    let Media::Document { document, .. } = out else {
        panic!("expected Media::Document");
    };
    assert_eq!(
        document.blocks,
        vec![Block::CodeBlock {
            language: Some("wat".to_owned()),
            code: "(module)".to_owned(),
        }]
    );

    let bin_code = Code::from_binary("wasm", b"\x00asm\x01\x00\x00\x00".to_vec());
    let bin_out = CodeToDocumentAdapter::new()
        .adapt(Media::code(bin_code))
        .expect("binary code -> document");
    let Media::Document {
        document: bin_doc, ..
    } = bin_out
    else {
        panic!("expected Media::Document");
    };
    let Block::CodeBlock { language, code } = &bin_doc.blocks[0] else {
        panic!("expected Block::CodeBlock");
    };
    assert_eq!(language.as_deref(), Some("hexdump"));
    assert!(code.contains("00 61 73 6d"));
    assert!(code.contains("|.asm....|"));
}

#[test]
fn adapters_reject_incompatible_media() {
    let data = Media::data(DataValue::Null);
    assert!(matches!(
        SpreadsheetToDataAdapter::new().adapt(data.clone()),
        Err(Error::IncompatibleMedium {
            expected: Medium::Spreadsheet,
            actual: Medium::Data,
        })
    ));
    assert!(matches!(
        ArchiveToDataAdapter::new().adapt(data.clone()),
        Err(Error::IncompatibleMedium {
            expected: Medium::Archive,
            actual: Medium::Data,
        })
    ));
    assert!(matches!(
        AudioToImageAdapter::new().adapt(data.clone()),
        Err(Error::IncompatibleMedium {
            expected: Medium::Audio,
            actual: Medium::Data,
        })
    ));
    assert!(matches!(
        FontToImageAdapter::new().adapt(data.clone()),
        Err(Error::IncompatibleMedium {
            expected: Medium::Font,
            actual: Medium::Data,
        })
    ));
    assert!(matches!(
        ImageToDocumentAdapter::new().adapt(data.clone()),
        Err(Error::IncompatibleMedium {
            expected: Medium::Image,
            actual: Medium::Data,
        })
    ));
    assert!(matches!(
        CodeToDocumentAdapter::new().adapt(data),
        Err(Error::IncompatibleMedium {
            expected: Medium::Code,
            actual: Medium::Data,
        })
    ));
}

// ---------------------------------------------------------------------------
// Multi-hop ConversionGraph integration tests
// ---------------------------------------------------------------------------

fn build_full_graph() -> ConversionGraph {
    let mut registry = Registry::new();
    tradux_data::register_all(&mut registry);
    tradux_archives::register_all(&mut registry);
    tradux_audio::register_all(&mut registry);
    tradux_fonts::register_all(&mut registry);
    tradux_code::register_all(&mut registry);
    register_all(&mut registry);

    registry.register_encoder(DocumentSummaryEncoder::new());
    registry.register_encoder(ImageDimEncoder::new());
    registry.register_decoder(MockImageDecoder::new());
    registry.register_decoder(MockSpreadsheetDecoder::new());

    ConversionGraph::new(registry)
}

#[test]
fn graph_prefers_direct_same_medium_path_over_adapter_detour() {
    let graph = build_full_graph();
    let plan = graph
        .plan(&FormatId::new("json"), &FormatId::new("yaml"))
        .expect("json -> yaml plan");
    assert!(
        !plan
            .steps
            .iter()
            .any(|s| matches!(s, PlanStep::Adapt { .. })),
        "direct data conversion must not traverse cross-medium adapters"
    );
    assert!(plan.estimated_cost < Cost::CROSS_MEDIUM);
}

#[test]
fn graph_tar_to_json_and_csv_via_archive_adapter() {
    let graph = build_full_graph();

    let archive = Archive::new(vec![
        ArchiveEntry::file("hello.txt", b"hello world".to_vec()),
        ArchiveEntry::directory("sub/"),
    ]);
    let mut tar_bytes = Vec::new();
    tradux_archives::tar_fmt::TarEncoder
        .encode(&Media::archive(archive), &mut tar_bytes)
        .expect("tar encode");

    let mut json_out = Vec::new();
    let report = graph
        .convert(
            &FormatId::new("tar"),
            &FormatId::new("json"),
            &mut Cursor::new(&tar_bytes),
            &mut json_out,
        )
        .expect("tar -> json");
    assert!(report.plan.steps.iter().any(|s| matches!(
        s,
        PlanStep::Adapt {
            adapter: "archive-to-data",
            ..
        }
    )));
    let json_str = String::from_utf8(json_out).expect("utf8 json");
    assert!(json_str.contains("hello.txt"));
    assert!(json_str.contains("\"size\": 11") || json_str.contains("\"size\":11"));

    let mut csv_out = Vec::new();
    graph
        .convert(
            &FormatId::new("tar"),
            &FormatId::new("csv"),
            &mut Cursor::new(&tar_bytes),
            &mut csv_out,
        )
        .expect("tar -> csv");
    let csv_str = String::from_utf8(csv_out).expect("utf8 csv");
    assert!(csv_str.contains("path,kind,size,mode,mtime"));
    assert!(csv_str.contains("hello.txt,file,11"));
}

#[test]
fn graph_midi_to_image_three_hop_chain() {
    let graph = build_full_graph();

    let mut track = MidiTrack::new();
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
    track
        .events
        .push(TimedMidiEvent::new(0, MidiEvent::EndOfTrack));
    let midi = SymbolicAudio::new(480, vec![track]);
    let mut midi_bytes = Vec::new();
    tradux_audio::midi::MidiEncoder
        .encode(&Media::symbolic_audio(midi), &mut midi_bytes)
        .expect("midi encode");

    let mut out = Vec::new();
    let report = graph
        .convert(
            &FormatId::new("midi"),
            &FormatId::new("img-dim"),
            &mut Cursor::new(&midi_bytes),
            &mut out,
        )
        .expect("midi -> audio -> image");
    assert!(report.plan.steps.iter().any(|s| matches!(
        s,
        PlanStep::Adapt {
            adapter: "midi-to-audio",
            ..
        }
    )));
    assert!(report.plan.steps.iter().any(|s| matches!(
        s,
        PlanStep::Adapt {
            adapter: "audio-to-image",
            ..
        }
    )));
    assert_eq!(String::from_utf8(out).expect("utf8"), "800x200:640000");
}

#[test]
fn graph_ttf_to_image_and_wat_to_document_and_json_to_document() {
    let graph = build_full_graph();

    // TTF -> FontToImageAdapter -> Image
    let ttf = sample_ttf_bytes();
    let mut img_out = Vec::new();
    let ttf_report = graph
        .convert(
            &FormatId::new("ttf"),
            &FormatId::new("img-dim"),
            &mut Cursor::new(&ttf),
            &mut img_out,
        )
        .expect("ttf -> image");
    assert!(ttf_report.plan.steps.iter().any(|s| matches!(
        s,
        PlanStep::Adapt {
            adapter: "font-to-image",
            ..
        }
    )));
    assert_ne!(img_out, b"");

    // WAT -> CodeToDocumentAdapter -> Document
    let wat_src = b"(module (func (export \"answer\") (result i32) i32.const 42))";
    let mut doc_out = Vec::new();
    graph
        .convert(
            &FormatId::new("wat"),
            &FormatId::new("doc-summary"),
            &mut Cursor::new(wat_src),
            &mut doc_out,
        )
        .expect("wat -> document");
    let doc_str = String::from_utf8(doc_out).expect("utf8");
    assert!(doc_str.contains("CODE(wat):"));
    assert!(doc_str.contains("answer"));

    // JSON -> DataToDocumentAdapter -> Document
    let json_src = br#"[{"city":"Paris","pop":2161000}]"#;
    let mut json_doc = Vec::new();
    graph
        .convert(
            &FormatId::new("json"),
            &FormatId::new("doc-summary"),
            &mut Cursor::new(json_src),
            &mut json_doc,
        )
        .expect("json -> document");
    let json_doc_str = String::from_utf8(json_doc).expect("utf8");
    assert!(json_doc_str.contains("TABLE_HDR: city|pop"));
    assert!(json_doc_str.contains("TABLE_ROW: Paris|2161000"));

    // MockSpreadsheet -> SpreadsheetToDocumentAdapter -> Document
    let mut sheet_doc = Vec::new();
    graph
        .convert(
            &FormatId::new("mock-sheet"),
            &FormatId::new("doc-summary"),
            &mut Cursor::new(&[]),
            &mut sheet_doc,
        )
        .expect("spreadsheet -> document");
    let sheet_doc_str = String::from_utf8(sheet_doc).expect("utf8");
    assert!(sheet_doc_str.contains("H2: Budget"));
    assert!(sheet_doc_str.contains("TABLE_ROW: Books|42"));

    // MockImage -> ImageToDocumentAdapter -> Document
    let mut ascii_doc = Vec::new();
    graph
        .convert(
            &FormatId::new("mock-img"),
            &FormatId::new("doc-summary"),
            &mut Cursor::new(&[]),
            &mut ascii_doc,
        )
        .expect("image -> document");
    let ascii_str = String::from_utf8(ascii_doc).expect("utf8");
    assert!(ascii_str.contains("CODE(text):"));
}
