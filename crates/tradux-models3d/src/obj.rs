//! Wavefront OBJ (`.obj`) 3D mesh codec.
//!
//! Clean-room implementation based on the public Wavefront OBJ specification:
//! <https://paulbourke.net/dataformats/obj/>

#[cfg(feature = "obj-decode")]
use std::collections::HashMap;
#[cfg(feature = "obj-decode")]
use std::io::BufReader;
#[cfg(feature = "obj-encode")]
use std::io::Write;

#[cfg(feature = "obj-encode")]
use tradux_core::Cost;
#[cfg(feature = "obj-decode")]
use tradux_core::Decoder;
#[cfg(feature = "obj-encode")]
use tradux_core::Encoder;
#[cfg(any(feature = "obj-decode", feature = "obj-encode"))]
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
#[cfg(feature = "obj-encode")]
use tradux_core::Lossiness;
#[cfg(any(feature = "obj-decode", feature = "obj-encode"))]
use tradux_core::Media;
use tradux_core::Medium;
#[cfg(any(feature = "obj-decode", feature = "obj-encode"))]
use tradux_core::Mesh;
#[cfg(feature = "obj-decode")]
use tradux_core::Mesh3d;
#[cfg(feature = "obj-decode")]
use tradux_core::Metadata;
#[cfg(feature = "obj-decode")]
use tradux_core::ReadSeek;
#[cfg(any(feature = "obj-decode", feature = "obj-encode"))]
use tradux_core::Result;

#[cfg(feature = "obj-encode")]
use crate::common::expect_mesh3d;
#[cfg(feature = "obj-encode")]
use crate::common::validate_mesh;

/// Static format descriptor for Wavefront OBJ.
#[must_use]
pub const fn format_info() -> FormatInfo {
    FormatInfo {
        id: FormatId::new("obj"),
        name: "Wavefront OBJ",
        medium: Medium::Mesh3d,
        extensions: &["obj"],
        mime_types: &["model/obj", "text/plain"],
        lossless: true,
    }
}

/// Decoder for Wavefront OBJ (`.obj`) files backed by [`tobj`].
#[cfg(feature = "obj-decode")]
#[derive(Debug, Clone)]
pub struct ObjDecoder {
    info: FormatInfo,
}

#[cfg(feature = "obj-decode")]
impl ObjDecoder {
    /// Construct a new [`ObjDecoder`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            info: format_info(),
        }
    }
}

#[cfg(feature = "obj-decode")]
impl Default for ObjDecoder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "obj-decode")]
impl Decoder for ObjDecoder {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut reader = BufReader::new(src);
        let options = tobj::LoadOptions {
            single_index: false,
            triangulate: true,
            ignore_points: true,
            ignore_lines: true,
        };

        let (models, _materials) =
            tobj::load_obj_buf(&mut reader, &options, |_| Ok((Vec::new(), HashMap::new())))
                .map_err(|err| Error::decode(FormatId::new("obj"), err.to_string()))?;

        if models.is_empty() {
            return Err(Error::decode(
                FormatId::new("obj"),
                "OBJ input contains no mesh geometry",
            ));
        }

        let mut meshes = Vec::with_capacity(models.len());
        for model in models {
            meshes.push(convert_tobj_model(model)?);
        }

        Ok(Media::Mesh3d {
            scene: Mesh3d::new(meshes, Vec::new()),
            metadata: Metadata::default(),
        })
    }
}

