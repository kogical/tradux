//! Minecraft Named Binary Tag (NBT) codec.
//!
//! Public specification: <https://minecraft.wiki/w/NBT_format>
//!
//! Implemented clean-room using `fastnbt` with order-preserving `serde`
//! wrappers so compound key order is preserved deterministically across
//! conversions. NBT requires a root compound, has no distinct boolean or null
//! tag, and requires homogeneous list elements; all such coercions are
//! explicitly reported by [`NbtEncoder::lossiness`].

#[cfg(feature = "nbt-decode")]
use std::fmt;
#[cfg(feature = "nbt-encode")]
use std::io;

#[cfg(feature = "nbt-decode")]
use serde::Deserialize;
#[cfg(feature = "nbt-decode")]
use serde::Deserializer;
#[cfg(feature = "nbt-encode")]
use serde::Serialize;
#[cfg(feature = "nbt-encode")]
use serde::Serializer;
#[cfg(feature = "nbt-decode")]
use serde::de;
#[cfg(feature = "nbt-encode")]
use serde::ser::SerializeMap as _;
#[cfg(feature = "nbt-encode")]
use serde::ser::SerializeSeq as _;
#[cfg(feature = "nbt-encode")]
use tradux_core::Cost;
#[cfg(any(feature = "nbt-decode", feature = "nbt-encode"))]
use tradux_core::DataValue;
#[cfg(feature = "nbt-decode")]
use tradux_core::Decoder;
#[cfg(feature = "nbt-encode")]
use tradux_core::Encoder;
#[cfg(any(feature = "nbt-decode", feature = "nbt-encode"))]
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
#[cfg(feature = "nbt-encode")]
use tradux_core::Lossiness;
#[cfg(any(feature = "nbt-decode", feature = "nbt-encode"))]
use tradux_core::Media;
use tradux_core::Medium;
#[cfg(feature = "nbt-decode")]
use tradux_core::ReadSeek;
#[cfg(any(feature = "nbt-decode", feature = "nbt-encode"))]
use tradux_core::Result;

#[cfg(feature = "nbt-encode")]
use crate::util;

/// Canonical [`FormatId`] for Minecraft NBT (`"nbt"`).
pub const FORMAT_ID: FormatId = FormatId::new("nbt");

static FORMAT_INFO: FormatInfo = FormatInfo {
    id: FORMAT_ID,
    name: "NBT",
    medium: Medium::Data,
    extensions: &["nbt"],
    mime_types: &["application/x-minecraft-nbt"],
    lossless: true,
};

/// Static [`FormatInfo`] descriptor for NBT.
#[must_use]
pub fn format_info() -> &'static FormatInfo {
    &FORMAT_INFO
}

/// Decodes uncompressed NBT into [`Media::Data`].
#[cfg(feature = "nbt-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct NbtDecoder;

#[cfg(feature = "nbt-decode")]
impl Decoder for NbtDecoder {
    fn format(&self) -> &FormatInfo {
        format_info()
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let decoded: NbtValue =
            fastnbt::from_reader(src).map_err(|err| Error::decode(FORMAT_ID, err.to_string()))?;
        Ok(Media::data(decoded.0))
    }
}

#[cfg(feature = "nbt-decode")]
struct NbtValue(DataValue);

#[cfg(feature = "nbt-decode")]
impl<'de> Deserialize<'de> for NbtValue {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct NbtVisitor;

        impl<'de> de::Visitor<'de> for NbtVisitor {
            type Value = NbtValue;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("any valid NBT value")
            }

            fn visit_bool<E>(self, v: bool) -> std::result::Result<Self::Value, E> {
                Ok(NbtValue(DataValue::Bool(v)))
            }

            fn visit_i8<E>(self, v: i8) -> std::result::Result<Self::Value, E> {
                Ok(NbtValue(DataValue::Int(i128::from(v))))
            }

            fn visit_i16<E>(self, v: i16) -> std::result::Result<Self::Value, E> {
                Ok(NbtValue(DataValue::Int(i128::from(v))))
            }

            fn visit_i32<E>(self, v: i32) -> std::result::Result<Self::Value, E> {
                Ok(NbtValue(DataValue::Int(i128::from(v))))
            }

