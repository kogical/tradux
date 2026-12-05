#![no_main]

use std::io::Cursor;

use libfuzzer_sys::fuzz_target;
use tradux_core::Decoder as _;

fuzz_target!(|data: &[u8]| {
    let _ = tradux_documents::markdown::MarkdownDecoder.decode(&mut Cursor::new(data));
    let _ = tradux_documents::html::HtmlDecoder.decode(&mut Cursor::new(data));
    let _ = tradux_documents::typst::TypstDecoder.decode(&mut Cursor::new(data));
    let _ = tradux_documents::docx::DocxDecoder.decode(&mut Cursor::new(data));
    let _ = tradux_documents::epub::EpubDecoder.decode(&mut Cursor::new(data));
    let _ = tradux_documents::txt::TxtDecoder.decode(&mut Cursor::new(data));
    let _ = tradux_documents::rtf::RtfDecoder.decode(&mut Cursor::new(data));
    let _ = tradux_documents::srt::SrtDecoder.decode(&mut Cursor::new(data));
    let _ = tradux_documents::vtt::VttDecoder.decode(&mut Cursor::new(data));
    let _ = tradux_documents::xlsx::XlsxDecoder.decode(&mut Cursor::new(data));
    let _ = tradux_documents::ods::OdsDecoder.decode(&mut Cursor::new(data));
    let _ = tradux_documents::pdf::PdfDecoder.decode(&mut Cursor::new(data));
});
