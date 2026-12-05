//! Integration, end-to-end, and A -> B -> A matrix tests for `tradux-documents`.

#![cfg(feature = "all")]

use std::io::Cursor;

use tradux_core::Alignment;
use tradux_core::Block;
use tradux_core::CellValue;
use tradux_core::ConversionGraph;
use tradux_core::Decoder as _;
use tradux_core::Document;
use tradux_core::Encoder as _;
use tradux_core::FormatId;
use tradux_core::Inline;
use tradux_core::Media;
use tradux_core::Registry;
use tradux_core::Sheet;
use tradux_core::Spreadsheet;
use tradux_documents::docx::DocxEncoder;
use tradux_documents::epub::EpubEncoder;
use tradux_documents::ods::OdsEncoder;
use tradux_documents::pdf::PdfEncoder;
use tradux_documents::register_all;
use tradux_documents::xlsx::XlsxEncoder;
use tradux_test_harness::MatrixRunner;
use tradux_test_harness::Sample;

fn build_graph() -> ConversionGraph {
    let mut registry = Registry::new();
    register_all(&mut registry);
    ConversionGraph::new(registry)
}

fn convert(graph: &ConversionGraph, from: &'static str, to: &'static str, input: &[u8]) -> Vec<u8> {
    let mut src = Cursor::new(input);
    let mut dst = Vec::new();
    let report = graph
        .convert(&FormatId::new(from), &FormatId::new(to), &mut src, &mut dst)
        .unwrap_or_else(|err| panic!("conversion {from} -> {to} failed: {err}"));
    assert_ne!(report.plan.steps.len(), 0);
    dst
}

fn sample_rich_document() -> Document {
    Document::new(vec![
        Block::Heading {
            level: 1,
            content: vec![Inline::Text("Tradux Document Test".to_owned())],
        },
        Block::Paragraph(vec![
            Inline::Text("Hello ".to_owned()),
            Inline::Strong(vec![Inline::Text("bold".to_owned())]),
            Inline::Text(" and ".to_owned()),
            Inline::Emphasis(vec![Inline::Text("italic".to_owned())]),
            Inline::Text(" with ".to_owned()),
            Inline::Code("inline_code".to_owned()),
            Inline::Text(".".to_owned()),
        ]),
        Block::List {
            ordered: false,
            start: None,
            items: vec![
                vec![Block::Paragraph(vec![Inline::Text(
                    "First item".to_owned(),
                )])],
                vec![Block::Paragraph(vec![Inline::Text(
                    "Second item".to_owned(),
                )])],
            ],
        },
        Block::Table {
            headers: vec![
                vec![Inline::Text("Name".to_owned())],
                vec![Inline::Text("Value".to_owned())],
            ],
            alignments: vec![Alignment::None, Alignment::None],
            rows: vec![vec![
                vec![Inline::Text("Alpha".to_owned())],
                vec![Inline::Text("42".to_owned())],
            ]],
        },
    ])
}

fn sample_spreadsheet() -> Spreadsheet {
    Spreadsheet::new(vec![
        Sheet::new(
            "Metrics",
            vec![
                vec![
                    CellValue::String("Item".to_owned()),
                    CellValue::String("Count".to_owned()),
                    CellValue::String("Ratio".to_owned()),
                    CellValue::String("Active".to_owned()),
                ],
                vec![
                    CellValue::String("Widgets".to_owned()),
                    CellValue::Int(42),
                    CellValue::Float(3.5),
                    CellValue::Bool(true),
                ],
                vec![
                    CellValue::String("Gadgets".to_owned()),
                    CellValue::Int(7),
                    CellValue::Float(0.25),
                    CellValue::Bool(false),
                ],
            ],
        ),
        Sheet::new(
            "Summary",
            vec![vec![
                CellValue::String("Total".to_owned()),
                CellValue::Int(49),
            ]],
        ),
    ])
}

