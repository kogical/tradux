//! Shared internal helpers for `tradux-niche` codecs.

#[cfg(any(
    feature = "bencode-decode",
    feature = "dotenv-decode",
    feature = "ihex-decode",
    feature = "ini-decode",
    feature = "properties-decode",
    feature = "sexp-decode",
    feature = "srec-decode",
    feature = "vox-decode",
    feature = "xbm-decode",
))]
use std::io::Read as _;

#[cfg(any(
    feature = "bencode-decode",
    feature = "dotenv-decode",
    feature = "ihex-decode",
    feature = "ini-decode",
    feature = "properties-decode",
    feature = "sexp-decode",
    feature = "srec-decode",
    feature = "vox-decode",
    feature = "xbm-decode",
))]
use tradux_core::Error;
#[cfg(any(
    feature = "bencode-decode",
    feature = "dotenv-decode",
    feature = "ihex-decode",
    feature = "ini-decode",
    feature = "properties-decode",
    feature = "sexp-decode",
    feature = "srec-decode",
    feature = "vox-decode",
    feature = "xbm-decode",
))]
use tradux_core::FormatId;
#[cfg(any(
    feature = "bencode-decode",
    feature = "dotenv-decode",
    feature = "ihex-decode",
    feature = "ini-decode",
    feature = "properties-decode",
    feature = "sexp-decode",
    feature = "srec-decode",
    feature = "vox-decode",
    feature = "xbm-decode",
))]
use tradux_core::ReadSeek;
#[cfg(any(
    feature = "bencode-decode",
    feature = "dotenv-decode",
    feature = "ihex-decode",
    feature = "ini-decode",
    feature = "properties-decode",
    feature = "sexp-decode",
    feature = "srec-decode",
    feature = "vox-decode",
    feature = "xbm-decode",
))]
use tradux_core::Result;

/// Maximum input size accepted by decoders (32 MiB) to guard against OOM on malformed inputs.
#[cfg(any(
    feature = "bencode-decode",
    feature = "dotenv-decode",
    feature = "ihex-decode",
    feature = "ini-decode",
    feature = "properties-decode",
    feature = "sexp-decode",
    feature = "srec-decode",
    feature = "vox-decode",
    feature = "xbm-decode",
))]
pub(crate) const MAX_INPUT_BYTES: usize = 32 * 1024 * 1024;

/// Read all bytes from `src` up to [`MAX_INPUT_BYTES`].
#[cfg(any(
    feature = "bencode-decode",
    feature = "dotenv-decode",
    feature = "ihex-decode",
    feature = "ini-decode",
    feature = "properties-decode",
    feature = "sexp-decode",
    feature = "srec-decode",
    feature = "vox-decode",
    feature = "xbm-decode",
))]
pub(crate) fn read_bounded(src: &mut dyn ReadSeek, format: &'static str) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    let limit = (MAX_INPUT_BYTES as u64).saturating_add(1);
    src.take(limit).read_to_end(&mut buf)?;
    if buf.len() > MAX_INPUT_BYTES {
        return Err(Error::decode(
            FormatId::new(format),
            format!("input exceeds maximum allowed size of {MAX_INPUT_BYTES} bytes"),
        ));
    }
    Ok(buf)
}

/// Read all bytes from `src` and decode as UTF-8.
#[cfg(any(
    feature = "dotenv-decode",
    feature = "ihex-decode",
    feature = "ini-decode",
    feature = "properties-decode",
    feature = "sexp-decode",
    feature = "srec-decode",
    feature = "xbm-decode",
))]
pub(crate) fn read_utf8(src: &mut dyn ReadSeek, format: &'static str) -> Result<String> {
    let bytes = read_bounded(src, format)?;
    String::from_utf8(bytes)
        .map_err(|err| Error::decode(FormatId::new(format), format!("invalid UTF-8: {err}")))
}

/// Parse two ASCII hex digits into a single byte.
#[cfg(any(feature = "ihex-decode", feature = "srec-decode"))]
pub(crate) fn parse_hex_byte(pair: &[u8]) -> Option<u8> {
    if pair.len() != 2 {
        return None;
    }
    let hi = hex_nibble(pair[0])?;
    let lo = hex_nibble(pair[1])?;
    Some((hi << 4) | lo)
}

#[cfg(any(feature = "ihex-decode", feature = "srec-decode"))]
const fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Stringify any [`tradux_core::DataValue`] into a flat human-readable string.
#[cfg(any(
    feature = "bencode-encode",
    feature = "dotenv-encode",
    feature = "ini-encode",
    feature = "properties-encode",
))]
pub(crate) fn stringify_scalar(value: &tradux_core::DataValue) -> String {
    use tradux_core::DataValue;
    match value {
        DataValue::Bool(b) => b.to_string(),
        DataValue::Int(n) => n.to_string(),
        DataValue::Float(f) => f.to_string(),
        DataValue::String(s) => s.clone(),
        DataValue::Bytes(bytes) => {
            use std::fmt::Write as _;
            let mut out = String::with_capacity(bytes.len() * 2);
            for b in bytes {
                let _ = write!(out, "{b:02x}");
            }
            out
        }
        DataValue::Array(items) => {
            let parts: Vec<String> = items.iter().map(stringify_scalar).collect();
            parts.join(",")
        }
        DataValue::Map(entries) => {
            let parts: Vec<String> = entries
                .iter()
                .map(|(k, v)| format!("{}={}", stringify_scalar(k), stringify_scalar(v)))
                .collect();
            parts.join(",")
        }
        _ => String::new(),
    }
}
