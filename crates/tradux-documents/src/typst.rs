//! Typst markup (`typst`) decoder and encoder.
//!
//! Implemented from the public Typst Syntax Reference:
//! [Typst Syntax Reference](https://typst.app/docs/reference/syntax/).

#[cfg(feature = "typst-encode")]
use std::fmt::Write as _;
#[cfg(feature = "typst-encode")]
use std::io;

use tradux_core::Alignment;
use tradux_core::Block;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Inline;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::Result;
#[cfg(feature = "typst-encode")]
use tradux_core::{Cost, Encoder, Lossiness};
#[cfg(feature = "typst-decode")]
use tradux_core::{Decoder, Document, ReadSeek};

#[cfg(feature = "typst-encode")]
use crate::common::expect_document;
#[cfg(feature = "typst-decode")]
use crate::common::normalize_inlines;
#[cfg(feature = "typst-decode")]
use crate::common::read_utf8;

/// Static format descriptor for Typst (`typst`).
pub static TYPST_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("typst"),
    name: "Typst",
    medium: Medium::Document,
    extensions: &["typ"],
    mime_types: &["text/x-typst"],
    lossless: true,
};

/// Decodes Typst markup into [`Media::Document`] via `typst-syntax`.
#[cfg(feature = "typst-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct TypstDecoder;

#[cfg(feature = "typst-decode")]
impl Decoder for TypstDecoder {
    fn format(&self) -> &FormatInfo {
        &TYPST_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let text = read_utf8(src, &TYPST_FORMAT.id)?;
        let root = typst_syntax::parse(&text);
        let blocks = parse_markup_blocks(&root);
        Ok(Media::document(Document::new(blocks)))
    }
}

#[cfg(feature = "typst-decode")]
fn parse_markup_blocks(node: &typst_syntax::SyntaxNode) -> Vec<Block> {
    use typst_syntax::SyntaxKind;

    let mut blocks = Vec::new();
    let mut current_inlines: Vec<Inline> = Vec::new();
    let mut pending_list: Option<(bool, Vec<Vec<Block>>)> = None;

    for child in node.children() {
        match child.kind() {
            SyntaxKind::Heading => {
                flush_list(&mut pending_list, &mut blocks);
                flush_para(&mut current_inlines, &mut blocks);
                blocks.push(parse_heading(child));
            }
            SyntaxKind::Parbreak => {
                flush_list(&mut pending_list, &mut blocks);
                flush_para(&mut current_inlines, &mut blocks);
            }
            SyntaxKind::ListItem => {
                flush_para(&mut current_inlines, &mut blocks);
                let item_blocks = parse_list_item(child);
                if let Some((false, items)) = &mut pending_list {
                    items.push(item_blocks);
                } else {
                    flush_list(&mut pending_list, &mut blocks);
                    pending_list = Some((false, vec![item_blocks]));
                }
            }
            SyntaxKind::EnumItem => {
                flush_para(&mut current_inlines, &mut blocks);
                let item_blocks = parse_list_item(child);
                if let Some((true, items)) = &mut pending_list {
                    items.push(item_blocks);
                } else {
                    flush_list(&mut pending_list, &mut blocks);
                    pending_list = Some((true, vec![item_blocks]));
                }
            }
            SyntaxKind::Raw => {
                if is_block_raw(child) {
                    flush_list(&mut pending_list, &mut blocks);
                    flush_para(&mut current_inlines, &mut blocks);
                    blocks.push(parse_raw_block(child));
                } else {
                    flush_list(&mut pending_list, &mut blocks);
                    parse_inline(child, &mut current_inlines);
                }
            }
            SyntaxKind::FuncCall => {
                if let Some(block) = try_parse_block_func_call(child) {
                    flush_list(&mut pending_list, &mut blocks);
                    flush_para(&mut current_inlines, &mut blocks);
                    blocks.push(block);
                } else {
                    flush_list(&mut pending_list, &mut blocks);
                    parse_inline(child, &mut current_inlines);
                }
            }
            SyntaxKind::Hash | SyntaxKind::LineComment | SyntaxKind::BlockComment => {}
            SyntaxKind::Space if current_inlines.is_empty() => {}
            _ => {
                flush_list(&mut pending_list, &mut blocks);
                parse_inline(child, &mut current_inlines);
            }
        }
    }

    flush_list(&mut pending_list, &mut blocks);
    flush_para(&mut current_inlines, &mut blocks);
    blocks
}

