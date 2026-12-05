//! Cross-medium [`DataToDocumentAdapter`] rendering structured [`Media::Data`]
//! into semantic [`Media::Document`] blocks.

use tradux_core::Adapter;
use tradux_core::Alignment;
use tradux_core::Block;
use tradux_core::Cost;
use tradux_core::DataValue;
use tradux_core::Document;
use tradux_core::Error;
use tradux_core::Inline;
use tradux_core::Lossiness;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::Result;

use crate::data_util::collect_union_keys;
use crate::data_util::format_compact;
use crate::data_util::format_float;
use crate::data_util::format_pretty;
use crate::data_util::hex_encode;
use crate::data_util::key_to_string;

const ADAPTER_ID: &str = "data-to-document";

/// Cross-medium adapter converting [`Media::Data`] into a semantic
/// [`Media::Document`].
///
/// - Arrays of objects render as Markdown/HTML-compatible [`Block::Table`]s.
/// - Flat key-value maps render as two-column `Key` / `Value` tables.
/// - Nested maps render section [`Block::Heading`]s (up to level 6) with
///   tables, lists, or fenced JSON [`Block::CodeBlock`]s for deeply nested
///   structures.
/// - Scalar arrays render as bulleted [`Block::List`]s.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DataToDocumentAdapter;

impl DataToDocumentAdapter {
    /// Construct a new [`DataToDocumentAdapter`].
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl Adapter for DataToDocumentAdapter {
    fn id(&self) -> &'static str {
        ADAPTER_ID
    }

    fn source_medium(&self) -> Medium {
        Medium::Data
    }

    fn target_medium(&self) -> Medium {
        Medium::Document
    }

    fn cost(&self) -> Cost {
        Cost::CROSS_MEDIUM
    }

    fn lossiness(&self, _media: &Media) -> Lossiness {
        Lossiness::lossy(
            self.cost(),
            vec![
                "cross-medium data-to-document adaptation",
                "structured data types flattened into semantic document blocks",
            ],
        )
    }

    fn adapt(&self, media: Media) -> Result<Media> {
        let Media::Data { value, metadata } = media else {
            return Err(Error::IncompatibleMedium {
                expected: Medium::Data,
                actual: media.medium(),
            });
        };

        let mut blocks = Vec::new();
        render_value(&value, 1, &mut blocks);

        let mut out = Media::document(Document::new(blocks));
        *out.metadata_mut() = metadata;
        Ok(out)
    }
}

fn is_scalar(value: &DataValue) -> bool {
    !matches!(value, DataValue::Array(_) | DataValue::Map(_))
}

fn render_value(value: &DataValue, heading_level: u8, out: &mut Vec<Block>) {
    match value {
        DataValue::Array(items) => render_array(items, value, out),
        DataValue::Map(entries) => render_map(entries, heading_level, out),
        scalar => out.push(Block::Paragraph(vec![scalar_inline(scalar)])),
    }
}

fn render_array(items: &[DataValue], original: &DataValue, out: &mut Vec<Block>) {
    if items.is_empty() {
        out.push(Block::Paragraph(vec![Inline::Emphasis(vec![
            Inline::Text("(empty list)".to_owned()),
        ])]));
        return;
    }

    if items.iter().all(|v| matches!(v, DataValue::Map(_))) {
        let keys = collect_union_keys(items);
        if keys.is_empty() {
            out.push(Block::CodeBlock {
                language: Some("json".to_owned()),
                code: format_pretty(original),
            });
            return;
        }
        let headers: Vec<Vec<Inline>> = keys
            .iter()
            .map(|k| vec![Inline::Text(key_to_string(k))])
            .collect();
        let alignments = vec![Alignment::None; headers.len()];
        let rows: Vec<Vec<Vec<Inline>>> = items
            .iter()
            .map(|item| {
                keys.iter()
                    .map(|k| item.get(k).map_or_else(Vec::new, |v| vec![cell_inline(v)]))
                    .collect()
            })
            .collect();
        out.push(Block::Table {
            headers,
            alignments,
            rows,
        });
        return;
    }

    if items.iter().all(is_scalar) {
        let list_items = items
            .iter()
            .map(|item| vec![Block::Paragraph(vec![scalar_inline(item)])])
            .collect();
        out.push(Block::List {
            ordered: false,
            start: None,
            items: list_items,
        });
        return;
    }

    out.push(Block::CodeBlock {
        language: Some("json".to_owned()),
        code: format_pretty(original),
    });
}

fn render_map(entries: &[(DataValue, DataValue)], heading_level: u8, out: &mut Vec<Block>) {
    if entries.is_empty() {
        out.push(Block::Paragraph(vec![Inline::Emphasis(vec![
            Inline::Text("(empty object)".to_owned()),
        ])]));
        return;
    }

    let mut scalar_rows = Vec::new();
    let mut nested_entries = Vec::new();
    for (k, v) in entries {
        if is_scalar(v) {
            scalar_rows.push(vec![
                vec![Inline::Text(key_to_string(k))],
                vec![scalar_inline(v)],
            ]);
        } else {
            nested_entries.push((k, v));
        }
    }

    if !scalar_rows.is_empty() {
        out.push(Block::Table {
            headers: vec![
                vec![Inline::Text("Key".to_owned())],
                vec![Inline::Text("Value".to_owned())],
            ],
            alignments: vec![Alignment::Left, Alignment::Left],
            rows: scalar_rows,
        });
    }

    for (k, v) in nested_entries {
        if heading_level <= 6 {
            out.push(Block::Heading {
                level: heading_level,
                content: vec![Inline::Text(key_to_string(k))],
            });
            render_value(v, heading_level.saturating_add(1), out);
        } else {
            out.push(Block::Paragraph(vec![Inline::Strong(vec![Inline::Text(
                key_to_string(k),
            )])]));
            out.push(Block::CodeBlock {
                language: Some("json".to_owned()),
                code: format_pretty(v),
            });
        }
    }
}

fn scalar_inline(value: &DataValue) -> Inline {
    match value {
        DataValue::Null => Inline::Code("null".to_owned()),
        DataValue::Bool(b) => Inline::Text(b.to_string()),
        DataValue::Int(i) => Inline::Text(i.to_string()),
        DataValue::Float(f) => Inline::Text(format_float(*f)),
        DataValue::String(s) => Inline::Text(s.clone()),
        DataValue::Bytes(b) => Inline::Code(hex_encode(b)),
        _ => Inline::Code(format_compact(value)),
    }
}

fn cell_inline(value: &DataValue) -> Inline {
    if is_scalar(value) {
        scalar_inline(value)
    } else {
        Inline::Code(format_compact(value))
    }
}
