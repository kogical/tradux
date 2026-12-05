//! Single-stream compression format handlers (`gzip`, `zlib`, `bzip2`, `xz`,
//! `lzma`, `zstd`, `brotli`, `lz4`).
//!
//! Each single-stream format decodes into a single-entry [`tradux_core::Archive`]
//! and encodes the primary regular file entry from an [`tradux_core::Archive`],
//! declaring lossiness whenever additional entries or unsupported metadata are
//! present.
//!
//! Public specifications:
//! - GZIP: RFC 1952 (<https://datatracker.ietf.org/doc/html/rfc1952>)
//! - ZLIB: RFC 1950 (<https://datatracker.ietf.org/doc/html/rfc1950>)
//! - BZIP2: <https://github.com/dsnet/compress/blob/master/doc/bzip2-format.pdf>
//! - XZ: <https://tukaani.org/xz/xz-file-format.txt>
//! - LZMA: <https://www.7-zip.org/sdk.html>
//! - Zstandard: RFC 8878 (<https://datatracker.ietf.org/doc/html/rfc8878>)
//! - Brotli: RFC 7932 (<https://datatracker.ietf.org/doc/html/rfc7932>)
//! - LZ4 Frame: <https://github.com/lz4/lz4/blob/dev/doc/lz4_Frame_format.md>

#[cfg(any(
    feature = "gzip-decode",
    feature = "gzip-encode",
    feature = "zlib-decode",
    feature = "zlib-encode",
    feature = "bzip2-decode",
    feature = "bzip2-encode",
    feature = "xz-decode",
    feature = "xz-encode",
    feature = "lzma-decode",
    feature = "lzma-encode",
    feature = "zstd-decode",
    feature = "zstd-encode",
    feature = "brotli-decode",
    feature = "brotli-encode",
    feature = "lz4-decode",
    feature = "lz4-encode",
))]
use std::io;

#[cfg(any(
    feature = "gzip-decode",
    feature = "gzip-encode",
    feature = "zlib-decode",
    feature = "zlib-encode",
    feature = "bzip2-decode",
    feature = "bzip2-encode",
    feature = "xz-decode",
    feature = "xz-encode",
    feature = "lzma-decode",
    feature = "lzma-encode",
    feature = "zstd-decode",
    feature = "zstd-encode",
    feature = "brotli-decode",
    feature = "brotli-encode",
    feature = "lz4-decode",
    feature = "lz4-encode",
))]
use tradux_core::{Error, FormatId, FormatInfo, Media, Medium, Result};

#[cfg(any(
    feature = "gzip-decode",
    feature = "zlib-decode",
    feature = "bzip2-decode",
    feature = "xz-decode",
    feature = "lzma-decode",
    feature = "zstd-decode",
    feature = "brotli-decode",
    feature = "lz4-decode",
))]
use tradux_core::{Decoder, ReadSeek};

#[cfg(any(
    feature = "gzip-encode",
    feature = "zlib-encode",
    feature = "bzip2-encode",
    feature = "xz-encode",
    feature = "lzma-encode",
    feature = "zstd-encode",
    feature = "brotli-encode",
    feature = "lz4-encode",
))]
use tradux_core::{Encoder, Lossiness};

/// Format descriptor for GZIP (`gzip`).
#[cfg(any(feature = "gzip-decode", feature = "gzip-encode"))]
pub static GZIP_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("gzip"),
    name: "GZIP",
    medium: Medium::Archive,
    extensions: &["gz"],
    mime_types: &["application/gzip"],
    lossless: true,
};

/// Format descriptor for ZLIB (`zlib`).
#[cfg(any(feature = "zlib-decode", feature = "zlib-encode"))]
pub static ZLIB_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("zlib"),
    name: "ZLIB",
    medium: Medium::Archive,
    extensions: &["zz", "zlib"],
    mime_types: &["application/zlib"],
    lossless: true,
};