#[cfg(feature = "typst-decode")]
fn flush_list(pending: &mut Option<(bool, Vec<Vec<Block>>)>, blocks: &mut Vec<Block>) {
    if let Some((ordered, items)) = pending.take() {
        blocks.push(Block::List {
            ordered,
            start: ordered.then_some(1),
            items,
        });
    }
}

#[cfg(feature = "typst-decode")]
fn flush_para(inlines: &mut Vec<Inline>, blocks: &mut Vec<Block>) {
    normalize_inlines(inlines);
    while matches!(inlines.first(), Some(Inline::SoftBreak)) {
        inlines.remove(0);
    }
    while matches!(inlines.last(), Some(Inline::SoftBreak)) {
        inlines.pop();
    }
    if let Some(Inline::Text(first)) = inlines.first_mut() {
        *first = first.trim_start().to_owned();
    }
    if let Some(Inline::Text(last)) = inlines.last_mut() {
        *last = last.trim_end().to_owned();
    }
    normalize_inlines(inlines);
    if !inlines.is_empty() {
        blocks.push(Block::Paragraph(std::mem::take(inlines)));
    }
}

#[cfg(feature = "typst-decode")]
fn parse_heading(node: &typst_syntax::SyntaxNode) -> Block {
    use typst_syntax::SyntaxKind;

    let mut level = 1_u8;
    let mut inlines = Vec::new();
    for child in node.children() {
        match child.kind() {
            SyntaxKind::HeadingMarker => {
                let count = child.leaf_text().chars().filter(|&c| c == '=').count();
                level = u8::try_from(count.clamp(1, 6)).unwrap_or(1);
            }
            SyntaxKind::Space if inlines.is_empty() => {}
            _ => parse_inline(child, &mut inlines),
        }
    }
    normalize_inlines(&mut inlines);
    if let Some(Inline::Text(last)) = inlines.last_mut() {
        *last = last.trim_end().to_owned();
    }
    normalize_inlines(&mut inlines);
    Block::Heading {
        level,
        content: inlines,
    }
}

#[cfg(feature = "typst-decode")]
fn parse_list_item(node: &typst_syntax::SyntaxNode) -> Vec<Block> {
    use typst_syntax::SyntaxKind;

    let mut inlines = Vec::new();
    for child in node.children() {
        match child.kind() {
            SyntaxKind::ListMarker | SyntaxKind::EnumMarker => {}
            SyntaxKind::Space if inlines.is_empty() => {}
            SyntaxKind::Markup => {
                let sub = parse_markup_blocks(child);
                if !sub.is_empty() {
                    return sub;
                }
            }
            _ => parse_inline(child, &mut inlines),
        }
    }
    let mut blocks = Vec::new();
    flush_para(&mut inlines, &mut blocks);
    blocks
}

#[cfg(feature = "typst-decode")]
fn is_block_raw(node: &typst_syntax::SyntaxNode) -> bool {
    let full = node.full_text();
    full.starts_with("```") && full.contains('\n')
}

#[cfg(feature = "typst-decode")]
fn parse_raw_block(node: &typst_syntax::SyntaxNode) -> Block {
    use typst_syntax::SyntaxKind;

    let mut language = None;
    let mut code = String::new();
    for child in node.children() {
        match child.kind() {
            SyntaxKind::RawLang => {
                let lang = child.leaf_text().trim();
                if !lang.is_empty() {
                    language = Some(lang.to_owned());
                }
            }
            SyntaxKind::Text | SyntaxKind::RawTrimmed => {
                code.push_str(child.leaf_text());
                code.push('\n');
            }
            _ => {}
        }
    }
    Block::CodeBlock { language, code }
}

