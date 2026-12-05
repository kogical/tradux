//! Plain text (`txt`) decoder and encoder.
//!
//! Implemented from the public MIME `text/plain` specification:
//! [RFC 2046 Section 4.1.3](https://datatracker.ietf.org/doc/html/rfc2046#section-4.1.3).

#[cfg(feature = "txt-encode")]
use std::io;

use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::Result;
#[cfg(feature = "txt-decode")]
use tradux_core::{Block, Decoder, Document, Inline, ReadSeek};
#[cfg(feature = "txt-encode")]
use tradux_core::{Cost, Encoder, Lossiness};

#[cfg(feature = "txt-encode")]
use crate::common::block_to_plain_paragraphs;
#[cfg(feature = "txt-encode")]
use crate::common::expect_document;
#[cfg(feature = "txt-encode")]
use crate::common::has_rich_structure;
#[cfg(feature = "txt-decode")]
use crate::common::read_utf8;

/// Static format descriptor for plain text (`txt`).
pub static TXT_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("txt"),
    name: "Plain Text",
    medium: Medium::Document,
    extensions: &["txt", "text"],
    mime_types: &["text/plain"],
    lossless: false,
};

/// Decodes UTF-8 plain text into [`Media::Document`], splitting paragraphs on
/// blank lines and preserving intra-paragraph line breaks as
/// [`Inline::HardBreak`].
#[cfg(feature = "txt-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct TxtDecoder;

#[cfg(feature = "txt-decode")]
impl Decoder for TxtDecoder {
    fn format(&self) -> &FormatInfo {
        &TXT_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let text = read_utf8(src, &TXT_FORMAT.id)?;
        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");

        let mut blocks = Vec::new();
        let mut current_lines: Vec<&str> = Vec::new();

        for line in normalized.split('\n') {
            if line.trim().is_empty() {
                flush_paragraph(&mut current_lines, &mut blocks);
            } else {
                current_lines.push(line);
            }
        }
        flush_paragraph(&mut current_lines, &mut blocks);

        Ok(Media::document(Document::new(blocks)))
    }
}

#[cfg(feature = "txt-decode")]
fn flush_paragraph(lines: &mut Vec<&str>, blocks: &mut Vec<Block>) {
    if lines.is_empty() {
        return;
    }
    let mut inlines = Vec::with_capacity(lines.len().saturating_mul(2));
    for (idx, line) in lines.drain(..).enumerate() {
        if idx > 0 {
            inlines.push(Inline::HardBreak);
        }
        inlines.push(Inline::Text(line.to_owned()));
    }
    blocks.push(Block::Paragraph(inlines));
}

/// Encodes [`Media::Document`] as UTF-8 plain text.
#[cfg(feature = "txt-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct TxtEncoder;

#[cfg(feature = "txt-encode")]
impl Encoder for TxtEncoder {
    fn format(&self) -> &FormatInfo {
        &TXT_FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        match media {
            Media::Document { document, .. } if !has_rich_structure(document) => {
                Lossiness::lossless()
            }
            _ => Lossiness::lossy(
                Cost::LOSSY,
                vec!["plain text drops document structure and inline formatting"],
            ),
        }
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let document = expect_document(media)?;
        let mut paragraphs = Vec::new();
        if let Some(title) = &document.title
            && !title.is_empty()
        {
            paragraphs.push(title.clone());
        }
        for block in &document.blocks {
            block_to_plain_paragraphs(block, &mut paragraphs);
        }
        let mut output = paragraphs.join("\n\n");
        if !output.is_empty() {
            output.push('\n');
        }
        dst.write_all(output.as_bytes())?;
        Ok(())
    }
}
