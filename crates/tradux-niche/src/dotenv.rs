//! Dotenv `.env` configuration codec (`dotenv`).
//!
//! Decodes `.env` environment files into [`tradux_core::Media::Data`] and
//! encodes [`tradux_core::Media::Data`] back into `.env` `KEY=VALUE` lines.
//!
//! # Specification
//!
//! Implemented clean-room from the public `.env` file format specification:
//! <https://dotenvx.com/docs/env-file>

use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Medium;

/// Static format descriptor for `.env` dotenv files.
pub static FORMAT_INFO: FormatInfo = FormatInfo {
    id: FormatId::new("dotenv"),
    name: "Dotenv",
    medium: Medium::Data,
    extensions: &["env"],
    mime_types: &["text/plain"],
    lossless: false,
};

#[cfg(feature = "dotenv-decode")]
mod decode {
    use tradux_core::DataValue;
    use tradux_core::Decoder;
    use tradux_core::Error;
    use tradux_core::FormatId;
    use tradux_core::FormatInfo;
    use tradux_core::Media;
    use tradux_core::ReadSeek;
    use tradux_core::Result;

    use super::FORMAT_INFO;
    use crate::util::read_utf8;

    /// Decoder for `.env` dotenv files.
    #[derive(Debug, Default, Clone, Copy)]
    pub struct DotenvDecoder;

    impl DotenvDecoder {
        /// Construct a new [`DotenvDecoder`].
        #[must_use]
        pub const fn new() -> Self {
            Self
        }
    }

    impl Decoder for DotenvDecoder {
        fn format(&self) -> &FormatInfo {
            &FORMAT_INFO
        }

        fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
            let text = read_utf8(src, "dotenv")?;
            let value = parse_dotenv(&text)?;
            Ok(Media::data(value))
        }
    }

    fn parse_dotenv(input: &str) -> Result<DataValue> {
        let mut entries: Vec<(DataValue, DataValue)> = Vec::new();

        for (line_idx, raw_line) in input.lines().enumerate() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let body = line
                .strip_prefix("export ")
                .or_else(|| line.strip_prefix("export\t"))
                .map_or(line, str::trim_start);

            let Some(eq) = body.find('=') else {
                return Err(Error::decode(
                    FormatId::new("dotenv"),
                    format!("line {}: expected KEY=VALUE assignment", line_idx + 1),
                ));
            };
            let key = body[..eq].trim();
            if key.is_empty() {
                return Err(Error::decode(
                    FormatId::new("dotenv"),
                    format!("line {}: empty variable name", line_idx + 1),
                ));
            }
            let raw_val = body[eq + 1..].trim_start();
            let val = parse_env_value(raw_val, line_idx + 1)?;

            let k = DataValue::String(key.to_owned());
            let v = DataValue::String(val);
            if let Some((_, existing)) = entries.iter_mut().find(|(ek, _)| *ek == k) {
                *existing = v;
            } else {
                entries.push((k, v));
            }
        }

        Ok(DataValue::Map(entries))
    }

    fn parse_env_value(raw: &str, line_num: usize) -> Result<String> {
        if let Some(rest) = raw.strip_prefix('"') {
            let mut out = String::new();
            let mut chars = rest.chars();
            let mut closed = false;
            while let Some(c) = chars.next() {
                match c {
                    '"' => {
                        closed = true;
                        break;
                    }
                    '\\' => match chars.next() {
                        Some('n') => out.push('\n'),
                        Some('r') => out.push('\r'),
                        Some('t') => out.push('\t'),
                        Some('"') => out.push('"'),
                        Some('\\') => out.push('\\'),
                        Some(other) => {
                            out.push('\\');
                            out.push(other);
                        }
                        None => {
                            return Err(Error::decode(
                                FormatId::new("dotenv"),
                                format!(
                                    "line {line_num}: trailing backslash in double-quoted value"
                                ),
                            ));
                        }
                    },
                    other => out.push(other),
                }
            }
            if !closed {
                return Err(Error::decode(
                    FormatId::new("dotenv"),
                    format!("line {line_num}: unterminated double-quoted value"),
                ));
            }
            return Ok(out);
        }

        if let Some(rest) = raw.strip_prefix('\'') {
            let Some(end) = rest.find('\'') else {
                return Err(Error::decode(
                    FormatId::new("dotenv"),
                    format!("line {line_num}: unterminated single-quoted value"),
                ));
            };
            return Ok(rest[..end].to_owned());
        }

        // Unquoted value: strip inline comment preceded by whitespace.
        let mut end = raw.len();
        let bytes = raw.as_bytes();
        for i in 1..bytes.len() {
            if bytes[i] == b'#' && bytes[i - 1].is_ascii_whitespace() {
                end = i;
                break;
            }
        }
        Ok(raw[..end].trim_end().to_owned())
    }
}

#[cfg(feature = "dotenv-encode")]
mod encode {
    use std::fmt::Write as _;
    use std::io;

    use tradux_core::Cost;
    use tradux_core::DataValue;
    use tradux_core::Encoder;
    use tradux_core::Error;
    use tradux_core::FormatInfo;
    use tradux_core::Lossiness;
    use tradux_core::Media;
    use tradux_core::Medium;
    use tradux_core::Result;

