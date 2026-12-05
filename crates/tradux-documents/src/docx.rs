//! Office Open XML `WordprocessingML` (`docx`) decoder and encoder.
//!
//! Implemented from the public ECMA-376 / ISO/IEC 29500-1 Office Open XML
//! specification:
//! [ECMA-376 Office Open XML File Formats](https://ecma-international.org/publications-and-standards/standards/ecma-376/).

#[cfg(feature = "docx-decode")]
use std::collections::BTreeMap;
#[cfg(feature = "docx-encode")]
use std::fmt::Write as _;
#[cfg(any(feature = "docx-decode", feature = "docx-encode"))]
use std::io::Cursor;
#[cfg(feature = "docx-decode")]
use std::io::Read as _;
#[cfg(feature = "docx-encode")]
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
#[cfg(feature = "docx-encode")]
use tradux_core::{Cost, Encoder, Lossiness};
#[cfg(feature = "docx-decode")]
use tradux_core::{Decoder, Document, ReadSeek};

#[cfg(feature = "docx-encode")]
use crate::common::escape_xml;
#[cfg(feature = "docx-encode")]
use crate::common::expect_document;
#[cfg(feature = "docx-decode")]
use crate::common::normalize_inlines;
#[cfg(feature = "docx-decode")]
use crate::common::read_all_bytes;

/// Static format descriptor for `WordprocessingML` (`docx`).
pub static DOCX_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("docx"),
    name: "DOCX",
    medium: Medium::Document,
    extensions: &["docx"],
    mime_types: &["application/vnd.openxmlformats-officedocument.wordprocessingml.document"],
    lossless: true,
};

/// Decodes OOXML `.docx` packages into [`Media::Document`].
#[cfg(feature = "docx-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct DocxDecoder;

#[cfg(feature = "docx-decode")]
impl Decoder for DocxDecoder {
    fn format(&self) -> &FormatInfo {
        &DOCX_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let bytes = read_all_bytes(src)?;
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|err| {
            Error::decode(DOCX_FORMAT.id.clone(), format!("invalid DOCX zip: {err}"))
        })?;

        let title = read_zip_string(&mut archive, "docProps/core.xml")
            .ok()
            .and_then(|xml| parse_core_title(&xml));

        let rels = read_zip_string(&mut archive, "word/_rels/document.xml.rels")
            .ok()
            .map_or_else(BTreeMap::new, |xml| parse_relationships(&xml));

        let doc_xml = read_zip_string(&mut archive, "word/document.xml")?;
        let blocks = parse_document_xml(&doc_xml, &rels)?;

        let mut document = Document::new(blocks);
        document.title = title;
        Ok(Media::document(document))
    }
}

#[cfg(feature = "docx-decode")]
fn read_zip_string(archive: &mut zip::ZipArchive<Cursor<Vec<u8>>>, name: &str) -> Result<String> {
    let mut entry = archive
        .by_name(name)
        .map_err(|err| Error::decode(DOCX_FORMAT.id.clone(), format!("missing `{name}`: {err}")))?;
    let mut text = String::new();
    entry.read_to_string(&mut text).map_err(|err| {
        Error::decode(
            DOCX_FORMAT.id.clone(),
            format!("invalid UTF-8 in `{name}`: {err}"),
        )
    })?;
    Ok(text)
}

