//! Bidirectional adapters between [`Media::Data`] and [`Media::Spreadsheet`].
//!
//! Enables conversion paths such as `JSON/YAML/TOML/CSV <-> XLSX/ODS` via the
//! [`tradux_core::ConversionGraph`].

use tradux_core::Adapter;
use tradux_core::CellValue;
use tradux_core::Cost;
use tradux_core::DataValue;
use tradux_core::Error;
use tradux_core::Lossiness;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::Result;
use tradux_core::Sheet;
use tradux_core::Spreadsheet;

use crate::data_util::collect_union_keys;
use crate::data_util::format_compact;
use crate::data_util::hex_encode;
use crate::data_util::key_to_string;

const DATA_TO_SPREADSHEET_ID: &str = "data-to-spreadsheet";
const SPREADSHEET_TO_DATA_ID: &str = "spreadsheet-to-data";
const DEFAULT_SHEET_NAME: &str = "Sheet1";

/// Cross-medium adapter converting [`Media::Data`] into [`Media::Spreadsheet`].
///
/// Mapping rules:
/// - An array of maps becomes a single sheet whose header row is the
///   insertion-ordered union of keys across all objects.
/// - An array of arrays becomes a single sheet of raw rows.
/// - A map whose values are all arrays becomes a multi-sheet workbook (one
///   sheet per map entry).
/// - Any other map becomes a two-column `Key` / `Value` sheet.
/// - Any other array becomes a single-column `Value` sheet.
/// - Scalar values become a 1×1 sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataToSpreadsheetAdapter {
    default_sheet_name: String,
}

impl Default for DataToSpreadsheetAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl DataToSpreadsheetAdapter {
    /// Construct a [`DataToSpreadsheetAdapter`] with default sheet name `"Sheet1"`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            default_sheet_name: DEFAULT_SHEET_NAME.to_owned(),
        }
    }

    /// Override the default sheet name used when the input has no explicit
    /// sheet names.
    #[must_use]
    pub fn with_default_sheet_name(mut self, name: impl Into<String>) -> Self {
        self.default_sheet_name = name.into();
        self
    }

    /// Configured default sheet name.
    #[must_use]
    pub fn default_sheet_name(&self) -> &str {
        &self.default_sheet_name
    }
}

impl Adapter for DataToSpreadsheetAdapter {
    fn id(&self) -> &'static str {
        DATA_TO_SPREADSHEET_ID
    }

    fn source_medium(&self) -> Medium {
        Medium::Data
    }

    fn target_medium(&self) -> Medium {
        Medium::Spreadsheet
    }

    fn cost(&self) -> Cost {
        Cost::CROSS_MEDIUM
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        let mut reasons = vec!["cross-medium data-to-spreadsheet adaptation"];
        if let Media::Data { value, .. } = media {
            let mut flags = DataLossFlags::default();
            inspect_data_value(value, 0, &mut flags);
            if flags.has_nested {
                reasons.push("nested data structures serialised as cell text");
            }
            if flags.has_bytes {
                reasons.push("raw byte buffers hex-encoded as cell text");
            }
            if flags.has_wide_int {
                reasons.push("integers outside i64 range converted to cell text");
            }
        }
        Lossiness::lossy(self.cost(), reasons)
    }

    fn adapt(&self, media: Media) -> Result<Media> {
        let Media::Data { value, metadata } = media else {
            return Err(Error::IncompatibleMedium {
                expected: Medium::Data,
                actual: media.medium(),
            });
        };

        let sheet_name = if self.default_sheet_name.is_empty() {
            DEFAULT_SHEET_NAME
        } else {
            &self.default_sheet_name
        };

        let sheets = match &value {
            DataValue::Map(entries)
                if !entries.is_empty()
                    && entries
                        .iter()
                        .all(|(_, v)| matches!(v, DataValue::Array(_))) =>
            {
                entries
                    .iter()
                    .enumerate()
                    .map(|(idx, (k, v))| {
                        let raw_name = key_to_string(k);
                        let name = if raw_name.is_empty() {
                            format!("Sheet{}", idx + 1)
                        } else {
                            raw_name
                        };
                        let rows = match v {
                            DataValue::Array(items) => array_to_rows(items),
                            _ => Vec::new(),
                        };
                        Sheet::new(name, rows)
                    })
                    .collect()
            }
            DataValue::Map(entries) => {
                if entries.is_empty() {
                    vec![Sheet::new(sheet_name, Vec::new())]
                } else {
                    let mut rows = Vec::with_capacity(entries.len() + 1);
                    rows.push(vec![
                        CellValue::String("Key".to_owned()),
                        CellValue::String("Value".to_owned()),
                    ]);
                    for (k, v) in entries {
                        rows.push(vec![
                            CellValue::String(key_to_string(k)),
                            data_value_to_cell(v),
                        ]);
                    }
                    vec![Sheet::new(sheet_name, rows)]
                }
            }
            DataValue::Array(items) => {
                vec![Sheet::new(sheet_name, array_to_rows(items))]
            }
            scalar => {
                vec![Sheet::new(
                    sheet_name,
                    vec![vec![data_value_to_cell(scalar)]],
                )]
            }
        };

        let mut out = Media::spreadsheet(Spreadsheet::new(sheets));
        *out.metadata_mut() = metadata;
        Ok(out)
    }
}

