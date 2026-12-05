//! Markdown (`markdown`) decoder and encoder.
//!
//! Implemented from the public `CommonMark` and GitHub Flavored Markdown
//! specifications:
//! - [CommonMark Spec 0.31.2](https://spec.commonmark.org/0.31.2/)
//! - [GitHub Flavored Markdown Spec](https://github.github.com/gfm/)

#[cfg(feature = "markdown-encode")]
use std::io;

use tradux_core::Alignment;
use tradux_core::Block;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Inline;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::Result;
#[cfg(feature = "markdown-encode")]
use tradux_core::{Cost, Encoder, Lossiness};
#[cfg(feature = "markdown-decode")]
use tradux_core::{Decoder, Document, ReadSeek};

#[cfg(feature = "markdown-encode")]
use crate::common::expect_document;
#[cfg(feature = "markdown-decode")]
use crate::common::normalize_inlines;
#[cfg(feature = "markdown-decode")]
use crate::common::read_utf8;

/// Static format descriptor for Markdown (`markdown`).
pub static MARKDOWN_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("markdown"),
    name: "Markdown",
    medium: Medium::Document,
    extensions: &["md", "markdown"],
    mime_types: &["text/markdown"],
    lossless: true,
};

/// Decodes `CommonMark` / GFM Markdown into [`Media::Document`] via
/// `pulldown-cmark`.
#[cfg(feature = "markdown-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct MarkdownDecoder;

#[cfg(feature = "markdown-decode")]
#[derive(Debug)]
enum Container {
    Document(Vec<Block>),
    Heading {
        level: u8,
        inlines: Vec<Inline>,
    },
    Paragraph(Vec<Inline>),
    CodeBlock {
        language: Option<String>,
        code: String,
    },
    BlockQuote(Vec<Block>),
    List {
        ordered: bool,
        start: Option<u64>,
        items: Vec<Vec<Block>>,
    },
    ListItem(Vec<Block>),
    Table {
        alignments: Vec<Alignment>,
        headers: Vec<Vec<Inline>>,
        rows: Vec<Vec<Vec<Inline>>>,
        in_head: bool,
        current_row: Vec<Vec<Inline>>,
    },
    TableCell(Vec<Inline>),
    Emphasis(Vec<Inline>),
    Strong(Vec<Inline>),
    Strikethrough(Vec<Inline>),
    Link {
        url: String,
        title: Option<String>,
        content: Vec<Inline>,
    },
    Image {
        src: String,
        title: Option<String>,
        alt: String,
    },
}

#[cfg(feature = "markdown-decode")]
impl Container {
    fn push_block(&mut self, block: Block) {
        match self {
            Self::Document(blocks) | Self::BlockQuote(blocks) | Self::ListItem(blocks) => {
                blocks.push(block);
            }
            _ => {}
        }
    }

    fn push_inline(&mut self, inline: Inline) {
        match self {
            Self::Heading { inlines, .. }
            | Self::Paragraph(inlines)
            | Self::TableCell(inlines)
            | Self::Emphasis(inlines)
            | Self::Strong(inlines)
            | Self::Strikethrough(inlines)
            | Self::Link {
                content: inlines, ..
            } => inlines.push(inline),
            Self::Image { alt, .. } => {
                if let Inline::Text(text) | Inline::Code(text) = inline {
                    alt.push_str(&text);
                }
            }
            Self::CodeBlock { code, .. } => {
                if let Inline::Text(text) = inline {
                    code.push_str(&text);
                }
            }
            Self::ListItem(blocks) => {
                if let Some(Block::Paragraph(inlines)) = blocks.last_mut() {
                    inlines.push(inline);
                } else {
                    blocks.push(Block::Paragraph(vec![inline]));
                }
            }
            _ => {}
        }
    }
}

#[cfg(feature = "markdown-decode")]
impl Decoder for MarkdownDecoder {
    fn format(&self) -> &FormatInfo {
        &MARKDOWN_FORMAT
    }

