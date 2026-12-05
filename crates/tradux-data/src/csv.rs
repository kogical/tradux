//! CSV codec (RFC 4180).
//!
//! Public specification: <https://datatracker.ietf.org/doc/html/rfc4180>
//!
//! Implemented clean-room using the `csv` crate. Decodes headered CSV tables
//! into an array of string-keyed row maps (`DataValue::Array` of
//! `DataValue::Map`), and encodes tabular or general [`DataValue`] trees back
//! to RFC 4180 CSV.

#[cfg(feature = "csv-encode")]
use std::io;

#[cfg(feature = "csv-encode")]
use tradux_core::Cost;
#[cfg(any(feature = "csv-decode", feature = "csv-encode"))]
use tradux_core::DataValue;
#[cfg(feature = "csv-decode")]
use tradux_core::Decoder;
#[cfg(feature = "csv-encode")]
use tradux_core::Encoder;
#[cfg(any(feature = "csv-decode", feature = "csv-encode"))]
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
#[cfg(feature = "csv-encode")]
use tradux_core::Lossiness;
#[cfg(any(feature = "csv-decode", feature = "csv-encode"))]
use tradux_core::Media;
use tradux_core::Medium;
#[cfg(feature = "csv-decode")]
use tradux_core::ReadSeek;
#[cfg(any(feature = "csv-decode", feature = "csv-encode"))]
use tradux_core::Result;

#[cfg(feature = "csv-encode")]
use crate::util;

/// Canonical [`FormatId`] for CSV (`"csv"`).
pub const FORMAT_ID: FormatId = FormatId::new("csv");

static FORMAT_INFO: FormatInfo = FormatInfo {
    id: FORMAT_ID,
    name: "CSV",
    medium: Medium::Data,
    extensions: &["csv"],
    mime_types: &["text/csv"],
    lossless: false,
};

/// Static [`FormatInfo`] descriptor for CSV.
#[must_use]
pub fn format_info() -> &'static FormatInfo {
    &FORMAT_INFO
}

/// Decodes headered CSV (RFC 4180) into [`Media::Data`] as an array of row maps.
#[cfg(feature = "csv-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct CsvDecoder;

#[cfg(feature = "csv-decode")]
impl Decoder for CsvDecoder {
    fn format(&self) -> &FormatInfo {
        format_info()
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut reader = csv::ReaderBuilder::new()
            .has_headers(true)
            .flexible(true)
            .from_reader(src);

        let headers = reader
            .headers()
            .map_err(|err| Error::decode(FORMAT_ID, err.to_string()))?
            .clone();

        if headers.is_empty() {
            return Ok(Media::data(DataValue::Array(Vec::new())));
        }

        let mut rows = Vec::new();
        for record_result in reader.records() {
            let record = record_result.map_err(|err| Error::decode(FORMAT_ID, err.to_string()))?;
            let width = headers.len().max(record.len());
            let mut entries = Vec::with_capacity(width);
            for idx in 0..width {
                let key = headers
                    .get(idx)
                    .map_or_else(|| format!("column_{idx}"), str::to_owned);
                let val = record.get(idx).unwrap_or("").to_owned();
                entries.push((DataValue::String(key), DataValue::String(val)));
            }
            rows.push(DataValue::Map(entries));
        }

        Ok(Media::data(DataValue::Array(rows)))
    }
}

/// Encodes [`Media::Data`] as RFC 4180 CSV.
#[cfg(feature = "csv-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct CsvEncoder;

