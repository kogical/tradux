//! Shared internal utilities for document, spreadsheet, and fixed-layout codecs.

use tradux_core::Block;
use tradux_core::Document;
use tradux_core::Error;
use tradux_core::FixedDocument;
use tradux_core::FormatId;
use tradux_core::Inline;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::ReadSeek;
use tradux_core::Result;
use tradux_core::Spreadsheet;

/// Read all remaining bytes from `src`.
#[allow(
    dead_code,
    reason = "only used when at least one decoder feature is enabled"
)]
pub(crate) fn read_all_bytes(src: &mut dyn ReadSeek) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    src.read_to_end(&mut buf)?;
    Ok(buf)
}

/// Read all remaining bytes from `src` and decode as UTF-8, stripping an
/// optional leading UTF-8 BOM.
#[allow(
    dead_code,
    reason = "only used when at least one text decoder feature is enabled"
)]
pub(crate) fn read_utf8(src: &mut dyn ReadSeek, format: &FormatId) -> Result<String> {
    let bytes = read_all_bytes(src)?;
    let text = String::from_utf8(bytes)
        .map_err(|err| Error::decode(format.clone(), format!("invalid UTF-8: {err}")))?;
    if let Some(stripped) = text.strip_prefix('\u{feff}') {
        Ok(stripped.to_owned())
    } else {
        Ok(text)
    }
}

/// Extract a [`Document`] reference from [`Media`], or return
/// [`Error::IncompatibleMedium`].
#[allow(
    dead_code,
    reason = "only used when at least one document encoder is enabled"
)]
pub(crate) fn expect_document(media: &Media) -> Result<&Document> {
    match media {
        Media::Document { document, .. } => Ok(document),
        other => Err(Error::IncompatibleMedium {
            expected: Medium::Document,
            actual: other.medium(),
        }),
    }
}

/// Extract a [`Spreadsheet`] reference from [`Media`], or return
/// [`Error::IncompatibleMedium`].
#[allow(
    dead_code,
    reason = "only used when at least one spreadsheet encoder is enabled"
)]
pub(crate) fn expect_spreadsheet(media: &Media) -> Result<&Spreadsheet> {
    match media {
        Media::Spreadsheet { spreadsheet, .. } => Ok(spreadsheet),
        other => Err(Error::IncompatibleMedium {
            expected: Medium::Spreadsheet,
            actual: other.medium(),
        }),
    }
}

/// Extract a [`FixedDocument`] reference from [`Media`], or return
/// [`Error::IncompatibleMedium`].
#[allow(dead_code, reason = "only used when pdf-encode is enabled")]
pub(crate) fn expect_fixed_document(media: &Media) -> Result<&FixedDocument> {
    match media {
        Media::FixedDocument { document, .. } => Ok(document),
        other => Err(Error::IncompatibleMedium {
            expected: Medium::FixedLayout,
            actual: other.medium(),
        }),
    }
}

/// Flatten a slice of [`Inline`] nodes into plain UTF-8 text.
#[allow(
    dead_code,
    reason = "only used by text-extracting encoders and adapters"
)]
pub(crate) fn inlines_to_plain_text(inlines: &[Inline]) -> String {
    let mut out = String::new();
    append_inlines_plain(inlines, &mut out);
    out
}

#[allow(dead_code, reason = "helper for inlines_to_plain_text")]
fn append_inlines_plain(inlines: &[Inline], out: &mut String) {
    for inline in inlines {
        match inline {
            Inline::Text(text) | Inline::Code(text) => out.push_str(text),
            Inline::Emphasis(children)
            | Inline::Strong(children)
            | Inline::Strikethrough(children)
            | Inline::Link {
                content: children, ..
            } => append_inlines_plain(children, out),
            Inline::Image { alt, .. } => out.push_str(alt),
            Inline::SoftBreak => out.push(' '),
            Inline::HardBreak => out.push('\n'),
            _ => {}
        }
    }
}

/// Flatten a [`Block`] into plain-text paragraph lines.
#[allow(
    dead_code,
    reason = "only used by plain text, subtitle, and layout modules"
)]
pub(crate) fn block_to_plain_paragraphs(block: &Block, out: &mut Vec<String>) {
    match block {
        Block::Heading { content, .. } | Block::Paragraph(content) => {
            let text = inlines_to_plain_text(content);
            if !text.is_empty() {
                out.push(text);
            }
        }
        Block::CodeBlock { code, .. } => {
            let trimmed = code.trim_end_matches('\n');
            if !trimmed.is_empty() {
                out.push(trimmed.to_owned());
            }
        }
        Block::BlockQuote(children) => {
            for child in children {
                block_to_plain_paragraphs(child, out);
            }
        }
        Block::List {
            ordered,
            start,
            items,
        } => {
            let base = start.unwrap_or(1);
            for (idx, item_blocks) in items.iter().enumerate() {
                let mut parts = Vec::new();
                for child in item_blocks {
                    block_to_plain_paragraphs(child, &mut parts);
                }
                let joined = parts.join(" ");
                if !joined.is_empty() {
                    if *ordered {
                        let num = base.saturating_add(idx as u64);
                        out.push(format!("{num}. {joined}"));
                    } else {
                        out.push(format!("- {joined}"));
                    }
                }
            }
        }
        Block::Table { headers, rows, .. } => {
            if !headers.is_empty() {
                let line = headers
                    .iter()
                    .map(|cell| inlines_to_plain_text(cell))
                    .collect::<Vec<_>>()
                    .join(" | ");
                if !line.trim().is_empty() {
                    out.push(line);
                }
            }
            for row in rows {
                let line = row
                    .iter()
                    .map(|cell| inlines_to_plain_text(cell))
                    .collect::<Vec<_>>()
                    .join(" | ");
                if !line.trim().is_empty() {
                    out.push(line);
                }
            }
        }
        Block::ThematicBreak => {
            out.push("---".to_owned());
        }
        Block::Image { alt, src, .. } => {
            if !alt.is_empty() {
                out.push(alt.clone());
            } else if !src.is_empty() {
                out.push(src.clone());
            }
        }
        Block::Raw { content, .. } => {
            let trimmed = content.trim();
            if !trimmed.is_empty() {
                out.push(trimmed.to_owned());
            }
        }
        _ => {}
    }
}