    #[expect(
        clippy::too_many_lines,
        reason = "handles all CommonMark and GFM pulldown-cmark event variants"
    )]
    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        use pulldown_cmark::Alignment as CmAlign;
        use pulldown_cmark::CodeBlockKind;
        use pulldown_cmark::Event;
        use pulldown_cmark::HeadingLevel;
        use pulldown_cmark::Options;
        use pulldown_cmark::Parser;
        use pulldown_cmark::Tag;
        use pulldown_cmark::TagEnd;

        let text = read_utf8(src, &MARKDOWN_FORMAT.id)?;
        let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH;
        let parser = Parser::new_ext(&text, options);

        let mut stack = vec![Container::Document(Vec::new())];

        for event in parser {
            match event {
                Event::Start(tag) => match tag {
                    Tag::Heading { level, .. } => {
                        let lvl = match level {
                            HeadingLevel::H1 => 1,
                            HeadingLevel::H2 => 2,
                            HeadingLevel::H3 => 3,
                            HeadingLevel::H4 => 4,
                            HeadingLevel::H5 => 5,
                            HeadingLevel::H6 => 6,
                        };
                        stack.push(Container::Heading {
                            level: lvl,
                            inlines: Vec::new(),
                        });
                    }
                    Tag::Paragraph => stack.push(Container::Paragraph(Vec::new())),
                    Tag::CodeBlock(kind) => {
                        let language = match kind {
                            CodeBlockKind::Fenced(lang) => {
                                let trimmed = lang.trim();
                                if trimmed.is_empty() {
                                    None
                                } else {
                                    Some(trimmed.to_owned())
                                }
                            }
                            CodeBlockKind::Indented => None,
                        };
                        stack.push(Container::CodeBlock {
                            language,
                            code: String::new(),
                        });
                    }
                    Tag::BlockQuote(_) => stack.push(Container::BlockQuote(Vec::new())),
                    Tag::List(start) => stack.push(Container::List {
                        ordered: start.is_some(),
                        start,
                        items: Vec::new(),
                    }),
                    Tag::Item => stack.push(Container::ListItem(Vec::new())),
                    Tag::Table(aligns) => {
                        let alignments = aligns
                            .into_iter()
                            .map(|a| match a {
                                CmAlign::None => Alignment::None,
                                CmAlign::Left => Alignment::Left,
                                CmAlign::Center => Alignment::Center,
                                CmAlign::Right => Alignment::Right,
                            })
                            .collect();
                        stack.push(Container::Table {
                            alignments,
                            headers: Vec::new(),
                            rows: Vec::new(),
                            in_head: false,
                            current_row: Vec::new(),
                        });
                    }
                    Tag::TableHead => {
                        if let Some(Container::Table { in_head, .. }) = stack.last_mut() {
                            *in_head = true;
                        }
                    }
                    Tag::TableRow => {
                        if let Some(Container::Table { current_row, .. }) = stack.last_mut() {
                            current_row.clear();
                        }
                    }
                    Tag::TableCell => stack.push(Container::TableCell(Vec::new())),
                    Tag::Emphasis => stack.push(Container::Emphasis(Vec::new())),
                    Tag::Strong => stack.push(Container::Strong(Vec::new())),
                    Tag::Strikethrough => stack.push(Container::Strikethrough(Vec::new())),
                    Tag::Link {
                        dest_url, title, ..
                    } => stack.push(Container::Link {
                        url: dest_url.into_string(),
                        title: if title.is_empty() {
                            None
                        } else {
                            Some(title.into_string())
                        },
                        content: Vec::new(),
                    }),
                    Tag::Image {
                        dest_url, title, ..
                    } => stack.push(Container::Image {
                        src: dest_url.into_string(),
                        title: if title.is_empty() {
                            None
                        } else {
                            Some(title.into_string())
                        },
                        alt: String::new(),
                    }),
                    _ => {}
                },
                Event::End(tag_end) => match tag_end {
                    TagEnd::TableHead => {
                        if let Some(Container::Table {
                            in_head,
                            headers,
                            current_row,
                            ..
                        }) = stack.last_mut()
                        {
                            *in_head = false;
                            if !current_row.is_empty() {
                                *headers = std::mem::take(current_row);
                            }
                        }
                    }
                    TagEnd::TableRow => {
                        if let Some(Container::Table {
                            in_head,
                            headers,
                            rows,
                            current_row,
                            ..
                        }) = stack.last_mut()
                        {
                            let row = std::mem::take(current_row);
                            if *in_head {
                                *headers = row;
                            } else {
                                rows.push(row);
                            }
                        }
                    }
                    TagEnd::Heading(_)
                    | TagEnd::Paragraph
                    | TagEnd::CodeBlock
                    | TagEnd::BlockQuote(_)
                    | TagEnd::List(_)
                    | TagEnd::Item
                    | TagEnd::Table
                    | TagEnd::TableCell
                    | TagEnd::Emphasis
                    | TagEnd::Strong
                    | TagEnd::Strikethrough
                    | TagEnd::Link
                    | TagEnd::Image => {
                        if stack.len() > 1
                            && let Some(finished) = stack.pop()
                        {
                            attach_container(&mut stack, finished);
                        }
                    }
                    _ => {}
                },
                Event::Text(t) => {
                    if let Some(top) = stack.last_mut() {
                        top.push_inline(Inline::Text(t.into_string()));
                    }
                }
                Event::Code(c) => {
                    if let Some(top) = stack.last_mut() {
                        top.push_inline(Inline::Code(c.into_string()));
                    }
                }
                Event::SoftBreak => {
                    if let Some(top) = stack.last_mut() {
                        top.push_inline(Inline::SoftBreak);
                    }
                }
                Event::HardBreak => {
                    if let Some(top) = stack.last_mut() {
                        top.push_inline(Inline::HardBreak);
                    }
                }
                Event::Rule => {
                    if let Some(top) = stack.last_mut() {
                        top.push_block(Block::ThematicBreak);
                    }
                }
                Event::Html(raw) => {
                    let trimmed = raw.trim();
                    if !trimmed.is_empty()
                        && let Some(top) = stack.last_mut()
                    {
                        top.push_block(Block::Raw {
                            format: "html".to_owned(),
                            content: trimmed.to_owned(),
                        });
                    }
                }
                _ => {}
            }
        }

        let blocks = match stack.into_iter().next() {
            Some(Container::Document(blocks)) => blocks,
            _ => Vec::new(),
        };

        Ok(Media::document(Document::new(blocks)))
    }
}

