//! Java `.properties` codec (`properties`).
//!
//! Decodes Java `.properties` key-value files into [`tradux_core::Media::Data`]
//! and encodes [`tradux_core::Media::Data`] back into Java `.properties` syntax.
//!
//! # Specification
//!
//! Implemented clean-room from the public `java.util.Properties.load(Reader)`
//! specification:
//! <https://docs.oracle.com/javase/8/docs/api/java/util/Properties.html#load-java.io.Reader->

use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Medium;

/// Static format descriptor for Java `.properties`.
pub static FORMAT_INFO: FormatInfo = FormatInfo {
    id: FormatId::new("properties"),
    name: "Java Properties",
    medium: Medium::Data,
    extensions: &["properties"],
    mime_types: &["text/x-java-properties", "text/plain"],
    lossless: false,
};

#[cfg(feature = "properties-decode")]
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

    /// Decoder for Java `.properties` files.
    #[derive(Debug, Default, Clone, Copy)]
    pub struct PropertiesDecoder;

    impl PropertiesDecoder {
        /// Construct a new [`PropertiesDecoder`].
        #[must_use]
        pub const fn new() -> Self {
            Self
        }
    }

    impl Decoder for PropertiesDecoder {
        fn format(&self) -> &FormatInfo {
            &FORMAT_INFO
        }

        fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
            let text = read_utf8(src, "properties")?;
            let value = parse_properties(&text)?;
            Ok(Media::data(value))
        }
    }

    fn is_prop_ws(c: char) -> bool {
        matches!(c, ' ' | '\t' | '\x0C')
    }

    fn logical_lines(input: &str) -> Vec<String> {
        let mut result = Vec::new();
        let mut current = String::new();
        let mut continuing = false;

        for raw in input.lines() {
            let line = raw.strip_suffix('\r').unwrap_or(raw);
            if continuing {
                let trimmed = line.trim_start_matches(is_prop_ws);
                current.push_str(trimmed);
            } else {
                let trimmed = line.trim_start_matches(is_prop_ws);
                if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('!') {
                    continue;
                }
                current.clear();
                current.push_str(trimmed);
            }

            let trailing_backslashes = current.chars().rev().take_while(|&c| c == '\\').count();
            if trailing_backslashes % 2 == 1 {
                current.pop();
                continuing = true;
            } else {
                continuing = false;
                result.push(std::mem::take(&mut current));
            }
        }
        if continuing {
            result.push(current);
        }
        result
    }

    fn parse_properties(input: &str) -> Result<DataValue> {
        let mut entries: Vec<(DataValue, DataValue)> = Vec::new();

        for line in logical_lines(input) {
            let chars: Vec<char> = line.chars().collect();
            let mut idx = 0;
            let mut key = String::new();

            while idx < chars.len() {
                let c = chars[idx];
                if c == '\\' {
                    idx += 1;
                    key.push(unescape_char(&chars, &mut idx)?);
                } else if c == '=' || c == ':' || is_prop_ws(c) {
                    break;
                } else {
                    key.push(c);
                    idx += 1;
                }
            }

            while idx < chars.len() && is_prop_ws(chars[idx]) {
                idx += 1;
            }
            if idx < chars.len() && (chars[idx] == '=' || chars[idx] == ':') {
                idx += 1;
                while idx < chars.len() && is_prop_ws(chars[idx]) {
                    idx += 1;
                }
            }

            let mut val = String::new();
            while idx < chars.len() {
                let c = chars[idx];
                if c == '\\' {
                    idx += 1;
                    val.push(unescape_char(&chars, &mut idx)?);
                } else {
                    val.push(c);
                    idx += 1;
                }
            }

            let k = DataValue::String(key);
            let v = DataValue::String(val);
            if let Some((_, existing)) = entries.iter_mut().find(|(ek, _)| *ek == k) {
                *existing = v;
            } else {
                entries.push((k, v));
            }
        }

        Ok(DataValue::Map(entries))
    }

    fn unescape_char(chars: &[char], idx: &mut usize) -> Result<char> {
        let Some(&c) = chars.get(*idx) else {
            return Ok('\\');
        };
        *idx += 1;
        match c {
            't' => Ok('\t'),
            'n' => Ok('\n'),
            'r' => Ok('\r'),
            'f' => Ok('\x0C'),
            'u' => {
                if *idx + 4 > chars.len() {
                    return Err(Error::decode(
                        FormatId::new("properties"),
                        "truncated \\uXXXX unicode escape",
                    ));
                }
                let hex: String = chars[*idx..*idx + 4].iter().collect();
                *idx += 4;
                let code = u32::from_str_radix(&hex, 16).map_err(|_| {
                    Error::decode(
                        FormatId::new("properties"),
                        format!("invalid \\uXXXX escape: \\u{hex}"),
                    )
                })?;
                char::from_u32(code).ok_or_else(|| {
                    Error::decode(
                        FormatId::new("properties"),
                        format!("invalid Unicode scalar value: U+{code:04X}"),
                    )
                })
            }
            other => Ok(other),
        }
    }
}