#[cfg(feature = "typst-decode")]
fn try_parse_block_func_call(node: &typst_syntax::SyntaxNode) -> Option<Block> {
    let name = func_call_name(node)?;
    match name.as_str() {
        "line" => Some(Block::ThematicBreak),
        "quote" => {
            let content = first_content_block(node)?;
            let children = parse_markup_blocks(content);
            Some(Block::BlockQuote(children))
        }
        "image" => {
            let src = first_string_arg(node).unwrap_or_default();
            Some(Block::Image {
                src,
                alt: String::new(),
                title: None,
            })
        }
        "table" => Some(parse_typst_table(node)),
        _ => None,
    }
}

#[cfg(feature = "typst-decode")]
fn parse_typst_table(node: &typst_syntax::SyntaxNode) -> Block {
    use typst_syntax::SyntaxKind;

    let mut columns = 1_usize;
    let mut cells: Vec<Vec<Inline>> = Vec::new();

    if let Some(args) = node.children().find(|c| c.kind() == SyntaxKind::Args) {
        for arg in args.children() {
            match arg.kind() {
                SyntaxKind::Named => {
                    let text = arg.full_text();
                    if let Some(rest) = text.strip_prefix("columns:")
                        && let Ok(n) = rest.trim().parse::<usize>()
                    {
                        columns = n.max(1);
                    }
                }
                SyntaxKind::ContentBlock => {
                    let mut inlines = Vec::new();
                    for inner in arg.children() {
                        if inner.kind() == SyntaxKind::Markup {
                            parse_markup_inlines(inner, &mut inlines);
                        }
                    }
                    normalize_inlines(&mut inlines);
                    cells.push(inlines);
                }
                _ => {}
            }
        }
    }

    let mut headers = Vec::new();
    let mut rows = Vec::new();
    for (idx, chunk) in cells.chunks(columns).enumerate() {
        if idx == 0 {
            headers = chunk.to_vec();
        } else {
            rows.push(chunk.to_vec());
        }
    }
    let alignments = vec![Alignment::None; headers.len()];
    Block::Table {
        headers,
        alignments,
        rows,
    }
}

#[cfg(feature = "typst-decode")]
fn parse_markup_inlines(node: &typst_syntax::SyntaxNode, out: &mut Vec<Inline>) {
    for child in node.children() {
        parse_inline(child, out);
    }
}