#[cfg(feature = "markdown-decode")]
fn attach_container(stack: &mut [Container], finished: Container) {
    let Some(parent) = stack.last_mut() else {
        return;
    };
    match finished {
        Container::Heading { level, mut inlines } => {
            normalize_inlines(&mut inlines);
            parent.push_block(Block::Heading {
                level,
                content: inlines,
            });
        }
        Container::Paragraph(mut inlines) => {
            normalize_inlines(&mut inlines);
            if inlines.len() == 1
                && let Some(Inline::Image { src, alt, title }) = inlines.first()
            {
                parent.push_block(Block::Image {
                    src: src.clone(),
                    alt: alt.clone(),
                    title: title.clone(),
                });
                return;
            }
            parent.push_block(Block::Paragraph(inlines));
        }
        Container::CodeBlock { language, code } => {
            parent.push_block(Block::CodeBlock { language, code });
        }
        Container::BlockQuote(blocks) => {
            parent.push_block(Block::BlockQuote(blocks));
        }
        Container::List {
            ordered,
            start,
            items,
        } => {
            parent.push_block(Block::List {
                ordered,
                start,
                items,
            });
        }
        Container::ListItem(blocks) => {
            if let Container::List { items, .. } = parent {
                items.push(blocks);
            }
        }
        Container::Table {
            alignments,
            headers,
            rows,
            ..
        } => {
            parent.push_block(Block::Table {
                headers,
                alignments,
                rows,
            });
        }
        Container::TableCell(mut inlines) => {
            normalize_inlines(&mut inlines);
            if let Container::Table { current_row, .. } = parent {
                current_row.push(inlines);
            }
        }
        Container::Emphasis(mut inlines) => {
            normalize_inlines(&mut inlines);
            parent.push_inline(Inline::Emphasis(inlines));
        }
        Container::Strong(mut inlines) => {
            normalize_inlines(&mut inlines);
            parent.push_inline(Inline::Strong(inlines));
        }
        Container::Strikethrough(mut inlines) => {
            normalize_inlines(&mut inlines);
            parent.push_inline(Inline::Strikethrough(inlines));
        }
        Container::Link {
            url,
            title,
            mut content,
        } => {
            normalize_inlines(&mut content);
            parent.push_inline(Inline::Link {
                url,
                title,
                content,
            });
        }
        Container::Image { src, title, alt } => {
            parent.push_inline(Inline::Image { src, alt, title });
        }
        Container::Document(_) => {}
    }
}

