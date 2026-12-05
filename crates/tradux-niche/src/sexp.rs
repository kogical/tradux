//! S-Expression codec (`sexp`).
//!
//! Decodes S-Expression documents (`.sexp`, `.scm`) into
//! [`tradux_core::Media::Data`] and encodes any [`tradux_core::DataValue`]
//! losslessly into canonical S-Expression syntax (`nil`, `#t`/`#f`, integers,
//! floats, double-quoted strings, `#u8(...)` bytevectors, lists `(...)`, and
//! tagged maps `(#map (k v) ...)`).
//!
//! # Specification
//!
//! Implemented clean-room from the public S-Expression and R7RS Scheme external
//! representation specifications:
//! - <https://people.csail.mit.edu/rivest/Sexp.txt>
//! - <https://small.r7rs.org/attachment/r7rs.pdf>

use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Medium;

/// Static format descriptor for S-Expressions.
pub static FORMAT_INFO: FormatInfo = FormatInfo {
    id: FormatId::new("sexp"),
    name: "S-Expression",
    medium: Medium::Data,
    extensions: &["sexp", "scm"],
    mime_types: &["text/plain"],
    lossless: true,
};

#[cfg(feature = "sexp-decode")]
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

    /// Maximum list nesting depth permitted during decoding.
    const MAX_DEPTH: usize = 128;

    /// Decoder for S-Expression files.
    #[derive(Debug, Default, Clone, Copy)]
    pub struct SexpDecoder;

    impl SexpDecoder {
        /// Construct a new [`SexpDecoder`].
        #[must_use]
        pub const fn new() -> Self {
            Self
        }
    }

    impl Decoder for SexpDecoder {
        fn format(&self) -> &FormatInfo {
            &FORMAT_INFO
        }

        fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
            let text = read_utf8(src, "sexp")?;
            let mut parser = Parser::new(&text);
            parser.skip_ws();
            if parser.is_eof() {
                return Err(Error::decode(
                    FormatId::new("sexp"),
                    "empty S-Expression input",
                ));
            }
            let value = parser.parse_value(0)?;
            parser.skip_ws();
            if !parser.is_eof() {
                return Err(Error::decode(
                    FormatId::new("sexp"),
                    format!("trailing tokens at byte offset {}", parser.pos),
                ));
            }
            Ok(Media::data(value))
        }
    }

    struct Parser<'a> {
        input: &'a str,
        bytes: &'a [u8],
        pos: usize,
    }

    impl<'a> Parser<'a> {
        const fn new(input: &'a str) -> Self {
            Self {
                input,
                bytes: input.as_bytes(),
                pos: 0,
            }
        }

        const fn is_eof(&self) -> bool {
            self.pos >= self.bytes.len()
        }

        fn peek(&self) -> Option<u8> {
            self.bytes.get(self.pos).copied()
        }

        fn skip_ws(&mut self) {
            while let Some(b) = self.peek() {
                if b.is_ascii_whitespace() {
                    self.pos += 1;
                } else if b == b';' {
                    while let Some(c) = self.peek() {
                        self.pos += 1;
                        if c == b'\n' {
                            break;
                        }
                    }
                } else {
                    break;
                }
            }
        }

        fn parse_value(&mut self, depth: usize) -> Result<DataValue> {
            if depth > MAX_DEPTH {
                return Err(Error::decode(
                    FormatId::new("sexp"),
                    "S-Expression nesting exceeds maximum depth",
                ));
            }
            self.skip_ws();
            let Some(b) = self.peek() else {
                return Err(Error::decode(
                    FormatId::new("sexp"),
                    "unexpected end of S-Expression",
                ));
            };
            match b {
                b'(' => self.parse_list(depth + 1),
                b'"' => self.parse_string(),
                b'#' => self.parse_hash(depth + 1),
                b')' => Err(Error::decode(
                    FormatId::new("sexp"),
                    format!("unexpected ')' at byte offset {}", self.pos),
                )),
                _ => self.parse_atom(),
            }
        }

        fn parse_list(&mut self, depth: usize) -> Result<DataValue> {
            self.pos += 1;
            self.skip_ws();
            if self.peek() == Some(b')') {
                self.pos += 1;
                return Ok(DataValue::Array(Vec::new()));
            }

            if self.input[self.pos..].starts_with("#map")
                && self
                    .bytes
                    .get(self.pos + 4)
                    .is_none_or(|&c| c.is_ascii_whitespace() || c == b')' || c == b'(')
            {
                self.pos += 4;
                let mut entries = Vec::new();
                loop {
                    self.skip_ws();
                    if self.peek() == Some(b')') {
                        self.pos += 1;
                        return Ok(DataValue::Map(entries));
                    }
                    let pair = self.parse_value(depth)?;
                    let DataValue::Array(mut elems) = pair else {
                        return Err(Error::decode(
                            FormatId::new("sexp"),
                            "#map entry must be a (key value) pair",
                        ));
                    };
                    if elems.len() != 2 {
                        return Err(Error::decode(
                            FormatId::new("sexp"),
                            "#map entry must have exactly 2 elements",
                        ));
                    }
                    let v = elems.pop().ok_or_else(|| {
                        Error::decode(FormatId::new("sexp"), "missing #map value")
                    })?;
                    let k = elems
                        .pop()
                        .ok_or_else(|| Error::decode(FormatId::new("sexp"), "missing #map key"))?;
                    entries.push((k, v));
                }
            }

            let mut items = Vec::new();
            loop {
                self.skip_ws();
                if self.peek() == Some(b')') {
                    self.pos += 1;
                    return Ok(DataValue::Array(items));
                }
                if self.is_eof() {
                    return Err(Error::decode(
                        FormatId::new("sexp"),
                        "unterminated S-Expression list",
                    ));
                }
                items.push(self.parse_value(depth)?);
            }
        }

        fn parse_string(&mut self) -> Result<DataValue> {
            self.pos += 1;
            let mut out = String::new();
            while !self.is_eof() {
                let ch = self.next_char()?;
                match ch {
                    '"' => return Ok(DataValue::String(out)),
                    '\\' => {
                        let esc = self.next_char()?;
                        match esc {
                            'n' => out.push('\n'),
                            'r' => out.push('\r'),
                            't' => out.push('\t'),
                            '"' => out.push('"'),
                            '\\' => out.push('\\'),
                            other => {
                                return Err(Error::decode(
                                    FormatId::new("sexp"),
                                    format!("unsupported string escape '\\{other}'"),
                                ));
                            }
                        }
                    }
                    other => out.push(other),
                }
            }
            Err(Error::decode(
                FormatId::new("sexp"),
                "unterminated S-Expression string",
            ))
        }

        fn parse_hash(&mut self, _depth: usize) -> Result<DataValue> {
            let start = self.pos;
            if self.input[start..].starts_with("#u8(") {
                self.pos += 4;
                let mut bytes = Vec::new();
                loop {
                    self.skip_ws();
                    if self.peek() == Some(b')') {
                        self.pos += 1;
                        return Ok(DataValue::Bytes(bytes));
                    }
                    if self.is_eof() {
                        return Err(Error::decode(
                            FormatId::new("sexp"),
                            "unterminated #u8(...) bytevector",
                        ));
                    }
                    let tok = self.read_token();
                    let b: u8 = tok.parse().map_err(|_| {
                        Error::decode(
                            FormatId::new("sexp"),
                            format!("invalid byte `{tok}` in #u8(...)"),
                        )
                    })?;
                    bytes.push(b);
                }
            }

            let tok = self.read_token();
            match tok {
                "#t" | "#true" => Ok(DataValue::Bool(true)),
                "#f" | "#false" => Ok(DataValue::Bool(false)),
                "#inf" => Ok(DataValue::Float(f64::INFINITY)),
                "#-inf" => Ok(DataValue::Float(f64::NEG_INFINITY)),
                "#nan" => Ok(DataValue::Float(f64::NAN)),
                other => Err(Error::decode(
                    FormatId::new("sexp"),
                    format!("unknown # literal `{other}`"),
                )),
            }
        }

        fn parse_atom(&mut self) -> Result<DataValue> {
            let tok = self.read_token();
            if tok.is_empty() {
                return Err(Error::decode(
                    FormatId::new("sexp"),
                    "empty S-Expression atom",
                ));
            }
            if tok == "nil" {
                return Ok(DataValue::Null);
            }
            if let Ok(n) = tok.parse::<i128>() {
                return Ok(DataValue::Int(n));
            }
            if (tok.contains('.') || tok.contains('e') || tok.contains('E'))
                && let Ok(f) = tok.parse::<f64>()
                && f.is_finite()
            {
                return Ok(DataValue::Float(f));
            }
            Ok(DataValue::String(tok.to_owned()))
        }

        fn read_token(&mut self) -> &'a str {
            let start = self.pos;
            while let Some(b) = self.peek() {
                if b.is_ascii_whitespace() || matches!(b, b'(' | b')' | b'"' | b';') {
                    break;
                }
                self.pos += 1;
            }
            &self.input[start..self.pos]
        }

        fn next_char(&mut self) -> Result<char> {
            let ch = self.input[self.pos..].chars().next().ok_or_else(|| {
                Error::decode(FormatId::new("sexp"), "unexpected end of S-Expression")
            })?;
            self.pos += ch.len_utf8();
            Ok(ch)
        }
    }
}

