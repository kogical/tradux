//! Office Open XML `SpreadsheetML` (`xlsx`) decoder and encoder.
//!
//! Implemented from the public ECMA-376 / ISO/IEC 29500-1 `SpreadsheetML`
//! specification:
//! [ECMA-376 Office Open XML File Formats](https://ecma-international.org/publications-and-standards/standards/ecma-376/).

#[cfg(feature = "xlsx-encode")]
use std::io;
#[cfg(feature = "xlsx-decode")]
use std::io::Cursor;

use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::Result;
#[cfg(feature = "xlsx-encode")]
use tradux_core::{CellValue, Encoder, Lossiness};
#[cfg(feature = "xlsx-decode")]
use tradux_core::{Decoder, ReadSeek, Sheet, Spreadsheet};

#[cfg(feature = "xlsx-encode")]
use crate::common::expect_spreadsheet;
#[cfg(feature = "xlsx-decode")]
use crate::common::read_all_bytes;

/// Static format descriptor for XLSX (`xlsx`).
pub static XLSX_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("xlsx"),
    name: "XLSX",
    medium: Medium::Spreadsheet,
    extensions: &["xlsx"],
    mime_types: &["application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"],
    lossless: true,
};

/// Decodes `.xlsx` workbooks into [`Media::Spreadsheet`] via `calamine`.
#[cfg(feature = "xlsx-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct XlsxDecoder;

#[cfg(feature = "xlsx-decode")]
impl Decoder for XlsxDecoder {
    fn format(&self) -> &FormatInfo {
        &XLSX_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        use calamine::Reader as _;

        let bytes = read_all_bytes(src)?;
        let mut workbook: calamine::Xlsx<Cursor<Vec<u8>>> = calamine::Xlsx::new(Cursor::new(bytes))
            .map_err(|err| {
                Error::decode(
                    XLSX_FORMAT.id.clone(),
                    format!("invalid XLSX workbook: {err}"),
                )
            })?;

        let names: Vec<String> = workbook.sheet_names();
        let mut sheets = Vec::with_capacity(names.len());
        for name in names {
            let range = workbook.worksheet_range(&name).map_err(|err| {
                Error::decode(
                    XLSX_FORMAT.id.clone(),
                    format!("failed to read sheet `{name}`: {err}"),
                )
            })?;
            let formulas = workbook.worksheet_formula(&name).ok();
            let rows = crate::common::calamine_range_to_rows(&range, formulas.as_ref());
            sheets.push(Sheet::new(name, rows));
        }

        Ok(Media::spreadsheet(Spreadsheet::new(sheets)))
    }
}

/// Encodes [`Media::Spreadsheet`] into `.xlsx` via `rust_xlsxwriter`.
#[cfg(feature = "xlsx-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct XlsxEncoder;

#[cfg(feature = "xlsx-encode")]
impl Encoder for XlsxEncoder {
    fn format(&self) -> &FormatInfo {
        &XLSX_FORMAT
    }

    fn lossiness(&self, _media: &Media) -> Lossiness {
        Lossiness::lossless()
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let spreadsheet = expect_spreadsheet(media)?;
        let mut workbook = rust_xlsxwriter::Workbook::new();

        if spreadsheet.sheets.is_empty() {
            let _ = workbook.add_worksheet();
        }

        for (idx, sheet) in spreadsheet.sheets.iter().enumerate() {
            let worksheet = workbook.add_worksheet();
            let safe_name = sanitize_sheet_name(&sheet.name, idx);
            worksheet.set_name(&safe_name).map_err(|err| {
                Error::encode(
                    XLSX_FORMAT.id.clone(),
                    format!("invalid sheet name `{safe_name}`: {err}"),
                )
            })?;

            for (r_idx, row) in sheet.rows.iter().enumerate() {
                let row_u32 = u32::try_from(r_idx).map_err(|_| {
                    Error::encode(XLSX_FORMAT.id.clone(), "row index exceeds XLSX limit")
                })?;
                for (c_idx, cell) in row.iter().enumerate() {
                    let col_u16 = u16::try_from(c_idx).map_err(|_| {
                        Error::encode(XLSX_FORMAT.id.clone(), "column index exceeds XLSX limit")
                    })?;
                    write_xlsx_cell(worksheet, row_u32, col_u16, cell)?;
                }
            }
        }

        let bytes = workbook.save_to_buffer().map_err(|err| {
            Error::encode(XLSX_FORMAT.id.clone(), format!("XLSX write error: {err}"))
        })?;
        dst.write_all(&bytes)?;
        Ok(())
    }
}

#[cfg(feature = "xlsx-encode")]
#[expect(
    clippy::cast_precision_loss,
    reason = "XLSX stores all numeric cell values as IEEE 754 f64"
)]
fn write_xlsx_cell(
    worksheet: &mut rust_xlsxwriter::Worksheet,
    row: u32,
    col: u16,
    cell: &CellValue,
) -> Result<()> {
    let map_err = |err: rust_xlsxwriter::XlsxError| {
        Error::encode(
            XLSX_FORMAT.id.clone(),
            format!("XLSX cell write error: {err}"),
        )
    };
    match cell {
        CellValue::Bool(b) => {
            worksheet.write_boolean(row, col, *b).map_err(map_err)?;
        }
        CellValue::Int(i) => {
            worksheet
                .write_number(row, col, *i as f64)
                .map_err(map_err)?;
        }
        CellValue::Float(f) => {
            worksheet.write_number(row, col, *f).map_err(map_err)?;
        }
        CellValue::String(s) => {
            worksheet.write_string(row, col, s).map_err(map_err)?;
        }
        CellValue::Formula { expression, .. } => {
            worksheet
                .write_formula(row, col, expression.as_str())
                .map_err(map_err)?;
        }
        CellValue::Empty | _ => {}
    }
    Ok(())
}

#[cfg(feature = "xlsx-encode")]
fn sanitize_sheet_name(name: &str, idx: usize) -> String {
    let cleaned: String = name
        .chars()
        .filter(|c| !matches!(c, '[' | ']' | ':' | '*' | '?' | '/' | '\\'))
        .take(31)
        .collect();
    if cleaned.trim().is_empty() {
        format!("Sheet{}", idx + 1)
    } else {
        cleaned
    }
}
