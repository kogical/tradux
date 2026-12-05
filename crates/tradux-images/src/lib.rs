//! Pure-Rust, WASM-ready image format decoders and encoders for
//! [Tradux](https://crates.io/crates/tradux).
//!
//! **Status: Alpha.** APIs are unstable and subject to breaking changes.
//!
//! Each image format is gated behind hybrid Cargo features: `<fmt>-decode`,
//! `<fmt>-encode`, and `<fmt>` (enabling both, or decode-only for `jxl`, `psd`,
//! and `svg`). Enable `all` for every supported image format.
//!
//! Call [`register_all`] to register all enabled decoders and encoders into a
//! [`tradux_core::Registry`].

#[cfg(any(feature = "bmp-decode", feature = "bmp-encode"))]
pub mod bmp;
#[cfg(any(feature = "dds-decode", feature = "dds-encode"))]
pub mod dds;
#[cfg(any(feature = "exr-decode", feature = "exr-encode"))]
pub mod exr;
#[cfg(any(feature = "farbfeld-decode", feature = "farbfeld-encode"))]
pub mod farbfeld;
#[cfg(any(feature = "gif-decode", feature = "gif-encode"))]
pub mod gif;
#[cfg(any(feature = "icns-decode", feature = "icns-encode"))]
pub mod icns;
#[cfg(any(feature = "ico-decode", feature = "ico-encode"))]
pub mod ico;
#[cfg(any(feature = "jpeg-decode", feature = "jpeg-encode"))]
pub mod jpeg;
#[cfg(feature = "jxl-decode")]
pub mod jxl;
#[cfg(any(feature = "png-decode", feature = "png-encode"))]
pub mod png;
#[cfg(any(feature = "pnm-decode", feature = "pnm-encode"))]
pub mod pnm;
#[cfg(feature = "psd-decode")]
pub mod psd;
#[cfg(any(feature = "qoi-decode", feature = "qoi-encode"))]
pub mod qoi;
#[cfg(feature = "svg-decode")]
pub mod svg;
#[cfg(any(feature = "tga-decode", feature = "tga-encode"))]
pub mod tga;
#[cfg(any(feature = "tiff-decode", feature = "tiff-encode"))]
pub mod tiff;
#[cfg(any(feature = "webp-decode", feature = "webp-encode"))]
pub mod webp;

mod util;

use tradux_core::Registry;

/// Register all image decoders and encoders enabled by Cargo features into
/// `registry`.
pub fn register_all(registry: &mut Registry) {
    let _ = &registry;

    #[cfg(feature = "png-decode")]
    registry.register_decoder(png::PngDecoder);
    #[cfg(feature = "png-encode")]
    registry.register_encoder(png::PngEncoder);

    #[cfg(feature = "jpeg-decode")]
    registry.register_decoder(jpeg::JpegDecoder);
    #[cfg(feature = "jpeg-encode")]
    registry.register_encoder(jpeg::JpegEncoder::default());

    #[cfg(feature = "gif-decode")]
    registry.register_decoder(gif::GifDecoder);
    #[cfg(feature = "gif-encode")]
    registry.register_encoder(gif::GifEncoder);

    #[cfg(feature = "webp-decode")]
    registry.register_decoder(webp::WebpDecoder);
    #[cfg(feature = "webp-encode")]
    registry.register_encoder(webp::WebpEncoder);

    #[cfg(feature = "tiff-decode")]
    registry.register_decoder(tiff::TiffDecoder);
    #[cfg(feature = "tiff-encode")]
    registry.register_encoder(tiff::TiffEncoder);

    #[cfg(feature = "bmp-decode")]
    registry.register_decoder(bmp::BmpDecoder);
    #[cfg(feature = "bmp-encode")]
    registry.register_encoder(bmp::BmpEncoder);

    #[cfg(feature = "tga-decode")]
    registry.register_decoder(tga::TgaDecoder);
    #[cfg(feature = "tga-encode")]
    registry.register_encoder(tga::TgaEncoder);

    #[cfg(feature = "pnm-decode")]
    registry.register_decoder(pnm::PnmDecoder);
    #[cfg(feature = "pnm-encode")]
    registry.register_encoder(pnm::PnmEncoder);

    #[cfg(feature = "farbfeld-decode")]
    registry.register_decoder(farbfeld::FarbfeldDecoder);
    #[cfg(feature = "farbfeld-encode")]
    registry.register_encoder(farbfeld::FarbfeldEncoder);

    #[cfg(feature = "qoi-decode")]
    registry.register_decoder(qoi::QoiDecoder);
    #[cfg(feature = "qoi-encode")]
    registry.register_encoder(qoi::QoiEncoder);

    #[cfg(feature = "ico-decode")]
    registry.register_decoder(ico::IcoDecoder);
    #[cfg(feature = "ico-encode")]
    registry.register_encoder(ico::IcoEncoder);

    #[cfg(feature = "icns-decode")]
    registry.register_decoder(icns::IcnsDecoder);
    #[cfg(feature = "icns-encode")]
    registry.register_encoder(icns::IcnsEncoder);

    #[cfg(feature = "dds-decode")]
    registry.register_decoder(dds::DdsDecoder);
    #[cfg(feature = "dds-encode")]
    registry.register_encoder(dds::DdsEncoder);

    #[cfg(feature = "exr-decode")]
    registry.register_decoder(exr::ExrDecoder);
    #[cfg(feature = "exr-encode")]
    registry.register_encoder(exr::ExrEncoder);

    #[cfg(feature = "jxl-decode")]
    registry.register_decoder(jxl::JxlDecoder);

    #[cfg(feature = "psd-decode")]
    registry.register_decoder(psd::PsdDecoder);

    #[cfg(feature = "svg-decode")]
    registry.register_decoder(svg::SvgDecoder);
}