#[cfg(feature = "docx-decode")]
fn parse_core_title(xml: &str) -> Option<String> {
    use quick_xml::Reader;
    use quick_xml::events::Event;

    let mut reader = Reader::from_str(xml);
    let mut in_title = false;
    let mut title = String::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) if local_name(e.name().as_ref()) == "title" => {
                in_title = true;
            }
            Ok(Event::End(e)) if local_name(e.name().as_ref()) == "title" => {
                in_title = false;
            }
            Ok(Event::Text(t)) if in_title => {
                title.push_str(&t.xml10_content());
            }
            Ok(Event::GeneralRef(r)) if in_title => {
                if let Some(ch) = decode_xml_ref(&r) {
                    title.push(ch);
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    let trimmed = title.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

#[cfg(feature = "docx-decode")]
fn parse_relationships(xml: &str) -> BTreeMap<String, String> {
    use quick_xml::Reader;
    use quick_xml::events::Event;

    let mut reader = Reader::from_str(xml);
    let mut map = BTreeMap::new();
    loop {
        match reader.read_event() {
            Ok(Event::Empty(e) | Event::Start(e))
                if local_name(e.name().as_ref()) == "Relationship" =>
            {
                let mut id = None;
                let mut target = None;
                for attr in e.attributes().flatten() {
                    match local_name(attr.key.as_ref()) {
                        "Id" => {
                            id = attr
                                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                                .ok()
                                .map(std::borrow::Cow::into_owned);
                        }
                        "Target" => {
                            target = attr
                                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                                .ok()
                                .map(std::borrow::Cow::into_owned);
                        }
                        _ => {}
                    }
                }
                if let (Some(k), Some(v)) = (id, target) {
                    map.insert(k, v);
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    map
}

#[cfg(feature = "docx-decode")]
#[derive(Debug, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "DOCX run properties track orthogonal inline formatting flags"
)]
struct RunProps {
    bold: bool,
    italic: bool,
    strike: bool,
    code: bool,
}

#[cfg(feature = "docx-decode")]
#[derive(Debug, Default)]
struct ParaState {
    style: Option<String>,
    is_list_item: bool,
    list_ordered: bool,
    inlines: Vec<Inline>,
}

#[cfg(feature = "docx-decode")]
#[derive(Debug, Default)]
struct TableState {
    rows: Vec<Vec<Vec<Inline>>>,
    current_row: Vec<Vec<Inline>>,
    current_cell: Vec<Inline>,
    in_cell: bool,
}

#[cfg(feature = "docx-decode")]
#[expect(
    clippy::too_many_lines,
    reason = "streaming WordprocessingML XML state machine"
)]
fn parse_document_xml(xml: &str, rels: &BTreeMap<String, String>) -> Result<Vec<Block>> {
    use quick_xml::Reader;
    use quick_xml::events::Event;

    let mut reader = Reader::from_str(xml);
    let mut blocks: Vec<Block> = Vec::new();
    let mut pending_list: Option<(bool, Vec<Vec<Block>>)> = None;

    let mut in_body = false;
    let mut in_p = false;
    let mut in_para_props = false;
    let mut in_r = false;
    let mut in_run_props = false;
    let mut in_t = false;
    let mut hyperlink_url: Option<String> = None;
    let mut hyperlink_inlines: Vec<Inline> = Vec::new();

    let mut para = ParaState::default();
    let mut run_props = RunProps::default();
    let mut run_text = String::new();
    let mut table: Option<TableState> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => match local_name(e.name().as_ref()) {
                "body" => in_body = true,
                "tbl" if in_body => {
                    flush_docx_list(&mut pending_list, &mut blocks);
                    table = Some(TableState::default());
                }
                "tr" if table.is_some() => {
                    if let Some(tbl) = table.as_mut() {
                        tbl.current_row.clear();
                    }
                }
                "tc" if table.is_some() => {
                    if let Some(tbl) = table.as_mut() {
                        tbl.current_cell.clear();
                        tbl.in_cell = true;
                    }
                }
                "p" if in_body => {
                    in_p = true;
                    para = ParaState::default();
                }
                "pPr" if in_p => in_para_props = true,
                "numPr" if in_para_props => para.is_list_item = true,
                "hyperlink" if in_p => {
                    let url = find_attr(&e, "id")
                        .and_then(|rid| rels.get(&rid).cloned())
                        .unwrap_or_default();
                    hyperlink_url = Some(url);
                    hyperlink_inlines.clear();
                }
                "r" if in_p => {
                    in_r = true;
                    run_props = RunProps::default();
                    run_text.clear();
                }
                "rPr" if in_r => in_run_props = true,
                "t" if in_r => in_t = true,
                "pStyle" if in_para_props => {
                    para.style = find_attr(&e, "val");
                }
                "numId" if in_para_props => {
                    if find_attr(&e, "val").as_deref() == Some("2") {
                        para.list_ordered = true;
                    }
                }
                "b" if in_run_props => {
                    run_props.bold = find_attr(&e, "val").as_deref() != Some("0");
                }
                "i" if in_run_props => {
                    run_props.italic = find_attr(&e, "val").as_deref() != Some("0");
                }
                "strike" if in_run_props => {
                    run_props.strike = find_attr(&e, "val").as_deref() != Some("0");
                }
                "rStyle" if in_run_props && find_attr(&e, "val").as_deref() == Some("Code") => {
                    run_props.code = true;
                }
                _ => {}
            },
            Ok(Event::Empty(e)) => match local_name(e.name().as_ref()) {
                "pStyle" if in_para_props => {
                    para.style = find_attr(&e, "val");
                }
                "numId" if in_para_props => {
                    if find_attr(&e, "val").as_deref() == Some("2") {
                        para.list_ordered = true;
                    }
                }
                "b" if in_run_props => {
                    run_props.bold = find_attr(&e, "val").as_deref() != Some("0");
                }
                "i" if in_run_props => {
                    run_props.italic = find_attr(&e, "val").as_deref() != Some("0");
                }
                "strike" if in_run_props => {
                    run_props.strike = find_attr(&e, "val").as_deref() != Some("0");
                }
                "rStyle" if in_run_props && find_attr(&e, "val").as_deref() == Some("Code") => {
                    run_props.code = true;
                }
                "br" if in_r => {
                    let target = if hyperlink_url.is_some() {
                        &mut hyperlink_inlines
                    } else {
                        &mut para.inlines
                    };
                    flush_docx_run(&mut run_text, &run_props, target);
                    target.push(Inline::HardBreak);
                }
                "pBdr" if in_para_props => {}
                _ => {}
            },
            Ok(Event::Text(t)) if in_t => {
                run_text.push_str(&t.xml10_content());
            }
            Ok(Event::GeneralRef(r)) if in_t => {
                if let Some(ch) = decode_xml_ref(&r) {
                    run_text.push(ch);
                }
            }
            Ok(Event::End(e)) => match local_name(e.name().as_ref()) {
                "body" => in_body = false,
                "t" => in_t = false,
                "rPr" => in_run_props = false,
                "r" if in_r => {
                    in_r = false;
                    let target = if hyperlink_url.is_some() {
                        &mut hyperlink_inlines
                    } else {
                        &mut para.inlines
                    };
                    flush_docx_run(&mut run_text, &run_props, target);
                }
                "hyperlink" if in_p => {
                    if let Some(url) = hyperlink_url.take() {
                        normalize_inlines(&mut hyperlink_inlines);
                        para.inlines.push(Inline::Link {
                            url,
                            title: None,
                            content: std::mem::take(&mut hyperlink_inlines),
                        });
                    }
                }
                "pPr" => in_para_props = false,
                "p" if in_p => {
                    in_p = false;
                    normalize_inlines(&mut para.inlines);
                    if let Some(tbl) = table.as_mut()
                        && tbl.in_cell
                    {
                        if !tbl.current_cell.is_empty() && !para.inlines.is_empty() {
                            tbl.current_cell.push(Inline::HardBreak);
                        }
                        tbl.current_cell.append(&mut para.inlines);
                    } else {
                        finalize_docx_paragraph(
                            std::mem::take(&mut para),
                            &mut pending_list,
                            &mut blocks,
                        );
                    }
                }
                "tc" => {
                    if let Some(tbl) = table.as_mut() {
                        tbl.in_cell = false;
                        normalize_inlines(&mut tbl.current_cell);
                        let cell = std::mem::take(&mut tbl.current_cell);
                        tbl.current_row.push(cell);
                    }
                }
                "tr" => {
                    if let Some(tbl) = table.as_mut()
                        && !tbl.current_row.is_empty()
                    {
                        let row = std::mem::take(&mut tbl.current_row);
                        tbl.rows.push(row);
                    }
                }
                "tbl" => {
                    if let Some(tbl) = table.take()
                        && !tbl.rows.is_empty()
                    {
                        let mut iter = tbl.rows.into_iter();
                        let headers = iter.next().unwrap_or_default();
                        let alignments = vec![Alignment::None; headers.len()];
                        let rows: Vec<_> = iter.collect();
                        blocks.push(Block::Table {
                            headers,
                            alignments,
                            rows,
                        });
                    }
                }
                _ => {}
            },
            Ok(Event::Eof) => break,
            Err(err) => {
                return Err(Error::decode(
                    DOCX_FORMAT.id.clone(),
                    format!("XML parse error in word/document.xml: {err}"),
                ));
            }
            _ => {}
        }
    }

    flush_docx_list(&mut pending_list, &mut blocks);
    Ok(blocks)
}

