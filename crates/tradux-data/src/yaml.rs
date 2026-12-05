//! YAML 1.2 codec.
//!
//! Public specification: <https://yaml.org/spec/1.2.2/>
//!
//! Implemented clean-room using `yaml-rust2` (pure Rust, MIT OR Apache-2.0),
//! which preserves mapping insertion order and supports arbitrary YAML keys.

#[cfg(feature = "yaml-encode")]
use std::io;

#[cfg(feature = "yaml-encode")]
use tradux_core::Cost;
#[cfg(any(feature = "yaml-decode", feature = "yaml-encode"))]
use tradux_core::DataValue;
#[cfg(feature = "yaml-decode")]
use tradux_core::Decoder;
#[cfg(feature = "yaml-encode")]
use tradux_core::Encoder;
#[cfg(any(feature = "yaml-decode", feature = "yaml-encode"))]
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
#[cfg(feature = "yaml-encode")]
use tradux_core::Lossiness;
#[cfg(any(feature = "yaml-decode", feature = "yaml-encode"))]
use tradux_core::Media;
use tradux_core::Medium;
#[cfg(feature = "yaml-decode")]
use tradux_core::ReadSeek;
#[cfg(any(feature = "yaml-decode", feature = "yaml-encode"))]
use tradux_core::Result;

#[cfg(any(feature = "yaml-decode", feature = "yaml-encode"))]
use crate::util;

/// Canonical [`FormatId`] for YAML (`"yaml"`).
pub const FORMAT_ID: FormatId = FormatId::new("yaml");

static FORMAT_INFO: FormatInfo = FormatInfo {
    id: FORMAT_ID,
    name: "YAML",
    medium: Medium::Data,
    extensions: &["yaml", "yml"],
    mime_types: &["application/yaml", "text/yaml", "application/x-yaml"],
    lossless: true,
};

/// Static [`FormatInfo`] descriptor for YAML.
#[must_use]
pub fn format_info() -> &'static FormatInfo {
    &FORMAT_INFO
}

/// Decodes YAML 1.2 into [`Media::Data`].
#[cfg(feature = "yaml-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct YamlDecoder;

#[cfg(feature = "yaml-decode")]
impl Decoder for YamlDecoder {
    fn format(&self) -> &FormatInfo {
        format_info()
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let text = util::read_to_utf8(src, FORMAT_ID)?;
        let docs = yaml_rust2::YamlLoader::load_from_str(&text)
            .map_err(|err| Error::decode(FORMAT_ID, err.to_string()))?;
        let value = match docs.len() {
            0 => DataValue::Null,
            1 => {
                let Some(doc) = docs.into_iter().next() else {
                    return Ok(Media::data(DataValue::Null));
                };
                from_yaml(doc)?
            }
            _ => {
                let mut out = Vec::with_capacity(docs.len());
                for doc in docs {
                    out.push(from_yaml(doc)?);
                }
                DataValue::Array(out)
            }
        };
        Ok(Media::data(value))
    }
}

