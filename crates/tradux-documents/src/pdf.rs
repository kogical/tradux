//! Portable Document Format (`pdf`) decoder and encoder.
//!
//! Implemented from the public ISO 32000-1 / PDF 1.7 specification:
//! [PDF 1.7 Reference (ISO 32000-1)](https://opensource.adobe.com/dc-acrobat-sdk-docs/pdfstandards/PDF32000_2008.pdf).

#[cfg(feature = "pdf-encode")]
use std::io;

use tradux_core::FixedPage;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::Result;
#[cfg(feature = "pdf-encode")]
use tradux_core::{Cost, Encoder, Lossiness};
#[cfg(feature = "pdf-decode")]
use tradux_core::{Decoder, Error, FixedDocument, FixedTextRun, ReadSeek};

#[cfg(feature = "pdf-encode")]
use crate::common::expect_fixed_document;
#[cfg(feature = "pdf-decode")]
use crate::common::read_all_bytes;

/// Static format descriptor for PDF (`pdf`).
pub static PDF_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("pdf"),
    name: "PDF",
    medium: Medium::FixedLayout,
    extensions: &["pdf"],
    mime_types: &["application/pdf"],
    lossless: true,
};

/// Default A4 page width in PostScript points (`1/72` inch).
pub const A4_WIDTH_PT: f32 = 595.28;
/// Default A4 page height in PostScript points (`1/72` inch).
pub const A4_HEIGHT_PT: f32 = 841.89;

/// Decodes PDF files into [`Media::FixedDocument`] via `lopdf`, extracting
/// per-page dimensions and text content.
#[cfg(feature = "pdf-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct PdfDecoder;

#[cfg(feature = "pdf-decode")]
impl Decoder for PdfDecoder {
    fn format(&self) -> &FormatInfo {
        &PDF_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let bytes = read_all_bytes(src)?;
        let doc = lopdf::Document::load_mem(&bytes)
            .map_err(|err| Error::decode(PDF_FORMAT.id.clone(), format!("invalid PDF: {err}")))?;

        let page_map = doc.get_pages();
        let mut pages = Vec::with_capacity(page_map.len());

        for (&page_num, &page_id) in &page_map {
            let (width_pt, height_pt) = page_dimensions(&doc, page_id);
            let extracted = doc.extract_text(&[page_num]).unwrap_or_default();
            let normalized = extracted.replace("\r\n", "\n").replace('\r', "\n");

            let mut page = FixedPage::new(width_pt, height_pt);
            normalized.trim().clone_into(&mut page.text);

            let mut y = (height_pt - 54.0).max(36.0);
            for line in page.text.lines() {
                let trimmed = line.trim();
                if !trimmed.is_empty() {
                    page.runs.push(FixedTextRun::new(trimmed, 54.0, y, 11.0));
                }
                y -= 15.0;
            }
            pages.push(page);
        }

        let mut fixed = FixedDocument::new(pages);
        fixed.raw_pdf = Some(bytes);
        Ok(Media::fixed_document(fixed))
    }
}

#[cfg(feature = "pdf-decode")]
fn page_dimensions(doc: &lopdf::Document, page_id: lopdf::ObjectId) -> (f32, f32) {
    let Ok(page_dict) = doc.get_dictionary(page_id) else {
        return (A4_WIDTH_PT, A4_HEIGHT_PT);
    };
    let Ok(media_box) = page_dict.get(b"MediaBox").and_then(lopdf::Object::as_array) else {
        return (A4_WIDTH_PT, A4_HEIGHT_PT);
    };
    if media_box.len() < 4 {
        return (A4_WIDTH_PT, A4_HEIGHT_PT);
    }
    let x0 = obj_to_f32(&media_box[0]).unwrap_or(0.0);
    let y0 = obj_to_f32(&media_box[1]).unwrap_or(0.0);
    let x1 = obj_to_f32(&media_box[2]).unwrap_or(A4_WIDTH_PT);
    let y1 = obj_to_f32(&media_box[3]).unwrap_or(A4_HEIGHT_PT);
    let w = (x1 - x0).abs();
    let h = (y1 - y0).abs();
    if w > 1.0 && h > 1.0 {
        (w, h)
    } else {
        (A4_WIDTH_PT, A4_HEIGHT_PT)
    }
}

#[cfg(feature = "pdf-decode")]
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "PDF MediaBox coordinates are small PostScript point numbers"
)]
fn obj_to_f32(obj: &lopdf::Object) -> Option<f32> {
    match obj {
        lopdf::Object::Real(v) => Some(*v as f32),
        lopdf::Object::Integer(v) => Some(*v as f32),
        _ => None,
    }
}

/// Encodes [`Media::FixedDocument`] into PDF 1.7 via `pdf-writer`.
#[cfg(feature = "pdf-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct PdfEncoder;

