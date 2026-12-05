//! glTF 2.0 Binary (`.glb`) 3D scene codec.
//!
//! Clean-room implementation based on the Khronos glTF 2.0 GLB specification:
//! <https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html#glb-file-format-specification>

#[cfg(feature = "glb-encode")]
use std::io::Write;

#[cfg(feature = "glb-decode")]
use tradux_core::Decoder;
#[cfg(feature = "glb-encode")]
use tradux_core::Encoder;
#[cfg(feature = "glb-encode")]
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
#[cfg(any(feature = "glb-decode", feature = "glb-encode"))]
use tradux_core::Media;
use tradux_core::Medium;
#[cfg(feature = "glb-decode")]
use tradux_core::ReadSeek;
#[cfg(any(feature = "glb-decode", feature = "glb-encode"))]
use tradux_core::Result;

#[cfg(feature = "glb-encode")]
use crate::common::expect_mesh3d;
#[cfg(feature = "glb-encode")]
use crate::gltf_common::GLB_MAGIC;
#[cfg(feature = "glb-encode")]
use crate::gltf_common::build_gltf_payload;
#[cfg(feature = "glb-decode")]
use crate::gltf_common::decode_gltf_or_glb;

/// Static format descriptor for glTF 2.0 Binary (GLB).
#[must_use]
pub const fn format_info() -> FormatInfo {
    FormatInfo {
        id: FormatId::new("glb"),
        name: "glTF 2.0 Binary (GLB)",
        medium: Medium::Mesh3d,
        extensions: &["glb"],
        mime_types: &["model/gltf-binary"],
        lossless: true,
    }
}

/// Decoder for glTF 2.0 Binary (`.glb`) files backed by [`gltf`].
#[cfg(feature = "glb-decode")]
#[derive(Debug, Clone)]
pub struct GlbDecoder {
    info: FormatInfo,
}

#[cfg(feature = "glb-decode")]
impl GlbDecoder {
    /// Construct a new [`GlbDecoder`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            info: format_info(),
        }
    }
}

#[cfg(feature = "glb-decode")]
impl Default for GlbDecoder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "glb-decode")]
impl Decoder for GlbDecoder {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        decode_gltf_or_glb(src, "glb", true)
    }
}

/// Pure-Rust encoder for glTF 2.0 Binary (`.glb`) containers.
#[cfg(feature = "glb-encode")]
#[derive(Debug, Clone)]
pub struct GlbEncoder {
    info: FormatInfo,
}

#[cfg(feature = "glb-encode")]
impl GlbEncoder {
    /// Construct a new [`GlbEncoder`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            info: format_info(),
        }
    }
}

#[cfg(feature = "glb-encode")]
impl Default for GlbEncoder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "glb-encode")]
impl Encoder for GlbEncoder {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn encode(&self, media: &Media, dst: &mut dyn Write) -> Result<()> {
        const GLB_VERSION: u32 = 2;
        const CHUNK_JSON: &[u8; 4] = b"JSON";
        const CHUNK_BIN: &[u8; 4] = b"BIN\0";

        let scene = expect_mesh3d(media)?;
        let (json, mut bin) = build_gltf_payload(scene, "glb", false)?;

        let mut json_bytes = json.into_bytes();
        while !json_bytes.len().is_multiple_of(4) {
            json_bytes.push(b' ');
        }
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }

        let json_len = u32::try_from(json_bytes.len())
            .map_err(|_| Error::encode(FormatId::new("glb"), "GLB JSON chunk exceeds u32::MAX"))?;
        let bin_len = u32::try_from(bin.len())
            .map_err(|_| Error::encode(FormatId::new("glb"), "GLB BIN chunk exceeds u32::MAX"))?;

        let bin_section_len = if bin.is_empty() {
            0_u32
        } else {
            8_u32
                .checked_add(bin_len)
                .ok_or_else(|| Error::encode(FormatId::new("glb"), "GLB length overflow"))?
        };
        let total_len = 12_u32
            .checked_add(8)
            .and_then(|n| n.checked_add(json_len))
            .and_then(|n| n.checked_add(bin_section_len))
            .ok_or_else(|| {
                Error::encode(FormatId::new("glb"), "GLB total length exceeds u32::MAX")
            })?;

        // 12-byte GLB header.
        dst.write_all(GLB_MAGIC)?;
        dst.write_all(&GLB_VERSION.to_le_bytes())?;
        dst.write_all(&total_len.to_le_bytes())?;

        // Chunk 0: JSON.
        dst.write_all(&json_len.to_le_bytes())?;
        dst.write_all(CHUNK_JSON)?;
        dst.write_all(&json_bytes)?;

        // Chunk 1: BIN (if non-empty).
        if !bin.is_empty() {
            dst.write_all(&bin_len.to_le_bytes())?;
            dst.write_all(CHUNK_BIN)?;
            dst.write_all(&bin)?;
        }

        Ok(())
    }
}
