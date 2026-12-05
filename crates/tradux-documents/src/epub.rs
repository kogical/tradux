//! EPUB 3.3 (`epub`) decoder and encoder.
//!
//! Implemented from the public W3C EPUB 3.3 specification:
//! [EPUB 3.3](https://www.w3.org/TR/epub-33/).

#[cfg(feature = "epub-decode")]
use std::collections::BTreeMap;
#[cfg(feature = "epub-encode")]
use std::fmt::Write as _;
#[cfg(any(feature = "epub-decode", feature = "epub-encode"))]
use std::io::Cursor;
#[cfg(feature = "epub-decode")]
use std::io::Read as _;
#[cfg(feature = "epub-encode")]
use std::io::{self, Write as _};

use tradux_core::Alignment;
use tradux_core::Block;
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Inline;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::Result;
#[cfg(feature = "epub-encode")]
use tradux_core::{Cost, Encoder, Lossiness};
#[cfg(feature = "epub-decode")]
use tradux_core::{Decoder, Document, ReadSeek};

#[cfg(feature = "epub-encode")]
use crate::common::escape_xml;
#[cfg(feature = "epub-encode")]
use crate::common::expect_document;
#[cfg(feature = "epub-decode")]
use crate::common::normalize_inlines;
#[cfg(feature = "epub-decode")]
use crate::common::read_all_bytes;

/// Static format descriptor for EPUB (`epub`).
pub static EPUB_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("epub"),
    name: "EPUB",
    medium: Medium::Document,
    extensions: &["epub"],
    mime_types: &["application/epub+zip"],
    lossless: true,
};

/// Decodes EPUB 2/3 archives into [`Media::Document`].
#[cfg(feature = "epub-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct EpubDecoder;

#[cfg(feature = "epub-decode")]
impl Decoder for EpubDecoder {
    fn format(&self) -> &FormatInfo {
        &EPUB_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let bytes = read_all_bytes(src)?;
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|err| {
            Error::decode(EPUB_FORMAT.id.clone(), format!("invalid EPUB zip: {err}"))
        })?;

        let container_xml = read_epub_entry(&mut archive, "META-INF/container.xml")?;
        let package_path = parse_container_rootfile(&container_xml).ok_or_else(|| {
            Error::decode(
                EPUB_FORMAT.id.clone(),
                "missing rootfile full-path in META-INF/container.xml",
            )
        })?;

        let package_xml = read_epub_entry(&mut archive, &package_path)?;
        let (title, spine_hrefs) = parse_package_document(&package_xml);

        let base_dir = package_path
            .rsplit_once('/')
            .map_or_else(String::new, |(dir, _)| format!("{dir}/"));

        let mut blocks = Vec::new();
        for href in spine_hrefs {
            let full_path = format!("{base_dir}{href}");
            if let Ok(xhtml) = read_epub_entry(&mut archive, &full_path) {
                parse_xhtml_body(&xhtml, &mut blocks)?;
            }
        }

        let mut document = Document::new(blocks);
        document.title = title;
        Ok(Media::document(document))
    }
}

#[cfg(feature = "epub-decode")]
fn read_epub_entry(archive: &mut zip::ZipArchive<Cursor<Vec<u8>>>, path: &str) -> Result<String> {
    let mut entry = archive
        .by_name(path)
        .map_err(|err| Error::decode(EPUB_FORMAT.id.clone(), format!("missing `{path}`: {err}")))?;
    let mut text = String::new();
    entry.read_to_string(&mut text).map_err(|err| {
        Error::decode(
            EPUB_FORMAT.id.clone(),
            format!("invalid UTF-8 in `{path}`: {err}"),
        )
    })?;
    Ok(text)
}

