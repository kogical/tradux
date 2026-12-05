//! INI configuration file codec (`ini`).
//!
//! Decodes `.ini` files into [`tradux_core::Media::Data`] (top-level keys and
//! `[section]` maps of string values) and encodes [`tradux_core::Media::Data`]
//! back into canonical INI syntax.
//!
//! # Specification
//!
//! Implemented clean-room from the public INI file format conventions:
//! <https://en.wikipedia.org/wiki/INI_file>

use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Medium;

/// Static format descriptor for INI configuration files.
pub static FORMAT_INFO: FormatInfo = FormatInfo {
    id: FormatId::new("ini"),
    name: "INI",
    medium: Medium::Data,
    extensions: &["ini"],
    mime_types: &["text/plain"],
    lossless: false,
};

#[cfg(feature = "ini-decode")]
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

    /// Decoder for INI configuration files.
    #[derive(Debug, Default, Clone, Copy)]
    pub struct IniDecoder;

    impl IniDecoder {
        /// Construct a new [`IniDecoder`].
        #[must_use]
        pub const fn new() -> Self {
            Self
        }
    }

    impl Decoder for IniDecoder {
        fn format(&self) -> &FormatInfo {
            &FORMAT_INFO
        }

        fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
            let text = read_utf8(src, "ini")?;
            let value = parse_ini(&text)?;
            Ok(Media::data(value))
        }
    }

    fn parse_ini(input: &str) -> Result<DataValue> {
        let mut root: Vec<(DataValue, DataValue)> = Vec::new();
        let mut current_section: Option<String> = None;

        for (line_idx, raw_line) in input.lines().enumerate() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
                continue;
            }
            if let Some(rest) = line.strip_prefix('[') {
                let end = rest.find(']').ok_or_else(|| {
                    Error::decode(
                        FormatId::new("ini"),
                        format!("line {}: unterminated section header", line_idx + 1),
                    )
                })?;
                let section = rest[..end].trim();
                if section.is_empty() {
                    return Err(Error::decode(
                        FormatId::new("ini"),
                        format!("line {}: empty section name", line_idx + 1),
                    ));
                }
                ensure_section(&mut root, section);
                current_section = Some(section.to_owned());
                continue;
            }

            let sep = line.find('=').or_else(|| line.find(':')).ok_or_else(|| {
                Error::decode(
                    FormatId::new("ini"),
                    format!("line {}: expected key=value pair", line_idx + 1),
                )
            })?;
            let key = line[..sep].trim();
            if key.is_empty() {
                return Err(Error::decode(
                    FormatId::new("ini"),
                    format!("line {}: empty key", line_idx + 1),
                ));
            }
            let raw_val = line[sep + 1..].trim();
            let val = parse_value(raw_val);

            if let Some(sec_name) = &current_section {
                insert_into_section(&mut root, sec_name, key, val);
            } else {
                upsert_entry(&mut root, key, DataValue::String(val));
            }
        }

        Ok(DataValue::Map(root))
    }

    fn ensure_section(root: &mut Vec<(DataValue, DataValue)>, section: &str) {
        let sec_key = DataValue::String(section.to_owned());
        if !root.iter().any(|(k, _)| *k == sec_key) {
            root.push((sec_key, DataValue::Map(Vec::new())));
        }
    }

    fn insert_into_section(
        root: &mut Vec<(DataValue, DataValue)>,
        section: &str,
        key: &str,
        val: String,
    ) {
        let sec_key = DataValue::String(section.to_owned());
        for (k, v) in root.iter_mut() {
            if *k == sec_key {
                if let DataValue::Map(entries) = v {
                    upsert_entry(entries, key, DataValue::String(val));
                    return;
                }
                *v = DataValue::Map(vec![(
                    DataValue::String(key.to_owned()),
                    DataValue::String(val),
                )]);
                return;
            }
        }
        root.push((
            sec_key,
            DataValue::Map(vec![(
                DataValue::String(key.to_owned()),
                DataValue::String(val),
            )]),
        ));
    }

    fn upsert_entry(entries: &mut Vec<(DataValue, DataValue)>, key: &str, val: DataValue) {
        let k = DataValue::String(key.to_owned());
        for (existing_k, existing_v) in entries.iter_mut() {
            if *existing_k == k {
                *existing_v = val;
                return;
            }
        }
        entries.push((k, val));
    }

    fn parse_value(raw: &str) -> String {
        if raw.len() >= 2 && raw.starts_with('"') && raw.ends_with('"') {
            return unescape_quoted(&raw[1..raw.len() - 1]);
        }
        if raw.len() >= 2 && raw.starts_with('\'') && raw.ends_with('\'') {
            return raw[1..raw.len() - 1].to_owned();
        }
        raw.to_owned()
    }

    fn unescape_quoted(s: &str) -> String {
        let mut out = String::with_capacity(s.len());
        let mut chars = s.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some('"') => out.push('"'),
                    Some('\\') | None => out.push('\\'),
                    Some(other) => {
                        out.push('\\');
                        out.push(other);
                    }
                }
            } else {
                out.push(c);
            }
        }
        out
    }
}

