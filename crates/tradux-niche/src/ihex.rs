//! Intel HEX firmware record codec (`ihex`).
//!
//! Decodes Intel HEX records (`.hex`, `.ihex`) into [`tradux_core::Media::Code`]
//! carrying both the decoded binary payload (`binary: Some(bytes)`) and the
//! textual record source, and encodes [`tradux_core::Media::Code`] back into
//! canonical Intel HEX records.
//!
//! # Specification
//!
//! Implemented clean-room from the Intel Hexadecimal Object File Format
//! Specification (Rev. A, 1988):
//! <https://developer.arm.com/documentation/ka003292/latest/>

use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Medium;

/// Static format descriptor for Intel HEX.
pub static FORMAT_INFO: FormatInfo = FormatInfo {
    id: FormatId::new("ihex"),
    name: "Intel HEX",
    medium: Medium::Code,
    extensions: &["hex", "ihex"],
    mime_types: &["application/octet-stream", "text/plain"],
    lossless: true,
};

#[cfg(feature = "ihex-decode")]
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

    /// Decoder for Intel HEX (`.hex`, `.ihex`) files.
    #[derive(Debug, Default, Clone, Copy)]
    pub struct IhexDecoder;

    impl IhexDecoder {
        /// Construct a new [`IhexDecoder`].
        #[must_use]
        pub const fn new() -> Self {
            Self
        }
    }

    impl Decoder for IhexDecoder {
        fn format(&self) -> &FormatInfo {
            &FORMAT_INFO
        }

        fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
            let text = read_utf8(src, "ihex")?;
            let binary = parse_ihex(&text)?;
            let mut code = Code::from_binary("ihex", binary);
            code.source = text;
            Ok(Media::code(code))
        }
    }

    fn parse_ihex(input: &str) -> Result<Vec<u8>> {
        let mut image = Vec::new();
        let mut base_addr: u32 = 0;
        let mut saw_eof = false;

        for (line_idx, raw_line) in input.lines().enumerate() {
            let line = raw_line.trim();
            if line.is_empty() {
                continue;
            }
            let Some(hex_body) = line.strip_prefix(':') else {
                return Err(Error::decode(
                    FormatId::new("ihex"),
                    format!("line {}: record missing leading ':'", line_idx + 1),
                ));
            };
            let hex_bytes = hex_body.as_bytes();
            if hex_bytes.len() < 10 || !hex_bytes.len().is_multiple_of(2) {
                return Err(Error::decode(
                    FormatId::new("ihex"),
                    format!("line {}: invalid Intel HEX record length", line_idx + 1),
                ));
            }

            let mut record = Vec::with_capacity(hex_bytes.len() / 2);
            for pair in hex_bytes.as_chunks::<2>().0 {
                let b = parse_hex_byte(pair).ok_or_else(|| {
                    Error::decode(
                        FormatId::new("ihex"),
                        format!("line {}: invalid hex byte", line_idx + 1),
                    )
                })?;
                record.push(b);
            }

            if apply_record(&record, line_idx + 1, &mut base_addr, &mut image)? {
                saw_eof = true;
                break;
            }
        }

        if !saw_eof {
            return Err(Error::decode(
                FormatId::new("ihex"),
                "missing Intel HEX EOF record (:00000001FF)",
            ));
        }

        Ok(image)
    }

    fn apply_record(
        record: &[u8],
        line_num: usize,
        base_addr: &mut u32,
        image: &mut Vec<u8>,
    ) -> Result<bool> {
        let data_len = usize::from(record[0]);
        if record.len() != data_len + 5 {
            return Err(Error::decode(
                FormatId::new("ihex"),
                format!(
                    "line {line_num}: declared length {data_len} does not match record size {}",
                    record.len() - 5
                ),
            ));
        }

        let sum = record.iter().fold(0_u8, |acc, &b| acc.wrapping_add(b));
        if sum != 0 {
            return Err(Error::decode(
                FormatId::new("ihex"),
                format!("line {line_num}: checksum mismatch"),
            ));
        }

        let addr_offset = u16::from_be_bytes([record[1], record[2]]);
        let rec_type = record[3];
        let data = &record[4..4 + data_len];

        match rec_type {
            0x00 => {
                let start = base_addr
                    .checked_add(u32::from(addr_offset))
                    .ok_or_else(|| Error::decode(FormatId::new("ihex"), "address overflow"))?
                    as usize;
                let end = start
                    .checked_add(data.len())
                    .ok_or_else(|| Error::decode(FormatId::new("ihex"), "address end overflow"))?;
                if end > MAX_IMAGE_BYTES {
                    return Err(Error::decode(
                        FormatId::new("ihex"),
                        format!("decoded image size {end} exceeds {MAX_IMAGE_BYTES} byte limit"),
                    ));
                }
                if image.len() < end {
                    image.resize(end, 0);
                }
                image[start..end].copy_from_slice(data);
                Ok(false)
            }
            0x01 => Ok(true),
            0x02 => {
                if data.len() != 2 {
                    return Err(Error::decode(
                        FormatId::new("ihex"),
                        format!("line {line_num}: extended segment address must be 2 bytes"),
                    ));
                }
                let seg = u32::from(u16::from_be_bytes([data[0], data[1]]));
                *base_addr = seg << 4;
                Ok(false)
            }
            0x04 => {
                if data.len() != 2 {
                    return Err(Error::decode(
                        FormatId::new("ihex"),
                        format!("line {line_num}: extended linear address must be 2 bytes"),
                    ));
                }
                let upper = u32::from(u16::from_be_bytes([data[0], data[1]]));
                *base_addr = upper << 16;
                Ok(false)
            }
            0x03 | 0x05 => Ok(false),
            other => Err(Error::decode(
                FormatId::new("ihex"),
                format!("line {line_num}: unsupported record type 0x{other:02X}"),
            )),
        }
    }
}