            fn visit_i64<E>(self, v: i64) -> std::result::Result<Self::Value, E> {
                Ok(NbtValue(DataValue::Int(i128::from(v))))
            }

            fn visit_u8<E>(self, v: u8) -> std::result::Result<Self::Value, E> {
                Ok(NbtValue(DataValue::Int(i128::from(v))))
            }

            fn visit_u16<E>(self, v: u16) -> std::result::Result<Self::Value, E> {
                Ok(NbtValue(DataValue::Int(i128::from(v))))
            }

            fn visit_u32<E>(self, v: u32) -> std::result::Result<Self::Value, E> {
                Ok(NbtValue(DataValue::Int(i128::from(v))))
            }

            fn visit_u64<E>(self, v: u64) -> std::result::Result<Self::Value, E> {
                Ok(NbtValue(DataValue::Int(i128::from(v))))
            }

            fn visit_f32<E>(self, v: f32) -> std::result::Result<Self::Value, E> {
                Ok(NbtValue(DataValue::Float(f64::from(v))))
            }

            fn visit_f64<E>(self, v: f64) -> std::result::Result<Self::Value, E> {
                Ok(NbtValue(DataValue::Float(v)))
            }

            fn visit_str<E>(self, v: &str) -> std::result::Result<Self::Value, E> {
                Ok(NbtValue(DataValue::String(v.to_owned())))
            }

            fn visit_string<E>(self, v: String) -> std::result::Result<Self::Value, E> {
                Ok(NbtValue(DataValue::String(v)))
            }

            fn visit_bytes<E>(self, v: &[u8]) -> std::result::Result<Self::Value, E> {
                Ok(NbtValue(DataValue::Bytes(v.to_vec())))
            }

            fn visit_byte_buf<E>(self, v: Vec<u8>) -> std::result::Result<Self::Value, E> {
                Ok(NbtValue(DataValue::Bytes(v)))
            }

            fn visit_unit<E>(self) -> std::result::Result<Self::Value, E> {
                Ok(NbtValue(DataValue::Null))
            }

            fn visit_seq<A>(self, mut seq: A) -> std::result::Result<Self::Value, A::Error>
            where
                A: de::SeqAccess<'de>,
            {
                let mut items = Vec::with_capacity(seq.size_hint().unwrap_or(0));
                while let Some(elem) = seq.next_element::<NbtValue>()? {
                    items.push(elem.0);
                }
                Ok(NbtValue(DataValue::Array(items)))
            }

            fn visit_map<A>(self, mut map: A) -> std::result::Result<Self::Value, A::Error>
            where
                A: de::MapAccess<'de>,
            {
                let mut entries = Vec::with_capacity(map.size_hint().unwrap_or(0));
                while let Some((k, v)) = map.next_entry::<String, NbtValue>()? {
                    entries.push((DataValue::String(k), v.0));
                }
                Ok(NbtValue(DataValue::Map(entries)))
            }
        }

        deserializer.deserialize_any(NbtVisitor)
    }
}

/// Encodes [`Media::Data`] as uncompressed NBT.
#[cfg(feature = "nbt-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct NbtEncoder;

#[cfg(feature = "nbt-encode")]
impl Encoder for NbtEncoder {
    fn format(&self) -> &FormatInfo {
        format_info()
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        let Ok(value) = util::extract_data(media) else {
            return Lossiness::lossless();
        };
        let mut reasons = Vec::new();
        if !matches!(value, DataValue::Map(_)) {
            reasons.push("NBT requires a root compound; wrapped non-map root");
        }
        if util::contains_null(value) {
            reasons.push("NBT has no null tag; null values encoded as empty string");
        }
        if util::contains_bool(value) {
            reasons.push("NBT encodes booleans as 8-bit integers");
        }
        if util::contains_non_string_key(value) {
            reasons.push("NBT compound keys must be strings; non-string keys coerced");
        }
        if util::contains_int_outside_i64(value) {
            reasons.push("NBT integer outside i64 range coerced to string");
        }
        if contains_heterogeneous_array(value) {
            reasons.push("NBT lists must be homogeneous; wrapped mixed-type elements");
        }
        if reasons.is_empty() {
            Lossiness::lossless()
        } else {
            Lossiness::lossy(Cost::LOSSY, reasons)
        }
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let value = util::extract_data(media)?;
        match value {
            DataValue::Map(_) => fastnbt::to_writer(dst, &NbtRef(value))
                .map_err(|err| Error::encode(FORMAT_ID, err.to_string())),
            other => {
                let wrapped =
                    DataValue::Map(vec![(DataValue::String("root".to_owned()), other.clone())]);
                fastnbt::to_writer(dst, &NbtRef(&wrapped))
                    .map_err(|err| Error::encode(FORMAT_ID, err.to_string()))
            }
        }
    }
}

