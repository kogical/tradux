//! Motorola S-record firmware codec (`srec`).
//!
//! Decodes Motorola S-record files (`.srec`, `.s19`, `.s28`, `.s37`) into
//! [`tradux_core::Media::Code`] carrying both the decoded binary payload
//! (`binary: Some(bytes)`) and the textual record source, and encodes
//! [`tradux_core::Media::Code`] back into canonical S-record lines.
//!
//! # Specification
//!
//! Implemented clean-room from the public Motorola S-record specification
//! (M68000 Family Programmer's Reference Manual, Appendix C):
//! <https://en.wikipedia.org/wiki/SREC_(file_format)>

use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Medium;

/// Static format descriptor for Motorola S-record.
pub static FORMAT_INFO: FormatInfo = FormatInfo {
    id: FormatId::new("srec"),
    name: "Motorola S-record",
    medium: Medium::Code,
    extensions: &["srec", "s19", "s28", "s37"],
    mime_types: &["application/octet-stream", "text/plain"],
    lossless: true,
};

#[cfg(feature = "srec-decode")]
mod decode {
    use tradux_core::Code;
    use tradux_core::Decoder;
    use tradux_core::Error;
    use tradux_core::FormatId;
    use tradux_core::FormatInfo;
    use tradux_core::Media;
    use tradux_core::ReadSeek;
    use tradux_core::Result;

    use super::FORMAT_INFO;
    use crate::util::parse_hex_byte;
    use crate::util::read_utf8;

    /// Maximum decoded binary image size (16 MiB) to prevent OOM on sparse addresses.
    const MAX_IMAGE_BYTES: usize = 16 * 1024 * 1024;

    /// Decoder for Motorola S-record (`.srec`, `.s19`, `.s28`, `.s37`) files.
    #[derive(Debug, Default, Clone, Copy)]
    pub struct SrecDecoder;

    impl SrecDecoder {
        /// Construct a new [`SrecDecoder`].
        #[must_use]
        pub const fn new() -> Self {
            Self
        }
    }

    impl Decoder for SrecDecoder {
        fn format(&self) -> &FormatInfo {
            &FORMAT_INFO
        }

        fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
            let text = read_utf8(src, "srec")?;
            let binary = parse_srec(&text)?;
            let mut code = Code::from_binary("srec", binary);
            code.source = text;
            Ok(Media::code(code))
        }
    }

    fn parse_srec(input: &str) -> Result<Vec<u8>> {
        let mut image = Vec::new();
        let mut saw_term = false;

        for (line_idx, raw_line) in input.lines().enumerate() {
            let line = raw_line.trim();
            if line.is_empty() {
                continue;
            }
            let bytes = line.as_bytes();
            if bytes.len() < 10 || bytes[0] != b'S' {
                return Err(Error::decode(
                    FormatId::new("srec"),
                    format!("line {}: invalid S-record prefix or length", line_idx + 1),
                ));
            }
            let rec_type = bytes[1];
            let hex_body = &bytes[2..];
            if !hex_body.len().is_multiple_of(2) {
                return Err(Error::decode(
                    FormatId::new("srec"),
                    format!("line {}: odd number of hex digits", line_idx + 1),
                ));
            }

            let mut record = Vec::with_capacity(hex_body.len() / 2);
            for pair in hex_body.as_chunks::<2>().0 {
                let b = parse_hex_byte(pair).ok_or_else(|| {
                    Error::decode(
                        FormatId::new("srec"),
                        format!("line {}: invalid hex byte", line_idx + 1),
                    )
                })?;
                record.push(b);
            }

            let count = usize::from(record[0]);
            if count < 3 || record.len() != count + 1 {
                return Err(Error::decode(
                    FormatId::new("srec"),
                    format!(
                        "line {}: byte count {count} does not match record size {}",
                        line_idx + 1,
                        record.len() - 1
                    ),
                ));
            }

            let sum = record.iter().fold(0_u8, |acc, &b| acc.wrapping_add(b));
            if sum != 0xFF {
                return Err(Error::decode(
                    FormatId::new("srec"),
                    format!("line {}: checksum mismatch", line_idx + 1),
                ));
            }

            let payload = &record[1..record.len() - 1];
            match rec_type {
                b'0' | b'5' | b'6' => {}
                b'1' => write_data(&mut image, payload, 2, line_idx + 1)?,
                b'2' => write_data(&mut image, payload, 3, line_idx + 1)?,
                b'3' => write_data(&mut image, payload, 4, line_idx + 1)?,
                b'7' | b'8' | b'9' => {
                    saw_term = true;
                    break;
                }
                other => {
                    return Err(Error::decode(
                        FormatId::new("srec"),
                        format!(
                            "line {}: unsupported S-record type 'S{}'",
                            line_idx + 1,
                            char::from(other)
                        ),
                    ));
                }
            }
        }

        if !saw_term {
            return Err(Error::decode(
                FormatId::new("srec"),
                "missing S-record termination record (S7/S8/S9)",
            ));
        }

        Ok(image)
    }

    fn write_data(
        image: &mut Vec<u8>,
        payload: &[u8],
        addr_len: usize,
        line_num: usize,
    ) -> Result<()> {
        if payload.len() < addr_len {
            return Err(Error::decode(
                FormatId::new("srec"),
                format!("line {line_num}: S-record shorter than address width"),
            ));
        }
        let mut addr: u32 = 0;
        for &b in &payload[..addr_len] {
            addr = (addr << 8) | u32::from(b);
        }
        let data = &payload[addr_len..];
        let start = addr as usize;
        let end = start
            .checked_add(data.len())
            .ok_or_else(|| Error::decode(FormatId::new("srec"), "address overflow"))?;
        if end > MAX_IMAGE_BYTES {
            return Err(Error::decode(
                FormatId::new("srec"),
                format!("decoded image size {end} exceeds {MAX_IMAGE_BYTES} byte limit"),
            ));
        }
        if image.len() < end {
            image.resize(end, 0);
        }
        image[start..end].copy_from_slice(data);
        Ok(())
    }
}