#[cfg(feature = "ihex-encode")]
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

    /// Encoder for Intel HEX (`.hex`, `.ihex`) files.
    #[derive(Debug, Default, Clone, Copy)]
    pub struct IhexEncoder;

    impl IhexEncoder {
        /// Construct a new [`IhexEncoder`].
        #[must_use]
        pub const fn new() -> Self {
            Self
        }
    }

    impl Encoder for IhexEncoder {
        fn format(&self) -> &FormatInfo {
            &FORMAT_INFO
        }

        fn lossiness(&self, media: &Media) -> Lossiness {
            let Media::Code { code, metadata } = media else {
                return Lossiness::lossy(Cost::LOSSY, vec!["incompatible medium"]);
            };
            let mut reasons = Vec::new();
            if !metadata.is_empty() {
                reasons.push("Intel HEX does not store side-bag metadata");
            }
            if code.binary.is_none() {
                reasons.push("Intel HEX encodes textual source as raw UTF-8 bytes");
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
                    FormatId::new("ihex"),
                    "payload exceeds 32-bit Intel HEX address space",
                ));
            }
            let text = encode_ihex(payload);
            dst.write_all(text.as_bytes())?;
            Ok(())
        }
    }

    fn write_record(out: &mut String, addr: u16, rec_type: u8, data: &[u8]) {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "data chunk length is at most 16 bytes"
        )]
        let len = data.len() as u8;
        let [hi, lo] = addr.to_be_bytes();
        let mut sum = len.wrapping_add(hi).wrapping_add(lo).wrapping_add(rec_type);
        let _ = write!(out, ":{len:02X}{addr:04X}{rec_type:02X}");
        for &b in data {
            sum = sum.wrapping_add(b);
            let _ = write!(out, "{b:02X}");
        }
        let checksum = 0_u8.wrapping_sub(sum);
        let _ = writeln!(out, "{checksum:02X}");
    }

    fn encode_ihex(bytes: &[u8]) -> String {
        let mut out = String::new();
        let mut current_upper: u16 = 0;

        for (chunk_idx, chunk) in bytes.chunks(16).enumerate() {
            let addr_usize = chunk_idx * 16;
            #[expect(
                clippy::cast_possible_truncation,
                reason = "payload length was validated to fit in u32"
            )]
            let addr32 = addr_usize as u32;
            let upper = (addr32 >> 16) as u16;
            #[expect(
                clippy::cast_possible_truncation,
                reason = "lower 16 bits of 32-bit address"
            )]
            let lower = addr32 as u16;

            if upper != current_upper {
                write_record(&mut out, 0, 0x04, &upper.to_be_bytes());
                current_upper = upper;
            }
            write_record(&mut out, lower, 0x00, chunk);
        }

        write_record(&mut out, 0, 0x01, &[]);
        out
    }
}

#[cfg(feature = "ihex-decode")]
pub use decode::IhexDecoder;
#[cfg(feature = "ihex-encode")]
pub use encode::IhexEncoder;
