//! `MessagePack` codec.
//!
//! Public specification: <https://github.com/msgpack/msgpack/blob/master/spec.md>
//!
//! Implemented clean-room using `rmp-serde` with custom `serde` wrappers so
//! binary byte arrays, insertion-ordered maps, and arbitrary map keys are
//! preserved faithfully.

#[cfg(feature = "msgpack-decode")]
use std::fmt;
#[cfg(feature = "msgpack-encode")]
use std::io;

#[cfg(feature = "msgpack-decode")]
use serde::Deserialize;
#[cfg(feature = "msgpack-decode")]
use serde::Deserializer;
#[cfg(feature = "msgpack-encode")]
use serde::Serialize;
#[cfg(feature = "msgpack-encode")]
use serde::Serializer;
#[cfg(feature = "msgpack-decode")]
use serde::de;
#[cfg(feature = "msgpack-encode")]
use serde::ser::SerializeMap as _;
#[cfg(feature = "msgpack-encode")]
use serde::ser::SerializeSeq as _;
#[cfg(feature = "msgpack-encode")]
use tradux_core::Cost;
#[cfg(any(feature = "msgpack-decode", feature = "msgpack-encode"))]
use tradux_core::DataValue;
#[cfg(feature = "msgpack-decode")]
use tradux_core::Decoder;
#[cfg(feature = "msgpack-encode")]
use tradux_core::Encoder;
#[cfg(any(feature = "msgpack-decode", feature = "msgpack-encode"))]
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
#[cfg(feature = "msgpack-encode")]
use tradux_core::Lossiness;
#[cfg(any(feature = "msgpack-decode", feature = "msgpack-encode"))]
use tradux_core::Media;
use tradux_core::Medium;
#[cfg(feature = "msgpack-decode")]
use tradux_core::ReadSeek;
#[cfg(any(feature = "msgpack-decode", feature = "msgpack-encode"))]
use tradux_core::Result;

#[cfg(feature = "msgpack-encode")]
use crate::util;

/// Canonical [`FormatId`] for `MessagePack` (`"msgpack"`).
pub const FORMAT_ID: FormatId = FormatId::new("msgpack");

static FORMAT_INFO: FormatInfo = FormatInfo {
    id: FORMAT_ID,
    name: "MessagePack",
    medium: Medium::Data,
    extensions: &["msgpack", "mpk"],
    mime_types: &[
        "application/vnd.msgpack",
        "application/msgpack",
        "application/x-msgpack",
    ],
    lossless: true,
};

/// Static [`FormatInfo`] descriptor for `MessagePack`.
#[must_use]
pub fn format_info() -> &'static FormatInfo {
    &FORMAT_INFO
}

/// Decodes `MessagePack` into [`Media::Data`].
#[cfg(feature = "msgpack-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct MsgpackDecoder;

#[cfg(feature = "msgpack-decode")]
impl Decoder for MsgpackDecoder {
    fn format(&self) -> &FormatInfo {
        format_info()
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let decoded: MsgpackValue =
            rmp_serde::from_read(src).map_err(|err| Error::decode(FORMAT_ID, err.to_string()))?;
        Ok(Media::data(decoded.0))
    }
}

#[cfg(feature = "msgpack-decode")]
struct MsgpackValue(DataValue);

#[cfg(feature = "msgpack-decode")]
impl<'de> Deserialize<'de> for MsgpackValue {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct ValueVisitor;

        impl<'de> de::Visitor<'de> for ValueVisitor {
            type Value = MsgpackValue;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("any valid MessagePack value")
            }

            fn visit_bool<E>(self, v: bool) -> std::result::Result<Self::Value, E> {
                Ok(MsgpackValue(DataValue::Bool(v)))
            }

            fn visit_i64<E>(self, v: i64) -> std::result::Result<Self::Value, E> {
                Ok(MsgpackValue(DataValue::Int(i128::from(v))))
            }

            fn visit_u64<E>(self, v: u64) -> std::result::Result<Self::Value, E> {
                Ok(MsgpackValue(DataValue::Int(i128::from(v))))
            }

            fn visit_f64<E>(self, v: f64) -> std::result::Result<Self::Value, E> {
                Ok(MsgpackValue(DataValue::Float(v)))
            }