/// Encodes [`Media::Document`] into GitHub Flavored Markdown.
#[cfg(feature = "markdown-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct MarkdownEncoder;

#[cfg(feature = "markdown-encode")]
impl Encoder for MarkdownEncoder {
    fn format(&self) -> &FormatInfo {
        &MARKDOWN_FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        let mut reasons = Vec::new();
        if let Media::Document { document, .. } = media {
            if document.title.is_some() {
                reasons.push("Markdown has no separate document title metadata");
            }
            if document
                .blocks
                .iter()
                .any(|b| matches!(b, Block::Raw { format, .. } if format != "html"))
            {
                reasons.push("non-HTML raw blocks cannot be faithfully represented in Markdown");
            }
        }
        if reasons.is_empty() {
            Lossiness::lossless()
        } else {
            Lossiness::lossy(Cost::LOSSY, reasons)
        }
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let document = expect_document(media)?;
        let mut out = String::new();
        write_blocks(&document.blocks, &mut out, "");
        dst.write_all(out.as_bytes())?;
        Ok(())
    }
}

#[cfg(feature = "markdown-encode")]
fn write_blocks(blocks: &[Block], out: &mut String, prefix: &str) {
    for (idx, block) in blocks.iter().enumerate() {
        if idx > 0 {
            if prefix.is_empty() {
                out.push('\n');
            } else {
                out.push_str(prefix.trim_end());
                out.push('\n');
            }
        }
        write_block(block, out, prefix);
    }
}