/// Format descriptor for BZIP2 (`bzip2`).
#[cfg(any(feature = "bzip2-decode", feature = "bzip2-encode"))]
pub static BZIP2_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("bzip2"),
    name: "BZIP2",
    medium: Medium::Archive,
    extensions: &["bz2"],
    mime_types: &["application/x-bzip2"],
    lossless: true,
};

/// Format descriptor for XZ (`xz`).
#[cfg(any(feature = "xz-decode", feature = "xz-encode"))]
pub static XZ_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("xz"),
    name: "XZ",
    medium: Medium::Archive,
    extensions: &["xz"],
    mime_types: &["application/x-xz"],
    lossless: true,
};

/// Format descriptor for LZMA (`lzma`).
#[cfg(any(feature = "lzma-decode", feature = "lzma-encode"))]
pub static LZMA_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("lzma"),
    name: "LZMA",
    medium: Medium::Archive,
    extensions: &["lzma"],
    mime_types: &["application/x-lzma"],
    lossless: true,
};

/// Format descriptor for Zstandard (`zstd`).
#[cfg(any(feature = "zstd-decode", feature = "zstd-encode"))]
pub static ZSTD_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("zstd"),
    name: "Zstandard",
    medium: Medium::Archive,
    extensions: &["zst", "zstd"],
    mime_types: &["application/zstd"],
    lossless: true,
};

/// Format descriptor for Brotli (`brotli`).
#[cfg(any(feature = "brotli-decode", feature = "brotli-encode"))]
pub static BROTLI_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("brotli"),
    name: "Brotli",
    medium: Medium::Archive,
    extensions: &["br"],
    mime_types: &["application/x-br", "application/brotli"],
    lossless: true,
};

/// Format descriptor for LZ4 frame (`lz4`).
#[cfg(any(feature = "lz4-decode", feature = "lz4-encode"))]
pub static LZ4_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("lz4"),
    name: "LZ4",
    medium: Medium::Archive,
    extensions: &["lz4"],
    mime_types: &["application/x-lz4"],
    lossless: true,
};

// ---------------- GZIP ----------------

/// Decoder for GZIP streams (RFC 1952).
#[cfg(feature = "gzip-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct GzipDecoder;

#[cfg(feature = "gzip-decode")]
impl Decoder for GzipDecoder {
    fn format(&self) -> &FormatInfo {
        &GZIP_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut decoder = flate2::read::GzDecoder::new(src);
        let (path, mtime) = if let Some(header) = decoder.header() {
            let name = header
                .filename()
                .and_then(|bytes| std::str::from_utf8(bytes).ok())
                .map(crate::common::normalize_path)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| crate::common::DEFAULT_STREAM_NAME.to_owned());
            let ts = (header.mtime() != 0).then(|| i64::from(header.mtime()));
            (name, ts)
        } else {
            (crate::common::DEFAULT_STREAM_NAME.to_owned(), None)
        };
        let mut data = Vec::new();
        io::Read::read_to_end(&mut decoder, &mut data).map_err(|err| {
            Error::decode(
                GZIP_FORMAT.id.clone(),
                format!("invalid gzip stream: {err}"),
            )
        })?;
        Ok(crate::common::single_entry_media(path, data, mtime))
    }
}

/// Encoder for GZIP streams (RFC 1952).
#[cfg(feature = "gzip-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct GzipEncoder;

#[cfg(feature = "gzip-encode")]
impl Encoder for GzipEncoder {
    fn format(&self) -> &FormatInfo {
        &GZIP_FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        crate::common::single_stream_lossiness(media, true, true)
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let archive = crate::common::expect_archive(media)?;
        let entry = crate::common::single_stream_entry(archive);
        let payload = entry.map_or(&[][..], |e| e.data.as_slice());
        let mtime = entry
            .and_then(|e| e.mtime)
            .and_then(|t| u32::try_from(t).ok())
            .unwrap_or(0);
        let mut builder = flate2::GzBuilder::new().mtime(mtime);
        if let Some(e) = entry
            && !e.path.is_empty()
        {
            builder = builder.filename(e.path.as_bytes());
        }
        let mut encoder = builder.write(dst, flate2::Compression::default());
        io::Write::write_all(&mut encoder, payload)?;
        encoder.finish()?;
        Ok(())
    }
}

