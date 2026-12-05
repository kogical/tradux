//! `WebVTT` subtitle (`vtt`) decoder and encoder.
//!
//! Implemented from the public W3C `WebVTT` specification:
//! [WebVTT: The Web Video Text Tracks Format](https://www.w3.org/TR/webvtt1/).

#[cfg(feature = "vtt-encode")]
use std::io;

use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::Result;
#[cfg(feature = "vtt-decode")]
use tradux_core::{Block, Decoder, Document, Error, Inline, ReadSeek};
#[cfg(feature = "vtt-encode")]
use tradux_core::{Cost, Encoder, Lossiness};

#[cfg(feature = "vtt-encode")]
use crate::common::block_to_plain_paragraphs;
#[cfg(feature = "vtt-encode")]
use crate::common::expect_document;
#[cfg(feature = "vtt-encode")]
use crate::common::has_rich_structure;
#[cfg(feature = "vtt-decode")]
use crate::common::read_utf8;

/// Static format descriptor for `WebVTT` subtitles (`vtt`).
pub static VTT_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("vtt"),
    name: "WebVTT Subtitles",
    medium: Medium::Document,
    extensions: &["vtt"],
    mime_types: &["text/vtt"],
    lossless: false,
};

/// Decodes `WebVTT` (`.vtt`) subtitle cues into [`Media::Document`] paragraphs.
#[cfg(feature = "vtt-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct VttDecoder;

#[cfg(feature = "vtt-decode")]
impl Decoder for VttDecoder {
    fn format(&self) -> &FormatInfo {
        &VTT_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let text = read_utf8(src, &VTT_FORMAT.id)?;
        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");

        let first_line = normalized.lines().next().unwrap_or_default().trim();
        if !first_line.starts_with("WEBVTT") {
            return Err(Error::decode(
                VTT_FORMAT.id.clone(),
                "missing required `WEBVTT` header",
            ));
        }

        let mut blocks = Vec::new();
        for chunk in normalized.split("\n\n").skip(1) {
            let lines: Vec<&str> = chunk
                .lines()
                .map(str::trim_end)
                .filter(|line| !line.trim().is_empty())
                .collect();
            if lines.is_empty() {
                continue;
            }
            let head = lines[0].trim();
            if head.starts_with("NOTE") || head.starts_with("STYLE") || head.starts_with("REGION") {
                continue;
            }
            let Some(timing_idx) = lines.iter().position(|line| line.contains("-->")) else {
                continue;
            };
            let text_lines = &lines[timing_idx + 1..];
            if text_lines.is_empty() {
                continue;
            }

            let mut inlines = Vec::new();
            for (idx, line) in text_lines.iter().enumerate() {
                if idx > 0 {
                    inlines.push(Inline::HardBreak);
                }
                inlines.push(Inline::Text((*line).to_owned()));
            }
            blocks.push(Block::Paragraph(inlines));
        }

        Ok(Media::document(Document::new(blocks)))
    }
}

/// Encodes [`Media::Document`] blocks as sequential `WebVTT` (`.vtt`) cues with
/// deterministic 3-second intervals.
#[cfg(feature = "vtt-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct VttEncoder;

#[cfg(feature = "vtt-encode")]
impl Encoder for VttEncoder {
    fn format(&self) -> &FormatInfo {
        &VTT_FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        match media {
            Media::Document { document, .. } if !has_rich_structure(document) => {
                Lossiness::lossy(Cost::LOSSY, vec!["WebVTT assigns synthetic cue timestamps"])
            }
            _ => Lossiness::lossy(
                Cost::LOSSY,
                vec![
                    "WebVTT drops document structure and rich inline formatting",
                    "WebVTT assigns synthetic cue timestamps",
                ],
            ),
        }
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let document = expect_document(media)?;
        let mut cues = Vec::new();
        for block in &document.blocks {
            block_to_plain_paragraphs(block, &mut cues);
        }

        writeln!(dst, "WEBVTT")?;
        for (idx, cue_text) in cues.iter().enumerate() {
            let start_sec = (idx as u64).saturating_mul(3);
            let end_sec = start_sec.saturating_add(3);
            let start_ts = format_vtt_timestamp(start_sec);
            let end_ts = format_vtt_timestamp(end_sec);
            writeln!(dst)?;
            writeln!(dst, "{start_ts} --> {end_ts}")?;
            writeln!(dst, "{cue_text}")?;
        }
        Ok(())
    }
}

#[cfg(feature = "vtt-encode")]
fn format_vtt_timestamp(total_seconds: u64) -> String {
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;
    format!("{hours:02}:{minutes:02}:{seconds:02}.000")
}
