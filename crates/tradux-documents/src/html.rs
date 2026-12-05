//! HTML5 (`html`) decoder and encoder.
//!
//! Implemented from the public WHATWG HTML Living Standard:
//! [HTML Living Standard](https://html.spec.whatwg.org/multipage/).

#[cfg(feature = "html-encode")]
use std::fmt::Write as _;
#[cfg(feature = "html-encode")]
use std::io;

use tradux_core::Alignment;
use tradux_core::Block;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Inline;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::Result;
#[cfg(feature = "html-encode")]
use tradux_core::{Cost, Encoder, Lossiness};
#[cfg(feature = "html-decode")]
use tradux_core::{Decoder, Document, Error, ReadSeek};

#[cfg(feature = "html-encode")]
use crate::common::escape_xml;
#[cfg(feature = "html-encode")]
use crate::common::expect_document;
#[cfg(feature = "html-decode")]
use crate::common::normalize_inlines;
#[cfg(feature = "html-decode")]
use crate::common::read_utf8;

/// Static format descriptor for HTML (`html`).
pub static HTML_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("html"),
    name: "HTML",
    medium: Medium::Document,
    extensions: &["html", "htm"],
    mime_types: &["text/html"],
    lossless: true,
};

/// Decodes HTML5 into [`Media::Document`] via `tl`.
#[cfg(feature = "html-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct HtmlDecoder;

#[cfg(feature = "html-decode")]
impl Decoder for HtmlDecoder {
    fn format(&self) -> &FormatInfo {
        &HTML_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let text = read_utf8(src, &HTML_FORMAT.id)?;
        let dom = tl::parse(&text, tl::ParserOptions::default()).map_err(|err| {
            Error::decode(HTML_FORMAT.id.clone(), format!("HTML parse error: {err}"))
        })?;
        let parser = dom.parser();

        let title = find_first_tag(&dom, "title")
            .map(|handle| decode_html_entities(&handle.inner_text(parser)))
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty());

        let mut blocks = Vec::new();
        if let Some(body) = find_first_tag(&dom, "body") {
            for child in body.children().top().iter() {
                parse_block_node(*child, parser, &mut blocks);
            }
        } else {
            for child in dom.children() {
                parse_block_node(*child, parser, &mut blocks);
            }
        }

        let mut doc = Document::new(blocks);
        doc.title = title;
        Ok(Media::document(doc))
    }
}

#[cfg(feature = "html-decode")]
fn find_first_tag<'a>(dom: &'a tl::VDom<'a>, target: &str) -> Option<&'a tl::HTMLTag<'a>> {
    let parser = dom.parser();
    for handle in dom.nodes() {
        if let tl::Node::Tag(tag) = handle
            && tag.name().as_utf8_str().eq_ignore_ascii_case(target)
        {
            return Some(tag);
        }
    }
    let _ = parser;
    None
}