#[cfg(feature = "srec-encode")]
mod encode {
    use std::fmt::Write as _;
    use std::io;

    use tradux_core::Cost;
    use tradux_core::Encoder;
    use tradux_core::Error;
    use tradux_core::FormatId;
    use tradux_core::FormatInfo;
    use tradux_core::Lossiness;
    use tradux_core::Media;
    use tradux_core::Medium;
    use tradux_core::Result;

    use super::FORMAT_INFO;

    /// Encoder for Motorola S-record (`.srec`, `.s19`, `.s28`, `.s37`) files.
    #[derive(Debug, Default, Clone, Copy)]
    pub struct SrecEncoder;

    impl SrecEncoder {
        /// Construct a new [`SrecEncoder`].
        #[must_use]
        pub const fn new() -> Self {
            Self
        }
    }

    impl Encoder for SrecEncoder {
        fn format(&self) -> &FormatInfo {
            &FORMAT_INFO
        }

        fn lossiness(&self, media: &Media) -> Lossiness {
            let Media::Code { code, metadata } = media else {
                return Lossiness::lossy(Cost::LOSSY, vec!["incompatible medium"]);
            };
            let mut reasons = Vec::new();
            if !metadata.is_empty() {
                reasons.push("Motorola S-record does not store side-bag metadata");
            }
            if code.binary.is_none() {
                reasons.push("Motorola S-record encodes textual source as raw UTF-8 bytes");
            }
            if reasons.is_empty() {
                Lossiness::lossless()
            } else {
                Lossiness::lossy(Cost::LOSSY, reasons)
            }
        }

        fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
            let Media::Code { code, .. } = media else {
                return Err(Error::IncompatibleMedium {
                    expected: Medium::Code,
                    actual: media.medium(),
                });
            };
            let payload = code.binary.as_deref().unwrap_or(code.source.as_bytes());
            if payload.len() > u32::MAX as usize {
                return Err(Error::encode(
                    FormatId::new("srec"),
                    "payload exceeds 32-bit S-record address space",
                ));
            }
            let text = encode_srec(payload);
            dst.write_all(text.as_bytes())?;
            Ok(())
        }
    }

    fn write_record(out: &mut String, rec_type: char, addr_bytes: &[u8], data: &[u8]) {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "record byte count is at most 4 + 16 + 1 = 21"
        )]
        let count = (addr_bytes.len() + data.len() + 1) as u8;
        let mut sum = count;
        let _ = write!(out, "S{rec_type}{count:02X}");
        for &b in addr_bytes {
            sum = sum.wrapping_add(b);
            let _ = write!(out, "{b:02X}");
        }
        for &b in data {
            sum = sum.wrapping_add(b);
            let _ = write!(out, "{b:02X}");
        }
        let checksum = !sum;
        let _ = writeln!(out, "{checksum:02X}");
    }

    fn encode_srec(bytes: &[u8]) -> String {
        let mut out = String::new();
        let (data_type, term_type, addr_len): (char, char, usize) = if bytes.len() <= 0xFFFF {
            ('1', '9', 2)
        } else if bytes.len() <= 0xFF_FFFF {
            ('2', '8', 3)
        } else {
            ('3', '7', 4)
        };

        for (chunk_idx, chunk) in bytes.chunks(16).enumerate() {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "payload length was validated to fit in u32"
            )]
            let addr = (chunk_idx * 16) as u32;
            let be = addr.to_be_bytes();
            write_record(&mut out, data_type, &be[4 - addr_len..], chunk);
        }

        let zero = [0_u8; 4];
        write_record(&mut out, term_type, &zero[..addr_len], &[]);
        out
    }
}

#[cfg(feature = "srec-decode")]
pub use decode::SrecDecoder;
#[cfg(feature = "srec-encode")]
pub use encode::SrecEncoder;