#[cfg(feature = "docx-decode")]
fn flush_docx_run(run_text: &mut String, props: &RunProps, out: &mut Vec<Inline>) {
    if run_text.is_empty() {
        return;
    }
    let text = std::mem::take(run_text);
    if props.code {
        out.push(Inline::Code(text));
        return;
    }
    let mut node = Inline::Text(text);
    if props.strike {
        node = Inline::Strikethrough(vec![node]);
    }
    if props.italic {
        node = Inline::Emphasis(vec![node]);
    }
    if props.bold {
        node = Inline::Strong(vec![node]);
    }
    out.push(node);
}

#[cfg(feature = "docx-decode")]
fn finalize_docx_paragraph(
    para: ParaState,
    pending_list: &mut Option<(bool, Vec<Vec<Block>>)>,
    blocks: &mut Vec<Block>,
) {
    let style = para.style.as_deref().unwrap_or_default();

    if style == "ThematicBreak" {
        flush_docx_list(pending_list, blocks);
        blocks.push(Block::ThematicBreak);
        return;
    }

    if para.inlines.is_empty() {
        return;
    }

    if para.is_list_item || style == "ListParagraph" {
        let ordered = para.list_ordered;
        let item = vec![Block::Paragraph(para.inlines)];
        match pending_list {
            Some((cur_ordered, items)) if *cur_ordered == ordered => items.push(item),
            _ => {
                flush_docx_list(pending_list, blocks);
                *pending_list = Some((ordered, vec![item]));
            }
        }
        return;
    }

    flush_docx_list(pending_list, blocks);

    if let Some(level) = heading_level_from_style(style) {
        blocks.push(Block::Heading {
            level,
            content: para.inlines,
        });
    } else if style.eq_ignore_ascii_case("Quote") {
        blocks.push(Block::BlockQuote(vec![Block::Paragraph(para.inlines)]));
    } else if style.eq_ignore_ascii_case("Code") {
        let code = crate::common::inlines_to_plain_text(&para.inlines);
        blocks.push(Block::CodeBlock {
            language: None,
            code,
        });
    } else {
        blocks.push(Block::Paragraph(para.inlines));
    }
}