#[cfg(feature = "epub-decode")]
fn parse_container_rootfile(xml: &str) -> Option<String> {
    use quick_xml::Reader;
    use quick_xml::events::Event;

    let mut reader = Reader::from_str(xml);
    loop {
        match reader.read_event() {
            Ok(Event::Empty(e) | Event::Start(e))
                if local_name(e.name().as_ref()) == "rootfile" =>
            {
                if let Some(path) = attr_val(&e, "full-path") {
                    return Some(path);
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    None
}

#[cfg(feature = "epub-decode")]
fn parse_package_document(xml: &str) -> (Option<String>, Vec<String>) {
    use quick_xml::Reader;
    use quick_xml::events::Event;

    let mut reader = Reader::from_str(xml);
    let mut in_title = false;
    let mut title = String::new();
    let mut manifest: BTreeMap<String, String> = BTreeMap::new();
    let mut spine: Vec<String> = Vec::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => match local_name(e.name().as_ref()) {
                "title" => in_title = true,
                "item" => {
                    if let (Some(id), Some(href)) = (attr_val(&e, "id"), attr_val(&e, "href")) {
                        manifest.insert(id, href);
                    }
                }
                "itemref" => {
                    if let Some(idref) = attr_val(&e, "idref") {
                        spine.push(idref);
                    }
                }
                _ => {}
            },
            Ok(Event::Empty(e)) => match local_name(e.name().as_ref()) {
                "item" => {
                    if let (Some(id), Some(href)) = (attr_val(&e, "id"), attr_val(&e, "href")) {
                        manifest.insert(id, href);
                    }
                }
                "itemref" => {
                    if let Some(idref) = attr_val(&e, "idref") {
                        spine.push(idref);
                    }
                }
                _ => {}
            },
            Ok(Event::Text(t)) if in_title => {
                title.push_str(&t.xml10_content());
            }
            Ok(Event::GeneralRef(r)) if in_title => {
                if let Some(ch) = decode_xml_ref(&r) {
                    title.push(ch);
                }
            }
            Ok(Event::End(e)) if local_name(e.name().as_ref()) == "title" => {
                in_title = false;
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }

    let resolved_title = {
        let trimmed = title.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_owned())
        }
    };
    let hrefs = spine
        .into_iter()
        .filter_map(|id| manifest.get(&id).cloned())
        .collect();
    (resolved_title, hrefs)
}

#[cfg(feature = "epub-decode")]
#[derive(Debug)]
enum XhtmlFrame {
    Body(Vec<Block>),
    Heading {
        level: u8,
        inlines: Vec<Inline>,
    },
    Paragraph(Vec<Inline>),
    Pre {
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
        headers: Vec<Vec<Inline>>,
        alignments: Vec<Alignment>,
        rows: Vec<Vec<Vec<Inline>>>,
        current_row: Vec<Vec<Inline>>,
        current_row_is_header: bool,
        current_row_aligns: Vec<Alignment>,
    },
    TableCell {
        is_header: bool,
        align: Alignment,
        inlines: Vec<Inline>,
    },
    Emphasis(Vec<Inline>),
    Strong(Vec<Inline>),
    Strikethrough(Vec<Inline>),
    Code(String),
    Link {
        url: String,
        title: Option<String>,
        content: Vec<Inline>,
    },
}

#[cfg(feature = "epub-decode")]
impl XhtmlFrame {
    fn push_block(&mut self, block: Block) {
        match self {
            Self::Body(blocks) | Self::BlockQuote(blocks) | Self::ListItem(blocks) => {
                blocks.push(block);
            }
            _ => {}
        }
    }

    fn push_inline(&mut self, inline: Inline) {
        match self {
            Self::Heading { inlines, .. }
            | Self::Paragraph(inlines)
            | Self::TableCell { inlines, .. }
            | Self::Emphasis(inlines)
            | Self::Strong(inlines)
            | Self::Strikethrough(inlines)
            | Self::Link {
                content: inlines, ..
            } => inlines.push(inline),
            Self::Pre { code, .. } | Self::Code(code) => {
                if let Inline::Text(t) = inline {
                    code.push_str(&t);
                }
            }
            Self::ListItem(blocks) => {
                if let Some(Block::Paragraph(inlines)) = blocks.last_mut() {
                    inlines.push(inline);
                } else if !matches!(&inline, Inline::Text(t) if t.trim().is_empty()) {
                    blocks.push(Block::Paragraph(vec![inline]));
                }
            }
            _ => {}
        }
    }
}

#[cfg(feature = "epub-decode")]
#[expect(
    clippy::too_many_lines,
    reason = "streaming XHTML body parser for EPUB content documents"
)]
fn parse_xhtml_body(xhtml: &str, out: &mut Vec<Block>) -> Result<()> {
    use quick_xml::Reader;
    use quick_xml::events::Event;

    let mut reader = Reader::from_str(xhtml);
    let mut stack: Vec<XhtmlFrame> = Vec::new();
    let mut in_body = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let tag = local_name(e.name().as_ref()).to_ascii_lowercase();
                if tag == "body" {
                    in_body = true;
                    stack.push(XhtmlFrame::Body(Vec::new()));
                    continue;
                }
                if !in_body {
                    continue;
                }
                match tag.as_str() {
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                        let level = tag.as_bytes()[1].saturating_sub(b'0');
                        stack.push(XhtmlFrame::Heading {
                            level,
                            inlines: Vec::new(),
                        });
                    }
                    "p" => stack.push(XhtmlFrame::Paragraph(Vec::new())),
                    "pre" => stack.push(XhtmlFrame::Pre {
                        language: None,
                        code: String::new(),
                    }),
                    "blockquote" => stack.push(XhtmlFrame::BlockQuote(Vec::new())),
                    "ul" | "ol" => {
                        let ordered = tag == "ol";
                        let start = if ordered {
                            attr_val(&e, "start")
                                .and_then(|v| v.parse::<u64>().ok())
                                .or(Some(1))
                        } else {
                            None
                        };
                        stack.push(XhtmlFrame::List {
                            ordered,
                            start,
                            items: Vec::new(),
                        });
                    }
                    "li" => stack.push(XhtmlFrame::ListItem(Vec::new())),
                    "table" => stack.push(XhtmlFrame::Table {
                        headers: Vec::new(),
                        alignments: Vec::new(),
                        rows: Vec::new(),
                        current_row: Vec::new(),
                        current_row_is_header: false,
                        current_row_aligns: Vec::new(),
                    }),
                    "tr" => {
                        if let Some(XhtmlFrame::Table {
                            current_row,
                            current_row_is_header,
                            current_row_aligns,
                            ..
                        }) = stack.last_mut()
                        {
                            current_row.clear();
                            *current_row_is_header = false;
                            current_row_aligns.clear();
                        }
                    }
                    "th" | "td" => {
                        let align = parse_style_align(attr_val(&e, "style").as_deref());
                        stack.push(XhtmlFrame::TableCell {
                            is_header: tag == "th",
                            align,
                            inlines: Vec::new(),
                        });
                    }
                    "em" | "i" => stack.push(XhtmlFrame::Emphasis(Vec::new())),
                    "strong" | "b" => stack.push(XhtmlFrame::Strong(Vec::new())),
                    "del" | "s" => stack.push(XhtmlFrame::Strikethrough(Vec::new())),
                    "code" => {
                        if let Some(XhtmlFrame::Pre { language, .. }) = stack.last_mut() {
                            if let Some(cls) = attr_val(&e, "class") {
                                *language = cls.split_whitespace().find_map(|tok| {
                                    tok.strip_prefix("language-").map(ToOwned::to_owned)
                                });
                            }
                        } else {
                            stack.push(XhtmlFrame::Code(String::new()));
                        }
                    }
                    "a" => stack.push(XhtmlFrame::Link {
                        url: attr_val(&e, "href").unwrap_or_default(),
                        title: attr_val(&e, "title").filter(|s| !s.is_empty()),
                        content: Vec::new(),
                    }),
                    _ => {}
                }
            }
            Ok(Event::Empty(e)) if in_body => {
                let tag = local_name(e.name().as_ref()).to_ascii_lowercase();
                match tag.as_str() {
                    "hr" => {
                        if let Some(top) = stack.last_mut() {
                            top.push_block(Block::ThematicBreak);
                        }
                    }
                    "br" => {
                        if let Some(top) = stack.last_mut() {
                            top.push_inline(Inline::HardBreak);
                        }
                    }
                    "img" => {
                        let src = attr_val(&e, "src").unwrap_or_default();
                        let alt = attr_val(&e, "alt").unwrap_or_default();
                        let title = attr_val(&e, "title").filter(|s| !s.is_empty());
                        if let Some(top) = stack.last_mut() {
                            match top {
                                XhtmlFrame::Body(_) | XhtmlFrame::BlockQuote(_) => {
                                    top.push_block(Block::Image { src, alt, title });
                                }
                                _ => top.push_inline(Inline::Image { src, alt, title }),
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Text(t)) if in_body => {
                let decoded = t.xml10_content();
                if !decoded.is_empty()
                    && let Some(top) = stack.last_mut()
                {
                    top.push_inline(Inline::Text(decoded.into_owned()));
                }
            }
            Ok(Event::GeneralRef(r)) if in_body => {
                if let Some(ch) = decode_xml_ref(&r)
                    && let Some(top) = stack.last_mut()
                {
                    top.push_inline(Inline::Text(ch.to_string()));
                }
            }
            Ok(Event::End(e)) if in_body => {
                let tag = local_name(e.name().as_ref()).to_ascii_lowercase();
                if tag == "body" {
                    in_body = false;
                    if let Some(XhtmlFrame::Body(mut blocks)) = stack.pop() {
                        out.append(&mut blocks);
                    }
                    continue;
                }
                if tag == "tr" {
                    if let Some(XhtmlFrame::Table {
                        headers,
                        alignments,
                        rows,
                        current_row,
                        current_row_is_header,
                        current_row_aligns,
                    }) = stack.last_mut()
                        && !current_row.is_empty()
                    {
                        let row = std::mem::take(current_row);
                        let row_aligns = std::mem::take(current_row_aligns);
                        if *current_row_is_header && headers.is_empty() {
                            *headers = row;
                            *alignments = row_aligns;
                        } else {
                            if alignments.is_empty() {
                                *alignments = row_aligns;
                            }
                            rows.push(row);
                        }
                    }
                    continue;
                }
                if tag == "code" && matches!(stack.last(), Some(XhtmlFrame::Pre { .. })) {
                    continue;
                }
                if matches!(
                    tag.as_str(),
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
                        | "li"
                        | "table"
                        | "th"
                        | "td"
                        | "em"
                        | "i"
                        | "strong"
                        | "b"
                        | "del"
                        | "s"
                        | "code"
                        | "a"
                ) && stack.len() > 1
                    && let Some(frame) = stack.pop()
                {
                    attach_xhtml_frame(&mut stack, frame);
                }
            }
            Ok(Event::Eof) => break,
            Err(err) => {
                return Err(Error::decode(
                    EPUB_FORMAT.id.clone(),
                    format!("XHTML parse error in EPUB chapter: {err}"),
                ));
            }
            _ => {}
        }
    }

    Ok(())
}

#[cfg(feature = "epub-decode")]
fn attach_xhtml_frame(stack: &mut [XhtmlFrame], frame: XhtmlFrame) {
    let Some(parent) = stack.last_mut() else {
        return;
    };
    match frame {
        XhtmlFrame::Heading { level, mut inlines } => {
            normalize_inlines(&mut inlines);
            parent.push_block(Block::Heading {
                level,
                content: inlines,
            });
        }
        XhtmlFrame::Paragraph(mut inlines) => {
            normalize_inlines(&mut inlines);
            if !inlines.is_empty() {
                parent.push_block(Block::Paragraph(inlines));
            }
        }
        XhtmlFrame::Pre { language, code } => {
            parent.push_block(Block::CodeBlock { language, code });
        }
        XhtmlFrame::BlockQuote(blocks) => parent.push_block(Block::BlockQuote(blocks)),
        XhtmlFrame::List {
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
        XhtmlFrame::ListItem(blocks) => {
            if let XhtmlFrame::List { items, .. } = parent {
                items.push(blocks);
            }
        }
        XhtmlFrame::Table {
            headers,
            alignments,
            rows,
            ..
        } => {
            parent.push_block(Block::Table {
                headers,
                alignments,
                rows,
            });
        }
        XhtmlFrame::TableCell {
            is_header,
            align,
            mut inlines,
        } => {
            normalize_inlines(&mut inlines);
            if let XhtmlFrame::Table {
                current_row,
                current_row_is_header,
                current_row_aligns,
                ..
            } = parent
            {
                if is_header {
                    *current_row_is_header = true;
                }
                current_row_aligns.push(align);
                current_row.push(inlines);
            }
        }
        XhtmlFrame::Emphasis(mut inlines) => {
            normalize_inlines(&mut inlines);
            parent.push_inline(Inline::Emphasis(inlines));
        }
        XhtmlFrame::Strong(mut inlines) => {
            normalize_inlines(&mut inlines);
            parent.push_inline(Inline::Strong(inlines));
        }
        XhtmlFrame::Strikethrough(mut inlines) => {
            normalize_inlines(&mut inlines);
            parent.push_inline(Inline::Strikethrough(inlines));
        }
        XhtmlFrame::Code(code) => parent.push_inline(Inline::Code(code)),
        XhtmlFrame::Link {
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
        XhtmlFrame::Body(_) => {}
    }
}

#[cfg(feature = "epub-decode")]
fn parse_style_align(style: Option<&str>) -> Alignment {
    let Some(s) = style else {
        return Alignment::None;
    };
    let lower = s.to_ascii_lowercase();
    if lower.contains("text-align:left") || lower.contains("text-align: left") {
        Alignment::Left
    } else if lower.contains("text-align:center") || lower.contains("text-align: center") {
        Alignment::Center
    } else if lower.contains("text-align:right") || lower.contains("text-align: right") {
        Alignment::Right
    } else {
        Alignment::None
    }
}

#[cfg(feature = "epub-decode")]
fn local_name(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

#[cfg(feature = "epub-decode")]
fn attr_val(e: &quick_xml::events::BytesStart<'_>, target: &str) -> Option<String> {
    for attr in e.attributes().flatten() {
        if local_name(attr.key.as_ref()) == target {
            return attr
                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .ok()
                .map(std::borrow::Cow::into_owned);
        }
    }
    None
}

#[cfg(feature = "epub-decode")]
fn decode_xml_ref(r: &quick_xml::events::BytesRef<'_>) -> Option<char> {
    if let Ok(Some(ch)) = r.resolve_char_ref() {
        return Some(ch);
    }
    match r.as_ref() {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => None,
    }
}

/// Encodes [`Media::Document`] into an EPUB 3.3 archive.
#[cfg(feature = "epub-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct EpubEncoder;

#[cfg(feature = "epub-encode")]
impl Encoder for EpubEncoder {
    fn format(&self) -> &FormatInfo {
        &EPUB_FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        let has_non_html_raw = matches!(
            media,
            Media::Document { document, .. }
                if document
                    .blocks
                    .iter()
                    .any(|b| matches!(b, Block::Raw { .. }))
        );
        if has_non_html_raw {
            Lossiness::lossy(
                Cost::LOSSY,
                vec!["EPUB escapes raw blocks as plain paragraphs for XHTML validity"],
            )
        } else {
            Lossiness::lossless()
        }
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let document = expect_document(media)?;
        let title = document.title.as_deref().unwrap_or("Untitled");
        let escaped_title = escape_xml(title);

        let mut body = String::new();
        write_xhtml_blocks(&document.blocks, &mut body);

        let chapter_xhtml = format!(
            concat!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
                "<!DOCTYPE html>\n",
                "<html xmlns=\"http://www.w3.org/1999/xhtml\">\n",
                "<head>\n<meta charset=\"utf-8\"/>\n<title>{title}</title>\n</head>\n",
                "<body>\n{body}</body>\n</html>\n"
            ),
            title = escaped_title,
            body = body
        );

        let nav_xhtml = format!(
            concat!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
                "<!DOCTYPE html>\n",
                "<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\">\n",
                "<head>\n<meta charset=\"utf-8\"/>\n<title>{title}</title>\n</head>\n",
                "<body>\n<nav epub:type=\"toc\"><ol><li><a href=\"chapter1.xhtml\">{title}</a></li></ol></nav>\n</body>\n</html>\n"
            ),
            title = escaped_title
        );

        let title_tag = document.title.as_ref().map_or_else(String::new, |t| {
            format!("<dc:title>{}</dc:title>\n", escape_xml(t))
        });

        let package_xml = format!(
            concat!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
                "<package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"bookid\">\n",
                "<metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n",
                "<dc:identifier id=\"bookid\">urn:tradux:document</dc:identifier>\n",
                "{title_tag}",
                "<dc:language>en</dc:language>\n",
                "<meta property=\"dcterms:modified\">2025-01-01T00:00:00Z</meta>\n",
                "</metadata>\n",
                "<manifest>\n",
                "<item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>\n",
                "<item id=\"chap1\" href=\"chapter1.xhtml\" media-type=\"application/xhtml+xml\"/>\n",
                "</manifest>\n",
                "<spine>\n",
                "<itemref idref=\"chap1\"/>\n",
                "</spine>\n",
                "</package>\n"
            ),
            title_tag = title_tag
        );

        let mut buffer = Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut buffer);
            let stored = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored)
                .last_modified_time(zip::DateTime::default());
            let deflated = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated)
                .last_modified_time(zip::DateTime::default());

            write_epub_zip_entry(&mut zip, "mimetype", "application/epub+zip", stored)?;
            write_epub_zip_entry(
                &mut zip,
                "META-INF/container.xml",
                EPUB_CONTAINER_XML,
                deflated,
            )?;
            write_epub_zip_entry(&mut zip, "OEBPS/content.opf", &package_xml, deflated)?;
            write_epub_zip_entry(&mut zip, "OEBPS/nav.xhtml", &nav_xhtml, deflated)?;
            write_epub_zip_entry(&mut zip, "OEBPS/chapter1.xhtml", &chapter_xhtml, deflated)?;

            zip.finish().map_err(|err| {
                Error::encode(EPUB_FORMAT.id.clone(), format!("zip finish error: {err}"))
            })?;
        }

        dst.write_all(&buffer.into_inner())?;
        Ok(())
    }
}

