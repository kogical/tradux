//! CBOR codec (RFC 8949).
//!
//! Public specification: <https://datatracker.ietf.org/doc/html/rfc8949>
//!
//! Implemented clean-room using `ciborium`. CBOR supports arbitrary map keys,
//! raw byte strings, integers, floats, arrays, booleans, and null natively.

#[cfg(feature = "cbor-encode")]
use std::io;

#[cfg(feature = "cbor-encode")]
use tradux_core::Cost;
#[cfg(any(feature = "cbor-decode", feature = "cbor-encode"))]
use tradux_core::DataValue;
#[cfg(feature = "cbor-decode")]
use tradux_core::Decoder;
#[cfg(feature = "cbor-encode")]
use tradux_core::Encoder;
#[cfg(any(feature = "cbor-decode", feature = "cbor-encode"))]
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
#[cfg(feature = "cbor-encode")]
use tradux_core::Lossiness;
#[cfg(any(feature = "cbor-decode", feature = "cbor-encode"))]
use tradux_core::Media;
use tradux_core::Medium;
#[cfg(feature = "cbor-decode")]
use tradux_core::ReadSeek;
#[cfg(any(feature = "cbor-decode", feature = "cbor-encode"))]
use tradux_core::Result;

#[cfg(feature = "cbor-encode")]
use crate::util;

/// Canonical [`FormatId`] for CBOR (`"cbor"`).
pub const FORMAT_ID: FormatId = FormatId::new("cbor");

static FORMAT_INFO: FormatInfo = FormatInfo {
    id: FORMAT_ID,
    name: "CBOR",
    medium: Medium::Data,
    extensions: &["cbor"],
    mime_types: &["application/cbor"],
    lossless: true,
};

/// Static [`FormatInfo`] descriptor for CBOR.
#[must_use]
pub fn format_info() -> &'static FormatInfo {
    &FORMAT_INFO
}

/// Decodes CBOR (RFC 8949) into [`Media::Data`].
#[cfg(feature = "cbor-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct CborDecoder;

#[cfg(feature = "cbor-decode")]
impl Decoder for CborDecoder {
    fn format(&self) -> &FormatInfo {
        format_info()
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let value: ciborium::Value =
            ciborium::from_reader(src).map_err(|err| Error::decode(FORMAT_ID, err.to_string()))?;
        Ok(Media::data(from_cbor(value)))
    }
}

#[cfg(feature = "cbor-decode")]
fn from_cbor(value: ciborium::Value) -> DataValue {
    match value {
        ciborium::Value::Bool(b) => DataValue::Bool(b),
        ciborium::Value::Integer(i) => DataValue::Int(i128::from(i)),
        ciborium::Value::Float(f) => DataValue::Float(f),
        ciborium::Value::Text(s) => DataValue::String(s),
        ciborium::Value::Bytes(b) => DataValue::Bytes(b),
        ciborium::Value::Array(arr) => DataValue::Array(arr.into_iter().map(from_cbor).collect()),
        ciborium::Value::Map(entries) => DataValue::Map(
            entries
                .into_iter()
                .map(|(k, v)| (from_cbor(k), from_cbor(v)))
                .collect(),
        ),
        ciborium::Value::Tag(_, inner) => from_cbor(*inner),
        _ => DataValue::Null,
    }
}

/// Encodes [`Media::Data`] as CBOR (RFC 8949).
#[cfg(feature = "cbor-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct CborEncoder;

#[cfg(feature = "cbor-encode")]
impl Encoder for CborEncoder {
    fn format(&self) -> &FormatInfo {
        format_info()
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        let Ok(value) = util::extract_data(media) else {
            return Lossiness::lossless();
        };
        if contains_int_outside_cbor(value) {
            Lossiness::lossy(
                Cost::LOSSY,
                vec!["CBOR integer outside [-2^64, 2^64-1] coerced to text"],
            )
        } else {
            Lossiness::lossless()
        }
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let value = util::extract_data(media)?;
        let cbor_val = to_cbor(value);
        ciborium::into_writer(&cbor_val, dst)
            .map_err(|err| Error::encode(FORMAT_ID, err.to_string()))
    }
}

#[cfg(feature = "cbor-encode")]
fn contains_int_outside_cbor(value: &DataValue) -> bool {
    match value {
        DataValue::Int(i) => ciborium::value::Integer::try_from(*i).is_err(),
        DataValue::Array(items) => items.iter().any(contains_int_outside_cbor),
        DataValue::Map(entries) => entries
            .iter()
            .any(|(k, v)| contains_int_outside_cbor(k) || contains_int_outside_cbor(v)),
        _ => false,
    }
}

#[cfg(feature = "cbor-encode")]
fn to_cbor(value: &DataValue) -> ciborium::Value {
    match value {
        DataValue::Bool(b) => ciborium::Value::Bool(*b),
        DataValue::Int(i) => ciborium::value::Integer::try_from(*i).map_or_else(
            |_| ciborium::Value::Text(i.to_string()),
            ciborium::Value::Integer,
        ),
        DataValue::Float(f) => ciborium::Value::Float(*f),
        DataValue::String(s) => ciborium::Value::Text(s.clone()),
        DataValue::Bytes(b) => ciborium::Value::Bytes(b.clone()),
        DataValue::Array(items) => ciborium::Value::Array(items.iter().map(to_cbor).collect()),
        DataValue::Map(entries) => ciborium::Value::Map(
            entries
                .iter()
                .map(|(k, v)| (to_cbor(k), to_cbor(v)))
                .collect(),
        ),
        _ => ciborium::Value::Null,
    }
}