#[cfg(feature = "docx-decode")]
fn flush_docx_list(pending_list: &mut Option<(bool, Vec<Vec<Block>>)>, blocks: &mut Vec<Block>) {
    if let Some((ordered, items)) = pending_list.take() {
        blocks.push(Block::List {
            ordered,
            start: ordered.then_some(1),
            items,
        });
    }
}

#[cfg(feature = "docx-decode")]
fn heading_level_from_style(style: &str) -> Option<u8> {
    let lower = style.to_ascii_lowercase();
    let suffix = lower.strip_prefix("heading")?;
    let trimmed = suffix.trim();
    let level: u8 = trimmed.parse().ok()?;
    (1..=6).contains(&level).then_some(level)
}

#[cfg(feature = "docx-decode")]
fn local_name(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

#[cfg(feature = "docx-decode")]
fn find_attr(e: &quick_xml::events::BytesStart<'_>, target: &str) -> Option<String> {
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

#[cfg(feature = "docx-decode")]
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

/// Encodes [`Media::Document`] into an OOXML `.docx` package.
#[cfg(feature = "docx-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct DocxEncoder;

#[cfg(feature = "docx-encode")]
impl Encoder for DocxEncoder {
    fn format(&self) -> &FormatInfo {
        &DOCX_FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        let mut reasons = Vec::new();
        if let Media::Document { document, .. } = media {
            for block in &document.blocks {
                match block {
                    Block::CodeBlock {
                        language: Some(_), ..
                    } => {
                        if !reasons.contains(&"DOCX code blocks omit syntax language tags") {
                            reasons.push("DOCX code blocks omit syntax language tags");
                        }
                    }
                    Block::Table { alignments, .. }
                        if alignments.iter().any(|a| !matches!(a, Alignment::None)) =>
                    {
                        if !reasons.contains(&"DOCX tables simplify column alignment hints") {
                            reasons.push("DOCX tables simplify column alignment hints");
                        }
                    }
                    Block::Image { .. } | Block::Raw { .. }
                        if !reasons.contains(
                            &"DOCX simplifies external image references and raw blocks",
                        ) =>
                    {
                        reasons.push("DOCX simplifies external image references and raw blocks");
                    }
                    _ => {}
                }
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
        let mut rels: Vec<(String, String)> = Vec::new();
        let mut body_xml = String::new();
        write_docx_blocks(&document.blocks, &mut body_xml, &mut rels);

        let document_xml = format!(
            concat!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
                "<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" ",
                "xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">\n",
                "<w:body>\n{body}</w:body>\n</w:document>\n"
            ),
            body = body_xml
        );

        let mut doc_rels = String::from(concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
            "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\n",
            "<Relationship Id=\"rIdStyles\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>\n"
        ));
        for (id, url) in &rels {
            let _ = writeln!(
                doc_rels,
                "<Relationship Id=\"{id}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink\" Target=\"{}\" TargetMode=\"External\"/>",
                escape_xml(url)
            );
        }
        doc_rels.push_str("</Relationships>\n");

        let core_xml = format!(
            concat!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
                "<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" ",
                "xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n",
                "{title}",
                "</cp:coreProperties>\n"
            ),
            title = document.title.as_ref().map_or_else(String::new, |t| {
                format!("<dc:title>{}</dc:title>\n", escape_xml(t))
            })
        );

        let mut buffer = Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut buffer);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated)
                .last_modified_time(zip::DateTime::default());

            write_zip_entry(&mut zip, "[Content_Types].xml", CONTENT_TYPES_XML, options)?;
            write_zip_entry(&mut zip, "_rels/.rels", ROOT_RELS_XML, options)?;
            write_zip_entry(&mut zip, "docProps/core.xml", &core_xml, options)?;
            write_zip_entry(&mut zip, "word/styles.xml", STYLES_XML, options)?;
            write_zip_entry(&mut zip, "word/_rels/document.xml.rels", &doc_rels, options)?;
            write_zip_entry(&mut zip, "word/document.xml", &document_xml, options)?;

            zip.finish().map_err(|err| {
                Error::encode(DOCX_FORMAT.id.clone(), format!("zip finish error: {err}"))
            })?;
        }

        dst.write_all(&buffer.into_inner())?;
        Ok(())
    }
}

