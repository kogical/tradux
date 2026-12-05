//! Pure-Rust, WASM-ready archive and compression format handlers for
//! [Tradux](https://crates.io/crates/tradux).
//!
//! All handlers decode into and encode from [`tradux_core::Archive`] and are
//! clean-room implementations written solely from public specifications and
//! permissive Rust crates.
//!
//! # Supported formats
//!
//! - **Multi-entry archives**: `tar`, `zip`, `7z`, `lzh` (decode-only), `cpio`
//!   (`newc`/SVR4), `ar` (Unix/GNU/BSD)
//! - **Compressed TAR wrappers**: `tar-gz`, `tar-bz2`, `tar-xz`, `tar-zst`
//! - **Single-stream compression**: `gzip`, `zlib`, `bzip2`, `xz`, `lzma`,
//!   `zstd`, `brotli`, `lz4`

mod common;

#[cfg(any(feature = "ar-decode", feature = "ar-encode"))]
pub mod ar_fmt;
#[cfg(any(feature = "cpio-decode", feature = "cpio-encode"))]
pub mod cpio_fmt;
#[cfg(feature = "lzh-decode")]
pub mod lzh_fmt;
#[cfg(any(feature = "7z-decode", feature = "7z-encode"))]
pub mod sevenz_fmt;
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
pub mod streams;
#[cfg(any(
    feature = "tar-decode",
    feature = "tar-encode",
    feature = "tar-gz-decode",
    feature = "tar-gz-encode",
    feature = "tar-bz2-decode",
    feature = "tar-bz2-encode",
    feature = "tar-xz-decode",
    feature = "tar-xz-encode",
    feature = "tar-zst-decode",
    feature = "tar-zst-encode",
))]
pub mod tar_fmt;
#[cfg(any(feature = "zip-decode", feature = "zip-encode"))]
pub mod zip_fmt;

use tradux_core::Registry;

/// Register all archive and compression decoders and encoders enabled by
/// Cargo features on `registry`.
pub fn register_all(registry: &mut Registry) {
    #[cfg(feature = "tar-decode")]
    registry.register_decoder(tar_fmt::TarDecoder);
    #[cfg(feature = "tar-encode")]
    registry.register_encoder(tar_fmt::TarEncoder);

    #[cfg(feature = "tar-gz-decode")]
    registry.register_decoder(tar_fmt::TarGzDecoder);
    #[cfg(feature = "tar-gz-encode")]
    registry.register_encoder(tar_fmt::TarGzEncoder);

    #[cfg(feature = "tar-bz2-decode")]
    registry.register_decoder(tar_fmt::TarBz2Decoder);
    #[cfg(feature = "tar-bz2-encode")]
    registry.register_encoder(tar_fmt::TarBz2Encoder);

    #[cfg(feature = "tar-xz-decode")]
    registry.register_decoder(tar_fmt::TarXzDecoder);
    #[cfg(feature = "tar-xz-encode")]
    registry.register_encoder(tar_fmt::TarXzEncoder);

    #[cfg(feature = "tar-zst-decode")]
    registry.register_decoder(tar_fmt::TarZstDecoder);
    #[cfg(feature = "tar-zst-encode")]
    registry.register_encoder(tar_fmt::TarZstEncoder);

    #[cfg(feature = "zip-decode")]
    registry.register_decoder(zip_fmt::ZipDecoder);
    #[cfg(feature = "zip-encode")]
    registry.register_encoder(zip_fmt::ZipEncoder);

    #[cfg(feature = "7z-decode")]
    registry.register_decoder(sevenz_fmt::SevenZDecoder);
    #[cfg(feature = "7z-encode")]
    registry.register_encoder(sevenz_fmt::SevenZEncoder);

    #[cfg(feature = "lzh-decode")]
    registry.register_decoder(lzh_fmt::LzhDecoder);

    #[cfg(feature = "cpio-decode")]
    registry.register_decoder(cpio_fmt::CpioDecoder);
    #[cfg(feature = "cpio-encode")]
    registry.register_encoder(cpio_fmt::CpioEncoder);

    #[cfg(feature = "ar-decode")]
    registry.register_decoder(ar_fmt::ArDecoder);
    #[cfg(feature = "ar-encode")]
    registry.register_encoder(ar_fmt::ArEncoder);

    #[cfg(feature = "gzip-decode")]
    registry.register_decoder(streams::GzipDecoder);
    #[cfg(feature = "gzip-encode")]
    registry.register_encoder(streams::GzipEncoder);

    #[cfg(feature = "zlib-decode")]
    registry.register_decoder(streams::ZlibDecoder);
    #[cfg(feature = "zlib-encode")]
    registry.register_encoder(streams::ZlibEncoder);

    #[cfg(feature = "bzip2-decode")]
    registry.register_decoder(streams::Bzip2Decoder);
    #[cfg(feature = "bzip2-encode")]
    registry.register_encoder(streams::Bzip2Encoder);

    #[cfg(feature = "xz-decode")]
    registry.register_decoder(streams::XzDecoder);
    #[cfg(feature = "xz-encode")]
    registry.register_encoder(streams::XzEncoder);

    #[cfg(feature = "lzma-decode")]
    registry.register_decoder(streams::LzmaDecoder);
    #[cfg(feature = "lzma-encode")]
    registry.register_encoder(streams::LzmaEncoder);

    #[cfg(feature = "zstd-decode")]
    registry.register_decoder(streams::ZstdDecoder);
    #[cfg(feature = "zstd-encode")]
    registry.register_encoder(streams::ZstdEncoder);

    #[cfg(feature = "brotli-decode")]
    registry.register_decoder(streams::BrotliDecoder);
    #[cfg(feature = "brotli-encode")]
    registry.register_encoder(streams::BrotliEncoder);

    #[cfg(feature = "lz4-decode")]
    registry.register_decoder(streams::Lz4Decoder);
    #[cfg(feature = "lz4-encode")]
    registry.register_encoder(streams::Lz4Encoder);

    let _ = registry;
}
