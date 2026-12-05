//! `OpenDocument` Spreadsheet (`ods`) decoder and encoder.
//!
//! Implemented from the public OASIS `OpenDocument` Format 1.3
//! specification:
//! [OASIS OpenDocument Format 1.3](https://docs.oasis-open.org/office/OpenDocument/v1.3/).

#[cfg(feature = "ods-encode")]
use std::fmt::Write as _;
#[cfg(any(feature = "ods-decode", feature = "ods-encode"))]
use std::io::Cursor;
#[cfg(feature = "ods-encode")]
use std::io::{self, Write as _};

use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::Result;
#[cfg(feature = "ods-encode")]
use tradux_core::{CellValue, Encoder, Lossiness};
#[cfg(feature = "ods-decode")]
use tradux_core::{Decoder, ReadSeek, Sheet, Spreadsheet};

#[cfg(feature = "ods-encode")]
use crate::common::escape_xml;
#[cfg(feature = "ods-encode")]
use crate::common::expect_spreadsheet;
#[cfg(feature = "ods-decode")]
use crate::common::read_all_bytes;

/// Static format descriptor for `OpenDocument` Spreadsheet (`ods`).
pub static ODS_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("ods"),
    name: "ODS",
    medium: Medium::Spreadsheet,
    extensions: &["ods"],
    mime_types: &["application/vnd.oasis.opendocument.spreadsheet"],
    lossless: true,
};

/// Decodes `.ods` workbooks into [`Media::Spreadsheet`] via `calamine`.
#[cfg(feature = "ods-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct OdsDecoder;

#[cfg(feature = "ods-decode")]
impl Decoder for OdsDecoder {
    fn format(&self) -> &FormatInfo {
        &ODS_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        use calamine::Reader as _;

        let bytes = read_all_bytes(src)?;
        let mut workbook: calamine::Ods<Cursor<Vec<u8>>> = calamine::Ods::new(Cursor::new(bytes))
            .map_err(|err| {
            Error::decode(
                ODS_FORMAT.id.clone(),
                format!("invalid ODS workbook: {err}"),
            )
        })?;

        let names: Vec<String> = workbook.sheet_names();
        let mut sheets = Vec::with_capacity(names.len());
        for name in names {
            let range = workbook.worksheet_range(&name).map_err(|err| {
                Error::decode(
                    ODS_FORMAT.id.clone(),
                    format!("failed to read ODS sheet `{name}`: {err}"),
                )
            })?;
            let formulas = workbook.worksheet_formula(&name).ok();
            let rows = crate::common::calamine_range_to_rows(&range, formulas.as_ref());
            sheets.push(Sheet::new(name, rows));
        }

        Ok(Media::spreadsheet(Spreadsheet::new(sheets)))
    }
}

/// Encodes [`Media::Spreadsheet`] into an `OpenDocument` 1.3 `.ods` package.
#[cfg(feature = "ods-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct OdsEncoder;

#[cfg(feature = "ods-encode")]
impl Encoder for OdsEncoder {
    fn format(&self) -> &FormatInfo {
        &ODS_FORMAT
    }

    fn lossiness(&self, _media: &Media) -> Lossiness {
        Lossiness::lossless()
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let spreadsheet = expect_spreadsheet(media)?;
        let mut tables_xml = String::new();

        for (idx, sheet) in spreadsheet.sheets.iter().enumerate() {
            let name = if sheet.name.trim().is_empty() {
                format!("Sheet{}", idx + 1)
            } else {
                sheet.name.clone()
            };
            let _ = writeln!(
                tables_xml,
                "<table:table table:name=\"{}\">",
                escape_xml(&name)
            );
            for row in &sheet.rows {
                tables_xml.push_str("<table:table-row>");
                for cell in row {
                    write_ods_cell(cell, &mut tables_xml);
                }
                tables_xml.push_str("</table:table-row>\n");
            }
            tables_xml.push_str("</table:table>\n");
        }

        let content_xml = format!(
            concat!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
                "<office:document-content ",
                "xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" ",
                "xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" ",
                "xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" ",
                "office:version=\"1.3\">\n",
                "<office:body>\n<office:spreadsheet>\n",
                "{tables}",
                "</office:spreadsheet>\n</office:body>\n</office:document-content>\n"
            ),
            tables = tables_xml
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

            write_ods_entry(
                &mut zip,
                "mimetype",
                "application/vnd.oasis.opendocument.spreadsheet",
                stored,
            )?;
            write_ods_entry(
                &mut zip,
                "META-INF/manifest.xml",
                ODS_MANIFEST_XML,
                deflated,
            )?;
            write_ods_entry(&mut zip, "content.xml", &content_xml, deflated)?;

            zip.finish().map_err(|err| {
                Error::encode(ODS_FORMAT.id.clone(), format!("ODS zip error: {err}"))
            })?;
        }

