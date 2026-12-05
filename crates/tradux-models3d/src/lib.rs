//! 3D mesh and scene format codecs (`Media::Mesh3d`) for
//! [Tradux](https://crates.io/crates/tradux).
//!
//! **Status: Alpha.** APIs are unstable and subject to breaking changes.
//!
//! Supported formats (each gated on `<fmt>-decode`, `<fmt>-encode`, and `<fmt>`):
//! - **OBJ**: Wavefront OBJ (`obj`)
//! - **STL**: Stereolithography binary and ASCII (`stl`)
//! - **PLY**: Polygon File Format ASCII and binary (`ply`)
//! - **glTF**: glTF 2.0 JSON with embedded data URI buffer (`gltf`)
//! - **GLB**: glTF 2.0 Binary container (`glb`)
//! - **OFF**: Geomview Object File Format (`off`)
//!
//! All codecs are pure-Rust, synchronous, free of C dependencies, and build for
//! `wasm32-unknown-unknown`.

#[cfg(any(
    feature = "obj-encode",
    feature = "stl-encode",
    feature = "ply-encode",
    feature = "gltf-encode",
    feature = "glb-encode",
    feature = "off-encode",
))]
mod common;

#[cfg(any(
    feature = "gltf-decode",
    feature = "gltf-encode",
    feature = "glb-decode",
    feature = "glb-encode",
))]
mod gltf_common;

#[cfg(any(feature = "glb-decode", feature = "glb-encode"))]
pub mod glb;
#[cfg(any(feature = "gltf-decode", feature = "gltf-encode"))]
pub mod gltf;
#[cfg(any(feature = "obj-decode", feature = "obj-encode"))]
pub mod obj;
#[cfg(any(feature = "off-decode", feature = "off-encode"))]
pub mod off;
#[cfg(any(feature = "ply-decode", feature = "ply-encode"))]
pub mod ply;
#[cfg(any(feature = "stl-decode", feature = "stl-encode"))]
pub mod stl;

use tradux_core::Registry;

/// Register all compiled-in 3D model decoders and encoders with `registry`.
pub fn register_all(registry: &mut Registry) {
    let _ = registry;
    #[cfg(feature = "obj-decode")]
    registry.register_decoder(obj::ObjDecoder::new());
    #[cfg(feature = "obj-encode")]
    registry.register_encoder(obj::ObjEncoder::new());

    #[cfg(feature = "stl-decode")]
    registry.register_decoder(stl::StlDecoder::new());
    #[cfg(feature = "stl-encode")]
    registry.register_encoder(stl::StlEncoder::new());

    #[cfg(feature = "ply-decode")]
    registry.register_decoder(ply::PlyDecoder::new());
    #[cfg(feature = "ply-encode")]
    registry.register_encoder(ply::PlyEncoder::new());

    #[cfg(feature = "gltf-decode")]
    registry.register_decoder(gltf::GltfDecoder::new());
    #[cfg(feature = "gltf-encode")]
    registry.register_encoder(gltf::GltfEncoder::new());

    #[cfg(feature = "glb-decode")]
    registry.register_decoder(glb::GlbDecoder::new());
    #[cfg(feature = "glb-encode")]
    registry.register_encoder(glb::GlbEncoder::new());

    #[cfg(feature = "off-decode")]
    registry.register_decoder(off::OffDecoder::new());
    #[cfg(feature = "off-encode")]
    registry.register_encoder(off::OffEncoder::new());
}