#[test]
fn end_to_end_markdown_to_pdf_to_txt() {
    let graph = build_graph();
    let md = b"# Quarterly Report\n\nThis is **bold** and *italic* text.\n\n- Alpha\n- Beta\n";

    let pdf_bytes = convert(&graph, "markdown", "pdf", md);
    assert!(
        pdf_bytes.starts_with(b"%PDF-"),
        "expected valid PDF header, got {:?}",
        &pdf_bytes[..pdf_bytes.len().min(16)]
    );

    let txt_bytes = convert(&graph, "pdf", "txt", &pdf_bytes);
    let txt = String::from_utf8(txt_bytes).expect("valid UTF-8 text");
    assert!(txt.contains("Quarterly Report"), "got: {txt:?}");
    assert!(txt.contains("bold"), "got: {txt:?}");
    assert!(txt.contains("Alpha"), "got: {txt:?}");
    assert!(txt.contains("Beta"), "got: {txt:?}");
}

#[test]
fn end_to_end_xlsx_to_ods_and_back() {
    let graph = build_graph();
    let workbook = sample_spreadsheet();

    let mut xlsx_bytes = Vec::new();
    XlsxEncoder
        .encode(&Media::spreadsheet(workbook.clone()), &mut xlsx_bytes)
        .expect("encode xlsx");

    let ods_bytes = convert(&graph, "xlsx", "ods", &xlsx_bytes);
    let back_xlsx = convert(&graph, "ods", "xlsx", &ods_bytes);

    let mut cursor = Cursor::new(back_xlsx);
    let decoded = tradux_documents::xlsx::XlsxDecoder
        .decode(&mut cursor)
        .expect("decode round-tripped xlsx");

    assert_eq!(decoded, Media::spreadsheet(workbook));
}

#[test]
fn end_to_end_docx_epub_html_markdown_typst() {
    let graph = build_graph();
    let doc = sample_rich_document();

    let mut docx_bytes = Vec::new();
    DocxEncoder
        .encode(&Media::document(doc), &mut docx_bytes)
        .expect("encode docx");

    let epub_bytes = convert(&graph, "docx", "epub", &docx_bytes);
    let html_bytes = convert(&graph, "epub", "html", &epub_bytes);
    let md_bytes = convert(&graph, "html", "markdown", &html_bytes);
    let typst_bytes = convert(&graph, "markdown", "typst", &md_bytes);

    let typst = String::from_utf8(typst_bytes).expect("valid UTF-8 typst");
    assert!(typst.contains("= Tradux Document Test"), "got: {typst}");
    assert!(typst.contains("*bold*"), "got: {typst}");
    assert!(typst.contains("_italic_"), "got: {typst}");
    assert!(typst.contains("`inline_code`"), "got: {typst}");
}

#[test]
fn end_to_end_subtitles_and_rtf() {
    let graph = build_graph();

    let srt = b"1\n00:00:00,000 --> 00:00:03,000\nHello world\n\n2\n00:00:03,000 --> 00:00:06,000\nSecond line\n";
    let vtt = convert(&graph, "srt", "vtt", srt);
    let vtt_str = String::from_utf8(vtt.clone()).expect("valid UTF-8 vtt");
    assert!(vtt_str.starts_with("WEBVTT"));
    assert!(vtt_str.contains("Hello world"));
    assert!(vtt_str.contains("Second line"));

    let back_srt = convert(&graph, "vtt", "srt", &vtt);
    assert_eq!(back_srt, srt);

    let rtf = br"{\rtf1\ansi\deff0{\fonttbl{\f0 Helvetica;}}\uc1\pard Hello {\b bold} and {\i italic}\par Second paragraph}";
    let html = convert(&graph, "rtf", "html", rtf);
    let html_str = String::from_utf8(html).expect("valid UTF-8 html");
    assert!(
        html_str.contains("<strong>bold</strong>"),
        "got: {html_str}"
    );
    assert!(html_str.contains("<em>italic</em>"), "got: {html_str}");
    assert!(html_str.contains("Second paragraph"), "got: {html_str}");
}

