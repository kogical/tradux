//! JSON codec (RFC 8259).
//!
//! Public specification: <https://datatracker.ietf.org/doc/html/rfc8259>
//!
//! Implemented clean-room using `serde_json` with `preserve_order` enabled so
//! object key order is preserved across conversions.

#[cfg(feature = "json-encode")]
use std::io;

#[cfg(feature = "json-encode")]
use tradux_core::Cost;
#[cfg(any(feature = "json-decode", feature = "json-encode"))]
use tradux_core::DataValue;
#[cfg(feature = "json-decode")]
use tradux_core::Decoder;
#[cfg(feature = "json-encode")]
use tradux_core::Encoder;
#[cfg(any(feature = "json-decode", feature = "json-encode"))]
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
#[cfg(feature = "json-encode")]
use tradux_core::Lossiness;
#[cfg(any(feature = "json-decode", feature = "json-encode"))]
use tradux_core::Media;
use tradux_core::Medium;
#[cfg(feature = "json-decode")]
use tradux_core::ReadSeek;
#[cfg(any(feature = "json-decode", feature = "json-encode"))]
use tradux_core::Result;

#[cfg(feature = "json-encode")]
use crate::util;

/// Canonical [`FormatId`] for JSON (`"json"`).
pub const FORMAT_ID: FormatId = FormatId::new("json");

static FORMAT_INFO: FormatInfo = FormatInfo {
    id: FORMAT_ID,
    name: "JSON",
    medium: Medium::Data,
    extensions: &["json"],
    mime_types: &["application/json", "text/json"],
    lossless: true,
};

/// Static [`FormatInfo`] descriptor for JSON.
#[must_use]
pub fn format_info() -> &'static FormatInfo {
    &FORMAT_INFO
}

/// Decodes JSON (RFC 8259) into [`Media::Data`].
#[cfg(feature = "json-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct JsonDecoder;

#[cfg(feature = "json-decode")]
impl Decoder for JsonDecoder {
    fn format(&self) -> &FormatInfo {
        format_info()
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let value: serde_json::Value = serde_json::from_reader(src)
            .map_err(|err| Error::decode(FORMAT_ID, err.to_string()))?;
        Ok(Media::data(from_json(value)))
    }
}

#[cfg(feature = "json-decode")]
fn from_json(value: serde_json::Value) -> DataValue {
    match value {
        serde_json::Value::Null => DataValue::Null,
        serde_json::Value::Bool(b) => DataValue::Bool(b),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                DataValue::Int(i128::from(i))
            } else if let Some(u) = n.as_u64() {
                DataValue::Int(i128::from(u))
            } else {
                DataValue::Float(n.as_f64().unwrap_or(0.0))
            }
        }
        serde_json::Value::String(s) => DataValue::String(s),
        serde_json::Value::Array(arr) => DataValue::Array(arr.into_iter().map(from_json).collect()),
        serde_json::Value::Object(obj) => DataValue::Map(
            obj.into_iter()
                .map(|(k, v)| (DataValue::String(k), from_json(v)))
                .collect(),
        ),
    }
}

/// Encodes [`Media::Data`] as compact deterministic JSON (RFC 8259).
#[cfg(feature = "json-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct JsonEncoder;

#[cfg(feature = "json-encode")]
impl Encoder for JsonEncoder {
    fn format(&self) -> &FormatInfo {
        format_info()
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        let Ok(value) = util::extract_data(media) else {
            return Lossiness::lossless();
        };
        let mut reasons = Vec::new();
        if util::contains_bytes(value) {
            reasons.push("JSON has no binary type; bytes encoded as integer array");
        }
        if util::contains_non_string_key(value) {
            reasons.push("JSON object keys must be strings; non-string keys coerced");
        }
        if util::contains_non_finite_float(value) {
            reasons.push("JSON cannot represent NaN or Infinity; encoded as null");
        }
        if util::contains_int_outside_i64_u64(value) {
            reasons.push("JSON integer outside i64/u64 range coerced to string");
        }
        if reasons.is_empty() {
            Lossiness::lossless()
        } else {
            Lossiness::lossy(Cost::LOSSY, reasons)
        }
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let value = util::extract_data(media)?;
        let json_val = to_json(value);
        serde_json::to_writer(dst, &json_val)
            .map_err(|err| Error::encode(FORMAT_ID, err.to_string()))
    }
}

#[cfg(feature = "json-encode")]
fn to_json(value: &DataValue) -> serde_json::Value {
    match value {
        DataValue::Bool(b) => serde_json::Value::Bool(*b),
        DataValue::Int(i) => {
            if let Ok(v) = i64::try_from(*i) {
                serde_json::Value::Number(serde_json::Number::from(v))
            } else if let Ok(v) = u64::try_from(*i) {
                serde_json::Value::Number(serde_json::Number::from(v))
            } else {
                serde_json::Value::String(i.to_string())
            }
        }
        DataValue::Float(f) => serde_json::Number::from_f64(*f)
            .map_or(serde_json::Value::Null, serde_json::Value::Number),
        DataValue::String(s) => serde_json::Value::String(s.clone()),
        DataValue::Bytes(bytes) => serde_json::Value::Array(
            bytes
                .iter()
                .map(|&b| serde_json::Value::Number(serde_json::Number::from(b)))
                .collect(),
        ),
        DataValue::Array(items) => serde_json::Value::Array(items.iter().map(to_json).collect()),
        DataValue::Map(entries) => {
            let mut map = serde_json::Map::with_capacity(entries.len());
            for (k, v) in entries {
                let key = match k {
                    DataValue::String(s) => s.clone(),
                    other => util::value_to_string(other),
                };
                map.insert(key, to_json(v));
            }
            serde_json::Value::Object(map)
        }
        _ => serde_json::Value::Null,
    }
}