#[cfg(feature = "typst-decode")]
fn parse_inline(node: &typst_syntax::SyntaxNode, out: &mut Vec<Inline>) {
    use typst_syntax::SyntaxKind;

    match node.kind() {
        SyntaxKind::Text => out.push(Inline::Text(node.leaf_text().to_string())),
        SyntaxKind::Space => {
            if node.leaf_text().contains('\n') {
                out.push(Inline::SoftBreak);
            } else {
                out.push(Inline::Text(" ".to_owned()));
            }
        }
        SyntaxKind::Linebreak => out.push(Inline::HardBreak),
        SyntaxKind::Escape => {
            let text = node.leaf_text();
            let unescaped = text.strip_prefix('\\').unwrap_or(text);
            out.push(Inline::Text(unescaped.to_owned()));
        }
        SyntaxKind::Strong => {
            let mut children = Vec::new();
            for c in node.children() {
                if c.kind() == SyntaxKind::Markup {
                    parse_markup_inlines(c, &mut children);
                }
            }
            normalize_inlines(&mut children);
            out.push(Inline::Strong(children));
        }
        SyntaxKind::Emph => {
            let mut children = Vec::new();
            for c in node.children() {
                if c.kind() == SyntaxKind::Markup {
                    parse_markup_inlines(c, &mut children);
                }
            }
            normalize_inlines(&mut children);
            out.push(Inline::Emphasis(children));
        }
        SyntaxKind::Raw => {
            let mut code = String::new();
            for c in node.children() {
                if matches!(c.kind(), SyntaxKind::Text | SyntaxKind::RawTrimmed) {
                    code.push_str(c.leaf_text());
                }
            }
            out.push(Inline::Code(code));
        }
        SyntaxKind::FuncCall => {
            let name = func_call_name(node).unwrap_or_default();
            match name.as_str() {
                "strike" => {
                    let mut children = Vec::new();
                    if let Some(content) = first_content_block(node) {
                        parse_markup_inlines(content, &mut children);
                    }
                    normalize_inlines(&mut children);
                    out.push(Inline::Strikethrough(children));
                }
                "link" => {
                    let url = first_string_arg(node).unwrap_or_default();
                    let mut content = Vec::new();
                    if let Some(cb) = first_content_block(node) {
                        parse_markup_inlines(cb, &mut content);
                    }
                    normalize_inlines(&mut content);
                    if content.is_empty() {
                        content.push(Inline::Text(url.clone()));
                    }
                    out.push(Inline::Link {
                        url,
                        title: None,
                        content,
                    });
                }
                _ => {
                    if let Some(cb) = first_content_block(node) {
                        parse_markup_inlines(cb, out);
                    }
                }
            }
        }
        SyntaxKind::Markup => parse_markup_inlines(node, out),
        _ => {}
    }
}

#[cfg(feature = "typst-decode")]
fn func_call_name(node: &typst_syntax::SyntaxNode) -> Option<String> {
    node.children()
        .find(|c| c.kind() == typst_syntax::SyntaxKind::Ident)
        .map(|id| id.leaf_text().to_string())
}

#[cfg(feature = "typst-decode")]
fn first_content_block(node: &typst_syntax::SyntaxNode) -> Option<&typst_syntax::SyntaxNode> {
    use typst_syntax::SyntaxKind;
    let args = node.children().find(|c| c.kind() == SyntaxKind::Args)?;
    let cb = args
        .children()
        .find(|c| c.kind() == SyntaxKind::ContentBlock)?;
    cb.children().find(|c| c.kind() == SyntaxKind::Markup)
}

#[cfg(feature = "typst-decode")]
fn first_string_arg(node: &typst_syntax::SyntaxNode) -> Option<String> {
    use typst_syntax::SyntaxKind;
    let args = node.children().find(|c| c.kind() == SyntaxKind::Args)?;
    let str_node = args.children().find(|c| c.kind() == SyntaxKind::Str)?;
    let raw = str_node.leaf_text();
    let inner = raw.strip_prefix('"')?.strip_suffix('"')?;
    Some(inner.replace("\\\"", "\"").replace("\\\\", "\\"))
}

/// Encodes [`Media::Document`] into Typst markup.
#[cfg(feature = "typst-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct TypstEncoder;