#[test]
fn decoders_reject_malformed_inputs_without_panicking() {
    let junk_cases: &[&[u8]] = &[
        b"",
        b"not a valid file at all",
        &[0x00, 0xFF, 0xFE, 0x01, 0x02, 0x80],
        b"PK\x03\x04truncated zip header",
        b"%PDF-1.7\ncorrupted body\n%%EOF",
    ];

    for &junk in junk_cases {
        let _ = tradux_documents::markdown::MarkdownDecoder.decode(&mut Cursor::new(junk));
        let _ = tradux_documents::html::HtmlDecoder.decode(&mut Cursor::new(junk));
        let _ = tradux_documents::typst::TypstDecoder.decode(&mut Cursor::new(junk));
        let _ = tradux_documents::docx::DocxDecoder.decode(&mut Cursor::new(junk));
        let _ = tradux_documents::epub::EpubDecoder.decode(&mut Cursor::new(junk));
        let _ = tradux_documents::txt::TxtDecoder.decode(&mut Cursor::new(junk));
        let _ = tradux_documents::rtf::RtfDecoder.decode(&mut Cursor::new(junk));
        let _ = tradux_documents::srt::SrtDecoder.decode(&mut Cursor::new(junk));
        let _ = tradux_documents::vtt::VttDecoder.decode(&mut Cursor::new(junk));
        let _ = tradux_documents::xlsx::XlsxDecoder.decode(&mut Cursor::new(junk));
        let _ = tradux_documents::ods::OdsDecoder.decode(&mut Cursor::new(junk));
        let _ = tradux_documents::pdf::PdfDecoder.decode(&mut Cursor::new(junk));
    }

    assert!(
        tradux_documents::rtf::RtfDecoder
            .decode(&mut Cursor::new(b"plain text"))
            .is_err()
    );
    assert!(
        tradux_documents::vtt::VttDecoder
            .decode(&mut Cursor::new(b"not vtt"))
            .is_err()
    );
    assert!(
        tradux_documents::srt::SrtDecoder
            .decode(&mut Cursor::new(b"no timestamps"))
            .is_err()
    );
    assert!(
        tradux_documents::docx::DocxDecoder
            .decode(&mut Cursor::new(b"not zip"))
            .is_err()
    );
    assert!(
        tradux_documents::epub::EpubDecoder
            .decode(&mut Cursor::new(b"not zip"))
            .is_err()
    );
    assert!(
        tradux_documents::xlsx::XlsxDecoder
            .decode(&mut Cursor::new(b"not zip"))
            .is_err()
    );
    assert!(
        tradux_documents::ods::OdsDecoder
            .decode(&mut Cursor::new(b"not zip"))
            .is_err()
    );
    assert!(
        tradux_documents::pdf::PdfDecoder
            .decode(&mut Cursor::new(b"not pdf"))
            .is_err()
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "constructs fixtures for all 12 formats and runs the full A->B->A matrix"
)]
fn round_trip_matrix_all_document_and_spreadsheet_formats() {
    let graph = build_graph();
    let prov = "self-generated, MIT OR Apache-2.0";

    let mut docx_bytes = Vec::new();
    DocxEncoder
        .encode(&Media::document(sample_rich_document()), &mut docx_bytes)
        .expect("encode docx sample");

    let mut epub_bytes = Vec::new();
    EpubEncoder
        .encode(&Media::document(sample_rich_document()), &mut epub_bytes)
        .expect("encode epub sample");

    let mut xlsx_bytes = Vec::new();
    XlsxEncoder
        .encode(&Media::spreadsheet(sample_spreadsheet()), &mut xlsx_bytes)
        .expect("encode xlsx sample");

    let mut ods_bytes = Vec::new();
    OdsEncoder
        .encode(&Media::spreadsheet(sample_spreadsheet()), &mut ods_bytes)
        .expect("encode ods sample");

    let pdf_doc = tradux_core::FixedDocument::new(vec![{
        let mut p = tradux_core::FixedPage::new(595.28, 841.89);
        p.text = "Hello PDF World".to_owned();
        p.runs.push(tradux_core::FixedTextRun::new(
            "Hello PDF World",
            54.0,
            750.0,
            12.0,
        ));
        p
    }]);
    let mut pdf_bytes = Vec::new();
    PdfEncoder
        .encode(&Media::fixed_document(pdf_doc), &mut pdf_bytes)
        .expect("encode pdf sample");

    let samples = vec![
        Sample::new(
            "rich-md",
            "markdown",
            b"# Heading\n\nHello **bold** and *italic*.\n".to_vec(),
            prov,
        ),
        Sample::new(
            "semantic-html",
            "html",
            b"<!DOCTYPE html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n</head>\n<body>\n<h1>Heading</h1>\n<p>Hello <strong>bold</strong> and <em>italic</em>.</p>\n</body>\n</html>\n".to_vec(),
            prov,
        ),
        Sample::new(
            "markup-typst",
            "typst",
            b"= Heading\n\nHello *bold* and _italic_.\n".to_vec(),
            prov,
        ),
        Sample::new("package-docx", "docx", docx_bytes, prov),
        Sample::new("book-epub", "epub", epub_bytes, prov),
        Sample::new("plain-txt", "txt", b"First paragraph\n\nSecond paragraph\n".to_vec(), prov),
        Sample::new(
            "styled-rtf",
            "rtf",
            br"{\rtf1\ansi\deff0{\fonttbl{\f0 Helvetica;}}\uc1\pard Hello {\b bold} world}".to_vec(),
            prov,
        ),
        Sample::new(
            "cues-srt",
            "srt",
            b"1\n00:00:00,000 --> 00:00:03,000\nFirst cue\n\n2\n00:00:03,000 --> 00:00:06,000\nSecond cue\n".to_vec(),
            prov,
        ),
        Sample::new(
            "cues-vtt",
            "vtt",
            b"WEBVTT\n\n00:00:00.000 --> 00:00:03.000\nFirst cue\n\n00:00:03.000 --> 00:00:06.000\nSecond cue\n".to_vec(),
            prov,
        ),
        Sample::new("workbook-xlsx", "xlsx", xlsx_bytes, prov),
        Sample::new("workbook-ods", "ods", ods_bytes, prov),
        Sample::new("page-pdf", "pdf", pdf_bytes, prov),
    ];

    let targets: Vec<FormatId> = [
        "markdown", "html", "typst", "docx", "epub", "txt", "rtf", "srt", "vtt", "xlsx", "ods",
        "pdf",
    ]
    .into_iter()
    .map(FormatId::new)
    .collect();

    let runner = MatrixRunner::new(&graph);
    let report = runner.run_matrix(&samples, &targets);

    let failures: Vec<_> = report.failures().collect();
    assert!(
        failures.is_empty(),
        "matrix had {} failures:\n{:#?}",
        failures.len(),
        failures
    );
    assert_ne!(report.entries.len(), 0);

    let baseline_path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/matrix_baseline.md");
    if std::env::var_os("TRADUX_UPDATE_BASELINE").is_some() {
        std::fs::write(baseline_path, report.to_markdown()).expect("write baseline");
    }

    let baseline_md = std::fs::read_to_string(baseline_path).expect("read matrix_baseline.md");
    let baseline = tradux_test_harness::MatrixReport::parse_markdown(&baseline_md)
        .expect("parse matrix_baseline.md");
    report
        .check_against_baseline(&baseline)
        .unwrap_or_else(|regressions| panic!("matrix regressions: {regressions:#?}"));
}