#[cfg(feature = "csv-encode")]
impl Encoder for CsvEncoder {
    fn format(&self) -> &FormatInfo {
        format_info()
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        let Ok(value) = util::extract_data(media) else {
            return Lossiness::lossy(
                Cost::LOSSY,
                vec!["CSV is a flat string-only tabular format"],
            );
        };
        if is_lossless_csv_table(value) {
            Lossiness::lossless()
        } else {
            Lossiness::lossy(
                Cost::LOSSY,
                vec!["CSV is a flat string-only tabular format; types or nesting are flattened"],
            )
        }
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let value = util::extract_data(media)?;
        let mut writer = csv::WriterBuilder::new().from_writer(dst);

        match value {
            DataValue::Array(rows) if rows.is_empty() => {}
            DataValue::Array(rows) if rows.iter().all(|r| matches!(r, DataValue::Map(_))) => {
                let mut headers: Vec<String> = Vec::new();
                for row in rows {
                    if let DataValue::Map(entries) = row {
                        for (k, _) in entries {
                            let key = match k {
                                DataValue::String(s) => s.clone(),
                                other => util::value_to_string(other),
                            };
                            if !headers.contains(&key) {
                                headers.push(key);
                            }
                        }
                    }
                }
                writer
                    .write_record(&headers)
                    .map_err(|err| Error::encode(FORMAT_ID, err.to_string()))?;
                for row in rows {
                    if let DataValue::Map(entries) = row {
                        let cells: Vec<String> = headers
                            .iter()
                            .map(|header| {
                                entries
                                    .iter()
                                    .find_map(|(k, v)| {
                                        let key_matches = match k {
                                            DataValue::String(s) => s == header,
                                            other => util::value_to_string(other) == *header,
                                        };
                                        key_matches.then(|| util::value_to_string(v))
                                    })
                                    .unwrap_or_default()
                            })
                            .collect();
                        writer
                            .write_record(&cells)
                            .map_err(|err| Error::encode(FORMAT_ID, err.to_string()))?;
                    }
                }
            }
            DataValue::Array(rows) if rows.iter().all(|r| matches!(r, DataValue::Array(_))) => {
                for row in rows {
                    if let DataValue::Array(cells) = row {
                        let rendered: Vec<String> =
                            cells.iter().map(util::value_to_string).collect();
                        writer
                            .write_record(&rendered)
                            .map_err(|err| Error::encode(FORMAT_ID, err.to_string()))?;
                    }
                }
            }
            DataValue::Array(items) => {
                writer
                    .write_record(["value"])
                    .map_err(|err| Error::encode(FORMAT_ID, err.to_string()))?;
                for item in items {
                    writer
                        .write_record([util::value_to_string(item)])
                        .map_err(|err| Error::encode(FORMAT_ID, err.to_string()))?;
                }
            }
            DataValue::Map(entries) => {
                let headers: Vec<String> = entries
                    .iter()
                    .map(|(k, _)| match k {
                        DataValue::String(s) => s.clone(),
                        other => util::value_to_string(other),
                    })
                    .collect();
                let cells: Vec<String> = entries
                    .iter()
                    .map(|(_, v)| util::value_to_string(v))
                    .collect();
                if !headers.is_empty() {
                    writer
                        .write_record(&headers)
                        .map_err(|err| Error::encode(FORMAT_ID, err.to_string()))?;
                    writer
                        .write_record(&cells)
                        .map_err(|err| Error::encode(FORMAT_ID, err.to_string()))?;
                }
            }
            other => {
                writer
                    .write_record(["value"])
                    .map_err(|err| Error::encode(FORMAT_ID, err.to_string()))?;
                writer
                    .write_record([util::value_to_string(other)])
                    .map_err(|err| Error::encode(FORMAT_ID, err.to_string()))?;
            }
        }

        writer
            .flush()
            .map_err(|err| Error::encode(FORMAT_ID, err.to_string()))?;
        Ok(())
    }
}

#[cfg(feature = "csv-encode")]
fn is_lossless_csv_table(value: &DataValue) -> bool {
    let DataValue::Array(rows) = value else {
        return false;
    };
    if rows.is_empty() {
        return true;
    }
    let DataValue::Map(first_entries) = &rows[0] else {
        return false;
    };
    if first_entries.is_empty() {
        return false;
    }
    let mut expected_headers: Vec<&str> = Vec::with_capacity(first_entries.len());
    for (k, v) in first_entries {
        let (DataValue::String(key), DataValue::String(_)) = (k, v) else {
            return false;
        };
        if expected_headers.contains(&key.as_str()) {
            return false;
        }
        expected_headers.push(key.as_str());
    }
    for row in &rows[1..] {
        let DataValue::Map(entries) = row else {
            return false;
        };
        if entries.len() != expected_headers.len() {
            return false;
        }
        for ((k, v), &expected) in entries.iter().zip(&expected_headers) {
            let (DataValue::String(key), DataValue::String(_)) = (k, v) else {
                return false;
            };
            if key != expected {
                return false;
            }
        }
    }
    true
}