#[cfg(feature = "html-decode")]
#[expect(
    clippy::too_many_lines,
    reason = "maps all semantic HTML5 block elements to universal Document blocks"
)]
fn parse_block_node(handle: tl::NodeHandle, parser: &tl::Parser<'_>, out: &mut Vec<Block>) {
    let Some(node) = handle.get(parser) else {
        return;
    };
    match node {
        tl::Node::Tag(tag) => {
            let name = tag.name().as_utf8_str().to_ascii_lowercase();
            match name.as_str() {
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                    let level = name.as_bytes()[1].saturating_sub(b'0');
                    let mut inlines = Vec::new();
                    for child in tag.children().top().iter() {
                        parse_inline_node(*child, parser, &mut inlines);
                    }
                    normalize_inlines(&mut inlines);
                    out.push(Block::Heading {
                        level,
                        content: inlines,
                    });
                }
                "p" => {
                    let mut inlines = Vec::new();
                    for child in tag.children().top().iter() {
                        parse_inline_node(*child, parser, &mut inlines);
                    }
                    normalize_inlines(&mut inlines);
                    if !inlines.is_empty() {
                        out.push(Block::Paragraph(inlines));
                    }
                }
                "pre" => {
                    let (language, code) = extract_pre_code(tag, parser);
                    out.push(Block::CodeBlock { language, code });
                }
                "blockquote" => {
                    let mut children = Vec::new();
                    for child in tag.children().top().iter() {
                        parse_block_node(*child, parser, &mut children);
                    }
                    out.push(Block::BlockQuote(children));
                }
                "ul" | "ol" => {
                    let ordered = name == "ol";
                    let start = if ordered {
                        tag.attributes()
                            .get("start")
                            .flatten()
                            .and_then(|v| v.as_utf8_str().parse::<u64>().ok())
                            .or(Some(1))
                    } else {
                        None
                    };
                    let mut items = Vec::new();
                    for child in tag.children().top().iter() {
                        if let Some(tl::Node::Tag(li)) = child.get(parser)
                            && li.name().as_utf8_str().eq_ignore_ascii_case("li")
                        {
                            let mut item_blocks = Vec::new();
                            let mut loose_inlines = Vec::new();
                            for li_child in li.children().top().iter() {
                                if is_block_tag(*li_child, parser) {
                                    flush_loose_inlines(&mut loose_inlines, &mut item_blocks);
                                    parse_block_node(*li_child, parser, &mut item_blocks);
                                } else {
                                    parse_inline_node(*li_child, parser, &mut loose_inlines);
                                }
                            }
                            flush_loose_inlines(&mut loose_inlines, &mut item_blocks);
                            items.push(item_blocks);
                        }
                    }
                    out.push(Block::List {
                        ordered,
                        start,
                        items,
                    });
                }
                "table" => {
                    out.push(parse_table(tag, parser));
                }
                "hr" => out.push(Block::ThematicBreak),
                "img" => {
                    let src = attr_string(tag, "src").unwrap_or_default();
                    let alt = attr_string(tag, "alt").unwrap_or_default();
                    let title = attr_string(tag, "title").filter(|s| !s.is_empty());
                    out.push(Block::Image { src, alt, title });
                }
                "head" | "script" | "style" | "meta" | "link" | "title" => {}
                "html" | "body" | "main" | "article" | "section" | "div" | "header" | "footer"
                | "nav" | "aside" | "figure" => {
                    let mut loose_inlines = Vec::new();
                    for child in tag.children().top().iter() {
                        if is_block_tag(*child, parser) {
                            flush_loose_inlines(&mut loose_inlines, out);
                            parse_block_node(*child, parser, out);
                        } else {
                            parse_inline_node(*child, parser, &mut loose_inlines);
                        }
                    }
                    flush_loose_inlines(&mut loose_inlines, out);
                }
                _ => {
                    let mut inlines = Vec::new();
                    parse_inline_node(handle, parser, &mut inlines);
                    flush_loose_inlines(&mut inlines, out);
                }
            }
        }
        tl::Node::Raw(bytes) => {
            let text = decode_html_entities(&bytes.as_utf8_str());
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                out.push(Block::Paragraph(vec![Inline::Text(trimmed.to_owned())]));
            }
        }
        tl::Node::Comment(_) => {}
    }
}

#[cfg(feature = "html-decode")]
fn is_block_tag(handle: tl::NodeHandle, parser: &tl::Parser<'_>) -> bool {
    let Some(tl::Node::Tag(tag)) = handle.get(parser) else {
        return false;
    };
    let name = tag.name().as_utf8_str().to_ascii_lowercase();
    matches!(
        name.as_str(),
        "h1" | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "p"
            | "pre"
            | "blockquote"
            | "ul"
            | "ol"
            | "table"
            | "hr"
            | "div"
            | "section"
            | "article"
            | "main"
            | "header"
            | "footer"
            | "figure"
    )
}