// ---------------- ZLIB ----------------

/// Decoder for ZLIB streams (RFC 1950).
#[cfg(feature = "zlib-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct ZlibDecoder;

#[cfg(feature = "zlib-decode")]
impl Decoder for ZlibDecoder {
    fn format(&self) -> &FormatInfo {
        &ZLIB_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut decoder = flate2::read::ZlibDecoder::new(src);
        let mut data = Vec::new();
        io::Read::read_to_end(&mut decoder, &mut data).map_err(|err| {
            Error::decode(
                ZLIB_FORMAT.id.clone(),
                format!("invalid zlib stream: {err}"),
            )
        })?;
        Ok(crate::common::single_entry_media(
            crate::common::DEFAULT_STREAM_NAME.to_owned(),
            data,
            None,
        ))
    }
}

/// Encoder for ZLIB streams (RFC 1950).
#[cfg(feature = "zlib-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct ZlibEncoder;

#[cfg(feature = "zlib-encode")]
impl Encoder for ZlibEncoder {
    fn format(&self) -> &FormatInfo {
        &ZLIB_FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        crate::common::single_stream_lossiness(media, false, false)
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let archive = crate::common::expect_archive(media)?;
        let payload =
            crate::common::single_stream_entry(archive).map_or(&[][..], |e| e.data.as_slice());
        let mut encoder = flate2::write::ZlibEncoder::new(dst, flate2::Compression::default());
        io::Write::write_all(&mut encoder, payload)?;
        encoder.finish()?;
        Ok(())
    }
}

// ---------------- BZIP2 ----------------

/// Decoder for BZIP2 streams.
#[cfg(feature = "bzip2-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct Bzip2Decoder;

#[cfg(feature = "bzip2-decode")]
impl Decoder for Bzip2Decoder {
    fn format(&self) -> &FormatInfo {
        &BZIP2_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut decoder = bzip2::read::BzDecoder::new(src);
        let mut data = Vec::new();
        io::Read::read_to_end(&mut decoder, &mut data).map_err(|err| {
            Error::decode(
                BZIP2_FORMAT.id.clone(),
                format!("invalid bzip2 stream: {err}"),
            )
        })?;
        Ok(crate::common::single_entry_media(
            crate::common::DEFAULT_STREAM_NAME.to_owned(),
            data,
            None,
        ))
    }
}

/// Encoder for BZIP2 streams.
#[cfg(feature = "bzip2-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct Bzip2Encoder;

#[cfg(feature = "bzip2-encode")]
impl Encoder for Bzip2Encoder {
    fn format(&self) -> &FormatInfo {
        &BZIP2_FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        crate::common::single_stream_lossiness(media, false, false)
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let archive = crate::common::expect_archive(media)?;
        let payload =
            crate::common::single_stream_entry(archive).map_or(&[][..], |e| e.data.as_slice());
        let mut encoder = bzip2::write::BzEncoder::new(dst, bzip2::Compression::default());
        io::Write::write_all(&mut encoder, payload)?;
        encoder.finish()?;
        Ok(())
    }
}

// ---------------- XZ ----------------

/// Decoder for XZ streams.
#[cfg(feature = "xz-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct XzDecoder;

#[cfg(feature = "xz-decode")]
impl Decoder for XzDecoder {
    fn format(&self) -> &FormatInfo {
        &XZ_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let raw = crate::common::read_all(src)?;
        let mut data = Vec::new();
        lzma_rs::xz_decompress(&mut io::Cursor::new(&raw), &mut data).map_err(|err| {
            Error::decode(XZ_FORMAT.id.clone(), format!("invalid xz stream: {err}"))
        })?;
        Ok(crate::common::single_entry_media(
            crate::common::DEFAULT_STREAM_NAME.to_owned(),
            data,
            None,
        ))
    }
}

