//! Polygon File Format (`.ply`) ASCII and binary 3D mesh codec.
//!
//! Clean-room implementation based on the public Stanford PLY specification:
//! <https://paulbourke.net/dataformats/ply/>

#[cfg(feature = "ply-decode")]
use std::io::BufReader;
#[cfg(feature = "ply-encode")]
use std::io::Write;

#[cfg(any(feature = "ply-decode", feature = "ply-encode"))]
use ply_rs::ply::DefaultElement;
#[cfg(any(feature = "ply-decode", feature = "ply-encode"))]
use ply_rs::ply::Property;
#[cfg(feature = "ply-encode")]
use tradux_core::Cost;
#[cfg(feature = "ply-decode")]
use tradux_core::Decoder;
#[cfg(feature = "ply-encode")]
use tradux_core::Encoder;
#[cfg(any(feature = "ply-decode", feature = "ply-encode"))]
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
#[cfg(feature = "ply-encode")]
use tradux_core::Lossiness;
#[cfg(any(feature = "ply-decode", feature = "ply-encode"))]
use tradux_core::Media;
use tradux_core::Medium;
#[cfg(feature = "ply-decode")]
use tradux_core::Mesh;
#[cfg(any(feature = "ply-decode", feature = "ply-encode"))]
use tradux_core::Mesh3d;
#[cfg(feature = "ply-decode")]
use tradux_core::Metadata;
#[cfg(feature = "ply-decode")]
use tradux_core::ReadSeek;
#[cfg(any(feature = "ply-decode", feature = "ply-encode"))]
use tradux_core::Result;

#[cfg(feature = "ply-encode")]
use crate::common::expect_mesh3d;
#[cfg(feature = "ply-encode")]
use crate::common::validate_mesh;

/// Static format descriptor for Polygon File Format (PLY).
#[must_use]
pub const fn format_info() -> FormatInfo {
    FormatInfo {
        id: FormatId::new("ply"),
        name: "PLY",
        medium: Medium::Mesh3d,
        extensions: &["ply"],
        mime_types: &["application/octet-stream", "text/plain"],
        lossless: true,
    }
}

/// Decoder for ASCII and binary PLY (`.ply`) files backed by [`ply_rs`].
#[cfg(feature = "ply-decode")]
#[derive(Debug, Clone)]
pub struct PlyDecoder {
    info: FormatInfo,
}

#[cfg(feature = "ply-decode")]
impl PlyDecoder {
    /// Construct a new [`PlyDecoder`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            info: format_info(),
        }
    }
}

#[cfg(feature = "ply-decode")]
impl Default for PlyDecoder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "ply-decode")]
impl Decoder for PlyDecoder {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut reader = BufReader::new(src);
        let parser = ply_rs::parser::Parser::<DefaultElement>::new();
        let ply = parser
            .read_ply(&mut reader)
            .map_err(|err| Error::decode(FormatId::new("ply"), err.to_string()))?;

        let vertices = ply
            .payload
            .get("vertex")
            .ok_or_else(|| Error::decode(FormatId::new("ply"), "PLY missing `vertex` element"))?;

        if vertices.is_empty() {
            return Err(Error::decode(
                FormatId::new("ply"),
                "PLY `vertex` element is empty",
            ));
        }

        let mut positions = Vec::with_capacity(vertices.len());
        let mut normals = Vec::new();
        let mut uvs = Vec::new();

        let has_normals = vertices
            .iter()
            .all(|v| v.contains_key("nx") && v.contains_key("ny") && v.contains_key("nz"));
        let uv_keys: Option<(&str, &str)> = if vertices
            .iter()
            .all(|v| v.contains_key("s") && v.contains_key("t"))
        {
            Some(("s", "t"))
        } else if vertices
            .iter()
            .all(|v| v.contains_key("u") && v.contains_key("v"))
        {
            Some(("u", "v"))
        } else if vertices
            .iter()
            .all(|v| v.contains_key("texture_u") && v.contains_key("texture_v"))
        {
            Some(("texture_u", "texture_v"))
        } else {
            None
        };