#[cfg(feature = "epub-encode")]
fn write_epub_zip_entry(
    zip: &mut zip::ZipWriter<&mut Cursor<Vec<u8>>>,
    path: &str,
    content: &str,
    options: zip::write::SimpleFileOptions,
) -> Result<()> {
    zip.start_file(path, options).map_err(|err| {
        Error::encode(EPUB_FORMAT.id.clone(), format!("zip entry `{path}`: {err}"))
    })?;
    zip.write_all(content.as_bytes())?;
    Ok(())
}

#[cfg(feature = "epub-encode")]
#[expect(
    clippy::too_many_lines,
    reason = "serializes all universal Document block variants into XHTML"
)]
fn write_xhtml_blocks(blocks: &[Block], out: &mut String) {
    for block in blocks {
        match block {
            Block::Heading { level, content } => {
                let lvl = (*level).clamp(1, 6);
                let _ = write!(out, "<h{lvl}>");
                write_xhtml_inlines(content, out);
                let _ = writeln!(out, "</h{lvl}>");
            }
            Block::Paragraph(inlines) => {
                out.push_str("<p>");
                write_xhtml_inlines(inlines, out);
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
                write_xhtml_blocks(children, out);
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
                        write_xhtml_inlines(inlines, out);
                    } else {
                        out.push('\n');
                        write_xhtml_blocks(item, out);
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
                        write_xhtml_align(alignments.get(idx).copied(), out);
                        out.push('>');
                        write_xhtml_inlines(cell, out);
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
                            write_xhtml_align(alignments.get(idx).copied(), out);
                            out.push('>');
                            write_xhtml_inlines(cell, out);
                            out.push_str("</td>");
                        }
                        out.push_str("</tr>\n");
                    }
                    out.push_str("</tbody>\n");
                }
                out.push_str("</table>\n");
            }
            Block::ThematicBreak => out.push_str("<hr/>\n"),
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
                out.push_str("/>\n");
            }
            Block::Raw { content, .. } => {
                out.push_str("<p>");
                out.push_str(&escape_xml(content));
                out.push_str("</p>\n");
            }
            _ => {}
        }
    }
}

