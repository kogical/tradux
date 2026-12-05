//! Apple Property List (plist) codec.
//!
//! Public specification:
//! <https://developer.apple.com/library/archive/documentation/General/Reference/InfoPlistKeyReference/Articles/AboutInformationPropertyListFiles.html>
//!
//! Implemented clean-room using the `plist` crate. Decoding accepts both XML
//! and binary property lists; encoding emits deterministic XML property lists.

#[cfg(feature = "plist-encode")]
use std::io;

#[cfg(feature = "plist-encode")]
use tradux_core::Cost;
#[cfg(any(feature = "plist-decode", feature = "plist-encode"))]
use tradux_core::DataValue;
#[cfg(feature = "plist-decode")]
use tradux_core::Decoder;
#[cfg(feature = "plist-encode")]
use tradux_core::Encoder;
#[cfg(any(feature = "plist-decode", feature = "plist-encode"))]
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
#[cfg(feature = "plist-encode")]
use tradux_core::Lossiness;
#[cfg(any(feature = "plist-decode", feature = "plist-encode"))]
use tradux_core::Media;
use tradux_core::Medium;
#[cfg(feature = "plist-decode")]
use tradux_core::ReadSeek;
#[cfg(any(feature = "plist-decode", feature = "plist-encode"))]
use tradux_core::Result;

#[cfg(feature = "plist-encode")]
use crate::util;

/// Canonical [`FormatId`] for Apple Property List (`"plist"`).
pub const FORMAT_ID: FormatId = FormatId::new("plist");

static FORMAT_INFO: FormatInfo = FormatInfo {
    id: FORMAT_ID,
    name: "Property List",
    medium: Medium::Data,
    extensions: &["plist"],
    mime_types: &["application/x-plist", "application/plist"],
    lossless: true,
};

/// Static [`FormatInfo`] descriptor for plist.
#[must_use]
pub fn format_info() -> &'static FormatInfo {
    &FORMAT_INFO
}

/// Decodes XML or binary Apple Property Lists into [`Media::Data`].
#[cfg(feature = "plist-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct PlistDecoder;

#[cfg(feature = "plist-decode")]
impl Decoder for PlistDecoder {
    fn format(&self) -> &FormatInfo {
        format_info()
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let value = plist::Value::from_reader(src)
            .map_err(|err| Error::decode(FORMAT_ID, err.to_string()))?;
        Ok(Media::data(from_plist(value)))
    }
}

#[cfg(feature = "plist-decode")]
fn from_plist(value: plist::Value) -> DataValue {
    match value {
        plist::Value::Boolean(b) => DataValue::Bool(b),
        plist::Value::Integer(i) => i.as_signed().map_or_else(
            || DataValue::Int(i128::from(i.as_unsigned().unwrap_or(0))),
            |v| DataValue::Int(i128::from(v)),
        ),
        plist::Value::Real(f) => DataValue::Float(f),
        plist::Value::String(s) => DataValue::String(s),
        plist::Value::Data(bytes) => DataValue::Bytes(bytes),
        plist::Value::Date(date) => DataValue::String(date.to_xml_format()),
        plist::Value::Uid(uid) => DataValue::Int(i128::from(uid.get())),
        plist::Value::Array(items) => DataValue::Array(items.into_iter().map(from_plist).collect()),
        plist::Value::Dictionary(dict) => DataValue::Map(
            dict.into_iter()
                .map(|(k, v)| (DataValue::String(k), from_plist(v)))
                .collect(),
        ),
        _ => DataValue::Null,
    }
}

/// Encodes [`Media::Data`] as a deterministic XML Apple Property List.
#[cfg(feature = "plist-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct PlistEncoder;

#[cfg(feature = "plist-encode")]
impl Encoder for PlistEncoder {
    fn format(&self) -> &FormatInfo {
        format_info()
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        let Ok(value) = util::extract_data(media) else {
            return Lossiness::lossless();
        };
        let mut reasons = Vec::new();
        if util::contains_null(value) {
            reasons.push("plist has no null type; null values encoded as empty string");
        }
        if util::contains_non_string_key(value) {
            reasons.push("plist dictionary keys must be strings; non-string keys coerced");
        }
        if util::contains_int_outside_i64_u64(value) {
            reasons.push("plist integer outside i64/u64 range coerced to string");
        }
        if reasons.is_empty() {
            Lossiness::lossless()
        } else {
            Lossiness::lossy(Cost::LOSSY, reasons)
        }
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let value = util::extract_data(media)?;
        let plist_val = to_plist(value);
        plist_val
            .to_writer_xml(dst)
            .map_err(|err| Error::encode(FORMAT_ID, err.to_string()))
    }
}

#[cfg(feature = "plist-encode")]
fn to_plist(value: &DataValue) -> plist::Value {
    match value {
        DataValue::Bool(b) => plist::Value::Boolean(*b),
        DataValue::Int(i) => {
            if let Ok(v) = i64::try_from(*i) {
                plist::Value::Integer(plist::Integer::from(v))
            } else if let Ok(v) = u64::try_from(*i) {
                plist::Value::Integer(plist::Integer::from(v))
            } else {
                plist::Value::String(i.to_string())
            }
        }
        DataValue::Float(f) => plist::Value::Real(*f),
        DataValue::String(s) => plist::Value::String(s.clone()),
        DataValue::Bytes(bytes) => plist::Value::Data(bytes.clone()),
        DataValue::Array(items) => plist::Value::Array(items.iter().map(to_plist).collect()),
        DataValue::Map(entries) => {
            let mut dict = plist::Dictionary::new();
            for (k, v) in entries {
                let key = match k {
                    DataValue::String(s) => s.clone(),
                    other => util::value_to_string(other),
                };
                dict.insert(key, to_plist(v));
            }
            plist::Value::Dictionary(dict)
        }
        _ => plist::Value::String(String::new()),
    }
}