/// Escape text for XML/HTML element content and attributes.
#[allow(dead_code, reason = "used by HTML, DOCX, EPUB, and ODS encoders")]
pub(crate) fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

/// Returns `true` if `document` contains any non-paragraph block, document
/// title, or non-plain-text inline formatting.
#[allow(dead_code, reason = "used by lossiness checks")]
pub(crate) fn has_rich_structure(document: &Document) -> bool {
    if document.title.is_some() {
        return true;
    }
    document.blocks.iter().any(|block| match block {
        Block::Paragraph(inlines) => inlines
            .iter()
            .any(|inline| !matches!(inline, Inline::Text(_) | Inline::HardBreak)),
        _ => true,
    })
}

/// Merge adjacent [`Inline::Text`] nodes in place for canonical AST output.
#[allow(dead_code, reason = "used by document decoders")]
pub(crate) fn normalize_inlines(inlines: &mut Vec<Inline>) {
    let mut merged: Vec<Inline> = Vec::with_capacity(inlines.len());
    for mut inline in inlines.drain(..) {
        match &mut inline {
            Inline::Emphasis(children)
            | Inline::Strong(children)
            | Inline::Strikethrough(children)
            | Inline::Link {
                content: children, ..
            } => normalize_inlines(children),
            _ => {}
        }
        if let Inline::Text(ref text) = inline {
            if text.is_empty() {
                continue;
            }
            if let Some(Inline::Text(prev)) = merged.last_mut() {
                prev.push_str(text);
                continue;
            }
        }
        merged.push(inline);
    }
    *inlines = merged;
}

/// Convert a `calamine` worksheet range (and optional formula range) into
/// universal [`tradux_core::CellValue`] rows.
#[cfg(any(feature = "xlsx-decode", feature = "ods-decode"))]
pub(crate) fn calamine_range_to_rows(
    range: &calamine::Range<calamine::Data>,
    formulas: Option<&calamine::Range<String>>,
) -> Vec<Vec<tradux_core::CellValue>> {
    use tradux_core::CellValue;

    let mut rows = Vec::with_capacity(range.height());
    for (r_idx, row) in range.rows().enumerate() {
        let mut cells = Vec::with_capacity(row.len());
        for (c_idx, cell) in row.iter().enumerate() {
            let value = calamine_data_to_cell(cell);
            let formula_expr = formulas
                .and_then(|f| f.get((r_idx, c_idx)))
                .filter(|expr| !expr.is_empty());
            if let Some(expr) = formula_expr {
                let normalized_expr = if expr.starts_with('=') {
                    expr.clone()
                } else {
                    format!("={expr}")
                };
                let cached = if matches!(value, CellValue::Empty) {
                    None
                } else {
                    Some(Box::new(value))
                };
                cells.push(CellValue::Formula {
                    expression: normalized_expr,
                    cached,
                });
            } else {
                cells.push(value);
            }
        }
        rows.push(cells);
    }
    rows
}

#[cfg(any(feature = "xlsx-decode", feature = "ods-decode"))]
#[expect(
    clippy::cast_possible_truncation,
    reason = "exact f64-to-i64 conversion is range-checked to +/-2^53"
)]
fn calamine_data_to_cell(data: &calamine::Data) -> tradux_core::CellValue {
    use tradux_core::CellValue;

    match data {
        calamine::Data::Empty => CellValue::Empty,
        calamine::Data::Bool(b) => CellValue::Bool(*b),
        calamine::Data::Int(i) => CellValue::Int(*i),
        calamine::Data::Float(f) => {
            if f.is_finite()
                && f.fract() == 0.0
                && *f >= -9_007_199_254_740_992.0
                && *f <= 9_007_199_254_740_992.0
            {
                CellValue::Int(*f as i64)
            } else {
                CellValue::Float(*f)
            }
        }
        calamine::Data::String(s)
        | calamine::Data::DateTimeIso(s)
        | calamine::Data::DurationIso(s) => CellValue::String(s.clone()),
        calamine::Data::DateTime(dt) => CellValue::Float(dt.as_f64()),
        calamine::Data::Error(err) => CellValue::String(format!("#{err:?}")),
    }
}