#[cfg(feature = "sexp-encode")]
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

    /// Encoder for S-Expression files.
    #[derive(Debug, Default, Clone, Copy)]
    pub struct SexpEncoder;

    impl SexpEncoder {
        /// Construct a new [`SexpEncoder`].
        #[must_use]
        pub const fn new() -> Self {
            Self
        }
    }

    impl Encoder for SexpEncoder {
        fn format(&self) -> &FormatInfo {
            &FORMAT_INFO
        }

        fn lossiness(&self, media: &Media) -> Lossiness {
            let Media::Data { metadata, .. } = media else {
                return Lossiness::lossy(Cost::LOSSY, vec!["incompatible medium"]);
            };
            if metadata.is_empty() {
                Lossiness::lossless()
            } else {
                Lossiness::lossy(
                    Cost::LOSSY,
                    vec!["S-Expression does not store side-bag metadata"],
                )
            }
        }

        fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
            let Media::Data { value, .. } = media else {
                return Err(Error::IncompatibleMedium {
                    expected: Medium::Data,
                    actual: media.medium(),
                });
            };
            let mut out = String::new();
            write_value(value, &mut out);
            out.push('\n');
            dst.write_all(out.as_bytes())?;
            Ok(())
        }
    }

    fn write_value(value: &DataValue, out: &mut String) {
        match value {
            DataValue::Bool(true) => out.push_str("#t"),
            DataValue::Bool(false) => out.push_str("#f"),
            DataValue::Int(n) => {
                let _ = write!(out, "{n}");
            }
            DataValue::Float(f) => {
                if f.is_nan() {
                    out.push_str("#nan");
                } else if f.is_infinite() {
                    if f.is_sign_positive() {
                        out.push_str("#inf");
                    } else {
                        out.push_str("#-inf");
                    }
                } else {
                    let s = f.to_string();
                    out.push_str(&s);
                    if !s.contains('.') && !s.contains('e') && !s.contains('E') {
                        out.push_str(".0");
                    }
                }
            }
            DataValue::String(s) => write_string(s, out),
            DataValue::Bytes(bytes) => {
                out.push_str("#u8(");
                for (i, b) in bytes.iter().enumerate() {
                    if i > 0 {
                        out.push(' ');
                    }
                    let _ = write!(out, "{b}");
                }
                out.push(')');
            }
            DataValue::Array(items) => {
                out.push('(');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(' ');
                    }
                    write_value(item, out);
                }
                out.push(')');
            }
            DataValue::Map(entries) => {
                out.push_str("(#map");
                for (k, v) in entries {
                    out.push_str(" (");
                    write_value(k, out);
                    out.push(' ');
                    write_value(v, out);
                    out.push(')');
                }
                out.push(')');
            }
            _ => out.push_str("nil"),
        }
    }

    fn write_string(s: &str, out: &mut String) {
        out.push('"');
        for c in s.chars() {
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
    }
}

#[cfg(feature = "sexp-decode")]
pub use decode::SexpDecoder;
#[cfg(feature = "sexp-encode")]
pub use encode::SexpEncoder;