/// Encoder for XZ streams.
#[cfg(feature = "xz-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct XzEncoder;

#[cfg(feature = "xz-encode")]
impl Encoder for XzEncoder {
    fn format(&self) -> &FormatInfo {
        &XZ_FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        crate::common::single_stream_lossiness(media, false, false)
    }

    fn encode(&self, media: &Media, mut dst: &mut dyn io::Write) -> Result<()> {
        let archive = crate::common::expect_archive(media)?;
        let payload =
            crate::common::single_stream_entry(archive).map_or(&[][..], |e| e.data.as_slice());
        lzma_rs::xz_compress(&mut io::Cursor::new(payload), &mut dst).map_err(|err| {
            Error::encode(
                XZ_FORMAT.id.clone(),
                format!("failed to compress xz stream: {err}"),
            )
        })?;
        Ok(())
    }
}

// ---------------- LZMA ----------------

/// Decoder for legacy `.lzma` streams.
#[cfg(feature = "lzma-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct LzmaDecoder;

#[cfg(feature = "lzma-decode")]
impl Decoder for LzmaDecoder {
    fn format(&self) -> &FormatInfo {
        &LZMA_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let raw = crate::common::read_all(src)?;
        let mut data = Vec::new();
        lzma_rs::lzma_decompress(&mut io::Cursor::new(&raw), &mut data).map_err(|err| {
            Error::decode(
                LZMA_FORMAT.id.clone(),
                format!("invalid lzma stream: {err}"),
            )
        })?;
        Ok(crate::common::single_entry_media(
            crate::common::DEFAULT_STREAM_NAME.to_owned(),
            data,
            None,
        ))
    }
}

/// Encoder for legacy `.lzma` streams.
#[cfg(feature = "lzma-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct LzmaEncoder;

#[cfg(feature = "lzma-encode")]
impl Encoder for LzmaEncoder {
    fn format(&self) -> &FormatInfo {
        &LZMA_FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        crate::common::single_stream_lossiness(media, false, false)
    }

    fn encode(&self, media: &Media, mut dst: &mut dyn io::Write) -> Result<()> {
        let archive = crate::common::expect_archive(media)?;
        let payload =
            crate::common::single_stream_entry(archive).map_or(&[][..], |e| e.data.as_slice());
        lzma_rs::lzma_compress(&mut io::Cursor::new(payload), &mut dst).map_err(|err| {
            Error::encode(
                LZMA_FORMAT.id.clone(),
                format!("failed to compress lzma stream: {err}"),
            )
        })?;
        Ok(())
    }
}

// ---------------- ZSTD ----------------

/// Decoder for Zstandard streams (RFC 8878).
#[cfg(feature = "zstd-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct ZstdDecoder;

#[cfg(feature = "zstd-decode")]
impl Decoder for ZstdDecoder {
    fn format(&self) -> &FormatInfo {
        &ZSTD_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let raw = crate::common::read_all(src)?;
        let mut decoder =
            ruzstd::decoding::StreamingDecoder::new(io::Cursor::new(&raw)).map_err(|err| {
                Error::decode(
                    ZSTD_FORMAT.id.clone(),
                    format!("invalid zstd stream: {err}"),
                )
            })?;
        let mut data = Vec::new();
        io::Read::read_to_end(&mut decoder, &mut data).map_err(|err| {
            Error::decode(
                ZSTD_FORMAT.id.clone(),
                format!("failed to decompress zstd stream: {err}"),
            )
        })?;
        Ok(crate::common::single_entry_media(
            crate::common::DEFAULT_STREAM_NAME.to_owned(),
            data,
            None,
        ))
    }
}

/// Encoder for Zstandard streams (RFC 8878).
#[cfg(feature = "zstd-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct ZstdEncoder;

