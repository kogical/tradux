//! Rich Text Format (`rtf`) decoder and encoder.
//!
//! Implemented from the public Microsoft Rich Text Format (RTF) Specification
//! Version 1.9.1:
//! [Microsoft RTF 1.9.1 Specification](https://interoperability.blob.core.windows.net/files/Archive_References/[MSFT-RTF].pdf).

#[cfg(feature = "rtf-encode")]
use std::io;

use tradux_core::Block;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Inline;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::Result;
#[cfg(feature = "rtf-encode")]
use tradux_core::{Cost, Encoder, Lossiness};
#[cfg(feature = "rtf-decode")]
use tradux_core::{Decoder, Document, Error, ReadSeek};

#[cfg(feature = "rtf-encode")]
use crate::common::block_to_plain_paragraphs;
#[cfg(feature = "rtf-encode")]
use crate::common::expect_document;
#[cfg(feature = "rtf-decode")]
use crate::common::normalize_inlines;
#[cfg(feature = "rtf-decode")]
use crate::common::read_all_bytes;

/// Static format descriptor for Rich Text Format (`rtf`).
pub static RTF_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("rtf"),
    name: "Rich Text Format",
    medium: Medium::Document,
    extensions: &["rtf"],
    mime_types: &["application/rtf", "text/rtf"],
    lossless: false,
};

/// Decodes RTF 1.x documents into [`Media::Document`].
#[cfg(feature = "rtf-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct RtfDecoder;

#[cfg(feature = "rtf-decode")]
#[derive(Debug, Clone, Copy)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "RTF group state tracks orthogonal boolean formatting flags"
)]
struct GroupState {
    bold: bool,
    italic: bool,
    strike: bool,
    uc: usize,
    skip: bool,
}

#[cfg(feature = "rtf-decode")]
impl Default for GroupState {
    fn default() -> Self {
        Self {
            bold: false,
            italic: false,
            strike: false,
            uc: 1,
            skip: false,
        }
    }
}

#[cfg(feature = "rtf-decode")]
impl Decoder for RtfDecoder {
    fn format(&self) -> &FormatInfo {
        &RTF_FORMAT
    }