fn array_to_rows(items: &[DataValue]) -> Vec<Vec<CellValue>> {
    if items.is_empty() {
        return Vec::new();
    }

    if items.iter().all(|v| matches!(v, DataValue::Map(_))) {
        let keys = collect_union_keys(items);
        let mut rows = Vec::with_capacity(items.len() + 1);
        rows.push(
            keys.iter()
                .map(|k| CellValue::String(key_to_string(k)))
                .collect(),
        );
        for item in items {
            let row = keys
                .iter()
                .map(|k| item.get(k).map_or(CellValue::Empty, data_value_to_cell))
                .collect();
            rows.push(row);
        }
        return rows;
    }

    if items.iter().all(|v| matches!(v, DataValue::Array(_))) {
        return items
            .iter()
            .map(|row| match row {
                DataValue::Array(cells) => cells.iter().map(data_value_to_cell).collect(),
                _ => Vec::new(),
            })
            .collect();
    }

    let mut rows = Vec::with_capacity(items.len() + 1);
    rows.push(vec![CellValue::String("Value".to_owned())]);
    for item in items {
        rows.push(vec![data_value_to_cell(item)]);
    }
    rows
}

fn data_value_to_cell(value: &DataValue) -> CellValue {
    match value {
        DataValue::Bool(b) => CellValue::Bool(*b),
        DataValue::Int(i) => {
            i64::try_from(*i).map_or_else(|_| CellValue::String(i.to_string()), CellValue::Int)
        }
        DataValue::Float(f) => CellValue::Float(*f),
        DataValue::String(s) => CellValue::String(s.clone()),
        DataValue::Bytes(b) => CellValue::String(hex_encode(b)),
        DataValue::Array(_) | DataValue::Map(_) => CellValue::String(format_compact(value)),
        _ => CellValue::Empty,
    }
}

#[derive(Default)]
struct DataLossFlags {
    has_nested: bool,
    has_bytes: bool,
    has_wide_int: bool,
}

fn inspect_data_value(value: &DataValue, depth: usize, flags: &mut DataLossFlags) {
    match value {
        DataValue::Bytes(_) => flags.has_bytes = true,
        DataValue::Int(i) => {
            if i64::try_from(*i).is_err() {
                flags.has_wide_int = true;
            }
        }
        DataValue::Array(items) => {
            if depth >= 2 {
                flags.has_nested = true;
            }
            for item in items {
                inspect_data_value(item, depth + 1, flags);
            }
        }
        DataValue::Map(entries) => {
            if depth >= 2 {
                flags.has_nested = true;
            }
            for (k, v) in entries {
                inspect_data_value(k, depth + 1, flags);
                inspect_data_value(v, depth + 1, flags);
            }
        }
        _ => {}
    }
}

/// Cross-medium adapter converting [`Media::Spreadsheet`] into [`Media::Data`].
///
/// When [`Self::first_row_as_headers`] is `true` (the default) and a sheet's
/// first row contains string column names, each subsequent row is emitted as an
/// ordered [`DataValue::Map`]. Otherwise, rows are emitted as arrays of cell
/// values. Single-sheet workbooks emit the sheet's array directly; multi-sheet
/// workbooks emit a [`DataValue::Map`] keyed by sheet name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpreadsheetToDataAdapter {
    first_row_as_headers: bool,
}