#[cfg(feature = "yaml-decode")]
fn from_yaml(yaml: yaml_rust2::Yaml) -> Result<DataValue> {
    match yaml {
        yaml_rust2::Yaml::Null | yaml_rust2::Yaml::BadValue => Ok(DataValue::Null),
        yaml_rust2::Yaml::Boolean(b) => Ok(DataValue::Bool(b)),
        yaml_rust2::Yaml::Integer(i) => Ok(DataValue::Int(i128::from(i))),
        yaml_rust2::Yaml::Real(s) => {
            let trimmed = s.trim();
            let parsed =
                if trimmed.eq_ignore_ascii_case(".inf") || trimmed.eq_ignore_ascii_case("+.inf") {
                    f64::INFINITY
                } else if trimmed.eq_ignore_ascii_case("-.inf") {
                    f64::NEG_INFINITY
                } else if trimmed.eq_ignore_ascii_case(".nan") {
                    f64::NAN
                } else {
                    trimmed.parse::<f64>().map_err(|err| {
                        Error::decode(FORMAT_ID, format!("invalid YAML float `{s}`: {err}"))
                    })?
                };
            Ok(DataValue::Float(parsed))
        }
        yaml_rust2::Yaml::String(s) => Ok(DataValue::String(s)),
        yaml_rust2::Yaml::Array(arr) => {
            let mut out = Vec::with_capacity(arr.len());
            for item in arr {
                out.push(from_yaml(item)?);
            }
            Ok(DataValue::Array(out))
        }
        yaml_rust2::Yaml::Hash(hash) => {
            let mut entries = Vec::with_capacity(hash.len());
            for (k, v) in hash {
                entries.push((from_yaml(k)?, from_yaml(v)?));
            }
            Ok(DataValue::Map(entries))
        }
        yaml_rust2::Yaml::Alias(_) => Err(Error::decode(
            FORMAT_ID,
            "unresolved YAML alias encountered",
        )),
    }
}

/// Encodes [`Media::Data`] as deterministic YAML 1.2.
#[cfg(feature = "yaml-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct YamlEncoder;

#[cfg(feature = "yaml-encode")]
impl Encoder for YamlEncoder {
    fn format(&self) -> &FormatInfo {
        format_info()
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        let Ok(value) = util::extract_data(media) else {
            return Lossiness::lossless();
        };
        let mut reasons = Vec::new();
        if util::contains_bytes(value) {
            reasons.push("YAML encoder writes raw bytes as integer sequence");
        }
        if util::contains_int_outside_i64(value) {
            reasons.push("YAML integer outside i64 range coerced to string");
        }
        if reasons.is_empty() {
            Lossiness::lossless()
        } else {
            Lossiness::lossy(Cost::LOSSY, reasons)
        }
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let value = util::extract_data(media)?;
        let yaml = to_yaml(value);
        let mut out = String::new();
        {
            let mut emitter = yaml_rust2::YamlEmitter::new(&mut out);
            emitter
                .dump(&yaml)
                .map_err(|err| Error::encode(FORMAT_ID, err.to_string()))?;
        }
        out.push('\n');
        dst.write_all(out.as_bytes())?;
        Ok(())
    }
}

#[cfg(feature = "yaml-encode")]
fn to_yaml(value: &DataValue) -> yaml_rust2::Yaml {
    match value {
        DataValue::Bool(b) => yaml_rust2::Yaml::Boolean(*b),
        DataValue::Int(i) => i64::try_from(*i).map_or_else(
            |_| yaml_rust2::Yaml::String(i.to_string()),
            yaml_rust2::Yaml::Integer,
        ),
        DataValue::Float(f) => {
            let repr = if f.is_nan() {
                ".nan".to_owned()
            } else if *f == f64::INFINITY {
                ".inf".to_owned()
            } else if *f == f64::NEG_INFINITY {
                "-.inf".to_owned()
            } else {
                let s = f.to_string();
                if s.contains('.') || s.contains('e') || s.contains('E') {
                    s
                } else {
                    format!("{s}.0")
                }
            };
            yaml_rust2::Yaml::Real(repr)
        }
        DataValue::String(s) => yaml_rust2::Yaml::String(s.clone()),
        DataValue::Bytes(bytes) => yaml_rust2::Yaml::Array(
            bytes
                .iter()
                .map(|&b| yaml_rust2::Yaml::Integer(i64::from(b)))
                .collect(),
        ),
        DataValue::Array(items) => yaml_rust2::Yaml::Array(items.iter().map(to_yaml).collect()),
        DataValue::Map(entries) => {
            let mut hash = yaml_rust2::yaml::Hash::new();
            for (k, v) in entries {
                hash.insert(to_yaml(k), to_yaml(v));
            }
            yaml_rust2::Yaml::Hash(hash)
        }
        _ => yaml_rust2::Yaml::Null,
    }
}