        if has_normals {
            normals.reserve(vertices.len());
        }
        if uv_keys.is_some() {
            uvs.reserve(vertices.len());
        }

        for vertex in vertices {
            let px = prop_to_f32(vertex.get("x"), "x")?;
            let py = prop_to_f32(vertex.get("y"), "y")?;
            let pz = prop_to_f32(vertex.get("z"), "z")?;
            positions.push([px, py, pz]);

            if has_normals {
                let nx = prop_to_f32(vertex.get("nx"), "nx")?;
                let ny = prop_to_f32(vertex.get("ny"), "ny")?;
                let nz = prop_to_f32(vertex.get("nz"), "nz")?;
                normals.push([nx, ny, nz]);
            }

            if let Some((uk, vk)) = uv_keys {
                let tu = prop_to_f32(vertex.get(uk), uk)?;
                let tv = prop_to_f32(vertex.get(vk), vk)?;
                uvs.push([tu, tv]);
            }
        }

        let indices = ply
            .payload
            .get("face")
            .map(|faces| decode_ply_faces(faces, positions.len()))
            .transpose()?
            .unwrap_or_default();

        let mut mesh = Mesh::new(positions, indices);
        mesh.normals = normals;
        mesh.uvs = uvs;
        Ok(Media::Mesh3d {
            scene: Mesh3d::new(vec![mesh], Vec::new()),
            metadata: Metadata::default(),
        })
    }
}

#[cfg(feature = "ply-decode")]
fn decode_ply_faces(faces: &[DefaultElement], vert_count: usize) -> Result<Vec<u32>> {
    let mut indices = Vec::new();
    for face in faces {
        let prop = face
            .get("vertex_indices")
            .or_else(|| face.get("vertex_index"))
            .ok_or_else(|| {
                Error::decode(
                    FormatId::new("ply"),
                    "PLY face missing `vertex_indices` property",
                )
            })?;
        let face_verts = prop_to_u32_list(prop)?;
        if face_verts.len() < 3 {
            continue;
        }
        for &vi in &face_verts {
            if (vi as usize) >= vert_count {
                return Err(Error::decode(
                    FormatId::new("ply"),
                    format!("PLY face vertex index {vi} out of bounds"),
                ));
            }
        }
        // Fan-triangulate polygon faces.
        let v0 = face_verts[0];
        for pair in face_verts[1..].windows(2) {
            indices.push(v0);
            indices.push(pair[0]);
            indices.push(pair[1]);
        }
    }
    Ok(indices)
}

#[cfg(feature = "ply-decode")]
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "PLY numeric properties may be stored as integer or f64 and must convert to f32"
)]
fn prop_to_f32(prop: Option<&Property>, field: &str) -> Result<f32> {
    match prop {
        Some(Property::Float(v)) => Ok(*v),
        Some(Property::Double(v)) => Ok(*v as f32),
        Some(Property::Char(v)) => Ok(f32::from(*v)),
        Some(Property::UChar(v)) => Ok(f32::from(*v)),
        Some(Property::Short(v)) => Ok(f32::from(*v)),
        Some(Property::UShort(v)) => Ok(f32::from(*v)),
        Some(Property::Int(v)) => Ok(*v as f32),
        Some(Property::UInt(v)) => Ok(*v as f32),
        Some(_) => Err(Error::decode(
            FormatId::new("ply"),
            format!("PLY property `{field}` is not a scalar number"),
        )),
        None => Err(Error::decode(
            FormatId::new("ply"),
            format!("PLY vertex missing `{field}` property"),
        )),
    }
}