#[cfg(feature = "docx-encode")]
fn write_zip_entry(
    zip: &mut zip::ZipWriter<&mut Cursor<Vec<u8>>>,
    path: &str,
    content: &str,
    options: zip::write::SimpleFileOptions,
) -> Result<()> {
    zip.start_file(path, options).map_err(|err| {
        Error::encode(DOCX_FORMAT.id.clone(), format!("zip entry `{path}`: {err}"))
    })?;
    zip.write_all(content.as_bytes())?;
    Ok(())
}

#[cfg(feature = "docx-encode")]
fn write_docx_blocks(blocks: &[Block], out: &mut String, rels: &mut Vec<(String, String)>) {
    for block in blocks {
        match block {
            Block::Heading { level, content } => {
                let lvl = (*level).clamp(1, 6);
                let _ = write!(
                    out,
                    "<w:p><w:pPr><w:pStyle w:val=\"Heading{lvl}\"/></w:pPr>"
                );
                write_docx_inlines(content, out, rels, (false, false, false));
                out.push_str("</w:p>\n");
            }
            Block::Paragraph(inlines) => {
                out.push_str("<w:p>");
                write_docx_inlines(inlines, out, rels, (false, false, false));
                out.push_str("</w:p>\n");
            }
            Block::CodeBlock { code, .. } => {
                out.push_str("<w:p><w:pPr><w:pStyle w:val=\"Code\"/></w:pPr><w:r><w:t xml:space=\"preserve\">");
                out.push_str(&escape_xml(code));
                out.push_str("</w:t></w:r></w:p>\n");
            }
            Block::BlockQuote(children) => {
                for child in children {
                    if let Block::Paragraph(inlines) = child {
                        out.push_str("<w:p><w:pPr><w:pStyle w:val=\"Quote\"/></w:pPr>");
                        write_docx_inlines(inlines, out, rels, (false, false, false));
                        out.push_str("</w:p>\n");
                    } else {
                        write_docx_blocks(std::slice::from_ref(child), out, rels);
                    }
                }
            }
            Block::List { ordered, items, .. } => {
                let num_id = if *ordered { "2" } else { "1" };
                for item in items {
                    for child in item {
                        if let Block::Paragraph(inlines) = child {
                            let _ = write!(
                                out,
                                "<w:p><w:pPr><w:pStyle w:val=\"ListParagraph\"/><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"{num_id}\"/></w:numPr></w:pPr>"
                            );
                            write_docx_inlines(inlines, out, rels, (false, false, false));
                            out.push_str("</w:p>\n");
                        } else {
                            write_docx_blocks(std::slice::from_ref(child), out, rels);
                        }
                    }
                }
            }
            Block::Table { headers, rows, .. } => {
                out.push_str("<w:tbl>\n");
                if !headers.is_empty() {
                    out.push_str("<w:tr>");
                    for cell in headers {
                        out.push_str("<w:tc><w:p>");
                        write_docx_inlines(cell, out, rels, (false, false, false));
                        out.push_str("</w:p></w:tc>");
                    }
                    out.push_str("</w:tr>\n");
                }
                for row in rows {
                    out.push_str("<w:tr>");
                    for cell in row {
                        out.push_str("<w:tc><w:p>");
                        write_docx_inlines(cell, out, rels, (false, false, false));
                        out.push_str("</w:p></w:tc>");
                    }
                    out.push_str("</w:tr>\n");
                }
                out.push_str("</w:tbl>\n");
            }
            Block::ThematicBreak => {
                out.push_str("<w:p><w:pPr><w:pStyle w:val=\"ThematicBreak\"/></w:pPr></w:p>\n");
            }
            Block::Image { alt, src, .. } => {
                let label = if alt.is_empty() { src } else { alt };
                out.push_str("<w:p><w:r><w:t xml:space=\"preserve\">");
                out.push_str(&escape_xml(label));
                out.push_str("</w:t></w:r></w:p>\n");
            }
            Block::Raw { content, .. } => {
                out.push_str("<w:p><w:r><w:t xml:space=\"preserve\">");
                out.push_str(&escape_xml(content));
                out.push_str("</w:t></w:r></w:p>\n");
            }
            _ => {}
        }
    }
}