#[cfg(feature = "obj-decode")]
fn convert_tobj_model(model: tobj::Model) -> Result<Mesh> {
    let raw = model.mesh;
    let raw_positions = chunk_vec3(&raw.positions);
    let raw_normals = chunk_vec3(&raw.normals);
    let raw_uvs = chunk_vec2(&raw.texcoords);

    let has_normals = !raw_normals.is_empty() && raw.normal_indices.len() == raw.indices.len();
    let has_uvs = !raw_uvs.is_empty() && raw.texcoord_indices.len() == raw.indices.len();

    let name = if model.name.is_empty() || model.name == "unnamed_object" {
        None
    } else {
        Some(model.name)
    };

    // Fast path: when all attribute index buffers already match `indices` and
    // attribute lengths match `raw_positions`, preserve exact vertex order.
    let normals_aligned = !has_normals
        || (raw_normals.len() == raw_positions.len() && raw.normal_indices == raw.indices);
    let uvs_aligned =
        !has_uvs || (raw_uvs.len() == raw_positions.len() && raw.texcoord_indices == raw.indices);

    if normals_aligned && uvs_aligned {
        for &idx in &raw.indices {
            if (idx as usize) >= raw_positions.len() {
                return Err(Error::decode(
                    FormatId::new("obj"),
                    format!("OBJ position index {idx} out of bounds"),
                ));
            }
        }
        let mut mesh = Mesh::new(raw_positions, raw.indices);
        mesh.name = name;
        if has_normals {
            mesh.normals = raw_normals;
        }
        if has_uvs {
            mesh.uvs = raw_uvs;
        }
        return Ok(mesh);
    }

    // General path: unify (position, uv, normal) index tuples into a single index buffer.
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::with_capacity(raw.indices.len());
    let mut vertex_map: HashMap<(u32, Option<u32>, Option<u32>), u32> = HashMap::new();

    for i in 0..raw.indices.len() {
        let p_idx = raw.indices[i];
        let uv_idx = has_uvs.then(|| raw.texcoord_indices[i]);
        let n_idx = has_normals.then(|| raw.normal_indices[i]);
        let key = (p_idx, uv_idx, n_idx);

        if let Some(&existing) = vertex_map.get(&key) {
            indices.push(existing);
            continue;
        }

        let pos = *raw_positions.get(p_idx as usize).ok_or_else(|| {
            Error::decode(
                FormatId::new("obj"),
                format!("OBJ position index {p_idx} out of bounds"),
            )
        })?;
        let new_idx = u32::try_from(positions.len()).map_err(|_| {
            Error::decode(FormatId::new("obj"), "OBJ vertex count exceeds u32::MAX")
        })?;
        positions.push(pos);

        if let Some(ui) = uv_idx {
            let uv = *raw_uvs.get(ui as usize).ok_or_else(|| {
                Error::decode(
                    FormatId::new("obj"),
                    format!("OBJ texcoord index {ui} out of bounds"),
                )
            })?;
            uvs.push(uv);
        }
        if let Some(ni) = n_idx {
            let norm = *raw_normals.get(ni as usize).ok_or_else(|| {
                Error::decode(
                    FormatId::new("obj"),
                    format!("OBJ normal index {ni} out of bounds"),
                )
            })?;
            normals.push(norm);
        }

        vertex_map.insert(key, new_idx);
        indices.push(new_idx);
    }

    let mut mesh = Mesh::new(positions, indices);
    mesh.name = name;
    mesh.normals = normals;
    mesh.uvs = uvs;
    Ok(mesh)
}

#[cfg(feature = "obj-decode")]
fn chunk_vec3(flat: &[f32]) -> Vec<[f32; 3]> {
    flat.as_chunks::<3>().0.to_vec()
}

#[cfg(feature = "obj-decode")]
fn chunk_vec2(flat: &[f32]) -> Vec<[f32; 2]> {
    flat.as_chunks::<2>().0.to_vec()
}

#[cfg(feature = "obj-encode")]
fn is_first_appearance_order(mesh: &Mesh) -> bool {
    let mut next_new: usize = 0;
    for &idx in &mesh.indices {
        let i = idx as usize;
        if i == next_new {
            next_new += 1;
        } else if i > next_new {
            return false;
        }
    }
    next_new == mesh.positions.len()
}

/// Pure-Rust encoder for Wavefront OBJ (`.obj`) files.
#[cfg(feature = "obj-encode")]
#[derive(Debug, Clone)]
pub struct ObjEncoder {
    info: FormatInfo,
}