#[cfg(feature = "ply-decode")]
fn prop_to_u32_list(prop: &Property) -> Result<Vec<u32>> {
    match prop {
        Property::ListUChar(list) => Ok(list.iter().map(|&v| u32::from(v)).collect()),
        Property::ListUShort(list) => Ok(list.iter().map(|&v| u32::from(v)).collect()),
        Property::ListUInt(list) => Ok(list.clone()),
        Property::ListChar(list) => list
            .iter()
            .map(|&v| {
                u32::try_from(v)
                    .map_err(|_| Error::decode(FormatId::new("ply"), "negative PLY vertex index"))
            })
            .collect(),
        Property::ListShort(list) => list
            .iter()
            .map(|&v| {
                u32::try_from(v)
                    .map_err(|_| Error::decode(FormatId::new("ply"), "negative PLY vertex index"))
            })
            .collect(),
        Property::ListInt(list) => list
            .iter()
            .map(|&v| {
                u32::try_from(v)
                    .map_err(|_| Error::decode(FormatId::new("ply"), "negative PLY vertex index"))
            })
            .collect(),
        _ => Err(Error::decode(
            FormatId::new("ply"),
            "PLY face `vertex_indices` is not an integer list",
        )),
    }
}

/// ASCII PLY (`.ply`) encoder backed by [`ply_rs`].
#[cfg(feature = "ply-encode")]
#[derive(Debug, Clone)]
pub struct PlyEncoder {
    info: FormatInfo,
}

#[cfg(feature = "ply-encode")]
impl PlyEncoder {
    /// Construct a new [`PlyEncoder`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            info: format_info(),
        }
    }
}

#[cfg(feature = "ply-encode")]
impl Default for PlyEncoder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "ply-encode")]
impl Encoder for PlyEncoder {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        let Media::Mesh3d { scene, .. } = media else {
            return Lossiness::lossless();
        };

        let mut reasons = Vec::new();
        if scene.meshes.len() > 1 {
            reasons.push("PLY merges multiple meshes into a single mesh");
            let any_normals = scene.meshes.iter().any(|m| !m.normals.is_empty());
            let all_normals = scene.meshes.iter().all(|m| !m.normals.is_empty());
            if any_normals && !all_normals {
                reasons.push("PLY drops per-vertex normals when only some meshes have them");
            }
            let any_uvs = scene.meshes.iter().any(|m| !m.uvs.is_empty());
            let all_uvs = scene.meshes.iter().all(|m| !m.uvs.is_empty());
            if any_uvs && !all_uvs {
                reasons.push("PLY drops texture coordinates when only some meshes have them");
            }
        }
        if scene.meshes.iter().any(|m| m.name.is_some()) {
            reasons.push("PLY does not support mesh names");
        }
        if !scene.materials.is_empty() || scene.meshes.iter().any(|m| m.material_index.is_some()) {
            reasons.push("PLY does not support materials");
        }

        if reasons.is_empty() {
            Lossiness::lossless()
        } else {
            Lossiness::lossy(Cost::LOSSY, reasons)
        }
    }

    fn encode(&self, media: &Media, dst: &mut dyn Write) -> Result<()> {
        let scene = expect_mesh3d(media)?;
        let mut ply = build_ply_document(scene)?;
        let writer = ply_rs::writer::Writer::new();
        let mut out = dst;
        writer
            .write_ply(&mut out, &mut ply)
            .map_err(|err| Error::encode(FormatId::new("ply"), err.to_string()))?;
        Ok(())
    }
}