    #[expect(
        clippy::too_many_lines,
        reason = "RTF single-pass control-word and group state machine"
    )]
    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let bytes = read_all_bytes(src)?;
        let text = String::from_utf8_lossy(&bytes);
        let trimmed = text.trim_start();
        if !trimmed.starts_with(r"{\rtf") {
            return Err(Error::decode(
                RTF_FORMAT.id.clone(),
                "input does not start with `{\\rtf`",
            ));
        }

        let chars: Vec<char> = trimmed.chars().collect();
        let mut pos = 0_usize;
        let mut stack = vec![GroupState::default()];
        let mut blocks: Vec<Block> = Vec::new();
        let mut current_inlines: Vec<Inline> = Vec::new();
        let mut run_buf = String::new();
        let mut run_style = (false, false, false);
        let mut skip_chars = 0_usize;

        while pos < chars.len() {
            let ch = chars[pos];
            let state = *stack.last().unwrap_or(&GroupState::default());

            match ch {
                '{' => {
                    pos += 1;
                    stack.push(state);
                }
                '}' => {
                    pos += 1;
                    flush_run(&mut run_buf, run_style, &mut current_inlines);
                    if stack.len() > 1 {
                        stack.pop();
                    }
                    let next_state = *stack.last().unwrap_or(&GroupState::default());
                    run_style = (next_state.bold, next_state.italic, next_state.strike);
                }
                '\\' => {
                    pos += 1;
                    if pos >= chars.len() {
                        break;
                    }
                    let esc = chars[pos];
                    match esc {
                        '\\' | '{' | '}' => {
                            pos += 1;
                            if !state.skip && skip_chars == 0 {
                                push_styled_char(
                                    esc,
                                    state,
                                    &mut run_buf,
                                    &mut run_style,
                                    &mut current_inlines,
                                );
                            } else {
                                skip_chars = skip_chars.saturating_sub(1);
                            }
                        }
                        '~' => {
                            pos += 1;
                            if !state.skip {
                                push_styled_char(
                                    '\u{00a0}',
                                    state,
                                    &mut run_buf,
                                    &mut run_style,
                                    &mut current_inlines,
                                );
                            }
                        }
                        '*' => {
                            pos += 1;
                            if let Some(top) = stack.last_mut() {
                                top.skip = true;
                            }
                        }
                        '\'' => {
                            pos += 1;
                            if pos + 1 < chars.len() {
                                let hex: String = chars[pos..pos + 2].iter().collect();
                                pos += 2;
                                if !state.skip
                                    && let Ok(byte) = u8::from_str_radix(&hex, 16)
                                {
                                    if skip_chars > 0 {
                                        skip_chars -= 1;
                                    } else {
                                        push_styled_char(
                                            char::from(byte),
                                            state,
                                            &mut run_buf,
                                            &mut run_style,
                                            &mut current_inlines,
                                        );
                                    }
                                }
                            }
                        }
                        '\n' | '\r' => {
                            pos += 1;
                            if !state.skip {
                                flush_run(&mut run_buf, run_style, &mut current_inlines);
                                flush_rtf_paragraph(&mut current_inlines, &mut blocks);
                            }
                        }
                        c if c.is_ascii_alphabetic() => {
                            let start = pos;
                            while pos < chars.len() && chars[pos].is_ascii_alphabetic() {
                                pos += 1;
                            }
                            let word: String = chars[start..pos].iter().collect();

                            let num_start = pos;
                            if pos < chars.len() && chars[pos] == '-' {
                                pos += 1;
                            }
                            while pos < chars.len() && chars[pos].is_ascii_digit() {
                                pos += 1;
                            }
                            let param: Option<i32> = if pos > num_start {
                                chars[num_start..pos]
                                    .iter()
                                    .collect::<String>()
                                    .parse()
                                    .ok()
                            } else {
                                None
                            };

                            if pos < chars.len() && chars[pos] == ' ' {
                                pos += 1;
                            }

                            apply_control_word(
                                &word,
                                param,
                                &mut stack,
                                &mut run_buf,
                                &mut run_style,
                                &mut current_inlines,
                                &mut blocks,
                                &mut skip_chars,
                            );
                        }
                        _ => {
                            pos += 1;
                        }
                    }
                }
                '\r' | '\n' => {
                    pos += 1;
                }
                other => {
                    pos += 1;
                    if state.skip {
                        continue;
                    }
                    if skip_chars > 0 {
                        skip_chars -= 1;
                        continue;
                    }
                    push_styled_char(
                        other,
                        state,
                        &mut run_buf,
                        &mut run_style,
                        &mut current_inlines,
                    );
                }
            }
        }

        flush_run(&mut run_buf, run_style, &mut current_inlines);
        flush_rtf_paragraph(&mut current_inlines, &mut blocks);

        Ok(Media::document(Document::new(blocks)))
    }
}

