//! `SubRip` subtitle (`srt`) decoder and encoder.
//!
//! Implemented from the public `SubRip` subtitle specification:
//! [Matroska SubRip (`SRT`) Subtitles](https://www.matroska.org/technical/subtitles.html#srt-subtitles).

#[cfg(feature = "srt-encode")]
use std::io;

use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::Result;
#[cfg(feature = "srt-decode")]
use tradux_core::{Block, Decoder, Document, Error, Inline, ReadSeek};
#[cfg(feature = "srt-encode")]
use tradux_core::{Cost, Encoder, Lossiness};

#[cfg(feature = "srt-encode")]
use crate::common::block_to_plain_paragraphs;
#[cfg(feature = "srt-encode")]
use crate::common::expect_document;
#[cfg(feature = "srt-encode")]
use crate::common::has_rich_structure;
#[cfg(feature = "srt-decode")]
use crate::common::read_utf8;

/// Static format descriptor for `SubRip` subtitles (`srt`).
pub static SRT_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("srt"),
    name: "SubRip Subtitles",
    medium: Medium::Document,
    extensions: &["srt"],
    mime_types: &["application/x-subrip", "text/srt"],
    lossless: false,
};

/// Decodes `SubRip` (`.srt`) subtitle cues into [`Media::Document`] paragraphs.
#[cfg(feature = "srt-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct SrtDecoder;

#[cfg(feature = "srt-decode")]
impl Decoder for SrtDecoder {
    fn format(&self) -> &FormatInfo {
        &SRT_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let text = read_utf8(src, &SRT_FORMAT.id)?;
        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");

        let mut blocks = Vec::new();
        let mut saw_timing = false;

        for chunk in normalized.split("\n\n") {
            let lines: Vec<&str> = chunk
                .lines()
                .map(str::trim_end)
                .filter(|line| !line.trim().is_empty())
                .collect();
            if lines.is_empty() {
                continue;
            }

            let Some(timing_idx) = lines.iter().position(|line| line.contains("-->")) else {
                continue;
            };
            saw_timing = true;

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

        if !normalized.trim().is_empty() && !saw_timing {
            return Err(Error::decode(
                SRT_FORMAT.id.clone(),
                "no valid SRT cue timestamps (`-->`) found",
            ));
        }

        Ok(Media::document(Document::new(blocks)))
    }
}

/// Encodes [`Media::Document`] blocks as sequential `SubRip` (`.srt`) cues with
/// deterministic 3-second intervals.
#[cfg(feature = "srt-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct SrtEncoder;

#[cfg(feature = "srt-encode")]
impl Encoder for SrtEncoder {
    fn format(&self) -> &FormatInfo {
        &SRT_FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        match media {
            Media::Document { document, .. } if !has_rich_structure(document) => {
                Lossiness::lossy(Cost::LOSSY, vec!["SRT assigns synthetic cue timestamps"])
            }
            _ => Lossiness::lossy(
                Cost::LOSSY,
                vec![
                    "SRT drops document structure and rich inline formatting",
                    "SRT assigns synthetic cue timestamps",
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

        for (idx, cue_text) in cues.iter().enumerate() {
            let cue_num = idx + 1;
            let start_sec = (idx as u64).saturating_mul(3);
            let end_sec = start_sec.saturating_add(3);
            let start_ts = format_srt_timestamp(start_sec);
            let end_ts = format_srt_timestamp(end_sec);
            if idx > 0 {
                writeln!(dst)?;
            }
            writeln!(dst, "{cue_num}")?;
            writeln!(dst, "{start_ts} --> {end_ts}")?;
            writeln!(dst, "{cue_text}")?;
        }
        Ok(())
    }
}

#[cfg(feature = "srt-encode")]
fn format_srt_timestamp(total_seconds: u64) -> String {
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;
    format!("{hours:02}:{minutes:02}:{seconds:02},000")
}
