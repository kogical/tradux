//! `BitTorrent` Bencode codec (`bencode`).
//!
//! Decodes `BitTorrent` Bencode streams (`.bencode`, `.torrent`) into
//! [`tradux_core::Media::Data`] and encodes [`tradux_core::Media::Data`] back
//! into canonical Bencode with lexicographically sorted dictionary keys.
//!
//! # Specification
//!
//! Implemented clean-room from `BitTorrent` Enhancement Proposal 3 (BEP 3):
//! <https://www.bittorrent.org/beps/bep_0003.html#bencoding>

use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Medium;

/// Static format descriptor for `BitTorrent` Bencode.
pub static FORMAT_INFO: FormatInfo = FormatInfo {
    id: FormatId::new("bencode"),
    name: "Bencode",
    medium: Medium::Data,
    extensions: &["bencode", "torrent"],
    mime_types: &["application/x-bittorrent"],
    lossless: false,
};

#[cfg(feature = "bencode-decode")]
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
    use crate::util::read_bounded;

    /// Maximum nesting depth permitted when decoding Bencode containers.
    const MAX_DEPTH: usize = 128;

    /// Decoder for `BitTorrent` Bencode streams.
    #[derive(Debug, Default, Clone, Copy)]
    pub struct BencodeDecoder;

    impl BencodeDecoder {
        /// Construct a new [`BencodeDecoder`].
        #[must_use]
        pub const fn new() -> Self {
            Self
        }
    }

    impl Decoder for BencodeDecoder {
        fn format(&self) -> &FormatInfo {
            &FORMAT_INFO
        }

        fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
            let bytes = read_bounded(src, "bencode")?;
            let mut pos = 0;
            let value = parse_value(&bytes, &mut pos, 0)?;
            if pos != bytes.len() {
                return Err(Error::decode(
                    FormatId::new("bencode"),
                    format!("trailing bytes after Bencode value at offset {pos}"),
                ));
            }
            Ok(Media::data(value))
        }
    }

    fn parse_value(data: &[u8], pos: &mut usize, depth: usize) -> Result<DataValue> {
        if depth > MAX_DEPTH {
            return Err(Error::decode(
                FormatId::new("bencode"),
                "Bencode nesting exceeds maximum depth",
            ));
        }
        let Some(&tag) = data.get(*pos) else {
            return Err(Error::decode(
                FormatId::new("bencode"),
                "unexpected end of Bencode input",
            ));
        };
        match tag {
            b'i' => parse_int(data, pos),
            b'l' => {
                *pos += 1;
                let mut items = Vec::new();
                while data.get(*pos) != Some(&b'e') {
                    items.push(parse_value(data, pos, depth + 1)?);
                }
                *pos += 1;
                Ok(DataValue::Array(items))
            }
            b'd' => {
                *pos += 1;
                let mut entries = Vec::new();
                while data.get(*pos) != Some(&b'e') {
                    let key_bytes = parse_byte_string(data, pos)?;
                    let key = bytes_to_value(key_bytes);
                    let val = parse_value(data, pos, depth + 1)?;
                    entries.push((key, val));
                }
                *pos += 1;
                Ok(DataValue::Map(entries))
            }
            b'0'..=b'9' => {
                let raw = parse_byte_string(data, pos)?;
                Ok(bytes_to_value(raw))
            }
            other => Err(Error::decode(
                FormatId::new("bencode"),
                format!(
                    "unexpected Bencode tag byte 0x{other:02x} at offset {}",
                    *pos
                ),
            )),
        }
    }

    fn parse_int(data: &[u8], pos: &mut usize) -> Result<DataValue> {
        *pos += 1;
        let start = *pos;
        let rel_end = data[start..]
            .iter()
            .position(|&b| b == b'e')
            .ok_or_else(|| {
                Error::decode(FormatId::new("bencode"), "unterminated Bencode integer")
            })?;
        let slice = &data[start..start + rel_end];
        *pos = start + rel_end + 1;

        if slice.is_empty() {
            return Err(Error::decode(
                FormatId::new("bencode"),
                "empty Bencode integer",
            ));
        }
        if slice == b"-0"
            || (slice.len() > 1 && slice[0] == b'0')
            || (slice.len() > 2 && slice[0] == b'-' && slice[1] == b'0')
        {
            return Err(Error::decode(
                FormatId::new("bencode"),
                "invalid leading zero in Bencode integer",
            ));
        }
        let s = std::str::from_utf8(slice).map_err(|_| {
            Error::decode(
                FormatId::new("bencode"),
                "non-UTF-8 bytes in Bencode integer",
            )
        })?;
        let n = s.parse::<i128>().map_err(|_| {
            Error::decode(
                FormatId::new("bencode"),
                format!("invalid Bencode integer `{s}`"),
            )
        })?;
        Ok(DataValue::Int(n))
    }

    fn parse_byte_string<'a>(data: &'a [u8], pos: &mut usize) -> Result<&'a [u8]> {
        let start = *pos;
        let rel_colon = data[start..]
            .iter()
            .position(|&b| b == b':')
            .ok_or_else(|| {
                Error::decode(
                    FormatId::new("bencode"),
                    "missing ':' in Bencode byte string",
                )
            })?;
        let len_slice = &data[start..start + rel_colon];
        if len_slice.is_empty() || (len_slice.len() > 1 && len_slice[0] == b'0') {
            return Err(Error::decode(
                FormatId::new("bencode"),
                "invalid Bencode byte string length prefix",
            ));
        }
        let len_str = std::str::from_utf8(len_slice).map_err(|_| {
            Error::decode(FormatId::new("bencode"), "non-ASCII Bencode length prefix")
        })?;
        let len: usize = len_str.parse().map_err(|_| {
            Error::decode(FormatId::new("bencode"), "invalid Bencode string length")
        })?;
        let content_start = start + rel_colon + 1;
        let content_end = content_start.checked_add(len).ok_or_else(|| {
            Error::decode(FormatId::new("bencode"), "Bencode string length overflow")
        })?;
        if content_end > data.len() {
            return Err(Error::decode(
                FormatId::new("bencode"),
                "Bencode byte string extends past end of input",
            ));
        }
        *pos = content_end;
        Ok(&data[content_start..content_end])
    }

    fn bytes_to_value(raw: &[u8]) -> DataValue {
        match std::str::from_utf8(raw) {
            Ok(s) => DataValue::String(s.to_owned()),
            Err(_) => DataValue::Bytes(raw.to_vec()),
        }
    }
}

