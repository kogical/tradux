//! Cross-medium [`SpreadsheetToDocumentAdapter`] rendering [`Media::Spreadsheet`]
//! worksheets as semantic [`Media::Document`] tables with sheet headings.

use tradux_core::Adapter;
use tradux_core::Alignment;
use tradux_core::Block;
use tradux_core::CellValue;
use tradux_core::Cost;
use tradux_core::Document;
use tradux_core::Error;
use tradux_core::Inline;
use tradux_core::Lossiness;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::Result;

const ADAPTER_ID: &str = "spreadsheet-to-document";

/// Cross-medium adapter converting [`Media::Spreadsheet`] into a semantic
/// [`Media::Document`].
///
/// Each worksheet becomes an optional level-2 [`Block::Heading`] (its sheet
/// name) followed by a Markdown/HTML-compatible [`Block::Table`]. Numeric
/// columns are automatically right-aligned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpreadsheetToDocumentAdapter {
    first_row_as_headers: bool,
}

impl Default for SpreadsheetToDocumentAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl SpreadsheetToDocumentAdapter {
    /// Construct a [`SpreadsheetToDocumentAdapter`] using the first row of
    /// each worksheet as table headers.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            first_row_as_headers: true,
        }
    }

    /// Configure whether the first row of each sheet becomes the table header
    /// row (`true`) or synthetic spreadsheet column letters `A, B, ...` are
    /// generated (`false`).
    #[must_use]
    pub const fn with_first_row_as_headers(mut self, first_row_as_headers: bool) -> Self {
        self.first_row_as_headers = first_row_as_headers;
        self
    }

    /// Whether the first row of each sheet is used as table headers.
    #[must_use]
    pub const fn first_row_as_headers(&self) -> bool {
        self.first_row_as_headers
    }
}

impl Adapter for SpreadsheetToDocumentAdapter {
    fn id(&self) -> &'static str {
        ADAPTER_ID
    }

    fn source_medium(&self) -> Medium {
        Medium::Spreadsheet
    }

    fn target_medium(&self) -> Medium {
        Medium::Document
    }

    fn cost(&self) -> Cost {
        Cost::CROSS_MEDIUM
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        let mut reasons = vec![
            "cross-medium spreadsheet-to-document adaptation",
            "spreadsheet cells flattened to document table text",
        ];
        if let Media::Spreadsheet { spreadsheet, .. } = media {
            let has_formula = spreadsheet.sheets.iter().any(|sheet| {
                sheet.rows.iter().any(|row| {
                    row.iter()
                        .any(|cell| matches!(cell, CellValue::Formula { .. }))
                })
            });
            if has_formula {
                reasons.push("spreadsheet formulas flattened to cached values or expression text");
            }
        }
        Lossiness::lossy(self.cost(), reasons)
    }

    fn adapt(&self, media: Media) -> Result<Media> {
        let Media::Spreadsheet {
            spreadsheet,
            metadata,
        } = media
        else {
            return Err(Error::IncompatibleMedium {
                expected: Medium::Spreadsheet,
                actual: media.medium(),
            });
        };

        let mut blocks = Vec::new();
        let single_title =
            if spreadsheet.sheets.len() == 1 && !spreadsheet.sheets[0].name.is_empty() {
                Some(spreadsheet.sheets[0].name.clone())
            } else {
                None
            };

        for sheet in &spreadsheet.sheets {
            if !sheet.name.is_empty() {
                blocks.push(Block::Heading {
                    level: 2,
                    content: vec![Inline::Text(sheet.name.clone())],
                });
            }

            let col_count = sheet.rows.iter().map(Vec::len).max().unwrap_or(0);
            if sheet.rows.is_empty() || col_count == 0 {
                blocks.push(Block::Paragraph(vec![Inline::Emphasis(vec![
                    Inline::Text("(empty sheet)".to_owned()),
                ])]));
                continue;
            }

            let (headers, body_slice): (Vec<Vec<Inline>>, &[Vec<CellValue>]) =
                if self.first_row_as_headers {
                    let (first, rest) = sheet
                        .rows
                        .split_first()
                        .map_or((&[][..], &[][..]), |(f, r)| (f.as_slice(), r));
                    let hdrs = (0..col_count)
                        .map(|col| {
                            first
                                .get(col)
                                .map_or_else(Vec::new, |c| vec![Inline::Text(cell_to_text(c))])
                        })
                        .collect();
                    (hdrs, rest)
                } else {
                    let hdrs = (0..col_count)
                        .map(|col| vec![Inline::Text(column_letter(col))])
                        .collect();
                    (hdrs, sheet.rows.as_slice())
                };

            let alignments = (0..col_count)
                .map(|col| infer_column_alignment(body_slice, col))
                .collect();

            let rows = body_slice
                .iter()
                .map(|row| {
                    (0..col_count)
                        .map(|col| {
                            row.get(col)
                                .map_or_else(Vec::new, |c| vec![Inline::Text(cell_to_text(c))])
                        })
                        .collect()
                })
                .collect();

            blocks.push(Block::Table {
                headers,
                alignments,
                rows,
            });
        }

        let mut document = Document::new(blocks);
        document.title = single_title;

        let mut out = Media::document(document);
        *out.metadata_mut() = metadata;
        Ok(out)
    }
}

fn cell_to_text(cell: &CellValue) -> String {
    match cell {
        CellValue::Bool(b) => b.to_string(),
        CellValue::Int(i) => i.to_string(),
        CellValue::Float(f) => f.to_string(),
        CellValue::String(s) => s.clone(),
        CellValue::Formula { expression, cached } => cached
            .as_deref()
            .map_or_else(|| expression.clone(), cell_to_text),
        _ => String::new(),
    }
}

fn is_numeric_cell(cell: &CellValue) -> bool {
    match cell {
        CellValue::Int(_) | CellValue::Float(_) => true,
        CellValue::Formula {
            cached: Some(inner),
            ..
        } => is_numeric_cell(inner),
        _ => false,
    }
}

fn infer_column_alignment(rows: &[Vec<CellValue>], col: usize) -> Alignment {
    let mut saw_non_empty = false;
    for row in rows {
        let Some(cell) = row.get(col) else {
            continue;
        };
        if matches!(cell, CellValue::Empty) {
            continue;
        }
        saw_non_empty = true;
        if !is_numeric_cell(cell) {
            return Alignment::Left;
        }
    }
    if saw_non_empty {
        Alignment::Right
    } else {
        Alignment::None
    }
}

fn column_letter(mut index: usize) -> String {
    let mut chars = Vec::new();
    loop {
        let rem = index % 26;
        #[expect(clippy::cast_possible_truncation, reason = "rem is always in 0..26")]
        chars.push((b'A' + rem as u8) as char);
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    chars.into_iter().rev().collect()
}
