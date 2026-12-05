//! Document, spreadsheet, and fixed-layout (PDF) format codecs and adapters for
//! [Tradux](https://crates.io/crates/tradux).
//!
//! All codecs are synchronous, pure-Rust, free of `unsafe` code, and target
//! `wasm32-unknown-unknown` as well as native platforms.
//!
//! # Supported formats
//!
//! - **Documents (`Medium::Document`):** Markdown (`markdown`), HTML (`html`),
//!   Typst (`typst`), DOCX (`docx`), EPUB (`epub`), Plain Text (`txt`),
//!   RTF (`rtf`), `SubRip` (`srt`), `WebVTT` (`vtt`).
//! - **Spreadsheets (`Medium::Spreadsheet`):** XLSX (`xlsx`), ODS (`ods`).
//! - **Fixed-layout (`Medium::FixedLayout`):** PDF (`pdf`).
//! - **Adapters:** [`DocumentToFixedDocument`] and [`FixedDocumentToDocument`].

mod common;

pub mod adapters;
#[cfg(any(feature = "docx-decode", feature = "docx-encode"))]
pub mod docx;
#[cfg(any(feature = "epub-decode", feature = "epub-encode"))]
pub mod epub;
#[cfg(any(feature = "html-decode", feature = "html-encode"))]
pub mod html;
#[cfg(any(feature = "markdown-decode", feature = "markdown-encode"))]
pub mod markdown;
#[cfg(any(feature = "ods-decode", feature = "ods-encode"))]
pub mod ods;
#[cfg(any(feature = "pdf-decode", feature = "pdf-encode"))]
pub mod pdf;
#[cfg(any(feature = "rtf-decode", feature = "rtf-encode"))]
pub mod rtf;
#[cfg(any(feature = "srt-decode", feature = "srt-encode"))]
pub mod srt;
#[cfg(any(feature = "txt-decode", feature = "txt-encode"))]
pub mod txt;
#[cfg(any(feature = "typst-decode", feature = "typst-encode"))]
pub mod typst;
#[cfg(any(feature = "vtt-decode", feature = "vtt-encode"))]
pub mod vtt;
#[cfg(any(feature = "xlsx-decode", feature = "xlsx-encode"))]
pub mod xlsx;

use tradux_core::Registry;

pub use adapters::DocumentToFixedDocument;
pub use adapters::FixedDocumentToDocument;

/// Register all enabled document, spreadsheet, and PDF codecs along with the
/// [`DocumentToFixedDocument`] and [`FixedDocumentToDocument`] adapters in
/// `registry`.
pub fn register_all(registry: &mut Registry) {
    registry.register_adapter(DocumentToFixedDocument);
    registry.register_adapter(FixedDocumentToDocument);

    #[cfg(feature = "markdown-decode")]
    registry.register_decoder(markdown::MarkdownDecoder);
    #[cfg(feature = "markdown-encode")]
    registry.register_encoder(markdown::MarkdownEncoder);

    #[cfg(feature = "html-decode")]
    registry.register_decoder(html::HtmlDecoder);
    #[cfg(feature = "html-encode")]
    registry.register_encoder(html::HtmlEncoder);

    #[cfg(feature = "typst-decode")]
    registry.register_decoder(typst::TypstDecoder);
    #[cfg(feature = "typst-encode")]
    registry.register_encoder(typst::TypstEncoder);

    #[cfg(feature = "docx-decode")]
    registry.register_decoder(docx::DocxDecoder);
    #[cfg(feature = "docx-encode")]
    registry.register_encoder(docx::DocxEncoder);

    #[cfg(feature = "epub-decode")]
    registry.register_decoder(epub::EpubDecoder);
    #[cfg(feature = "epub-encode")]
    registry.register_encoder(epub::EpubEncoder);

    #[cfg(feature = "txt-decode")]
    registry.register_decoder(txt::TxtDecoder);
    #[cfg(feature = "txt-encode")]
    registry.register_encoder(txt::TxtEncoder);

    #[cfg(feature = "rtf-decode")]
    registry.register_decoder(rtf::RtfDecoder);
    #[cfg(feature = "rtf-encode")]
    registry.register_encoder(rtf::RtfEncoder);

    #[cfg(feature = "srt-decode")]
    registry.register_decoder(srt::SrtDecoder);
    #[cfg(feature = "srt-encode")]
    registry.register_encoder(srt::SrtEncoder);

    #[cfg(feature = "vtt-decode")]
    registry.register_decoder(vtt::VttDecoder);
    #[cfg(feature = "vtt-encode")]
    registry.register_encoder(vtt::VttEncoder);

    #[cfg(feature = "xlsx-decode")]
    registry.register_decoder(xlsx::XlsxDecoder);
    #[cfg(feature = "xlsx-encode")]
    registry.register_encoder(xlsx::XlsxEncoder);

    #[cfg(feature = "ods-decode")]
    registry.register_decoder(ods::OdsDecoder);
    #[cfg(feature = "ods-encode")]
    registry.register_encoder(ods::OdsEncoder);

    #[cfg(feature = "pdf-decode")]
    registry.register_decoder(pdf::PdfDecoder);
    #[cfg(feature = "pdf-encode")]
    registry.register_encoder(pdf::PdfEncoder);
}