#[cfg(feature = "markdown-encode")]
#[expect(
    clippy::too_many_lines,
    reason = "renders all universal Document Block variants into GFM Markdown"
)]
fn write_block(block: &Block, out: &mut String, prefix: &str) {
    match block {
        Block::Heading { level, content } => {
            out.push_str(prefix);
            let hashes = usize::from((*level).clamp(1, 6));
            for _ in 0..hashes {
                out.push('#');
            }
            out.push(' ');
            write_inlines(content, out);
            out.push('\n');
        }
        Block::Paragraph(inlines) => {
            let mut rendered = String::new();
            write_inlines(inlines, &mut rendered);
            for line in rendered.split('\n') {
                out.push_str(prefix);
                out.push_str(line);
                out.push('\n');
            }
        }
        Block::CodeBlock { language, code } => {
            out.push_str(prefix);
            out.push_str("```");
            if let Some(lang) = language {
                out.push_str(lang);
            }
            out.push('\n');
            for line in code.trim_end_matches('\n').split('\n') {
                out.push_str(prefix);
                out.push_str(line);
                out.push('\n');
            }
            out.push_str(prefix);
            out.push_str("```\n");
        }
        Block::BlockQuote(children) => {
            let nested_prefix = format!("{prefix}> ");
            write_blocks(children, out, &nested_prefix);
        }
        Block::List {
            ordered,
            start,
            items,
        } => {
            let base = start.unwrap_or(1);
            for (idx, item_blocks) in items.iter().enumerate() {
                let marker = if *ordered {
                    format!("{}. ", base.saturating_add(idx as u64))
                } else {
                    "- ".to_owned()
                };
                let indent = " ".repeat(marker.len());
                let mut item_out = String::new();
                write_blocks(item_blocks, &mut item_out, "");
                for (line_idx, line) in item_out.trim_end_matches('\n').split('\n').enumerate() {
                    out.push_str(prefix);
                    if line_idx == 0 {
                        out.push_str(&marker);
                    } else if !line.is_empty() {
                        out.push_str(&indent);
                    }
                    out.push_str(line);
                    out.push('\n');
                }
            }
        }
        Block::Table {
            headers,
            alignments,
            rows,
        } => {
            let col_count = headers
                .len()
                .max(alignments.len())
                .max(rows.iter().map(Vec::len).max().unwrap_or(0));
            if col_count == 0 {
                return;
            }
            out.push_str(prefix);
            out.push('|');
            for col in 0..col_count {
                out.push(' ');
                if let Some(cell) = headers.get(col) {
                    write_table_cell(cell, out);
                }
                out.push_str(" |");
            }
            out.push('\n');

            out.push_str(prefix);
            out.push('|');
            for col in 0..col_count {
                let sep = match alignments.get(col).copied().unwrap_or(Alignment::None) {
                    Alignment::Left => " :--- ",
                    Alignment::Center => " :---: ",
                    Alignment::Right => " ---: ",
                    Alignment::None | _ => " --- ",
                };
                out.push_str(sep);
                out.push('|');
            }
            out.push('\n');

            for row in rows {
                out.push_str(prefix);
                out.push('|');
                for col in 0..col_count {
                    out.push(' ');
                    if let Some(cell) = row.get(col) {
                        write_table_cell(cell, out);
                    }
                    out.push_str(" |");
                }
                out.push('\n');
            }
        }
        Block::ThematicBreak => {
            out.push_str(prefix);
            out.push_str("---\n");
        }
        Block::Image { src, alt, title } => {
            out.push_str(prefix);
            out.push_str("![");
            out.push_str(alt);
            out.push_str("](");
            out.push_str(src);
            if let Some(t) = title {
                out.push_str(" \"");
                out.push_str(&t.replace('"', "\\\""));
                out.push('"');
            }
            out.push_str(")\n");
        }
        Block::Raw { content, .. } => {
            out.push_str(prefix);
            out.push_str(content);
            if !content.ends_with('\n') {
                out.push('\n');
            }
        }
        _ => {}
    }
}

#[cfg(feature = "markdown-encode")]
fn write_table_cell(inlines: &[Inline], out: &mut String) {
    let mut cell = String::new();
    write_inlines(inlines, &mut cell);
    out.push_str(&cell.replace('|', "\\|").replace('\n', " "));
}

#[cfg(feature = "markdown-encode")]
fn write_inlines(inlines: &[Inline], out: &mut String) {
    for inline in inlines {
        match inline {
            Inline::Text(text) => out.push_str(text),
            Inline::Emphasis(children) => {
                out.push('*');
                write_inlines(children, out);
                out.push('*');
            }
            Inline::Strong(children) => {
                out.push_str("**");
                write_inlines(children, out);
                out.push_str("**");
            }
            Inline::Strikethrough(children) => {
                out.push_str("~~");
                write_inlines(children, out);
                out.push_str("~~");
            }
            Inline::Code(code) => {
                let ticks = if code.contains('`') { "``" } else { "`" };
                out.push_str(ticks);
                if code.starts_with('`') || code.ends_with('`') {
                    out.push(' ');
                    out.push_str(code);
                    out.push(' ');
                } else {
                    out.push_str(code);
                }
                out.push_str(ticks);
            }
            Inline::Link {
                url,
                title,
                content,
            } => {
                out.push('[');
                write_inlines(content, out);
                out.push_str("](");
                out.push_str(url);
                if let Some(t) = title {
                    out.push_str(" \"");
                    out.push_str(&t.replace('"', "\\\""));
                    out.push('"');
                }
                out.push(')');
            }
            Inline::Image { src, alt, title } => {
                out.push_str("![");
                out.push_str(alt);
                out.push_str("](");
                out.push_str(src);
                if let Some(t) = title {
                    out.push_str(" \"");
                    out.push_str(&t.replace('"', "\\\""));
                    out.push('"');
                }
                out.push(')');
            }
            Inline::SoftBreak => out.push(' '),
            Inline::HardBreak => out.push_str("  \n"),
            _ => {}
        }
    }
}
