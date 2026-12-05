//! Font format decoders and encoders for Tradux (`Media::Font`).
//!
//! Supported formats (each gated behind its own hybrid Cargo feature):
//! - `ttf` (`ttf-decode`, `ttf-encode`): TrueType SFNT fonts.
//! - `otf` (`otf-decode`, `otf-encode`): OpenType SFNT fonts.
//! - `woff` (`woff-decode`, `woff-encode`): WOFF 1.0 web font container.
//! - `woff2` (`woff2-decode`, `woff2-encode`): WOFF 2.0 web font container.
//! - `bdf` (`bdf-decode`, `bdf-encode`): Adobe BDF 2.1 bitmap fonts.

mod sfnt;

#[cfg(any(feature = "bdf-decode", feature = "bdf-encode"))]
pub mod bdf;
#[cfg(any(feature = "otf-decode", feature = "otf-encode"))]
pub mod otf;
#[cfg(any(feature = "ttf-decode", feature = "ttf-encode"))]
pub mod ttf;
#[cfg(any(feature = "woff-decode", feature = "woff-encode"))]
pub mod woff;
#[cfg(any(feature = "woff2-decode", feature = "woff2-encode"))]
pub mod woff2;

use tradux_core::Registry;

/// Register all compiled-in font decoders and encoders in `registry`.
pub fn register_all(registry: &mut Registry) {
    #[cfg(feature = "ttf-decode")]
    registry.register_decoder(ttf::TtfDecoder);
    #[cfg(feature = "ttf-encode")]
    registry.register_encoder(ttf::TtfEncoder);

    #[cfg(feature = "otf-decode")]
    registry.register_decoder(otf::OtfDecoder);
    #[cfg(feature = "otf-encode")]
    registry.register_encoder(otf::OtfEncoder);

    #[cfg(feature = "woff-decode")]
    registry.register_decoder(woff::WoffDecoder);
    #[cfg(feature = "woff-encode")]
    registry.register_encoder(woff::WoffEncoder);

    #[cfg(feature = "woff2-decode")]
    registry.register_decoder(woff2::Woff2Decoder);
    #[cfg(feature = "woff2-encode")]
    registry.register_encoder(woff2::Woff2Encoder);

    #[cfg(feature = "bdf-decode")]
    registry.register_decoder(bdf::BdfDecoder);
    #[cfg(feature = "bdf-encode")]
    registry.register_encoder(bdf::BdfEncoder);

    let _ = registry;
}