#[cfg(feature = "docx-encode")]
fn write_docx_inlines(
    inlines: &[Inline],
    out: &mut String,
    rels: &mut Vec<(String, String)>,
    style: (bool, bool, bool),
) {
    let (bold, italic, strike) = style;
    for inline in inlines {
        match inline {
            Inline::Text(text) => {
                out.push_str("<w:r>");
                if bold || italic || strike {
                    out.push_str("<w:rPr>");
                    if bold {
                        out.push_str("<w:b/>");
                    }
                    if italic {
                        out.push_str("<w:i/>");
                    }
                    if strike {
                        out.push_str("<w:strike/>");
                    }
                    out.push_str("</w:rPr>");
                }
                out.push_str("<w:t xml:space=\"preserve\">");
                out.push_str(&escape_xml(text));
                out.push_str("</w:t></w:r>");
            }
            Inline::Strong(children) => {
                write_docx_inlines(children, out, rels, (true, italic, strike));
            }
            Inline::Emphasis(children) => {
                write_docx_inlines(children, out, rels, (bold, true, strike));
            }
            Inline::Strikethrough(children) => {
                write_docx_inlines(children, out, rels, (bold, italic, true));
            }
            Inline::Code(code) => {
                out.push_str(
                    "<w:r><w:rPr><w:rStyle w:val=\"Code\"/></w:rPr><w:t xml:space=\"preserve\">",
                );
                out.push_str(&escape_xml(code));
                out.push_str("</w:t></w:r>");
            }
            Inline::Link { url, content, .. } => {
                let rel_id = format!("rIdLink{}", rels.len() + 1);
                rels.push((rel_id.clone(), url.clone()));
                let _ = write!(out, "<w:hyperlink r:id=\"{rel_id}\">");
                write_docx_inlines(content, out, rels, style);
                out.push_str("</w:hyperlink>");
            }
            Inline::Image { alt, .. } => {
                out.push_str("<w:r><w:t xml:space=\"preserve\">");
                out.push_str(&escape_xml(alt));
                out.push_str("</w:t></w:r>");
            }
            Inline::SoftBreak => {
                out.push_str("<w:r><w:t xml:space=\"preserve\"> </w:t></w:r>");
            }
            Inline::HardBreak => {
                out.push_str("<w:r><w:br/></w:r>");
            }
            _ => {}
        }
    }
}