#[cfg(feature = "ini-encode")]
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

    /// Encoder for INI configuration files.
    #[derive(Debug, Default, Clone, Copy)]
    pub struct IniEncoder;

    impl IniEncoder {
        /// Construct a new [`IniEncoder`].
        #[must_use]
        pub const fn new() -> Self {
            Self
        }
    }

    impl Encoder for IniEncoder {
        fn format(&self) -> &FormatInfo {
            &FORMAT_INFO
        }

        fn lossiness(&self, media: &Media) -> Lossiness {
            let Media::Data { value, metadata } = media else {
                return Lossiness::lossy(Cost::LOSSY, vec!["incompatible medium"]);
            };
            let mut reasons = Vec::new();
            if !metadata.is_empty() {
                reasons.push("INI does not store side-bag metadata");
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
            let text = encode_ini(value);
            dst.write_all(text.as_bytes())?;
            Ok(())
        }
    }

    fn is_valid_ini_key(k: &str) -> bool {
        !k.is_empty()
            && k.trim() == k
            && !k.starts_with('[')
            && !k.starts_with(';')
            && !k.starts_with('#')
            && !k.contains(['=', ':', '\n', '\r'])
    }

    fn is_valid_section_name(s: &str) -> bool {
        !s.is_empty() && s.trim() == s && !s.contains(['[', ']', '\n', '\r'])
    }

    fn inspect_lossiness(value: &DataValue, reasons: &mut Vec<&'static str>) {
        let DataValue::Map(entries) = value else {
            reasons.push("INI requires a top-level key-value map");
            return;
        };

        let mut saw_section = false;
        let mut seen_keys = std::collections::BTreeSet::new();

        for (k, v) in entries {
            let DataValue::String(key) = k else {
                push_unique(reasons, "INI keys must be strings");
                continue;
            };
            if !seen_keys.insert(key.as_str()) {
                push_unique(reasons, "INI overwrites duplicate keys");
            }
            match v {
                DataValue::String(_) => {
                    if !is_valid_ini_key(key) {
                        push_unique(reasons, "INI cannot preserve special characters in keys");
                    }
                    if saw_section {
                        push_unique(reasons, "INI reorders top-level keys before sections");
                    }
                }
                DataValue::Map(sec_entries) => {
                    saw_section = true;
                    if !is_valid_section_name(key) {
                        push_unique(
                            reasons,
                            "INI cannot preserve special characters in section names",
                        );
                    }
                    let mut seen_sec_keys = std::collections::BTreeSet::new();
                    for (sk, sv) in sec_entries {
                        match (sk, sv) {
                            (DataValue::String(sec_key), DataValue::String(_)) => {
                                if !is_valid_ini_key(sec_key) {
                                    push_unique(
                                        reasons,
                                        "INI cannot preserve special characters in keys",
                                    );
                                }
                                if !seen_sec_keys.insert(sec_key.as_str()) {
                                    push_unique(reasons, "INI overwrites duplicate keys");
                                }
                            }
                            _ => {
                                push_unique(
                                    reasons,
                                    "INI flattens or stringifies non-string and deeply nested values",
                                );
                            }
                        }
                    }
                }
                _ => {
                    if saw_section {
                        push_unique(reasons, "INI reorders top-level keys before sections");
                    }
                    push_unique(
                        reasons,
                        "INI stringifies non-string scalar and array values",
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

    fn encode_ini(value: &DataValue) -> String {
        let mut out = String::new();
        let DataValue::Map(entries) = value else {
            let _ = writeln!(out, "value = {}", format_value(&stringify_scalar(value)));
            return out;
        };

        let mut top_level = Vec::new();
        let mut sections = Vec::new();
        for (k, v) in entries {
            let key = sanitize_key(&stringify_scalar(k));
            if let DataValue::Map(sec_entries) = v {
                sections.push((key, sec_entries));
            } else {
                top_level.push((key, stringify_scalar(v)));
            }
        }

        for (k, v) in &top_level {
            let _ = writeln!(out, "{k} = {}", format_value(v));
        }

        for (idx, (sec_name, sec_entries)) in sections.iter().enumerate() {
            if !top_level.is_empty() || idx > 0 {
                out.push('\n');
            }
            let clean_sec = sanitize_section(sec_name);
            let _ = writeln!(out, "[{clean_sec}]");
            let mut flat = Vec::new();
            for (sk, sv) in *sec_entries {
                flatten_into(&stringify_scalar(sk), sv, &mut flat);
            }
            for (fk, fv) in flat {
                let _ = writeln!(out, "{} = {}", sanitize_key(&fk), format_value(&fv));
            }
        }

        out
    }

    fn flatten_into(prefix: &str, value: &DataValue, out: &mut Vec<(String, String)>) {
        if let DataValue::Map(entries) = value {
            for (k, v) in entries {
                let next = format!("{prefix}.{}", stringify_scalar(k));
                flatten_into(&next, v, out);
            }
        } else {
            out.push((prefix.to_owned(), stringify_scalar(value)));
        }
    }

    fn sanitize_key(s: &str) -> String {
        let cleaned: String = s
            .trim()
            .chars()
            .map(|c| match c {
                '=' | ':' | '\n' | '\r' => '_',
                other => other,
            })
            .collect();
        if cleaned.is_empty() {
            "key".to_owned()
        } else if cleaned.starts_with(['[', ';', '#']) {
            format!("_{cleaned}")
        } else {
            cleaned
        }
    }

    fn sanitize_section(s: &str) -> String {
        let cleaned: String = s
            .trim()
            .chars()
            .map(|c| match c {
                '[' | ']' | '\n' | '\r' => '_',
                other => other,
            })
            .collect();
        if cleaned.is_empty() {
            "section".to_owned()
        } else {
            cleaned
        }
    }

    fn format_value(v: &str) -> String {
        let needs_quotes = v.is_empty()
            || v.trim() != v
            || v.starts_with('"')
            || v.starts_with('\'')
            || v.contains(['\n', '\r', '\t', '"', '\\']);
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

#[cfg(feature = "ini-decode")]
pub use decode::IniDecoder;
#[cfg(feature = "ini-encode")]
pub use encode::IniEncoder;