            fn visit_str<E>(self, v: &str) -> std::result::Result<Self::Value, E> {
                Ok(MsgpackValue(DataValue::String(v.to_owned())))
            }

            fn visit_string<E>(self, v: String) -> std::result::Result<Self::Value, E> {
                Ok(MsgpackValue(DataValue::String(v)))
            }

            fn visit_bytes<E>(self, v: &[u8]) -> std::result::Result<Self::Value, E> {
                Ok(MsgpackValue(DataValue::Bytes(v.to_vec())))
            }

            fn visit_byte_buf<E>(self, v: Vec<u8>) -> std::result::Result<Self::Value, E> {
                Ok(MsgpackValue(DataValue::Bytes(v)))
            }

            fn visit_none<E>(self) -> std::result::Result<Self::Value, E> {
                Ok(MsgpackValue(DataValue::Null))
            }

            fn visit_unit<E>(self) -> std::result::Result<Self::Value, E> {
                Ok(MsgpackValue(DataValue::Null))
            }

            fn visit_some<D>(self, deserializer: D) -> std::result::Result<Self::Value, D::Error>
            where
                D: Deserializer<'de>,
            {
                MsgpackValue::deserialize(deserializer)
            }

            fn visit_seq<A>(self, mut seq: A) -> std::result::Result<Self::Value, A::Error>
            where
                A: de::SeqAccess<'de>,
            {
                let mut items = Vec::with_capacity(seq.size_hint().unwrap_or(0));
                while let Some(elem) = seq.next_element::<MsgpackValue>()? {
                    items.push(elem.0);
                }
                Ok(MsgpackValue(DataValue::Array(items)))
            }

            fn visit_map<A>(self, mut map: A) -> std::result::Result<Self::Value, A::Error>
            where
                A: de::MapAccess<'de>,
            {
                let mut entries = Vec::with_capacity(map.size_hint().unwrap_or(0));
                while let Some((k, v)) = map.next_entry::<MsgpackValue, MsgpackValue>()? {
                    entries.push((k.0, v.0));
                }
                Ok(MsgpackValue(DataValue::Map(entries)))
            }
        }

        deserializer.deserialize_any(ValueVisitor)
    }
}

/// Encodes [`Media::Data`] as `MessagePack`.
#[cfg(feature = "msgpack-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct MsgpackEncoder;

#[cfg(feature = "msgpack-encode")]
impl Encoder for MsgpackEncoder {
    fn format(&self) -> &FormatInfo {
        format_info()
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        let Ok(value) = util::extract_data(media) else {
            return Lossiness::lossless();
        };
        if util::contains_int_outside_i64_u64(value) {
            Lossiness::lossy(
                Cost::LOSSY,
                vec!["MessagePack integer outside i64/u64 range coerced to string"],
            )
        } else {
            Lossiness::lossless()
        }
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let value = util::extract_data(media)?;
        rmp_serde::encode::write(dst, &MsgpackRef(value))
            .map_err(|err| Error::encode(FORMAT_ID, err.to_string()))
    }
}

#[cfg(feature = "msgpack-encode")]
struct MsgpackRef<'a>(&'a DataValue);

#[cfg(feature = "msgpack-encode")]
impl Serialize for MsgpackRef<'_> {
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self.0 {
            DataValue::Bool(b) => serializer.serialize_bool(*b),
            DataValue::Int(i) => {
                if let Ok(v) = i64::try_from(*i) {
                    serializer.serialize_i64(v)
                } else if let Ok(v) = u64::try_from(*i) {
                    serializer.serialize_u64(v)
                } else {
                    serializer.serialize_str(&i.to_string())
                }
            }
            DataValue::Float(f) => serializer.serialize_f64(*f),
            DataValue::String(s) => serializer.serialize_str(s),
            DataValue::Bytes(bytes) => serializer.serialize_bytes(bytes),
            DataValue::Array(items) => {
                let mut seq = serializer.serialize_seq(Some(items.len()))?;
                for item in items {
                    seq.serialize_element(&MsgpackRef(item))?;
                }
                seq.end()
            }
            DataValue::Map(entries) => {
                let mut map = serializer.serialize_map(Some(entries.len()))?;
                for (k, v) in entries {
                    map.serialize_entry(&MsgpackRef(k), &MsgpackRef(v))?;
                }
                map.end()
            }
            _ => serializer.serialize_unit(),
        }
    }
}