#[cfg(feature = "html-decode")]
fn flush_loose_inlines(inlines: &mut Vec<Inline>, out: &mut Vec<Block>) {
    normalize_inlines(inlines);
    let has_non_ws = inlines.iter().any(|i| match i {
        Inline::Text(t) => !t.trim().is_empty(),
        _ => true,
    });
    if has_non_ws {
        if let Some(Inline::Text(first)) = inlines.first_mut() {
            *first = first.trim_start().to_owned();
        }
        if let Some(Inline::Text(last)) = inlines.last_mut() {
            *last = last.trim_end().to_owned();
        }
        normalize_inlines(inlines);
        if !inlines.is_empty() {
            out.push(Block::Paragraph(std::mem::take(inlines)));
        }
    } else {
        inlines.clear();
    }
}

#[cfg(feature = "html-decode")]
fn extract_pre_code(tag: &tl::HTMLTag<'_>, parser: &tl::Parser<'_>) -> (Option<String>, String) {
    for child in tag.children().top().iter() {
        if let Some(tl::Node::Tag(code_tag)) = child.get(parser)
            && code_tag.name().as_utf8_str().eq_ignore_ascii_case("code")
        {
            let language = attr_string(code_tag, "class").and_then(|cls| {
                cls.split_whitespace()
                    .find_map(|tok| tok.strip_prefix("language-").map(ToOwned::to_owned))
            });
            let text = decode_html_entities(&code_tag.inner_text(parser));
            return (language, text);
        }
    }
    (None, decode_html_entities(&tag.inner_text(parser)))
}

#[cfg(feature = "html-decode")]
fn parse_table(tag: &tl::HTMLTag<'_>, parser: &tl::Parser<'_>) -> Block {
    let mut headers: Vec<Vec<Inline>> = Vec::new();
    let mut alignments: Vec<Alignment> = Vec::new();
    let mut rows: Vec<Vec<Vec<Inline>>> = Vec::new();

    let mut row_handles = Vec::new();
    collect_table_rows(tag, parser, &mut row_handles);

    for (row_idx, tr) in row_handles.into_iter().enumerate() {
        let mut cells = Vec::new();
        let mut is_header_row = false;
        let mut row_aligns = Vec::new();

        for child in tr.children().top().iter() {
            if let Some(tl::Node::Tag(cell)) = child.get(parser) {
                let cname = cell.name().as_utf8_str().to_ascii_lowercase();
                if cname == "th" || cname == "td" {
                    if cname == "th" {
                        is_header_row = true;
                    }
                    row_aligns.push(parse_cell_alignment(cell));
                    let mut inlines = Vec::new();
                    for c in cell.children().top().iter() {
                        parse_inline_node(*c, parser, &mut inlines);
                    }
                    normalize_inlines(&mut inlines);
                    cells.push(inlines);
                }
            }
        }

        if cells.is_empty() {
            continue;
        }
        if row_idx == 0 && is_header_row && headers.is_empty() {
            headers = cells;
            alignments = row_aligns;
        } else {
            if alignments.is_empty() {
                alignments = row_aligns;
            }
            rows.push(cells);
        }
    }

    Block::Table {
        headers,
        alignments,
        rows,
    }
}

#[cfg(feature = "html-decode")]
fn collect_table_rows<'a>(
    tag: &'a tl::HTMLTag<'a>,
    parser: &'a tl::Parser<'a>,
    out: &mut Vec<&'a tl::HTMLTag<'a>>,
) {
    for child in tag.children().top().iter() {
        if let Some(tl::Node::Tag(t)) = child.get(parser) {
            let name = t.name().as_utf8_str().to_ascii_lowercase();
            if name == "tr" {
                out.push(t);
            } else if matches!(name.as_str(), "thead" | "tbody" | "tfoot") {
                collect_table_rows(t, parser, out);
            }
        }
    }
}

