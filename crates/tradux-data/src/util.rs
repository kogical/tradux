//! Shared helpers for structured data codecs.

#[cfg(any(
    feature = "json-encode",
    feature = "yaml-encode",
    feature = "toml-encode",
    feature = "bson-encode",
    feature = "cbor-encode",
    feature = "msgpack-encode",
    feature = "csv-encode",
    feature = "plist-encode",
    feature = "nbt-encode",
))]
use tradux_core::DataValue;
#[cfg(any(
    feature = "json-encode",
    feature = "yaml-encode",
    feature = "toml-encode",
    feature = "bson-encode",
    feature = "cbor-encode",
    feature = "msgpack-encode",
    feature = "csv-encode",
    feature = "plist-encode",
    feature = "nbt-encode",
    feature = "yaml-decode",
    feature = "toml-decode",
))]
use tradux_core::Error;
#[cfg(any(feature = "yaml-decode", feature = "toml-decode",))]
use tradux_core::FormatId;
#[cfg(any(
    feature = "json-encode",
    feature = "yaml-encode",
    feature = "toml-encode",
    feature = "bson-encode",
    feature = "cbor-encode",
    feature = "msgpack-encode",
    feature = "csv-encode",
    feature = "plist-encode",
    feature = "nbt-encode",
))]
use tradux_core::Media;
#[cfg(any(
    feature = "json-encode",
    feature = "yaml-encode",
    feature = "toml-encode",
    feature = "bson-encode",
    feature = "cbor-encode",
    feature = "msgpack-encode",
    feature = "csv-encode",
    feature = "plist-encode",
    feature = "nbt-encode",
))]
use tradux_core::Medium;
#[cfg(any(feature = "yaml-decode", feature = "toml-decode",))]
use tradux_core::ReadSeek;
#[cfg(any(
    feature = "json-encode",
    feature = "yaml-encode",
    feature = "toml-encode",
    feature = "bson-encode",
    feature = "cbor-encode",
    feature = "msgpack-encode",
    feature = "csv-encode",
    feature = "plist-encode",
    feature = "nbt-encode",
    feature = "yaml-decode",
    feature = "toml-decode",
))]
use tradux_core::Result;

/// Extract the [`DataValue`] from [`Media::Data`], or return
/// [`Error::IncompatibleMedium`].
#[cfg(any(
    feature = "json-encode",
    feature = "yaml-encode",
    feature = "toml-encode",
    feature = "bson-encode",
    feature = "cbor-encode",
    feature = "msgpack-encode",
    feature = "csv-encode",
    feature = "plist-encode",
    feature = "nbt-encode",
))]
pub(crate) fn extract_data(media: &Media) -> Result<&DataValue> {
    match media {
        Media::Data { value, .. } => Ok(value),
        other => Err(Error::IncompatibleMedium {
            expected: Medium::Data,
            actual: other.medium(),
        }),
    }
}

/// Read all bytes from `src` and decode as UTF-8, mapping invalid UTF-8 to
/// [`tradux_core::Error::Decode`].
#[cfg(any(feature = "yaml-decode", feature = "toml-decode"))]
pub(crate) fn read_to_utf8(src: &mut dyn ReadSeek, format: FormatId) -> Result<String> {
    let mut bytes = Vec::new();
    src.read_to_end(&mut bytes)?;
    String::from_utf8(bytes).map_err(|err| Error::decode(format, format!("invalid UTF-8: {err}")))
}

