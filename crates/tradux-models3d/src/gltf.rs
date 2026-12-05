//! glTF 2.0 JSON (`.gltf`) 3D scene codec.
//!
//! Clean-room implementation based on the Khronos glTF 2.0 specification:
//! <https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html>
//!
//! Encoded `.gltf` documents embed their binary buffer as a base64 data URI
//! (`data:application/octet-stream;base64,...`) so they remain self-contained
//! in a single stream.

#[cfg(feature = "gltf-encode")]
use std::io::Write;

#[cfg(feature = "gltf-decode")]
use tradux_core::Decoder;
#[cfg(feature = "gltf-encode")]
use tradux_core::Encoder;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
#[cfg(any(feature = "gltf-decode", feature = "gltf-encode"))]
use tradux_core::Media;
use tradux_core::Medium;
#[cfg(feature = "gltf-decode")]
use tradux_core::ReadSeek;
#[cfg(any(feature = "gltf-decode", feature = "gltf-encode"))]
use tradux_core::Result;

#[cfg(feature = "gltf-encode")]
use crate::common::expect_mesh3d;
#[cfg(feature = "gltf-encode")]
use crate::gltf_common::build_gltf_payload;
#[cfg(feature = "gltf-decode")]
use crate::gltf_common::decode_gltf_or_glb;

/// Static format descriptor for glTF 2.0 JSON.
#[must_use]
pub const fn format_info() -> FormatInfo {
    FormatInfo {
        id: FormatId::new("gltf"),
        name: "glTF 2.0",
        medium: Medium::Mesh3d,
        extensions: &["gltf"],
        mime_types: &["model/gltf+json"],
        lossless: true,
    }
}

/// Decoder for self-contained glTF 2.0 JSON (`.gltf`) files backed by [`gltf`].
#[cfg(feature = "gltf-decode")]
#[derive(Debug, Clone)]
pub struct GltfDecoder {
    info: FormatInfo,
}

#[cfg(feature = "gltf-decode")]
impl GltfDecoder {
    /// Construct a new [`GltfDecoder`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            info: format_info(),
        }
    }
}

#[cfg(feature = "gltf-decode")]
impl Default for GltfDecoder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "gltf-decode")]
impl Decoder for GltfDecoder {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        decode_gltf_or_glb(src, "gltf", false)
    }
}

/// Pure-Rust encoder for self-contained glTF 2.0 JSON (`.gltf`) files with
/// embedded base64 data URI buffers.
#[cfg(feature = "gltf-encode")]
#[derive(Debug, Clone)]
pub struct GltfEncoder {
    info: FormatInfo,
}

#[cfg(feature = "gltf-encode")]
impl GltfEncoder {
    /// Construct a new [`GltfEncoder`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            info: format_info(),
        }
    }
}

#[cfg(feature = "gltf-encode")]
impl Default for GltfEncoder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "gltf-encode")]
impl Encoder for GltfEncoder {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn encode(&self, media: &Media, dst: &mut dyn Write) -> Result<()> {
        let scene = expect_mesh3d(media)?;
        let (json, _bin) = build_gltf_payload(scene, "gltf", true)?;
        dst.write_all(json.as_bytes())?;
        Ok(())
    }
}