#[cfg(feature = "docx-encode")]
const CONTENT_TYPES_XML: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
    "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\n",
    "<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\n",
    "<Default Extension=\"xml\" ContentType=\"application/xml\"/>\n",
    "<Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\n",
    "<Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>\n",
    "<Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/>\n",
    "</Types>\n"
);

#[cfg(feature = "docx-encode")]
const ROOT_RELS_XML: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
    "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\n",
    "<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/>\n",
    "<Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/>\n",
    "</Relationships>\n"
);

#[cfg(feature = "docx-encode")]
const STYLES_XML: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
    "<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\n",
    "<w:style w:type=\"paragraph\" w:styleId=\"Heading1\"><w:name w:val=\"heading 1\"/></w:style>\n",
    "<w:style w:type=\"paragraph\" w:styleId=\"Heading2\"><w:name w:val=\"heading 2\"/></w:style>\n",
    "<w:style w:type=\"paragraph\" w:styleId=\"Heading3\"><w:name w:val=\"heading 3\"/></w:style>\n",
    "<w:style w:type=\"paragraph\" w:styleId=\"Heading4\"><w:name w:val=\"heading 4\"/></w:style>\n",
    "<w:style w:type=\"paragraph\" w:styleId=\"Heading5\"><w:name w:val=\"heading 5\"/></w:style>\n",
    "<w:style w:type=\"paragraph\" w:styleId=\"Heading6\"><w:name w:val=\"heading 6\"/></w:style>\n",
    "<w:style w:type=\"paragraph\" w:styleId=\"Quote\"><w:name w:val=\"Quote\"/></w:style>\n",
    "<w:style w:type=\"paragraph\" w:styleId=\"Code\"><w:name w:val=\"Code\"/></w:style>\n",
    "<w:style w:type=\"paragraph\" w:styleId=\"ListParagraph\"><w:name w:val=\"List Paragraph\"/></w:style>\n",
    "<w:style w:type=\"paragraph\" w:styleId=\"ThematicBreak\"><w:name w:val=\"Thematic Break\"/></w:style>\n",
    "<w:style w:type=\"character\" w:styleId=\"Code\"><w:name w:val=\"Code\"/></w:style>\n",
    "</w:styles>\n"
);