#[cfg(feature = "ply-encode")]
fn build_ply_header(include_normals: bool, include_uvs: bool) -> ply_rs::ply::Ply<DefaultElement> {
    use ply_rs::ply::Addable;
    use ply_rs::ply::ElementDef;
    use ply_rs::ply::Encoding;
    use ply_rs::ply::Ply;
    use ply_rs::ply::PropertyDef;
    use ply_rs::ply::PropertyType;
    use ply_rs::ply::ScalarType;

    let mut ply = Ply::<DefaultElement>::new();
    ply.header.encoding = Encoding::Ascii;

    let mut vertex_def = ElementDef::new("vertex".to_owned());
    for name in ["x", "y", "z"] {
        vertex_def.properties.add(PropertyDef::new(
            name.to_owned(),
            PropertyType::Scalar(ScalarType::Float),
        ));
    }
    if include_normals {
        for name in ["nx", "ny", "nz"] {
            vertex_def.properties.add(PropertyDef::new(
                name.to_owned(),
                PropertyType::Scalar(ScalarType::Float),
            ));
        }
    }
    if include_uvs {
        for name in ["s", "t"] {
            vertex_def.properties.add(PropertyDef::new(
                name.to_owned(),
                PropertyType::Scalar(ScalarType::Float),
            ));
        }
    }
    ply.header.elements.add(vertex_def);

    let mut face_def = ElementDef::new("face".to_owned());
    face_def.properties.add(PropertyDef::new(
        "vertex_indices".to_owned(),
        PropertyType::List(ScalarType::UChar, ScalarType::UInt),
    ));
    ply.header.elements.add(face_def);
    ply
}

#[cfg(feature = "ply-encode")]
fn build_ply_document(scene: &Mesh3d) -> Result<ply_rs::ply::Ply<DefaultElement>> {
    if scene.meshes.is_empty() {
        return Err(Error::encode(
            FormatId::new("ply"),
            "cannot encode empty Mesh3d scene to PLY",
        ));
    }

    for mesh in &scene.meshes {
        validate_mesh("ply", mesh)?;
    }

    let include_normals = scene.meshes.iter().all(|m| !m.normals.is_empty());
    let include_uvs = scene.meshes.iter().all(|m| !m.uvs.is_empty());
    let mut ply = build_ply_header(include_normals, include_uvs);

    let mut vertex_rows = Vec::new();
    let mut face_rows = Vec::new();
    let mut base_vertex: u32 = 0;

    for mesh in &scene.meshes {
        for (i, &[x, y, z]) in mesh.positions.iter().enumerate() {
            let mut row = DefaultElement::new();
            row.insert("x".to_owned(), Property::Float(x));
            row.insert("y".to_owned(), Property::Float(y));
            row.insert("z".to_owned(), Property::Float(z));
            if include_normals {
                let [nx, ny, nz] = mesh.normals[i];
                row.insert("nx".to_owned(), Property::Float(nx));
                row.insert("ny".to_owned(), Property::Float(ny));
                row.insert("nz".to_owned(), Property::Float(nz));
            }
            if include_uvs {
                let [tu, tv] = mesh.uvs[i];
                row.insert("s".to_owned(), Property::Float(tu));
                row.insert("t".to_owned(), Property::Float(tv));
            }
            vertex_rows.push(row);
        }

        for tri in mesh.indices.as_chunks::<3>().0 {
            let mut row = DefaultElement::new();
            row.insert(
                "vertex_indices".to_owned(),
                Property::ListUInt(vec![
                    base_vertex + tri[0],
                    base_vertex + tri[1],
                    base_vertex + tri[2],
                ]),
            );
            face_rows.push(row);
        }

        let count = u32::try_from(mesh.positions.len()).map_err(|_| {
            Error::encode(FormatId::new("ply"), "PLY vertex count exceeds u32::MAX")
        })?;
        base_vertex = base_vertex.checked_add(count).ok_or_else(|| {
            Error::encode(
                FormatId::new("ply"),
                "PLY total vertex count exceeds u32::MAX",
            )
        })?;
    }

    if vertex_rows.is_empty() {
        return Err(Error::encode(
            FormatId::new("ply"),
            "cannot encode Mesh3d scene with zero vertices to PLY",
        ));
    }

    ply.payload.insert("vertex".to_owned(), vertex_rows);
    ply.payload.insert("face".to_owned(), face_rows);
    ply.make_consistent()
        .map_err(|err| Error::encode(FormatId::new("ply"), format!("{err:?}")))?;
    Ok(ply)
}