#[cfg(feature = "obj-encode")]
impl ObjEncoder {
    /// Construct a new [`ObjEncoder`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            info: format_info(),
        }
    }
}

#[cfg(feature = "obj-encode")]
impl Default for ObjEncoder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "obj-encode")]
impl Encoder for ObjEncoder {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        let Media::Mesh3d { scene, .. } = media else {
            return Lossiness::lossless();
        };

        let mut reasons = Vec::new();
        if !scene.materials.is_empty() || scene.meshes.iter().any(|m| m.material_index.is_some()) {
            reasons.push("Wavefront OBJ single-stream encoding drops external MTL materials");
        }
        if scene.meshes.len() > 1 && scene.meshes.iter().any(|m| m.name.is_none()) {
            reasons.push("Wavefront OBJ merges unnamed meshes");
        }
        if scene.meshes.iter().any(|m| !is_first_appearance_order(m)) {
            reasons.push("Wavefront OBJ decoding compacts and reorders vertices by face encounter");
        }

        if reasons.is_empty() {
            Lossiness::lossless()
        } else {
            Lossiness::lossy(Cost::LOSSY, reasons)
        }
    }

    fn encode(&self, media: &Media, dst: &mut dyn Write) -> Result<()> {
        let scene = expect_mesh3d(media)?;
        if scene.meshes.is_empty() {
            return Err(Error::encode(
                FormatId::new("obj"),
                "cannot encode empty Mesh3d scene to OBJ",
            ));
        }

        let mut v_offset: usize = 1;
        let mut vt_offset: usize = 1;
        let mut vn_offset: usize = 1;

        for mesh in &scene.meshes {
            validate_mesh("obj", mesh)?;

            if let Some(name) = &mesh.name
                && !name.is_empty()
            {
                let clean: String = name
                    .chars()
                    .map(|c| if c == '\r' || c == '\n' { ' ' } else { c })
                    .collect();
                writeln!(dst, "o {clean}")?;
            }

            for [x, y, z] in &mesh.positions {
                writeln!(dst, "v {x} {y} {z}")?;
            }

            let has_uvs = !mesh.uvs.is_empty();
            if has_uvs {
                for [u, v] in &mesh.uvs {
                    writeln!(dst, "vt {u} {v}")?;
                }
            }

            let has_normals = !mesh.normals.is_empty();
            if has_normals {
                for [nx, ny, nz] in &mesh.normals {
                    writeln!(dst, "vn {nx} {ny} {nz}")?;
                }
            }

            for tri in mesh.indices.as_chunks::<3>().0 {
                let a = tri[0] as usize;
                let b = tri[1] as usize;
                let c = tri[2] as usize;
                match (has_uvs, has_normals) {
                    (true, true) => writeln!(
                        dst,
                        "f {}/{}/{} {}/{}/{} {}/{}/{}",
                        a + v_offset,
                        a + vt_offset,
                        a + vn_offset,
                        b + v_offset,
                        b + vt_offset,
                        b + vn_offset,
                        c + v_offset,
                        c + vt_offset,
                        c + vn_offset,
                    )?,
                    (true, false) => writeln!(
                        dst,
                        "f {}/{} {}/{} {}/{}",
                        a + v_offset,
                        a + vt_offset,
                        b + v_offset,
                        b + vt_offset,
                        c + v_offset,
                        c + vt_offset,
                    )?,
                    (false, true) => writeln!(
                        dst,
                        "f {}//{} {}//{} {}//{}",
                        a + v_offset,
                        a + vn_offset,
                        b + v_offset,
                        b + vn_offset,
                        c + v_offset,
                        c + vn_offset,
                    )?,
                    (false, false) => {
                        writeln!(dst, "f {} {} {}", a + v_offset, b + v_offset, c + v_offset)?;
                    }
                }
            }

            v_offset += mesh.positions.len();
            vt_offset += mesh.uvs.len();
            vn_offset += mesh.normals.len();
        }

        Ok(())
    }
}