#[cfg(feature = "pdf-encode")]
impl Encoder for PdfEncoder {
    fn format(&self) -> &FormatInfo {
        &PDF_FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        if let Media::FixedDocument { document, .. } = media {
            if document.raw_pdf.is_some() {
                return Lossiness::lossless();
            }
            if document.pages.iter().any(|p| !p.images.is_empty()) {
                return Lossiness::lossy(
                    Cost::LOSSY,
                    vec!["PDF encoder does not yet embed raster FixedImage entries"],
                );
            }
        }
        Lossiness::lossless()
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        use pdf_writer::Content;
        use pdf_writer::Finish as _;
        use pdf_writer::Name;
        use pdf_writer::Pdf;
        use pdf_writer::Rect;
        use pdf_writer::Ref;
        use pdf_writer::Str;

        let fixed = expect_fixed_document(media)?;

        if let Some(raw) = &fixed.raw_pdf {
            dst.write_all(raw)?;
            return Ok(());
        }

        let mut pdf = Pdf::new();
        let mut next_id = 1_i32;
        let mut alloc = || {
            let id = Ref::new(next_id);
            next_id += 1;
            id
        };

        let catalog_id = alloc();
        let pages_id = alloc();
        let font_sans_id = alloc();
        let font_mono_id = alloc();

        let pages_to_write: Vec<&FixedPage> = if fixed.pages.is_empty() {
            Vec::new()
        } else {
            fixed.pages.iter().collect()
        };

        let page_count = pages_to_write.len().max(1);
        let mut page_ids = Vec::with_capacity(page_count);
        let mut content_ids = Vec::with_capacity(page_count);
        for _ in 0..page_count {
            page_ids.push(alloc());
            content_ids.push(alloc());
        }

        pdf.catalog(catalog_id).pages(pages_id);
        let count_i32 = i32::try_from(page_ids.len()).unwrap_or(i32::MAX);
        pdf.pages(pages_id)
            .kids(page_ids.iter().copied())
            .count(count_i32);

        pdf.type1_font(font_sans_id)
            .base_font(Name(b"Helvetica"))
            .encoding_predefined(Name(b"WinAnsiEncoding"));
        pdf.type1_font(font_mono_id)
            .base_font(Name(b"Courier"))
            .encoding_predefined(Name(b"WinAnsiEncoding"));

        let default_page = FixedPage::new(A4_WIDTH_PT, A4_HEIGHT_PT);

        for idx in 0..page_count {
            let page = pages_to_write.get(idx).copied().unwrap_or(&default_page);
            let current_page_id = page_ids[idx];
            let content_id = content_ids[idx];

            let mut page_writer = pdf.page(current_page_id);
            page_writer
                .parent(pages_id)
                .media_box(Rect::new(0.0, 0.0, page.width_pt, page.height_pt))
                .contents(content_id);
            let mut resources = page_writer.resources();
            let mut fonts = resources.fonts();
            fonts.pair(Name(b"F1"), font_sans_id);
            fonts.pair(Name(b"F2"), font_mono_id);
            fonts.finish();
            resources.finish();
            page_writer.finish();

            let mut content = Content::new();
            if !page.runs.is_empty() {
                for run in &page.runs {
                    let font_key = match run.font_name.as_deref() {
                        Some("Courier" | "monospace") => b"F2".as_slice(),
                        _ => b"F1".as_slice(),
                    };
                    let encoded = encode_winansi(&run.text);
                    content.begin_text();
                    content.set_font(Name(font_key), run.font_size_pt.max(6.0));
                    content.next_line(run.x_pt, run.y_pt);
                    content.show(Str(&encoded));
                    content.end_text();
                }
            } else if !page.text.is_empty() {
                let mut y = (page.height_pt - 54.0).max(36.0);
                for line in page.text.lines() {
                    let encoded = encode_winansi(line);
                    content.begin_text();
                    content.set_font(Name(b"F1"), 11.0);
                    content.next_line(54.0, y);
                    content.show(Str(&encoded));
                    content.end_text();
                    y -= 15.0;
                }
            }
            pdf.stream(content_id, &content.finish());
        }

        let bytes = pdf.finish();
        dst.write_all(&bytes)?;
        Ok(())
    }
}

#[cfg(feature = "pdf-encode")]
fn encode_winansi(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for ch in text.chars() {
        let code = ch as u32;
        if (0x20..=0x7E).contains(&code) || (0xA0..=0xFF).contains(&code) {
            out.push(u8::try_from(code).unwrap_or(b'?'));
        } else if ch == '\t' {
            out.extend_from_slice(b"    ");
        } else {
            out.push(b'?');
        }
    }
    out
}