    use super::FORMAT_INFO;
    use crate::util::stringify_scalar;

    /// Encoder for `.env` dotenv files.
    #[derive(Debug, Default, Clone, Copy)]
    pub struct DotenvEncoder;

    impl DotenvEncoder {
        /// Construct a new [`DotenvEncoder`].
        #[must_use]
        pub const fn new() -> Self {
            Self
        }
    }

    impl Encoder for DotenvEncoder {
        fn format(&self) -> &FormatInfo {
            &FORMAT_INFO
        }

        fn lossiness(&self, media: &Media) -> Lossiness {
            let Media::Data { value, metadata } = media else {
                return Lossiness::lossy(Cost::LOSSY, vec!["incompatible medium"]);
            };
            let mut reasons = Vec::new();
            if !metadata.is_empty() {
                reasons.push("dotenv does not store side-bag metadata");
            }
            inspect_lossiness(value, &mut reasons);
            if reasons.is_empty() {
                Lossiness::lossless()
            } else {
                Lossiness::lossy(Cost::LOSSY, reasons)
            }
        }

        fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
            let Media::Data { value, .. } = media else {
                return Err(Error::IncompatibleMedium {
                    expected: Medium::Data,
                    actual: media.medium(),
                });
            };
            let text = encode_dotenv(value);
            dst.write_all(text.as_bytes())?;
            Ok(())
        }
    }

    fn is_valid_env_key(k: &str) -> bool {
        !k.is_empty()
            && k.trim() == k
            && !k.starts_with('#')
            && !k.starts_with("export ")
            && !k.starts_with("export\t")
            && !k.contains(['=', '\n', '\r'])
    }

    fn inspect_lossiness(value: &DataValue, reasons: &mut Vec<&'static str>) {
        let DataValue::Map(entries) = value else {
            reasons.push("dotenv requires a flat string key-value map");
            return;
        };
        let mut seen = std::collections::BTreeSet::new();
        for (k, v) in entries {
            match (k, v) {
                (DataValue::String(key), DataValue::String(_)) => {
                    if !is_valid_env_key(key) {
                        push_unique(reasons, "dotenv cannot preserve special characters in keys");
                    }
                    if !seen.insert(key.as_str()) {
                        push_unique(reasons, "dotenv overwrites duplicate keys");
                    }
                }
                _ => {
                    push_unique(
                        reasons,
                        "dotenv flattens nested structures and stringifies non-string values",
                    );
                }
            }
        }
    }

    fn push_unique(reasons: &mut Vec<&'static str>, reason: &'static str) {
        if !reasons.contains(&reason) {
            reasons.push(reason);
        }
    }

    fn encode_dotenv(value: &DataValue) -> String {
        let mut pairs = Vec::new();
        flatten_value(None, value, &mut pairs);
        let mut out = String::new();
        for (k, v) in pairs {
            let _ = writeln!(out, "{}={}", sanitize_key(&k), format_env_value(&v));
        }
        out
    }

    fn flatten_value(prefix: Option<&str>, value: &DataValue, out: &mut Vec<(String, String)>) {
        match value {
            DataValue::Map(entries) => {
                for (k, v) in entries {
                    let ks = stringify_scalar(k);
                    let next = match prefix {
                        Some(p) => format!("{p}_{ks}"),
                        None => ks,
                    };
                    flatten_value(Some(&next), v, out);
                }
            }
            DataValue::Array(items) => {
                for (idx, item) in items.iter().enumerate() {
                    let next = match prefix {
                        Some(p) => format!("{p}_{idx}"),
                        None => idx.to_string(),
                    };
                    flatten_value(Some(&next), item, out);
                }
            }
            other => {
                let key = prefix.unwrap_or("VALUE").to_owned();
                out.push((key, stringify_scalar(other)));
            }
        }
    }

    fn sanitize_key(s: &str) -> String {
        let cleaned: String = s
            .trim()
            .chars()
            .map(|c| match c {
                '=' | '\n' | '\r' => '_',
                other => other,
            })
            .collect();
        if cleaned.is_empty() {
            "KEY".to_owned()
        } else if cleaned.starts_with('#')
            || cleaned.starts_with("export ")
            || cleaned.starts_with("export\t")
        {
            format!("_{cleaned}")
        } else {
            cleaned
        }
    }

    fn format_env_value(v: &str) -> String {
        let needs_quotes = v.is_empty()
            || v.trim() != v
            || v.starts_with('"')
            || v.starts_with('\'')
            || v.contains([' ', '\t', '\n', '\r', '#', '"', '\\']);
        if !needs_quotes {
            return v.to_owned();
        }
        let mut out = String::with_capacity(v.len() + 2);
        out.push('"');
        for c in v.chars() {
            match c {
                '\\' => out.push_str("\\\\"),
                '"' => out.push_str("\\\""),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                other => out.push(other),
            }
        }
        out.push('"');
        out
    }
}

#[cfg(feature = "dotenv-decode")]
pub use decode::DotenvDecoder;
#[cfg(feature = "dotenv-encode")]
pub use encode::DotenvEncoder;