#[cfg(feature = "epub-encode")]
fn write_xhtml_align(align: Option<Alignment>, out: &mut String) {
    match align.unwrap_or(Alignment::None) {
        Alignment::Left => out.push_str(" style=\"text-align:left\""),
        Alignment::Center => out.push_str(" style=\"text-align:center\""),
        Alignment::Right => out.push_str(" style=\"text-align:right\""),
        Alignment::None | _ => {}
    }
}

#[cfg(feature = "epub-encode")]
fn write_xhtml_inlines(inlines: &[Inline], out: &mut String) {
    for inline in inlines {
        match inline {
            Inline::Text(text) => out.push_str(&escape_xml(text)),
            Inline::Emphasis(children) => {
                out.push_str("<em>");
                write_xhtml_inlines(children, out);
                out.push_str("</em>");
            }
            Inline::Strong(children) => {
                out.push_str("<strong>");
                write_xhtml_inlines(children, out);
                out.push_str("</strong>");
            }
            Inline::Strikethrough(children) => {
                out.push_str("<del>");
                write_xhtml_inlines(children, out);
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
                write_xhtml_inlines(content, out);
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
                out.push_str("/>");
            }
            Inline::SoftBreak => out.push(' '),
            Inline::HardBreak => out.push_str("<br/>"),
            _ => {}
        }
    }
}

#[cfg(feature = "epub-encode")]
const EPUB_CONTAINER_XML: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
    "<container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\">\n",
    "<rootfiles>\n",
    "<rootfile full-path=\"OEBPS/content.opf\" media-type=\"application/oebps-package+xml\"/>\n",
    "</rootfiles>\n",
    "</container>\n"
);