#[cfg(feature = "bencode-encode")]
mod encode {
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

    /// Encoder for `BitTorrent` Bencode streams.
    #[derive(Debug, Default, Clone, Copy)]
    pub struct BencodeEncoder;

    impl BencodeEncoder {
        /// Construct a new [`BencodeEncoder`].
        #[must_use]
        pub const fn new() -> Self {
            Self
        }
    }

    impl Encoder for BencodeEncoder {
        fn format(&self) -> &FormatInfo {
            &FORMAT_INFO
        }

        fn lossiness(&self, media: &Media) -> Lossiness {
            let Media::Data { value, metadata } = media else {
                return Lossiness::lossy(Cost::LOSSY, vec!["incompatible medium"]);
            };
            let mut reasons = Vec::new();
            if !metadata.is_empty() {
                reasons.push("Bencode does not store side-bag metadata");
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
            let mut buf = Vec::new();
            write_value(value, &mut buf);
            dst.write_all(&buf)?;
            Ok(())
        }
    }

    fn inspect_lossiness(value: &DataValue, reasons: &mut Vec<&'static str>) {
        match value {
            DataValue::Null => push_unique(reasons, "Bencode has no null type"),
            DataValue::Bool(_) => push_unique(reasons, "Bencode has no boolean type"),
            DataValue::Float(_) => push_unique(reasons, "Bencode has no floating-point type"),
            DataValue::Int(_) | DataValue::String(_) => {}
            DataValue::Bytes(b) => {
                if std::str::from_utf8(b).is_ok() {
                    push_unique(
                        reasons,
                        "Bencode does not distinguish UTF-8 byte strings from text strings",
                    );
                }
            }
            DataValue::Array(items) => {
                for item in items {
                    inspect_lossiness(item, reasons);
                }
            }
            DataValue::Map(entries) => {
                let mut prev_key: Option<&[u8]> = None;
                for (k, v) in entries {
                    let key_bytes: Option<&[u8]> = match k {
                        DataValue::String(s) => Some(s.as_bytes()),
                        DataValue::Bytes(b) => {
                            if std::str::from_utf8(b).is_ok() {
                                push_unique(
                                    reasons,
                                    "Bencode does not distinguish UTF-8 byte strings from text strings",
                                );
                            }
                            Some(b.as_slice())
                        }
                        _ => {
                            push_unique(reasons, "Bencode dictionary keys must be byte strings");
                            None
                        }
                    };
                    if let Some(kb) = key_bytes {
                        if let Some(prev) = prev_key
                            && kb < prev
                        {
                            push_unique(reasons, "Bencode sorts dictionary keys lexicographically");
                        }
                        prev_key = Some(kb);
                    }
                    inspect_lossiness(v, reasons);
                }
            }
            _ => push_unique(reasons, "unsupported DataValue variant"),
        }
    }

    fn push_unique(reasons: &mut Vec<&'static str>, reason: &'static str) {
        if !reasons.contains(&reason) {
            reasons.push(reason);
        }
    }

    fn write_bytes(bytes: &[u8], out: &mut Vec<u8>) {
        let len_str = bytes.len().to_string();
        out.extend_from_slice(len_str.as_bytes());
        out.push(b':');
        out.extend_from_slice(bytes);
    }

    fn write_value(value: &DataValue, out: &mut Vec<u8>) {
        match value {
            DataValue::Bool(b) => {
                out.extend_from_slice(if *b { b"i1e" } else { b"i0e" });
            }
            DataValue::Int(n) => {
                out.push(b'i');
                out.extend_from_slice(n.to_string().as_bytes());
                out.push(b'e');
            }
            DataValue::Float(f) => write_bytes(f.to_string().as_bytes(), out),
            DataValue::String(s) => write_bytes(s.as_bytes(), out),
            DataValue::Bytes(b) => write_bytes(b, out),
            DataValue::Array(items) => {
                out.push(b'l');
                for item in items {
                    write_value(item, out);
                }
                out.push(b'e');
            }
            DataValue::Map(entries) => {
                out.push(b'd');
                let mut sorted: Vec<(Vec<u8>, &DataValue)> = entries
                    .iter()
                    .map(|(k, v)| {
                        let key_bytes = match k {
                            DataValue::String(s) => s.as_bytes().to_vec(),
                            DataValue::Bytes(b) => b.clone(),
                            other => stringify_scalar(other).into_bytes(),
                        };
                        (key_bytes, v)
                    })
                    .collect();
                sorted.sort_by(|a, b| a.0.cmp(&b.0));
                for (kb, v) in sorted {
                    write_bytes(&kb, out);
                    write_value(v, out);
                }
                out.push(b'e');
            }
            _ => write_bytes(b"", out),
        }
    }
}

#[cfg(feature = "bencode-decode")]
pub use decode::BencodeDecoder;
#[cfg(feature = "bencode-encode")]
pub use encode::BencodeEncoder;
