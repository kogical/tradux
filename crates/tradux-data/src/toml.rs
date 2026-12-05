//! TOML codec (TOML v1.0.0 / v1.1.0).
//!
//! Public specification: <https://toml.io/en/v1.0.0>
//!
//! Implemented clean-room using the `toml` crate with `preserve_order` enabled.
//! TOML requires a table at the document root and has no `null` or binary
//! types; non-table roots are wrapped under `"root"` with declared lossiness.

#[cfg(feature = "toml-encode")]
use std::io;

#[cfg(feature = "toml-encode")]
use tradux_core::Cost;
#[cfg(any(feature = "toml-decode", feature = "toml-encode"))]
use tradux_core::DataValue;
#[cfg(feature = "toml-decode")]
use tradux_core::Decoder;
#[cfg(feature = "toml-encode")]
use tradux_core::Encoder;
#[cfg(any(feature = "toml-decode", feature = "toml-encode"))]
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
#[cfg(feature = "toml-encode")]
use tradux_core::Lossiness;
#[cfg(any(feature = "toml-decode", feature = "toml-encode"))]
use tradux_core::Media;
use tradux_core::Medium;
#[cfg(feature = "toml-decode")]
use tradux_core::ReadSeek;
#[cfg(any(feature = "toml-decode", feature = "toml-encode"))]
use tradux_core::Result;

#[cfg(any(feature = "toml-decode", feature = "toml-encode"))]
use crate::util;

/// Canonical [`FormatId`] for TOML (`"toml"`).
pub const FORMAT_ID: FormatId = FormatId::new("toml");

static FORMAT_INFO: FormatInfo = FormatInfo {
    id: FORMAT_ID,
    name: "TOML",
    medium: Medium::Data,
    extensions: &["toml"],
    mime_types: &["application/toml"],
    lossless: true,
};

/// Static [`FormatInfo`] descriptor for TOML.
#[must_use]
pub fn format_info() -> &'static FormatInfo {
    &FORMAT_INFO
}

/// Decodes TOML into [`Media::Data`].
#[cfg(feature = "toml-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct TomlDecoder;

#[cfg(feature = "toml-decode")]
impl Decoder for TomlDecoder {
    fn format(&self) -> &FormatInfo {
        format_info()
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let text = util::read_to_utf8(src, FORMAT_ID)?;
        let table: toml::Table =
            toml::from_str(&text).map_err(|err| Error::decode(FORMAT_ID, err.to_string()))?;
        Ok(Media::data(from_toml_table(table)))
    }
}

#[cfg(feature = "toml-decode")]
fn from_toml_table(table: toml::Table) -> DataValue {
    DataValue::Map(
        table
            .into_iter()
            .map(|(k, v)| (DataValue::String(k), from_toml(v)))
            .collect(),
    )
}

#[cfg(feature = "toml-decode")]
fn from_toml(value: toml::Value) -> DataValue {
    match value {
        toml::Value::String(s) => DataValue::String(s),
        toml::Value::Integer(i) => DataValue::Int(i128::from(i)),
        toml::Value::Float(f) => DataValue::Float(f),
        toml::Value::Boolean(b) => DataValue::Bool(b),
        toml::Value::Datetime(dt) => DataValue::String(dt.to_string()),
        toml::Value::Array(arr) => DataValue::Array(arr.into_iter().map(from_toml).collect()),
        toml::Value::Table(tbl) => from_toml_table(tbl),
    }
}

/// Encodes [`Media::Data`] as TOML.
#[cfg(feature = "toml-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct TomlEncoder;

#[cfg(feature = "toml-encode")]
impl Encoder for TomlEncoder {
    fn format(&self) -> &FormatInfo {
        format_info()
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        let Ok(value) = util::extract_data(media) else {
            return Lossiness::lossless();
        };
        let mut reasons = Vec::new();
        if !matches!(value, DataValue::Map(_)) {
            reasons.push("TOML requires a root table; wrapped non-map root");
        }
        if util::contains_null(value) {
            reasons.push("TOML has no null type; null values omitted or coerced");
        }
        if util::contains_bytes(value) {
            reasons.push("TOML has no binary type; bytes encoded as integer array");
        }
        if util::contains_non_string_key(value) {
            reasons.push("TOML keys must be strings; non-string keys coerced");
        }
        if util::contains_int_outside_i64(value) {
            reasons.push("TOML integer outside i64 range coerced to string");
        }
        if reasons.is_empty() {
            Lossiness::lossless()
        } else {
            Lossiness::lossy(Cost::LOSSY, reasons)
        }
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let value = util::extract_data(media)?;
        let table = match value {
            DataValue::Map(entries) => to_toml_table(entries),
            other => {
                let mut root = toml::Table::new();
                if let Some(val) = to_toml_value(other) {
                    root.insert("root".to_owned(), val);
                }
                root
            }
        };
        let rendered =
            toml::to_string(&table).map_err(|err| Error::encode(FORMAT_ID, err.to_string()))?;
        dst.write_all(rendered.as_bytes())?;
        Ok(())
    }
}

#[cfg(feature = "toml-encode")]
fn to_toml_table(entries: &[(DataValue, DataValue)]) -> toml::Table {
    let mut table = toml::Table::new();
    for (k, v) in entries {
        if let Some(toml_val) = to_toml_value(v) {
            let key = match k {
                DataValue::String(s) => s.clone(),
                other => util::value_to_string(other),
            };
            table.insert(key, toml_val);
        }
    }
    table
}

#[cfg(feature = "toml-encode")]
fn to_toml_value(value: &DataValue) -> Option<toml::Value> {
    match value {
        DataValue::Bool(b) => Some(toml::Value::Boolean(*b)),
        DataValue::Int(i) => Some(
            i64::try_from(*i)
                .map_or_else(|_| toml::Value::String(i.to_string()), toml::Value::Integer),
        ),
        DataValue::Float(f) => Some(toml::Value::Float(*f)),
        DataValue::String(s) => Some(toml::Value::String(s.clone())),
        DataValue::Bytes(bytes) => Some(toml::Value::Array(
            bytes
                .iter()
                .map(|&b| toml::Value::Integer(i64::from(b)))
                .collect(),
        )),
        DataValue::Array(items) => Some(toml::Value::Array(
            items
                .iter()
                .map(|item| {
                    to_toml_value(item).unwrap_or_else(|| toml::Value::String(String::new()))
                })
                .collect(),
        )),
        DataValue::Map(entries) => Some(toml::Value::Table(to_toml_table(entries))),
        _ => None,
    }
}