#[cfg(feature = "html-decode")]
fn parse_cell_alignment(cell: &tl::HTMLTag<'_>) -> Alignment {
    if let Some(style) = attr_string(cell, "style") {
        let lower = style.to_ascii_lowercase();
        if lower.contains("text-align:left") || lower.contains("text-align: left") {
            return Alignment::Left;
        }
        if lower.contains("text-align:center") || lower.contains("text-align: center") {
            return Alignment::Center;
        }
        if lower.contains("text-align:right") || lower.contains("text-align: right") {
            return Alignment::Right;
        }
    }
    if let Some(align) = attr_string(cell, "align") {
        match align.to_ascii_lowercase().as_str() {
            "left" => return Alignment::Left,
            "center" => return Alignment::Center,
            "right" => return Alignment::Right,
            _ => {}
        }
    }
    Alignment::None
}

#[cfg(feature = "html-decode")]
fn parse_inline_node(handle: tl::NodeHandle, parser: &tl::Parser<'_>, out: &mut Vec<Inline>) {
    let Some(node) = handle.get(parser) else {
        return;
    };
    match node {
        tl::Node::Raw(bytes) => {
            let decoded = decode_html_entities(&bytes.as_utf8_str());
            if !decoded.is_empty() {
                out.push(Inline::Text(decoded));
            }
        }
        tl::Node::Tag(tag) => {
            let name = tag.name().as_utf8_str().to_ascii_lowercase();
            match name.as_str() {
                "em" | "i" => {
                    let mut children = Vec::new();
                    for c in tag.children().top().iter() {
                        parse_inline_node(*c, parser, &mut children);
                    }
                    normalize_inlines(&mut children);
                    out.push(Inline::Emphasis(children));
                }
                "strong" | "b" => {
                    let mut children = Vec::new();
                    for c in tag.children().top().iter() {
                        parse_inline_node(*c, parser, &mut children);
                    }
                    normalize_inlines(&mut children);
                    out.push(Inline::Strong(children));
                }
                "del" | "s" | "strike" => {
                    let mut children = Vec::new();
                    for c in tag.children().top().iter() {
                        parse_inline_node(*c, parser, &mut children);
                    }
                    normalize_inlines(&mut children);
                    out.push(Inline::Strikethrough(children));
                }
                "code" => {
                    let text = decode_html_entities(&tag.inner_text(parser));
                    out.push(Inline::Code(text));
                }
                "a" => {
                    let url = attr_string(tag, "href").unwrap_or_default();
                    let title = attr_string(tag, "title").filter(|s| !s.is_empty());
                    let mut content = Vec::new();
                    for c in tag.children().top().iter() {
                        parse_inline_node(*c, parser, &mut content);
                    }
                    normalize_inlines(&mut content);
                    out.push(Inline::Link {
                        url,
                        title,
                        content,
                    });
                }
                "img" => {
                    let src = attr_string(tag, "src").unwrap_or_default();
                    let alt = attr_string(tag, "alt").unwrap_or_default();
                    let title = attr_string(tag, "title").filter(|s| !s.is_empty());
                    out.push(Inline::Image { src, alt, title });
                }
                "br" => out.push(Inline::HardBreak),
                _ => {
                    for c in tag.children().top().iter() {
                        parse_inline_node(*c, parser, out);
                    }
                }
            }
        }
        tl::Node::Comment(_) => {}
    }
}

#[cfg(feature = "html-decode")]
fn attr_string(tag: &tl::HTMLTag<'_>, name: &str) -> Option<String> {
    tag.attributes()
        .get(name)
        .flatten()
        .map(|v| decode_html_entities(&v.as_utf8_str()))
}

#[cfg(feature = "html-decode")]
pub(crate) fn decode_html_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_owned();
    }
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'&'
            && let Some(semi) = input[i..].find(';')
        {
            let entity = &input[i + 1..i + semi];
            if let Some(ch) = decode_entity(entity) {
                out.push(ch);
                i += semi + 1;
                continue;
            }
        }
        let ch = input[i..].chars().next().unwrap_or('\0');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

