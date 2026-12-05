//! Pure-Rust niche format codecs for [Tradux](https://crates.io/crates/tradux).
//!
//! **Status: Alpha.** APIs are unstable and subject to breaking changes.
//!
//! This crate provides clean-room, zero-C-dependency, `wasm32-unknown-unknown`-compatible
//! decoders and encoders for:
//!
//! - **3D Voxel:** `MagicaVoxel` `.vox` (`vox`) -> [`tradux_core::Media::Mesh3d`]
//! - **Structured Data:** INI (`ini`), Java `.properties` (`properties`),
//!   dotenv (`dotenv`), `BitTorrent` Bencode (`bencode`), and S-Expressions (`sexp`)
//!   -> [`tradux_core::Media::Data`]
//! - **Images:** X11 Bitmap (`xbm`) -> [`tradux_core::Media::Image`]
//! - **Firmware / Code:** Intel HEX (`ihex`) and Motorola S-record (`srec`)
//!   -> [`tradux_core::Media::Code`]
//!
//! Every format is gated behind `<fmt>-decode`, `<fmt>-encode`, and `<fmt>` Cargo
//! features; `default` enables none and `all` enables every format.

#[cfg(any(feature = "bencode-decode", feature = "bencode-encode"))]
pub mod bencode;
#[cfg(any(feature = "dotenv-decode", feature = "dotenv-encode"))]
pub mod dotenv;
#[cfg(any(feature = "ihex-decode", feature = "ihex-encode"))]
pub mod ihex;
#[cfg(any(feature = "ini-decode", feature = "ini-encode"))]
pub mod ini;
#[cfg(any(feature = "properties-decode", feature = "properties-encode"))]
pub mod properties;
#[cfg(any(feature = "sexp-decode", feature = "sexp-encode"))]
pub mod sexp;
#[cfg(any(feature = "srec-decode", feature = "srec-encode"))]
pub mod srec;
#[cfg(any(feature = "vox-decode", feature = "vox-encode"))]
pub mod vox;
#[cfg(any(feature = "xbm-decode", feature = "xbm-encode"))]
pub mod xbm;

#[cfg(any(
    feature = "bencode-decode",
    feature = "bencode-encode",
    feature = "dotenv-decode",
    feature = "dotenv-encode",
    feature = "ihex-decode",
    feature = "ihex-encode",
    feature = "ini-decode",
    feature = "ini-encode",
    feature = "properties-decode",
    feature = "properties-encode",
    feature = "sexp-decode",
    feature = "sexp-encode",
    feature = "srec-decode",
    feature = "srec-encode",
    feature = "vox-decode",
    feature = "vox-encode",
    feature = "xbm-decode",
    feature = "xbm-encode",
))]
pub(crate) mod util;

use tradux_core::Registry;

/// Register all compiled-in decoders and encoders from `tradux-niche` into `registry`.
///
/// Each codec is registered only when its corresponding Cargo feature
/// (`<fmt>-decode` or `<fmt>-encode`) is enabled.
pub fn register_all(registry: &mut Registry) {
    let _ = &mut *registry;
    #[cfg(feature = "vox-decode")]
    registry.register_decoder(vox::VoxDecoder::new());
    #[cfg(feature = "vox-encode")]
    registry.register_encoder(vox::VoxEncoder::new());

    #[cfg(feature = "ini-decode")]
    registry.register_decoder(ini::IniDecoder::new());
    #[cfg(feature = "ini-encode")]
    registry.register_encoder(ini::IniEncoder::new());

    #[cfg(feature = "properties-decode")]
    registry.register_decoder(properties::PropertiesDecoder::new());
    #[cfg(feature = "properties-encode")]
    registry.register_encoder(properties::PropertiesEncoder::new());

    #[cfg(feature = "dotenv-decode")]
    registry.register_decoder(dotenv::DotenvDecoder::new());
    #[cfg(feature = "dotenv-encode")]
    registry.register_encoder(dotenv::DotenvEncoder::new());

    #[cfg(feature = "bencode-decode")]
    registry.register_decoder(bencode::BencodeDecoder::new());
    #[cfg(feature = "bencode-encode")]
    registry.register_encoder(bencode::BencodeEncoder::new());

    #[cfg(feature = "sexp-decode")]
    registry.register_decoder(sexp::SexpDecoder::new());
    #[cfg(feature = "sexp-encode")]
    registry.register_encoder(sexp::SexpEncoder::new());

    #[cfg(feature = "xbm-decode")]
    registry.register_decoder(xbm::XbmDecoder::new());
    #[cfg(feature = "xbm-encode")]
    registry.register_encoder(xbm::XbmEncoder::new());

    #[cfg(feature = "ihex-decode")]
    registry.register_decoder(ihex::IhexDecoder::new());
    #[cfg(feature = "ihex-encode")]
    registry.register_encoder(ihex::IhexEncoder::new());

    #[cfg(feature = "srec-decode")]
    registry.register_decoder(srec::SrecDecoder::new());
    #[cfg(feature = "srec-encode")]
    registry.register_encoder(srec::SrecEncoder::new());
}