#[cfg(feature = "rtf-decode")]
#[expect(
    clippy::too_many_arguments,
    reason = "internal RTF control word state machine helper"
)]
fn apply_control_word(
    word: &str,
    param: Option<i32>,
    stack: &mut [GroupState],
    run_buf: &mut String,
    run_style: &mut (bool, bool, bool),
    current_inlines: &mut Vec<Inline>,
    blocks: &mut Vec<Block>,
    skip_chars: &mut usize,
) {
    let Some(top) = stack.last_mut() else {
        return;
    };

    if matches!(
        word,
        "fonttbl"
            | "colortbl"
            | "stylesheet"
            | "info"
            | "pict"
            | "listtable"
            | "listoverridetable"
            | "revtbl"
    ) || word.starts_with("header")
        || word.starts_with("footer")
    {
        top.skip = true;
        return;
    }

    if top.skip {
        return;
    }

    match word {
        "b" => {
            flush_run(run_buf, *run_style, current_inlines);
            top.bold = param != Some(0);
            *run_style = (top.bold, top.italic, top.strike);
        }
        "i" => {
            flush_run(run_buf, *run_style, current_inlines);
            top.italic = param != Some(0);
            *run_style = (top.bold, top.italic, top.strike);
        }
        "strike" => {
            flush_run(run_buf, *run_style, current_inlines);
            top.strike = param != Some(0);
            *run_style = (top.bold, top.italic, top.strike);
        }
        "plain" => {
            flush_run(run_buf, *run_style, current_inlines);
            top.bold = false;
            top.italic = false;
            top.strike = false;
            *run_style = (false, false, false);
        }
        "par" => {
            flush_run(run_buf, *run_style, current_inlines);
            flush_rtf_paragraph(current_inlines, blocks);
        }
        "line" => {
            flush_run(run_buf, *run_style, current_inlines);
            current_inlines.push(Inline::HardBreak);
        }
        "tab" => {
            let state = *top;
            push_styled_char('\t', state, run_buf, run_style, current_inlines);
        }
        "uc" => {
            if let Some(n) = param
                && n >= 0
            {
                top.uc = usize::try_from(n).unwrap_or(1);
            }
        }
        "u" => {
            if let Some(code) = param {
                let code_u32 = if code < 0 {
                    u32::try_from(code + 65_536).unwrap_or(0)
                } else {
                    u32::try_from(code).unwrap_or(0)
                };
                if let Some(ch) = char::from_u32(code_u32) {
                    let state = *top;
                    push_styled_char(ch, state, run_buf, run_style, current_inlines);
                }
                *skip_chars = top.uc;
            }
        }
        _ => {}
    }
}

#[cfg(feature = "rtf-decode")]
fn push_styled_char(
    ch: char,
    state: GroupState,
    run_buf: &mut String,
    run_style: &mut (bool, bool, bool),
    current_inlines: &mut Vec<Inline>,
) {
    let desired = (state.bold, state.italic, state.strike);
    if desired != *run_style {
        flush_run(run_buf, *run_style, current_inlines);
        *run_style = desired;
    }
    run_buf.push(ch);
}

#[cfg(feature = "rtf-decode")]
fn flush_run(run_buf: &mut String, style: (bool, bool, bool), out: &mut Vec<Inline>) {
    if run_buf.is_empty() {
        return;
    }
    let text = std::mem::take(run_buf);
    let mut node = Inline::Text(text);
    if style.2 {
        node = Inline::Strikethrough(vec![node]);
    }
    if style.1 {
        node = Inline::Emphasis(vec![node]);
    }
    if style.0 {
        node = Inline::Strong(vec![node]);
    }
    out.push(node);
}

#[cfg(feature = "rtf-decode")]
fn flush_rtf_paragraph(inlines: &mut Vec<Inline>, blocks: &mut Vec<Block>) {
    normalize_inlines(inlines);
    if !inlines.is_empty() {
        blocks.push(Block::Paragraph(std::mem::take(inlines)));
    }
}

/// Encodes [`Media::Document`] into RTF 1.9.1 format.
#[cfg(feature = "rtf-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct RtfEncoder;