#[cfg(feature = "html-decode")]
fn decode_entity(entity: &str) -> Option<char> {
    match entity {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "nbsp" => Some('\u{00a0}'),
        _ if entity.starts_with("#x") || entity.starts_with("#X") => {
            u32::from_str_radix(&entity[2..], 16)
                .ok()
                .and_then(char::from_u32)
        }
        _ if entity.starts_with('#') => entity[1..].parse::<u32>().ok().and_then(char::from_u32),
        _ => None,
    }
}

/// Encodes [`Media::Document`] into clean semantic HTML5.
#[cfg(feature = "html-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct HtmlEncoder;

#[cfg(feature = "html-encode")]
impl Encoder for HtmlEncoder {
    fn format(&self) -> &FormatInfo {
        &HTML_FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        let has_non_html_raw = matches!(
            media,
            Media::Document { document, .. }
                if document
                    .blocks
                    .iter()
                    .any(|b| matches!(b, Block::Raw { format, .. } if format != "html"))
        );
        if has_non_html_raw {
            Lossiness::lossy(
                Cost::LOSSY,
                vec!["non-HTML raw blocks are embedded as comments or text"],
            )
        } else {
            Lossiness::lossless()
        }
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let document = expect_document(media)?;
        let mut out = String::new();
        out.push_str("<!DOCTYPE html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n");
        if let Some(title) = &document.title {
            out.push_str("<title>");
            out.push_str(&escape_xml(title));
            out.push_str("</title>\n");
        }
        out.push_str("</head>\n<body>\n");
        write_html_blocks(&document.blocks, &mut out);
        out.push_str("</body>\n</html>\n");
        dst.write_all(out.as_bytes())?;
        Ok(())
    }
}

#[cfg(feature = "html-encode")]
#[expect(
    clippy::too_many_lines,
    reason = "serializes all universal Document block variants into HTML5"
)]
pub(crate) fn write_html_blocks(blocks: &[Block], out: &mut String) {
    for block in blocks {
        match block {
            Block::Heading { level, content } => {
                let lvl = (*level).clamp(1, 6);
                let _ = write!(out, "<h{lvl}>");
                write_html_inlines(content, out);
                let _ = writeln!(out, "</h{lvl}>");
            }
            Block::Paragraph(inlines) => {
                out.push_str("<p>");
                write_html_inlines(inlines, out);
                out.push_str("</p>\n");
            }
            Block::CodeBlock { language, code } => {
                out.push_str("<pre><code");
                if let Some(lang) = language {
                    out.push_str(" class=\"language-");
                    out.push_str(&escape_xml(lang));
                    out.push('"');
                }
                out.push('>');
                out.push_str(&escape_xml(code));
                out.push_str("</code></pre>\n");
            }
            Block::BlockQuote(children) => {
                out.push_str("<blockquote>\n");
                write_html_blocks(children, out);
                out.push_str("</blockquote>\n");
            }
            Block::List {
                ordered,
                start,
                items,
            } => {
                if *ordered {
                    if let Some(s) = start
                        && *s != 1
                    {
                        let _ = writeln!(out, "<ol start=\"{s}\">");
                    } else {
                        out.push_str("<ol>\n");
                    }
                } else {
                    out.push_str("<ul>\n");
                }
                for item in items {
                    out.push_str("<li>");
                    if item.len() == 1
                        && let Some(Block::Paragraph(inlines)) = item.first()
                    {
                        write_html_inlines(inlines, out);
                    } else {
                        out.push('\n');
                        write_html_blocks(item, out);
                    }
                    out.push_str("</li>\n");
                }
                if *ordered {
                    out.push_str("</ol>\n");
                } else {
                    out.push_str("</ul>\n");
                }
            }
            Block::Table {
                headers,
                alignments,
                rows,
            } => {
                out.push_str("<table>\n");
                if !headers.is_empty() {
                    out.push_str("<thead>\n<tr>");
                    for (idx, cell) in headers.iter().enumerate() {
                        out.push_str("<th");
                        write_align_attr(alignments.get(idx).copied(), out);
                        out.push('>');
                        write_html_inlines(cell, out);
                        out.push_str("</th>");
                    }
                    out.push_str("</tr>\n</thead>\n");
                }
                if !rows.is_empty() {
                    out.push_str("<tbody>\n");
                    for row in rows {
                        out.push_str("<tr>");
                        for (idx, cell) in row.iter().enumerate() {
                            out.push_str("<td");
                            write_align_attr(alignments.get(idx).copied(), out);
                            out.push('>');
                            write_html_inlines(cell, out);
                            out.push_str("</td>");
                        }
                        out.push_str("</tr>\n");
                    }
                    out.push_str("</tbody>\n");
                }
                out.push_str("</table>\n");
            }
            Block::ThematicBreak => out.push_str("<hr>\n"),
            Block::Image { src, alt, title } => {
                out.push_str("<img src=\"");
                out.push_str(&escape_xml(src));
                out.push_str("\" alt=\"");
                out.push_str(&escape_xml(alt));
                out.push('"');
                if let Some(t) = title {
                    out.push_str(" title=\"");
                    out.push_str(&escape_xml(t));
                    out.push('"');
                }
                out.push_str(">\n");
            }
            Block::Raw { format, content } => {
                if format == "html" {
                    out.push_str(content);
                    if !content.ends_with('\n') {
                        out.push('\n');
                    }
                } else {
                    out.push_str("<p>");
                    out.push_str(&escape_xml(content));
                    out.push_str("</p>\n");
                }
            }
            _ => {}
        }
    }
}

