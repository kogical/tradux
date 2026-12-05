//! Stereolithography (`.stl`) binary and ASCII 3D mesh codec.
//!
//! Clean-room implementation based on the public STL format specification:
//! <https://www.loc.gov/preservation/digital/formats/fdd/fdd000504.shtml>

#[cfg(feature = "stl-decode")]
use std::io::BufReader;
#[cfg(feature = "stl-encode")]
use std::io::Write;

#[cfg(feature = "stl-encode")]
use tradux_core::Cost;
#[cfg(feature = "stl-decode")]
use tradux_core::Decoder;
#[cfg(feature = "stl-encode")]
use tradux_core::Encoder;
#[cfg(any(feature = "stl-decode", feature = "stl-encode"))]
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
#[cfg(feature = "stl-encode")]
use tradux_core::Lossiness;
#[cfg(any(feature = "stl-decode", feature = "stl-encode"))]
use tradux_core::Media;
use tradux_core::Medium;
#[cfg(feature = "stl-decode")]
use tradux_core::Mesh;
#[cfg(feature = "stl-decode")]
use tradux_core::Mesh3d;
#[cfg(feature = "stl-decode")]
use tradux_core::Metadata;
#[cfg(feature = "stl-decode")]
use tradux_core::ReadSeek;
#[cfg(any(feature = "stl-decode", feature = "stl-encode"))]
use tradux_core::Result;

#[cfg(feature = "stl-encode")]
use crate::common::expect_mesh3d;
#[cfg(feature = "stl-encode")]
use crate::common::validate_mesh;

/// Static format descriptor for Stereolithography (STL).
///
/// STL stores unindexed triangles with per-face normals only and cannot
/// represent per-vertex normals, UVs, materials, or multiple named meshes.
#[must_use]
pub const fn format_info() -> FormatInfo {
    FormatInfo {
        id: FormatId::new("stl"),
        name: "STL",
        medium: Medium::Mesh3d,
        extensions: &["stl"],
        mime_types: &["model/stl", "application/sla"],
        lossless: false,
    }
}

/// Decoder for binary and ASCII STL (`.stl`) files backed by [`stl_io`].
#[cfg(feature = "stl-decode")]
#[derive(Debug, Clone)]
pub struct StlDecoder {
    info: FormatInfo,
}

#[cfg(feature = "stl-decode")]
impl StlDecoder {
    /// Construct a new [`StlDecoder`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            info: format_info(),
        }
    }
}

#[cfg(feature = "stl-decode")]
impl Default for StlDecoder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "stl-decode")]
impl Decoder for StlDecoder {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut reader = BufReader::new(src);
        let indexed = stl_io::read_stl(&mut reader)
            .map_err(|err| Error::decode(FormatId::new("stl"), err.to_string()))?;

        if indexed.faces.is_empty() {
            return Err(Error::decode(
                FormatId::new("stl"),
                "STL input contains no triangles",
            ));
        }

        let positions: Vec<[f32; 3]> = indexed
            .vertices
            .into_iter()
            .map(|v| [v[0], v[1], v[2]])
            .collect();

        let mut indices = Vec::with_capacity(indexed.faces.len() * 3);
        for face in indexed.faces {
            for vi in face.vertices {
                let idx = u32::try_from(vi).map_err(|_| {
                    Error::decode(FormatId::new("stl"), "STL vertex index exceeds u32::MAX")
                })?;
                indices.push(idx);
            }
        }

        let mesh = Mesh::new(positions, indices);
        Ok(Media::Mesh3d {
            scene: Mesh3d::new(vec![mesh], Vec::new()),
            metadata: Metadata::default(),
        })
    }
}

/// Binary STL (`.stl`) encoder backed by [`stl_io`].
#[cfg(feature = "stl-encode")]
#[derive(Debug, Clone)]
pub struct StlEncoder {
    info: FormatInfo,
}

#[cfg(feature = "stl-encode")]
impl StlEncoder {
    /// Construct a new [`StlEncoder`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            info: format_info(),
        }
    }
}

#[cfg(feature = "stl-encode")]
impl Default for StlEncoder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "stl-encode")]
impl Encoder for StlEncoder {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        let mut reasons = vec!["STL stores unindexed triangles with per-face normals only"];
        if let Media::Mesh3d { scene, .. } = media {
            if scene.meshes.iter().any(|m| !m.normals.is_empty()) {
                reasons.push("STL drops per-vertex normals");
            }
            if scene.meshes.iter().any(|m| !m.uvs.is_empty()) {
                reasons.push("STL does not support texture coordinates");
            }
            if !scene.materials.is_empty()
                || scene.meshes.iter().any(|m| m.material_index.is_some())
            {
                reasons.push("STL does not support materials");
            }
            if scene.meshes.len() > 1 {
                reasons.push("STL merges multiple meshes into a single mesh");
            }
            if scene.meshes.iter().any(|m| m.name.is_some()) {
                reasons.push("STL does not preserve mesh names");
            }
        }
        Lossiness::lossy(Cost::LOSSY, reasons)
    }

    fn encode(&self, media: &Media, dst: &mut dyn Write) -> Result<()> {
        let scene = expect_mesh3d(media)?;
        let mut triangles = Vec::new();

        for mesh in &scene.meshes {
            validate_mesh("stl", mesh)?;
            for tri in mesh.indices.as_chunks::<3>().0 {
                let p0 = mesh.positions[tri[0] as usize];
                let p1 = mesh.positions[tri[1] as usize];
                let p2 = mesh.positions[tri[2] as usize];
                let normal = compute_face_normal(p0, p1, p2);
                triangles.push(stl_io::Triangle {
                    normal: stl_io::Normal::new(normal),
                    vertices: [
                        stl_io::Vertex::new(p0),
                        stl_io::Vertex::new(p1),
                        stl_io::Vertex::new(p2),
                    ],
                });
            }
        }

        if triangles.is_empty() {
            return Err(Error::encode(
                FormatId::new("stl"),
                "cannot encode empty Mesh3d scene to STL",
            ));
        }

        let mut writer = dst;
        stl_io::write_stl(&mut writer, triangles.iter())
            .map_err(|err| Error::encode(FormatId::new("stl"), err.to_string()))?;
        Ok(())
    }
}

#[cfg(feature = "stl-encode")]
fn compute_face_normal(p0: [f32; 3], p1: [f32; 3], p2: [f32; 3]) -> [f32; 3] {
    let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
    let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
    let cross = [
        e1[1] * e2[2] - e1[2] * e2[1],
        e1[2] * e2[0] - e1[0] * e2[2],
        e1[0] * e2[1] - e1[1] * e2[0],
    ];
    let len = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
    if len > 0.0 && len.is_finite() {
        [cross[0] / len, cross[1] / len, cross[2] / len]
    } else {
        [0.0, 0.0, 0.0]
    }
}