#[cfg(feature = "properties-encode")]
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

    /// Encoder for Java `.properties` files.
    #[derive(Debug, Default, Clone, Copy)]
    pub struct PropertiesEncoder;

    impl PropertiesEncoder {
        /// Construct a new [`PropertiesEncoder`].
        #[must_use]
        pub const fn new() -> Self {
            Self
        }
    }

    impl Encoder for PropertiesEncoder {
        fn format(&self) -> &FormatInfo {
            &FORMAT_INFO
        }

        fn lossiness(&self, media: &Media) -> Lossiness {
            let Media::Data { value, metadata } = media else {
                return Lossiness::lossy(Cost::LOSSY, vec!["incompatible medium"]);
            };
            let mut reasons = Vec::new();
            if !metadata.is_empty() {
                reasons.push("Java properties does not store side-bag metadata");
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
            let text = encode_properties(value);
            dst.write_all(text.as_bytes())?;
            Ok(())
        }
    }

    fn inspect_lossiness(value: &DataValue, reasons: &mut Vec<&'static str>) {
        let DataValue::Map(entries) = value else {
            reasons.push("Java properties requires a flat string key-value map");
            return;
        };
        let mut seen = std::collections::BTreeSet::new();
        for (k, v) in entries {
            match (k, v) {
                (DataValue::String(key), DataValue::String(_)) => {
                    if !seen.insert(key.as_str()) {
                        push_unique(reasons, "Java properties overwrites duplicate keys");
                    }
                }
                _ => {
                    push_unique(
                        reasons,
                        "Java properties flattens nested structures and stringifies non-string values",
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

    fn encode_properties(value: &DataValue) -> String {
        let mut pairs = Vec::new();
        flatten_value(None, value, &mut pairs);
        let mut out = String::new();
        for (k, v) in pairs {
            let _ = writeln!(out, "{}={}", escape_key(&k), escape_value(&v));
        }
        out
    }

    fn flatten_value(prefix: Option<&str>, value: &DataValue, out: &mut Vec<(String, String)>) {
        match value {
            DataValue::Map(entries) => {
                for (k, v) in entries {
                    let ks = stringify_scalar(k);
                    let next = match prefix {
                        Some(p) => format!("{p}.{ks}"),
                        None => ks,
                    };
                    flatten_value(Some(&next), v, out);
                }
            }
            DataValue::Array(items) => {
                for (idx, item) in items.iter().enumerate() {
                    let next = match prefix {
                        Some(p) => format!("{p}.{idx}"),
                        None => idx.to_string(),
                    };
                    flatten_value(Some(&next), item, out);
                }
            }
            other => {
                let key = prefix.unwrap_or("value").to_owned();
                out.push((key, stringify_scalar(other)));
            }
        }
    }

    fn escape_key(s: &str) -> String {
        let mut out = String::with_capacity(s.len());
        for (i, c) in s.chars().enumerate() {
            match c {
                '\\' => out.push_str("\\\\"),
                '\t' => out.push_str("\\t"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\x0C' => out.push_str("\\f"),
                ' ' | '=' | ':' => {
                    out.push('\\');
                    out.push(c);
                }
                '#' | '!' if i == 0 => {
                    out.push('\\');
                    out.push(c);
                }
                other => out.push(other),
            }
        }
        out
    }

    fn escape_value(s: &str) -> String {
        let mut out = String::with_capacity(s.len());
        let mut leading = true;
        for c in s.chars() {
            match c {
                '\\' => {
                    leading = false;
                    out.push_str("\\\\");
                }
                '\t' => {
                    leading = false;
                    out.push_str("\\t");
                }
                '\n' => {
                    leading = false;
                    out.push_str("\\n");
                }
                '\r' => {
                    leading = false;
                    out.push_str("\\r");
                }
                '\x0C' => {
                    leading = false;
                    out.push_str("\\f");
                }
                ' ' if leading => out.push_str("\\ "),
                other => {
                    leading = false;
                    out.push(other);
                }
            }
        }
        out
    }
}

#[cfg(feature = "properties-decode")]
pub use decode::PropertiesDecoder;
#[cfg(feature = "properties-encode")]
pub use encode::PropertiesEncoder;