        dst.write_all(&buffer.into_inner())?;
        Ok(())
    }
}

#[cfg(feature = "ods-encode")]
fn write_ods_entry(
    zip: &mut zip::ZipWriter<&mut Cursor<Vec<u8>>>,
    path: &str,
    content: &str,
    options: zip::write::SimpleFileOptions,
) -> Result<()> {
    zip.start_file(path, options).map_err(|err| {
        Error::encode(
            ODS_FORMAT.id.clone(),
            format!("ODS zip entry `{path}`: {err}"),
        )
    })?;
    zip.write_all(content.as_bytes())?;
    Ok(())
}

#[cfg(feature = "ods-encode")]
fn write_ods_cell(cell: &CellValue, out: &mut String) {
    match cell {
        CellValue::Bool(b) => {
            let val = if *b { "true" } else { "false" };
            let _ = write!(
                out,
                "<table:table-cell office:value-type=\"boolean\" office:boolean-value=\"{val}\"><text:p>{val}</text:p></table:table-cell>"
            );
        }
        CellValue::Int(i) => {
            let _ = write!(
                out,
                "<table:table-cell office:value-type=\"float\" office:value=\"{i}\"><text:p>{i}</text:p></table:table-cell>"
            );
        }
        CellValue::Float(f) => {
            let _ = write!(
                out,
                "<table:table-cell office:value-type=\"float\" office:value=\"{f}\"><text:p>{f}</text:p></table:table-cell>"
            );
        }
        CellValue::String(s) => {
            let escaped = escape_xml(s);
            let _ = write!(
                out,
                "<table:table-cell office:value-type=\"string\"><text:p>{escaped}</text:p></table:table-cell>"
            );
        }
        CellValue::Formula { expression, cached } => {
            let formula_attr = if expression.starts_with("of:") {
                expression.clone()
            } else {
                format!("of:{expression}")
            };
            let _ = write!(
                out,
                "<table:table-cell table:formula=\"{}\"",
                escape_xml(&formula_attr)
            );
            match cached.as_deref() {
                Some(CellValue::Int(i)) => {
                    let _ = write!(
                        out,
                        " office:value-type=\"float\" office:value=\"{i}\"><text:p>{i}</text:p>"
                    );
                }
                Some(CellValue::Float(f)) => {
                    let _ = write!(
                        out,
                        " office:value-type=\"float\" office:value=\"{f}\"><text:p>{f}</text:p>"
                    );
                }
                Some(CellValue::Bool(b)) => {
                    let val = if *b { "true" } else { "false" };
                    let _ = write!(
                        out,
                        " office:value-type=\"boolean\" office:boolean-value=\"{val}\"><text:p>{val}</text:p>"
                    );
                }
                Some(CellValue::String(s)) => {
                    let _ = write!(
                        out,
                        " office:value-type=\"string\"><text:p>{}</text:p>",
                        escape_xml(s)
                    );
                }
                _ => out.push('>'),
            }
            out.push_str("</table:table-cell>");
        }
        CellValue::Empty | _ => out.push_str("<table:table-cell/>"),
    }
}

#[cfg(feature = "ods-encode")]
const ODS_MANIFEST_XML: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
    "<manifest:manifest xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\" manifest:version=\"1.3\">\n",
    "<manifest:file-entry manifest:full-path=\"/\" manifest:media-type=\"application/vnd.oasis.opendocument.spreadsheet\"/>\n",
    "<manifest:file-entry manifest:full-path=\"content.xml\" manifest:media-type=\"text/xml\"/>\n",
    "</manifest:manifest>\n"
);