#[cfg(feature = "nbt-encode")]
#[derive(PartialEq, Eq)]
enum NbtTagKind {
    Byte,
    Long,
    Double,
    String,
    ByteArray,
    List,
    Compound,
}

#[cfg(feature = "nbt-encode")]
fn nbt_tag_kind(value: &DataValue) -> NbtTagKind {
    match value {
        DataValue::Bool(_) => NbtTagKind::Byte,
        DataValue::Int(i) => {
            if i64::try_from(*i).is_ok() {
                NbtTagKind::Long
            } else {
                NbtTagKind::String
            }
        }
        DataValue::Float(_) => NbtTagKind::Double,
        DataValue::Bytes(_) => NbtTagKind::ByteArray,
        DataValue::Array(_) => NbtTagKind::List,
        DataValue::Map(_) => NbtTagKind::Compound,
        _ => NbtTagKind::String,
    }
}

#[cfg(feature = "nbt-encode")]
fn is_heterogeneous_slice(items: &[DataValue]) -> bool {
    let Some(first) = items.first() else {
        return false;
    };
    let kind = nbt_tag_kind(first);
    items[1..].iter().any(|item| nbt_tag_kind(item) != kind)
}

#[cfg(feature = "nbt-encode")]
fn contains_heterogeneous_array(value: &DataValue) -> bool {
    match value {
        DataValue::Array(items) => {
            is_heterogeneous_slice(items) || items.iter().any(contains_heterogeneous_array)
        }
        DataValue::Map(entries) => entries.iter().any(|(_, v)| contains_heterogeneous_array(v)),
        _ => false,
    }
}

#[cfg(feature = "nbt-encode")]
struct NbtRef<'a>(&'a DataValue);

#[cfg(feature = "nbt-encode")]
struct NbtWrappedElem<'a>(&'a DataValue);

#[cfg(feature = "nbt-encode")]
impl Serialize for NbtWrappedElem<'_> {
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut map = serializer.serialize_map(Some(1))?;
        map.serialize_entry("value", &NbtRef(self.0))?;
        map.end()
    }
}

#[cfg(feature = "nbt-encode")]
impl Serialize for NbtRef<'_> {
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self.0 {
            DataValue::Bool(b) => serializer.serialize_i8(i8::from(*b)),
            DataValue::Int(i) => {
                if let Ok(v) = i64::try_from(*i) {
                    serializer.serialize_i64(v)
                } else {
                    serializer.serialize_str(&i.to_string())
                }
            }
            DataValue::Float(f) => serializer.serialize_f64(*f),
            DataValue::String(s) => serializer.serialize_str(s),
            DataValue::Bytes(bytes) => {
                let signed: Vec<i8> = bytes.iter().map(|&b| b.cast_signed()).collect();
                fastnbt::ByteArray::new(signed).serialize(serializer)
            }
            DataValue::Array(items) => {
                if is_heterogeneous_slice(items) {
                    let mut seq = serializer.serialize_seq(Some(items.len()))?;
                    for item in items {
                        seq.serialize_element(&NbtWrappedElem(item))?;
                    }
                    seq.end()
                } else {
                    let mut seq = serializer.serialize_seq(Some(items.len()))?;
                    for item in items {
                        seq.serialize_element(&NbtRef(item))?;
                    }
                    seq.end()
                }
            }
            DataValue::Map(entries) => {
                let mut map = serializer.serialize_map(Some(entries.len()))?;
                for (k, v) in entries {
                    let key = match k {
                        DataValue::String(s) => s.clone(),
                        other => util::value_to_string(other),
                    };
                    map.serialize_entry(&key, &NbtRef(v))?;
                }
                map.end()
            }
            _ => serializer.serialize_str(""),
        }
    }
}
