//! BSON codec (BSON Specification v1.1).
//!
//! Public specification: <https://bsonspec.org/spec.html>
//!
//! Implemented clean-room using the `bson` crate. BSON requires a document
//! (ordered string-keyed map) at the root; non-map roots are wrapped under
//! `"root"` with declared lossiness.

#[cfg(feature = "bson-encode")]
use std::io;

#[cfg(feature = "bson-encode")]
use tradux_core::Cost;
#[cfg(any(feature = "bson-decode", feature = "bson-encode"))]
use tradux_core::DataValue;
#[cfg(feature = "bson-decode")]
use tradux_core::Decoder;
#[cfg(feature = "bson-encode")]
use tradux_core::Encoder;
#[cfg(any(feature = "bson-decode", feature = "bson-encode"))]
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
#[cfg(feature = "bson-encode")]
use tradux_core::Lossiness;
#[cfg(any(feature = "bson-decode", feature = "bson-encode"))]
use tradux_core::Media;
use tradux_core::Medium;
#[cfg(feature = "bson-decode")]
use tradux_core::ReadSeek;
#[cfg(any(feature = "bson-decode", feature = "bson-encode"))]
use tradux_core::Result;

#[cfg(feature = "bson-encode")]
use crate::util;

/// Canonical [`FormatId`] for BSON (`"bson"`).
pub const FORMAT_ID: FormatId = FormatId::new("bson");

static FORMAT_INFO: FormatInfo = FormatInfo {
    id: FORMAT_ID,
    name: "BSON",
    medium: Medium::Data,
    extensions: &["bson"],
    mime_types: &["application/bson"],
    lossless: true,
};

/// Static [`FormatInfo`] descriptor for BSON.
#[must_use]
pub fn format_info() -> &'static FormatInfo {
    &FORMAT_INFO
}

/// Decodes a BSON document into [`Media::Data`].
#[cfg(feature = "bson-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct BsonDecoder;

#[cfg(feature = "bson-decode")]
impl Decoder for BsonDecoder {
    fn format(&self) -> &FormatInfo {
        format_info()
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let doc = bson::Document::from_reader(src)
            .map_err(|err| Error::decode(FORMAT_ID, err.to_string()))?;
        Ok(Media::data(from_bson_doc(doc)))
    }
}

#[cfg(feature = "bson-decode")]
fn from_bson_doc(doc: bson::Document) -> DataValue {
    DataValue::Map(
        doc.into_iter()
            .map(|(k, v)| (DataValue::String(k), from_bson(v)))
            .collect(),
    )
}

#[cfg(feature = "bson-decode")]
fn from_bson(value: bson::Bson) -> DataValue {
    match value {
        bson::Bson::Null | bson::Bson::Undefined => DataValue::Null,
        bson::Bson::Boolean(b) => DataValue::Bool(b),
        bson::Bson::Int32(i) => DataValue::Int(i128::from(i)),
        bson::Bson::Int64(i) => DataValue::Int(i128::from(i)),
        bson::Bson::Double(f) => DataValue::Float(f),
        bson::Bson::String(s) | bson::Bson::Symbol(s) => DataValue::String(s),
        bson::Bson::Binary(bin) => DataValue::Bytes(bin.bytes),
        bson::Bson::Array(arr) => DataValue::Array(arr.into_iter().map(from_bson).collect()),
        bson::Bson::Document(doc) => from_bson_doc(doc),
        other => DataValue::String(other.to_string()),
    }
}

/// Encodes [`Media::Data`] as a BSON document.
#[cfg(feature = "bson-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct BsonEncoder;

#[cfg(feature = "bson-encode")]
impl Encoder for BsonEncoder {
    fn format(&self) -> &FormatInfo {
        format_info()
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        let Ok(value) = util::extract_data(media) else {
            return Lossiness::lossless();
        };
        let mut reasons = Vec::new();
        if !matches!(value, DataValue::Map(_)) {
            reasons.push("BSON requires a root document; wrapped non-map root");
        }
        if util::contains_non_string_key(value) {
            reasons.push("BSON keys must be strings; non-string keys coerced");
        }
        if util::contains_int_outside_i64(value) {
            reasons.push("BSON integer outside i64 range coerced to string");
        }
        if reasons.is_empty() {
            Lossiness::lossless()
        } else {
            Lossiness::lossy(Cost::LOSSY, reasons)
        }
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let value = util::extract_data(media)?;
        let doc = match value {
            DataValue::Map(entries) => to_bson_doc(entries),
            other => {
                let mut root = bson::Document::new();
                root.insert("root", to_bson(other));
                root
            }
        };
        doc.to_writer(dst)
            .map_err(|err| Error::encode(FORMAT_ID, err.to_string()))
    }
}

#[cfg(feature = "bson-encode")]
fn to_bson_doc(entries: &[(DataValue, DataValue)]) -> bson::Document {
    let mut doc = bson::Document::new();
    for (k, v) in entries {
        let key = match k {
            DataValue::String(s) => s.clone(),
            other => util::value_to_string(other),
        };
        doc.insert(key, to_bson(v));
    }
    doc
}

#[cfg(feature = "bson-encode")]
fn to_bson(value: &DataValue) -> bson::Bson {
    match value {
        DataValue::Bool(b) => bson::Bson::Boolean(*b),
        DataValue::Int(i) => {
            if let Ok(v) = i32::try_from(*i) {
                bson::Bson::Int32(v)
            } else if let Ok(v) = i64::try_from(*i) {
                bson::Bson::Int64(v)
            } else {
                bson::Bson::String(i.to_string())
            }
        }
        DataValue::Float(f) => bson::Bson::Double(*f),
        DataValue::String(s) => bson::Bson::String(s.clone()),
        DataValue::Bytes(bytes) => bson::Bson::Binary(bson::Binary {
            subtype: bson::spec::BinarySubtype::Generic,
            bytes: bytes.clone(),
        }),
        DataValue::Array(items) => bson::Bson::Array(items.iter().map(to_bson).collect()),
        DataValue::Map(entries) => bson::Bson::Document(to_bson_doc(entries)),
        _ => bson::Bson::Null,
    }
}