#[cfg(feature = "typst-encode")]
impl Encoder for TypstEncoder {
    fn format(&self) -> &FormatInfo {
        &TYPST_FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        let mut reasons = Vec::new();
        if let Media::Document { document, .. } = media {
            if document.title.is_some() {
                reasons.push("Typst markup omits separate document title metadata");
            }
            if document.blocks.iter().any(|b| match b {
                Block::Raw { .. } => true,
                Block::Table { alignments, .. } => {
                    alignments.iter().any(|a| !matches!(a, Alignment::None))
                }
                Block::Image { alt, title, .. } => !alt.is_empty() || title.is_some(),
                _ => false,
            }) {
                reasons.push(
                    "Typst markup simplifies raw blocks, table alignments, and image metadata",
                );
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
        write_typst_blocks(&document.blocks, &mut out);
        dst.write_all(out.as_bytes())?;
        Ok(())
    }
}

#[cfg(feature = "typst-encode")]
fn write_typst_blocks(blocks: &[Block], out: &mut String) {
    for (idx, block) in blocks.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        match block {
            Block::Heading { level, content } => {
                for _ in 0..usize::from((*level).clamp(1, 6)) {
                    out.push('=');
                }
                out.push(' ');
                write_typst_inlines(content, out);
                out.push('\n');
            }
            Block::Paragraph(inlines) => {
                write_typst_inlines(inlines, out);
                out.push('\n');
            }
            Block::CodeBlock { language, code } => {
                out.push_str("```");
                if let Some(lang) = language {
                    out.push_str(lang);
                }
                out.push('\n');
                out.push_str(code.trim_end_matches('\n'));
                out.push_str("\n```\n");
            }
            Block::BlockQuote(children) => {
                out.push_str("#quote[\n");
                write_typst_blocks(children, out);
                out.push_str("]\n");
            }
            Block::List { ordered, items, .. } => {
                let marker = if *ordered { "+ " } else { "- " };
                for item in items {
                    out.push_str(marker);
                    let mut buf = String::new();
                    write_typst_blocks(item, &mut buf);
                    out.push_str(buf.trim_end());
                    out.push('\n');
                }
            }
            Block::Table { headers, rows, .. } => {
                let cols = headers
                    .len()
                    .max(rows.iter().map(Vec::len).max().unwrap_or(0))
                    .max(1);
                let _ = writeln!(out, "#table(\n  columns: {cols},");
                for cell in headers {
                    out.push_str("  [");
                    write_typst_inlines(cell, out);
                    out.push_str("],\n");
                }
                for row in rows {
                    for cell in row {
                        out.push_str("  [");
                        write_typst_inlines(cell, out);
                        out.push_str("],\n");
                    }
                }
                out.push_str(")\n");
            }
            Block::ThematicBreak => out.push_str("#line(length: 100%)\n"),
            Block::Image { src, .. } => {
                out.push_str("#image(\"");
                out.push_str(&escape_typst_string(src));
                out.push_str("\")\n");
            }
            Block::Raw { content, .. } => {
                out.push_str(&escape_typst_text(content));
                out.push('\n');
            }
            _ => {}
        }
    }
}

#[cfg(feature = "typst-encode")]
fn write_typst_inlines(inlines: &[Inline], out: &mut String) {
    for inline in inlines {
        match inline {
            Inline::Text(text) => out.push_str(&escape_typst_text(text)),
            Inline::Emphasis(children) => {
                out.push('_');
                write_typst_inlines(children, out);
                out.push('_');
            }
            Inline::Strong(children) => {
                out.push('*');
                write_typst_inlines(children, out);
                out.push('*');
            }
            Inline::Strikethrough(children) => {
                out.push_str("#strike[");
                write_typst_inlines(children, out);
                out.push(']');
            }
            Inline::Code(code) => {
                out.push('`');
                out.push_str(code);
                out.push('`');
            }
            Inline::Link { url, content, .. } => {
                out.push_str("#link(\"");
                out.push_str(&escape_typst_string(url));
                out.push_str("\")[");
                write_typst_inlines(content, out);
                out.push(']');
            }
            Inline::Image { src, .. } => {
                out.push_str("#image(\"");
                out.push_str(&escape_typst_string(src));
                out.push_str("\")");
            }
            Inline::SoftBreak => out.push(' '),
            Inline::HardBreak => out.push_str(" \\\n"),
            _ => {}
        }
    }
}

#[cfg(feature = "typst-encode")]
fn escape_typst_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '#' | '*' | '_' | '`' | '$' | '\\' | '<' | '>' | '@' | '[' | ']' => {
                out.push('\\');
                out.push(ch);
            }
            other => out.push(other),
        }
    }
    out
}

#[cfg(feature = "typst-encode")]
fn escape_typst_string(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}