/// Convert any [`DataValue`] into a deterministic string representation,
/// suitable for formats that require string map keys or string cells.
#[cfg(any(
    feature = "json-encode",
    feature = "toml-encode",
    feature = "bson-encode",
    feature = "csv-encode",
    feature = "plist-encode",
    feature = "nbt-encode",
))]
pub(crate) fn value_to_string(value: &DataValue) -> String {
    match value {
        DataValue::Bool(b) => b.to_string(),
        DataValue::Int(i) => i.to_string(),
        DataValue::Float(f) => f.to_string(),
        DataValue::String(s) => s.clone(),
        DataValue::Bytes(bytes) => {
            let mut out = String::with_capacity(bytes.len() * 2);
            for byte in bytes {
                use std::fmt::Write as _;
                let _ = write!(out, "{byte:02x}");
            }
            out
        }
        DataValue::Array(items) => {
            let parts: Vec<String> = items.iter().map(value_to_string).collect();
            format!("[{}]", parts.join(","))
        }
        DataValue::Map(entries) => {
            let parts: Vec<String> = entries
                .iter()
                .map(|(k, v)| format!("{}:{}", value_to_string(k), value_to_string(v)))
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        _ => String::new(),
    }
}

#[cfg(any(
    feature = "toml-encode",
    feature = "plist-encode",
    feature = "nbt-encode",
))]
pub(crate) fn contains_null(value: &DataValue) -> bool {
    match value {
        DataValue::Null => true,
        DataValue::Array(items) => items.iter().any(contains_null),
        DataValue::Map(entries) => entries
            .iter()
            .any(|(k, v)| contains_null(k) || contains_null(v)),
        _ => false,
    }
}

#[cfg(feature = "nbt-encode")]
pub(crate) fn contains_bool(value: &DataValue) -> bool {
    match value {
        DataValue::Bool(_) => true,
        DataValue::Array(items) => items.iter().any(contains_bool),
        DataValue::Map(entries) => entries
            .iter()
            .any(|(k, v)| contains_bool(k) || contains_bool(v)),
        _ => false,
    }
}

#[cfg(any(
    feature = "json-encode",
    feature = "yaml-encode",
    feature = "toml-encode",
))]
pub(crate) fn contains_bytes(value: &DataValue) -> bool {
    match value {
        DataValue::Bytes(_) => true,
        DataValue::Array(items) => items.iter().any(contains_bytes),
        DataValue::Map(entries) => entries
            .iter()
            .any(|(k, v)| contains_bytes(k) || contains_bytes(v)),
        _ => false,
    }
}

#[cfg(any(
    feature = "json-encode",
    feature = "toml-encode",
    feature = "bson-encode",
    feature = "plist-encode",
    feature = "nbt-encode",
))]
pub(crate) fn contains_non_string_key(value: &DataValue) -> bool {
    match value {
        DataValue::Array(items) => items.iter().any(contains_non_string_key),
        DataValue::Map(entries) => entries.iter().any(|(k, v)| {
            !matches!(k, DataValue::String(_))
                || contains_non_string_key(k)
                || contains_non_string_key(v)
        }),
        _ => false,
    }
}

#[cfg(feature = "json-encode")]
pub(crate) fn contains_non_finite_float(value: &DataValue) -> bool {
    match value {
        DataValue::Float(f) => !f.is_finite(),
        DataValue::Array(items) => items.iter().any(contains_non_finite_float),
        DataValue::Map(entries) => entries
            .iter()
            .any(|(k, v)| contains_non_finite_float(k) || contains_non_finite_float(v)),
        _ => false,
    }
}

#[cfg(any(
    feature = "yaml-encode",
    feature = "toml-encode",
    feature = "bson-encode",
    feature = "nbt-encode",
))]
pub(crate) fn contains_int_outside_i64(value: &DataValue) -> bool {
    match value {
        DataValue::Int(i) => i64::try_from(*i).is_err(),
        DataValue::Array(items) => items.iter().any(contains_int_outside_i64),
        DataValue::Map(entries) => entries
            .iter()
            .any(|(k, v)| contains_int_outside_i64(k) || contains_int_outside_i64(v)),
        _ => false,
    }
}

#[cfg(any(
    feature = "json-encode",
    feature = "msgpack-encode",
    feature = "plist-encode",
))]
pub(crate) fn contains_int_outside_i64_u64(value: &DataValue) -> bool {
    match value {
        DataValue::Int(i) => i64::try_from(*i).is_err() && u64::try_from(*i).is_err(),
        DataValue::Array(items) => items.iter().any(contains_int_outside_i64_u64),
        DataValue::Map(entries) => entries
            .iter()
            .any(|(k, v)| contains_int_outside_i64_u64(k) || contains_int_outside_i64_u64(v)),
        _ => false,
    }
}