#[cfg(feature = "rtf-encode")]
impl Encoder for RtfEncoder {
    fn format(&self) -> &FormatInfo {
        &RTF_FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        let is_plain_rtf_compatible = match media {
            Media::Document { document, .. } => {
                document.title.is_none()
                    && document.blocks.iter().all(|block| match block {
                        Block::Paragraph(inlines) => inlines_rtf_lossless(inlines),
                        _ => false,
                    })
            }
            _ => false,
        };
        if is_plain_rtf_compatible {
            Lossiness::lossless()
        } else {
            Lossiness::lossy(
                Cost::LOSSY,
                vec!["basic RTF encoding flattens structural blocks, links, images, and code"],
            )
        }
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let document = expect_document(media)?;
        write!(
            dst,
            "{{\\rtf1\\ansi\\deff0{{\\fonttbl{{\\f0 Helvetica;}}}}\\uc1\\pard "
        )?;

        let mut first = true;
        for block in &document.blocks {
            match block {
                Block::Paragraph(inlines) => {
                    if !first {
                        writeln!(dst, "\\par")?;
                    }
                    first = false;
                    write_rtf_inlines(inlines, dst)?;
                }
                Block::Heading { content, .. } => {
                    if !first {
                        writeln!(dst, "\\par")?;
                    }
                    first = false;
                    write!(dst, "{{\\b ")?;
                    write_rtf_inlines(content, dst)?;
                    write!(dst, "}}")?;
                }
                other => {
                    let mut paragraphs = Vec::new();
                    block_to_plain_paragraphs(other, &mut paragraphs);
                    for para in paragraphs {
                        if !first {
                            writeln!(dst, "\\par")?;
                        }
                        first = false;
                        write_rtf_escaped(&para, dst)?;
                    }
                }
            }
        }

        write!(dst, "}}")?;
        Ok(())
    }
}

#[cfg(feature = "rtf-encode")]
fn inlines_rtf_lossless(inlines: &[Inline]) -> bool {
    inlines.iter().all(|inline| match inline {
        Inline::Text(_) | Inline::HardBreak => true,
        Inline::Strong(children) | Inline::Emphasis(children) | Inline::Strikethrough(children) => {
            inlines_rtf_lossless(children)
        }
        _ => false,
    })
}

#[cfg(feature = "rtf-encode")]
fn write_rtf_inlines(inlines: &[Inline], dst: &mut dyn io::Write) -> Result<()> {
    for inline in inlines {
        match inline {
            Inline::Text(text) | Inline::Code(text) => write_rtf_escaped(text, dst)?,
            Inline::Strong(children) => {
                write!(dst, "{{\\b ")?;
                write_rtf_inlines(children, dst)?;
                write!(dst, "}}")?;
            }
            Inline::Emphasis(children) => {
                write!(dst, "{{\\i ")?;
                write_rtf_inlines(children, dst)?;
                write!(dst, "}}")?;
            }
            Inline::Strikethrough(children) => {
                write!(dst, "{{\\strike ")?;
                write_rtf_inlines(children, dst)?;
                write!(dst, "}}")?;
            }
            Inline::Link { content, .. } => {
                write_rtf_inlines(content, dst)?;
            }
            Inline::Image { alt, .. } => {
                write_rtf_escaped(alt, dst)?;
            }
            Inline::SoftBreak => write!(dst, " ")?,
            Inline::HardBreak => write!(dst, "\\line ")?,
            _ => {}
        }
    }
    Ok(())
}

#[cfg(feature = "rtf-encode")]
fn write_rtf_escaped(text: &str, dst: &mut dyn io::Write) -> Result<()> {
    for ch in text.chars() {
        match ch {
            '\\' => write!(dst, "\\\\")?,
            '{' => write!(dst, "\\{{")?,
            '}' => write!(dst, "\\}}")?,
            '\n' => write!(dst, "\\line ")?,
            '\t' => write!(dst, "\\tab ")?,
            c if c.is_ascii() && (c as u32) >= 0x20 => write!(dst, "{c}")?,
            c => {
                let code = c as u32;
                if code <= 0xFFFF {
                    let signed = i32::try_from(code).unwrap_or(0);
                    let rtf_val = if signed > 32_767 {
                        signed - 65_536
                    } else {
                        signed
                    };
                    write!(dst, "\\u{rtf_val}?")?;
                } else {
                    let mut utf16 = [0_u16; 2];
                    for unit in c.encode_utf16(&mut utf16) {
                        let signed = i32::from(*unit);
                        let rtf_val = if signed > 32_767 {
                            signed - 65_536
                        } else {
                            signed
                        };
                        write!(dst, "\\u{rtf_val}?")?;
                    }
                }
            }
        }
    }
    Ok(())
}