#[cfg(feature = "html-encode")]
fn write_align_attr(align: Option<Alignment>, out: &mut String) {
    match align.unwrap_or(Alignment::None) {
        Alignment::Left => out.push_str(" style=\"text-align:left\""),
        Alignment::Center => out.push_str(" style=\"text-align:center\""),
        Alignment::Right => out.push_str(" style=\"text-align:right\""),
        Alignment::None | _ => {}
    }
}

#[cfg(feature = "html-encode")]
pub(crate) fn write_html_inlines(inlines: &[Inline], out: &mut String) {
    for inline in inlines {
        match inline {
            Inline::Text(text) => out.push_str(&escape_xml(text)),
            Inline::Emphasis(children) => {
                out.push_str("<em>");
                write_html_inlines(children, out);
                out.push_str("</em>");
            }
            Inline::Strong(children) => {
                out.push_str("<strong>");
                write_html_inlines(children, out);
                out.push_str("</strong>");
            }
            Inline::Strikethrough(children) => {
                out.push_str("<del>");
                write_html_inlines(children, out);
                out.push_str("</del>");
            }
            Inline::Code(code) => {
                out.push_str("<code>");
                out.push_str(&escape_xml(code));
                out.push_str("</code>");
            }
            Inline::Link {
                url,
                title,
                content,
            } => {
                out.push_str("<a href=\"");
                out.push_str(&escape_xml(url));
                out.push('"');
                if let Some(t) = title {
                    out.push_str(" title=\"");
                    out.push_str(&escape_xml(t));
                    out.push('"');
                }
                out.push('>');
                write_html_inlines(content, out);
                out.push_str("</a>");
            }
            Inline::Image { src, alt, title } => {
                out.push_str("<img src=\"");
                out.push_str(&escape_xml(src));
                out.push_str("\" alt=\"");
                out.push_str(&escape_xml(alt));
                out.push('"');
                if let Some(t) = title {
                    out.push_str(" title=\"");
                    out.push_str(&escape_xml(t));
                    out.push('"');
                }
                out.push('>');
            }
            Inline::SoftBreak => out.push(' '),
            Inline::HardBreak => out.push_str("<br>"),
            _ => {}
        }
    }
}