#[cfg(feature = "zstd-encode")]
impl Encoder for ZstdEncoder {
    fn format(&self) -> &FormatInfo {
        &ZSTD_FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        crate::common::single_stream_lossiness(media, false, false)
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let archive = crate::common::expect_archive(media)?;
        let payload =
            crate::common::single_stream_entry(archive).map_or(&[][..], |e| e.data.as_slice());
        let compressed =
            ruzstd::encoding::compress_to_vec(payload, ruzstd::encoding::CompressionLevel::Fastest);
        dst.write_all(&compressed)?;
        Ok(())
    }
}

// ---------------- BROTLI ----------------

/// Decoder for Brotli streams (RFC 7932).
#[cfg(feature = "brotli-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct BrotliDecoder;

#[cfg(feature = "brotli-decode")]
impl Decoder for BrotliDecoder {
    fn format(&self) -> &FormatInfo {
        &BROTLI_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let raw = crate::common::read_all(src)?;
        let mut data = Vec::new();
        brotli::BrotliDecompress(&mut io::Cursor::new(&raw), &mut data).map_err(|err| {
            Error::decode(
                BROTLI_FORMAT.id.clone(),
                format!("invalid brotli stream: {err}"),
            )
        })?;
        Ok(crate::common::single_entry_media(
            crate::common::DEFAULT_STREAM_NAME.to_owned(),
            data,
            None,
        ))
    }
}

/// Encoder for Brotli streams (RFC 7932).
#[cfg(feature = "brotli-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct BrotliEncoder;

#[cfg(feature = "brotli-encode")]
impl Encoder for BrotliEncoder {
    fn format(&self) -> &FormatInfo {
        &BROTLI_FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        crate::common::single_stream_lossiness(media, false, false)
    }

    fn encode(&self, media: &Media, mut dst: &mut dyn io::Write) -> Result<()> {
        let archive = crate::common::expect_archive(media)?;
        let payload =
            crate::common::single_stream_entry(archive).map_or(&[][..], |e| e.data.as_slice());
        let params = brotli::enc::BrotliEncoderParams::default();
        brotli::BrotliCompress(&mut io::Cursor::new(payload), &mut dst, &params).map_err(
            |err| {
                Error::encode(
                    BROTLI_FORMAT.id.clone(),
                    format!("failed to compress brotli stream: {err}"),
                )
            },
        )?;
        Ok(())
    }
}

// ---------------- LZ4 ----------------

/// Decoder for LZ4 frame streams.
#[cfg(feature = "lz4-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct Lz4Decoder;

#[cfg(feature = "lz4-decode")]
impl Decoder for Lz4Decoder {
    fn format(&self) -> &FormatInfo {
        &LZ4_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let raw = crate::common::read_all(src)?;
        let mut decoder = lz4_flex::frame::FrameDecoder::new(io::Cursor::new(&raw));
        let mut data = Vec::new();
        io::Read::read_to_end(&mut decoder, &mut data).map_err(|err| {
            Error::decode(LZ4_FORMAT.id.clone(), format!("invalid lz4 frame: {err}"))
        })?;
        Ok(crate::common::single_entry_media(
            crate::common::DEFAULT_STREAM_NAME.to_owned(),
            data,
            None,
        ))
    }
}

/// Encoder for LZ4 frame streams.
#[cfg(feature = "lz4-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct Lz4Encoder;

#[cfg(feature = "lz4-encode")]
impl Encoder for Lz4Encoder {
    fn format(&self) -> &FormatInfo {
        &LZ4_FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        crate::common::single_stream_lossiness(media, false, false)
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let archive = crate::common::expect_archive(media)?;
        let payload =
            crate::common::single_stream_entry(archive).map_or(&[][..], |e| e.data.as_slice());
        let mut encoder = lz4_flex::frame::FrameEncoder::new(dst);
        io::Write::write_all(&mut encoder, payload)?;
        encoder.finish().map_err(|err| {
            Error::encode(
                LZ4_FORMAT.id.clone(),
                format!("failed to finalize lz4 frame: {err}"),
            )
        })?;
        Ok(())
    }
}