impl Default for SpreadsheetToDataAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl SpreadsheetToDataAdapter {
    /// Construct a [`SpreadsheetToDataAdapter`] treating the first row of each
    /// sheet as column headers.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            first_row_as_headers: true,
        }
    }

    /// Configure whether the first row of each sheet is interpreted as column
    /// headers (`true`) or as ordinary data (`false`).
    #[must_use]
    pub const fn with_first_row_as_headers(mut self, first_row_as_headers: bool) -> Self {
        self.first_row_as_headers = first_row_as_headers;
        self
    }

    /// Whether the first row of each sheet is interpreted as column headers.
    #[must_use]
    pub const fn first_row_as_headers(&self) -> bool {
        self.first_row_as_headers
    }
}

impl Adapter for SpreadsheetToDataAdapter {
    fn id(&self) -> &'static str {
        SPREADSHEET_TO_DATA_ID
    }

    fn source_medium(&self) -> Medium {
        Medium::Spreadsheet
    }

    fn target_medium(&self) -> Medium {
        Medium::Data
    }

    fn cost(&self) -> Cost {
        Cost::CROSS_MEDIUM
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        let mut reasons = vec!["cross-medium spreadsheet-to-data adaptation"];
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

        let value = match spreadsheet.sheets.as_slice() {
            [] => DataValue::Array(Vec::new()),
            [only] => sheet_to_data_value(only, self.first_row_as_headers),
            sheets => DataValue::Map(
                sheets
                    .iter()
                    .enumerate()
                    .map(|(idx, sheet)| {
                        let name = if sheet.name.is_empty() {
                            format!("Sheet{}", idx + 1)
                        } else {
                            sheet.name.clone()
                        };
                        (
                            DataValue::String(name),
                            sheet_to_data_value(sheet, self.first_row_as_headers),
                        )
                    })
                    .collect(),
            ),
        };

        let mut out = Media::data(value);
        *out.metadata_mut() = metadata;
        Ok(out)
    }
}

fn sheet_to_data_value(sheet: &Sheet, first_row_as_headers: bool) -> DataValue {
    if sheet.rows.is_empty() {
        return DataValue::Array(Vec::new());
    }

    if first_row_as_headers
        && let Some((header_row, body_rows)) = sheet.rows.split_first()
        && header_row
            .iter()
            .any(|cell| matches!(cell, CellValue::String(s) if !s.is_empty()))
    {
        let headers: Vec<String> = header_row
            .iter()
            .enumerate()
            .map(|(i, cell)| match cell {
                CellValue::String(s) if !s.is_empty() => s.clone(),
                _ => format!("col_{}", i + 1),
            })
            .collect();

        let records = body_rows
            .iter()
            .map(|row| {
                let width = headers.len().max(row.len());
                let mut entries = Vec::with_capacity(width);
                for col in 0..width {
                    let key = headers
                        .get(col)
                        .cloned()
                        .unwrap_or_else(|| format!("col_{}", col + 1));
                    let val = row.get(col).map_or(DataValue::Null, cell_to_data_value);
                    entries.push((DataValue::String(key), val));
                }
                DataValue::Map(entries)
            })
            .collect();

        return DataValue::Array(records);
    }

    DataValue::Array(
        sheet
            .rows
            .iter()
            .map(|row| DataValue::Array(row.iter().map(cell_to_data_value).collect()))
            .collect(),
    )
}

fn cell_to_data_value(cell: &CellValue) -> DataValue {
    match cell {
        CellValue::Bool(b) => DataValue::Bool(*b),
        CellValue::Int(i) => DataValue::Int(i128::from(*i)),
        CellValue::Float(f) => DataValue::Float(*f),
        CellValue::String(s) => DataValue::String(s.clone()),
        CellValue::Formula { expression, cached } => cached
            .as_deref()
            .map_or_else(|| DataValue::String(expression.clone()), cell_to_data_value),
        _ => DataValue::Null,
    }
}
