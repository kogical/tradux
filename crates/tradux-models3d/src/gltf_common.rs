//! Shared glTF 2.0 JSON and GLB encoding/decoding helpers.
//!
//! Clean-room implementation based on the Khronos glTF 2.0 specification:
//! <https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html>

#[cfg(any(feature = "gltf-encode", feature = "glb-encode"))]
use std::fmt::Write as _;

#[cfg(any(
    feature = "gltf-decode",
    feature = "glb-decode",
    feature = "gltf-encode",
    feature = "glb-encode",
))]
use tradux_core::Error;
#[cfg(any(
    feature = "gltf-decode",
    feature = "glb-decode",
    feature = "gltf-encode",
    feature = "glb-encode",
))]
use tradux_core::FormatId;
#[cfg(any(
    feature = "gltf-decode",
    feature = "glb-decode",
    feature = "gltf-encode",
    feature = "glb-encode",
))]
use tradux_core::Material3d;
#[cfg(any(feature = "gltf-decode", feature = "glb-decode"))]
use tradux_core::Media;
#[cfg(any(feature = "gltf-decode", feature = "glb-decode"))]
use tradux_core::Mesh;
#[cfg(any(
    feature = "gltf-decode",
    feature = "glb-decode",
    feature = "gltf-encode",
    feature = "glb-encode",
))]
use tradux_core::Mesh3d;
#[cfg(any(feature = "gltf-decode", feature = "glb-decode"))]
use tradux_core::Metadata;
#[cfg(any(feature = "gltf-decode", feature = "glb-decode"))]
use tradux_core::ReadSeek;
#[cfg(any(
    feature = "gltf-decode",
    feature = "glb-decode",
    feature = "gltf-encode",
    feature = "glb-encode",
))]
use tradux_core::Result;

#[cfg(any(feature = "gltf-encode", feature = "glb-encode"))]
use crate::common::validate_mesh;

/// GLB magic header bytes (`"glTF"`).
#[cfg(any(
    feature = "gltf-decode",
    feature = "glb-decode",
    feature = "glb-encode"
))]
pub(crate) const GLB_MAGIC: &[u8; 4] = b"glTF";

/// Decode a glTF 2.0 JSON or GLB stream into [`Media::Mesh3d`].
#[cfg(any(feature = "gltf-decode", feature = "glb-decode"))]
pub(crate) fn decode_gltf_or_glb(
    src: &mut dyn ReadSeek,
    format: &'static str,
    expect_glb: bool,
) -> Result<Media> {
    let mut bytes = Vec::new();
    src.read_to_end(&mut bytes)?;

    if bytes.is_empty() {
        return Err(Error::decode(FormatId::new(format), "empty glTF/GLB input"));
    }

    let is_glb = bytes.starts_with(GLB_MAGIC);
    if expect_glb && !is_glb {
        return Err(Error::decode(
            FormatId::new(format),
            "input does not start with GLB magic header",
        ));
    }
    if !expect_glb && is_glb {
        return Err(Error::decode(
            FormatId::new(format),
            "input is binary GLB, not JSON glTF",
        ));
    }

    let parsed = gltf::Gltf::from_slice(&bytes)
        .map_err(|err| Error::decode(FormatId::new(format), err.to_string()))?;

    let mut buffers = Vec::with_capacity(parsed.document.buffers().len());
    for buffer in parsed.document.buffers() {
        let data = match buffer.source() {
            gltf::buffer::Source::Bin => parsed
                .blob
                .clone()
                .ok_or_else(|| Error::decode(FormatId::new(format), "missing GLB binary chunk"))?,
            gltf::buffer::Source::Uri(uri) => decode_data_uri(uri, format)?,
        };
        buffers.push(data);
    }

    let materials: Vec<Material3d> = parsed
        .document
        .materials()
        .map(|mat| {
            let pbr = mat.pbr_metallic_roughness();
            let mut m = Material3d::default();
            m.name = mat.name().map(ToOwned::to_owned);
            m.base_color = pbr.base_color_factor();
            m.metallic = pbr.metallic_factor();
            m.roughness = pbr.roughness_factor();
            m
        })
        .collect();

    let mut meshes = Vec::new();
    for gmesh in parsed.document.meshes() {
        let mesh_name = gmesh.name().map(ToOwned::to_owned);
        for primitive in gmesh.primitives() {
            if let Some(mesh) =
                decode_primitive(&primitive, &buffers, mesh_name.as_deref(), format)?
            {
                meshes.push(mesh);
            }
        }
    }

    if meshes.is_empty() {
        return Err(Error::decode(
            FormatId::new(format),
            "glTF document contains no mesh primitives",
        ));
    }

    Ok(Media::Mesh3d {
        scene: Mesh3d::new(meshes, materials),
        metadata: Metadata::default(),
    })
}

#[cfg(any(feature = "gltf-decode", feature = "glb-decode"))]
fn decode_primitive(
    primitive: &gltf::Primitive<'_>,
    buffers: &[Vec<u8>],
    mesh_name: Option<&str>,
    format: &'static str,
) -> Result<Option<Mesh>> {
    let reader = primitive.reader(|buf| buffers.get(buf.index()).map(Vec::as_slice));
    let Some(positions_iter) = reader.read_positions() else {
        return Ok(None);
    };
    let positions: Vec<[f32; 3]> = positions_iter.collect();
    if positions.is_empty() {
        return Ok(None);
    }

    let normals: Vec<[f32; 3]> = reader.read_normals().map_or_default(Iterator::collect);
    let uvs: Vec<[f32; 2]> = reader
        .read_tex_coords(0)
        .map_or_default(|tc| tc.into_f32().collect());

    let raw_indices: Vec<u32> = if let Some(idx_reader) = reader.read_indices() {
        idx_reader.into_u32().collect()
    } else {
        let len = u32::try_from(positions.len())
            .map_err(|_| Error::decode(FormatId::new(format), "vertex count exceeds u32::MAX"))?;
        (0..len).collect()
    };

    let indices = triangulate_primitive(primitive.mode(), &raw_indices, format)?;
    for &idx in &indices {
        if (idx as usize) >= positions.len() {
            return Err(Error::decode(
                FormatId::new(format),
                format!("vertex index {idx} out of bounds"),
            ));
        }
    }

    let mut mesh = Mesh::new(positions, indices);
    mesh.name = mesh_name.map(ToOwned::to_owned);
    if normals.len() == mesh.positions.len() {
        mesh.normals = normals;
    }
    if uvs.len() == mesh.positions.len() {
        mesh.uvs = uvs;
    }
    mesh.material_index = primitive.material().index();
    Ok(Some(mesh))
}

#[cfg(any(feature = "gltf-decode", feature = "glb-decode"))]
fn triangulate_primitive(
    mode: gltf::mesh::Mode,
    raw: &[u32],
    format: &'static str,
) -> Result<Vec<u32>> {
    match mode {
        gltf::mesh::Mode::Triangles => {
            if !raw.len().is_multiple_of(3) {
                return Err(Error::decode(
                    FormatId::new(format),
                    "triangle primitive index count is not a multiple of 3",
                ));
            }
            Ok(raw.to_vec())
        }
        gltf::mesh::Mode::TriangleStrip => {
            if raw.len() < 3 {
                return Ok(Vec::new());
            }
            let mut out = Vec::with_capacity((raw.len() - 2) * 3);
            for i in 0..(raw.len() - 2) {
                if i % 2 == 0 {
                    out.extend_from_slice(&[raw[i], raw[i + 1], raw[i + 2]]);
                } else {
                    out.extend_from_slice(&[raw[i + 1], raw[i], raw[i + 2]]);
                }
            }
            Ok(out)
        }
        gltf::mesh::Mode::TriangleFan => {
            if raw.len() < 3 {
                return Ok(Vec::new());
            }
            let mut out = Vec::with_capacity((raw.len() - 2) * 3);
            let v0 = raw[0];
            for pair in raw[1..].windows(2) {
                out.extend_from_slice(&[v0, pair[0], pair[1]]);
            }
            Ok(out)
        }
        other => Err(Error::decode(
            FormatId::new(format),
            format!("unsupported glTF primitive mode: {other:?}"),
        )),
    }
}

#[cfg(any(feature = "gltf-decode", feature = "glb-decode"))]
fn decode_data_uri(uri: &str, format: &'static str) -> Result<Vec<u8>> {
    let rest = uri.strip_prefix("data:").ok_or_else(|| {
        Error::decode(
            FormatId::new(format),
            "external buffer URIs are not supported in single-stream glTF decoding",
        )
    })?;
    let (meta, payload) = rest
        .split_once(',')
        .ok_or_else(|| Error::decode(FormatId::new(format), "malformed data URI in glTF buffer"))?;
    if !meta.ends_with(";base64") {
        return Err(Error::decode(
            FormatId::new(format),
            "only base64-encoded data URIs are supported for glTF buffers",
        ));
    }
    decode_base64(payload, format)
}

#[cfg(any(feature = "gltf-decode", feature = "glb-decode"))]
fn decode_base64(input: &str, format: &'static str) -> Result<Vec<u8>> {
    let bytes: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if !bytes.len().is_multiple_of(4) {
        return Err(Error::decode(
            FormatId::new(format),
            "invalid base64 length in glTF data URI",
        ));
    }

    let mut out = Vec::with_capacity((bytes.len() / 4) * 3);
    for chunk in bytes.as_chunks::<4>().0 {
        let a = b64_val(chunk[0], format)?;
        let b = b64_val(chunk[1], format)?;
        out.push((a << 2) | (b >> 4));

        if chunk[2] != b'=' {
            let c = b64_val(chunk[2], format)?;
            out.push((b << 4) | (c >> 2));
            if chunk[3] != b'=' {
                let d = b64_val(chunk[3], format)?;
                out.push((c << 6) | d);
            }
        } else if chunk[3] != b'=' {
            return Err(Error::decode(
                FormatId::new(format),
                "invalid base64 padding in glTF data URI",
            ));
        }
    }
    Ok(out)
}

#[cfg(any(feature = "gltf-decode", feature = "glb-decode"))]
fn b64_val(byte: u8, format: &'static str) -> Result<u8> {
    match byte {
        b'A'..=b'Z' => Ok(byte - b'A'),
        b'a'..=b'z' => Ok(byte - b'a' + 26),
        b'0'..=b'9' => Ok(byte - b'0' + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        _ => Err(Error::decode(
            FormatId::new(format),
            "invalid base64 character in glTF data URI",
        )),
    }
}

#[cfg(feature = "gltf-encode")]
pub(crate) fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);

    for chunk in input.chunks(3) {
        let b0 = chunk[0];
        let b1 = chunk.get(1).copied().unwrap_or(0);
        let b2 = chunk.get(2).copied().unwrap_or(0);

        out.push(TABLE[usize::from(b0 >> 2)] as char);
        out.push(TABLE[usize::from(((b0 & 0x03) << 4) | (b1 >> 4))] as char);
        if chunk.len() > 1 {
            out.push(TABLE[usize::from(((b1 & 0x0f) << 2) | (b2 >> 6))] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[usize::from(b2 & 0x3f)] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[cfg(any(feature = "gltf-encode", feature = "glb-encode"))]
struct BufferViewDesc {
    byte_offset: usize,
    byte_length: usize,
    target: u32,
}

#[cfg(any(feature = "gltf-encode", feature = "glb-encode"))]
struct AccessorDesc {
    buffer_view: usize,
    component_type: u32,
    count: usize,
    accessor_type: &'static str,
    min_max: Option<([f32; 3], [f32; 3])>,
}

#[cfg(any(feature = "gltf-encode", feature = "glb-encode"))]
struct PrimitiveDesc {
    name: Option<String>,
    pos_accessor: usize,
    norm_accessor: Option<usize>,
    uv_accessor: Option<usize>,
    idx_accessor: usize,
    material: Option<usize>,
}

#[cfg(any(feature = "gltf-encode", feature = "glb-encode"))]
#[derive(Default)]
struct GltfBuildState {
    bin: Vec<u8>,
    buffer_views: Vec<BufferViewDesc>,
    accessors: Vec<AccessorDesc>,
}

#[cfg(any(feature = "gltf-encode", feature = "glb-encode"))]
impl GltfBuildState {
    fn push_vec3(
        &mut self,
        values: &[[f32; 3]],
        compute_bounds: bool,
        format: &'static str,
    ) -> Result<usize> {
        let mut min_p = [f32::INFINITY; 3];
        let mut max_p = [f32::NEG_INFINITY; 3];
        let offset = self.bin.len();
        for &[x, y, z] in values {
            check_finite(x, format)?;
            check_finite(y, format)?;
            check_finite(z, format)?;
            if compute_bounds {
                min_p[0] = min_p[0].min(x);
                min_p[1] = min_p[1].min(y);
                min_p[2] = min_p[2].min(z);
                max_p[0] = max_p[0].max(x);
                max_p[1] = max_p[1].max(y);
                max_p[2] = max_p[2].max(z);
            }
            self.bin.extend_from_slice(&x.to_le_bytes());
            self.bin.extend_from_slice(&y.to_le_bytes());
            self.bin.extend_from_slice(&z.to_le_bytes());
        }
        let bv = self.buffer_views.len();
        self.buffer_views.push(BufferViewDesc {
            byte_offset: offset,
            byte_length: self.bin.len() - offset,
            target: 34_962,
        });
        let acc = self.accessors.len();
        self.accessors.push(AccessorDesc {
            buffer_view: bv,
            component_type: 5_126,
            count: values.len(),
            accessor_type: "VEC3",
            min_max: compute_bounds.then_some((min_p, max_p)),
        });
        Ok(acc)
    }

    fn push_vec2(&mut self, values: &[[f32; 2]], format: &'static str) -> Result<usize> {
        let offset = self.bin.len();
        for &[u, v] in values {
            check_finite(u, format)?;
            check_finite(v, format)?;
            self.bin.extend_from_slice(&u.to_le_bytes());
            self.bin.extend_from_slice(&v.to_le_bytes());
        }
        let bv = self.buffer_views.len();
        self.buffer_views.push(BufferViewDesc {
            byte_offset: offset,
            byte_length: self.bin.len() - offset,
            target: 34_962,
        });
        let acc = self.accessors.len();
        self.accessors.push(AccessorDesc {
            buffer_view: bv,
            component_type: 5_126,
            count: values.len(),
            accessor_type: "VEC2",
            min_max: None,
        });
        Ok(acc)
    }

    fn push_indices(&mut self, indices: &[u32]) -> usize {
        let offset = self.bin.len();
        for &idx in indices {
            self.bin.extend_from_slice(&idx.to_le_bytes());
        }
        let bv = self.buffer_views.len();
        self.buffer_views.push(BufferViewDesc {
            byte_offset: offset,
            byte_length: self.bin.len() - offset,
            target: 34_963,
        });
        let acc = self.accessors.len();
        self.accessors.push(AccessorDesc {
            buffer_view: bv,
            component_type: 5_125,
            count: indices.len(),
            accessor_type: "SCALAR",
            min_max: None,
        });
        acc
    }
}

/// Build the glTF 2.0 JSON string and raw binary buffer for `scene`.
///
/// If `embed_data_uri` is `true`, the `"buffers"` entry includes a base64
/// `data:application/octet-stream;base64,...` URI (for standalone `.gltf`).
/// Otherwise `"buffers"` omits `"uri"` (for `.glb` binary chunk 1).
#[cfg(any(feature = "gltf-encode", feature = "glb-encode"))]
pub(crate) fn build_gltf_payload(
    scene: &Mesh3d,
    format: &'static str,
    embed_data_uri: bool,
) -> Result<(String, Vec<u8>)> {
    if scene.meshes.is_empty() {
        return Err(Error::encode(
            FormatId::new(format),
            "cannot encode empty Mesh3d scene to glTF",
        ));
    }

    let mut state = GltfBuildState::default();
    let mut primitives = Vec::with_capacity(scene.meshes.len());

    for mesh in &scene.meshes {
        validate_mesh(format, mesh)?;
        if mesh.positions.is_empty() {
            return Err(Error::encode(
                FormatId::new(format),
                "cannot encode mesh with zero vertices to glTF",
            ));
        }

        if let Some(mat_idx) = mesh.material_index
            && mat_idx >= scene.materials.len()
        {
            return Err(Error::encode(
                FormatId::new(format),
                format!("material index {mat_idx} out of bounds"),
            ));
        }

        let pos_accessor = state.push_vec3(&mesh.positions, true, format)?;
        let norm_accessor = if mesh.normals.is_empty() {
            None
        } else {
            Some(state.push_vec3(&mesh.normals, false, format)?)
        };
        let uv_accessor = if mesh.uvs.is_empty() {
            None
        } else {
            Some(state.push_vec2(&mesh.uvs, format)?)
        };
        let idx_accessor = state.push_indices(&mesh.indices);

        primitives.push(PrimitiveDesc {
            name: mesh.name.clone(),
            pos_accessor,
            norm_accessor,
            uv_accessor,
            idx_accessor,
            material: mesh.material_index,
        });
    }

    for mat in &scene.materials {
        for c in mat.base_color {
            check_finite(c, format)?;
        }
        check_finite(mat.metallic, format)?;
        check_finite(mat.roughness, format)?;
    }

    let json = serialize_gltf_json(
        scene,
        &primitives,
        &state.accessors,
        &state.buffer_views,
        &state.bin,
        embed_data_uri,
    );
    Ok((json, state.bin))
}

#[cfg(any(feature = "gltf-encode", feature = "glb-encode"))]
fn check_finite(val: f32, format: &'static str) -> Result<()> {
    if val.is_finite() {
        Ok(())
    } else {
        Err(Error::encode(
            FormatId::new(format),
            "non-finite floating-point value cannot be encoded in glTF",
        ))
    }
}

#[cfg(any(feature = "gltf-encode", feature = "glb-encode"))]
fn serialize_gltf_json(
    scene: &Mesh3d,
    primitives: &[PrimitiveDesc],
    accessors: &[AccessorDesc],
    buffer_views: &[BufferViewDesc],
    bin: &[u8],
    embed_data_uri: bool,
) -> String {
    let mut out = String::new();
    out.push_str(
        r#"{"asset":{"generator":"tradux-models3d","version":"2.0"},"scene":0,"scenes":[{"nodes":["#,
    );
    for i in 0..primitives.len() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "{i}");
    }
    out.push_str(r#"]}],"nodes":["#);
    for i in 0..primitives.len() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, r#"{{"mesh":{i}}}"#);
    }
    out.push_str(r#"],"meshes":["#);
    write_gltf_meshes(&mut out, primitives);
    out.push(']');

    if !scene.materials.is_empty() {
        write_gltf_materials(&mut out, &scene.materials);
    }

    write_gltf_accessors_and_buffers(&mut out, accessors, buffer_views, bin, embed_data_uri);
    out
}

#[cfg(any(feature = "gltf-encode", feature = "glb-encode"))]
fn write_gltf_meshes(out: &mut String, primitives: &[PrimitiveDesc]) {
    for (i, prim) in primitives.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push('{');
        if let Some(name) = &prim.name {
            out.push_str(r#""name":"#);
            push_json_string(out, name);
            out.push(',');
        }
        let _ = write!(
            out,
            r#""primitives":[{{"attributes":{{"POSITION":{}"#,
            prim.pos_accessor
        );
        if let Some(na) = prim.norm_accessor {
            let _ = write!(out, r#","NORMAL":{na}"#);
        }
        if let Some(ua) = prim.uv_accessor {
            let _ = write!(out, r#","TEXCOORD_0":{ua}"#);
        }
        let _ = write!(out, r#"}},"indices":{}"#, prim.idx_accessor);
        if let Some(mat) = prim.material {
            let _ = write!(out, r#","material":{mat}"#);
        }
        out.push_str("}]}");
    }
}

#[cfg(any(feature = "gltf-encode", feature = "glb-encode"))]
fn write_gltf_materials(out: &mut String, materials: &[Material3d]) {
    out.push_str(r#","materials":["#);
    for (i, mat) in materials.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push('{');
        if let Some(name) = &mat.name {
            out.push_str(r#""name":"#);
            push_json_string(out, name);
            out.push(',');
        }
        let [r, g, b, a] = mat.base_color;
        let _ = write!(
            out,
            r#""pbrMetallicRoughness":{{"baseColorFactor":[{r},{g},{b},{a}],"metallicFactor":{},"roughnessFactor":{}}}}}"#,
            mat.metallic, mat.roughness
        );
    }
    out.push(']');
}

#[cfg(any(feature = "gltf-encode", feature = "glb-encode"))]
fn write_gltf_accessors_and_buffers(
    out: &mut String,
    accessors: &[AccessorDesc],
    buffer_views: &[BufferViewDesc],
    bin: &[u8],
    embed_data_uri: bool,
) {
    out.push_str(r#","accessors":["#);
    for (i, acc) in accessors.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            r#"{{"bufferView":{},"componentType":{},"count":{},"type":"{}""#,
            acc.buffer_view, acc.component_type, acc.count, acc.accessor_type
        );
        if let Some(([min_x, min_y, min_z], [max_x, max_y, max_z])) = acc.min_max {
            let _ = write!(
                out,
                r#","max":[{max_x},{max_y},{max_z}],"min":[{min_x},{min_y},{min_z}]"#
            );
        }
        out.push('}');
    }

    out.push_str(r#"],"bufferViews":["#);
    for (i, bv) in buffer_views.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            r#"{{"buffer":0,"byteLength":{},"byteOffset":{},"target":{}}}"#,
            bv.byte_length, bv.byte_offset, bv.target
        );
    }

    out.push_str(r#"],"buffers":[{"byteLength":"#);
    let _ = write!(out, "{}", bin.len());
    #[cfg(feature = "gltf-encode")]
    if embed_data_uri {
        out.push_str(r#","uri":"data:application/octet-stream;base64,"#);
        out.push_str(&encode_base64(bin));
        out.push('"');
    }
    #[cfg(not(feature = "gltf-encode"))]
    let _ = embed_data_uri;
    out.push_str("}]}");
}

#[cfg(any(feature = "gltf-encode", feature = "glb-encode"))]
fn push_json_string(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str(r#"\""#),
            '\\' => out.push_str(r"\\"),
            '\x08' => out.push_str(r"\b"),
            '\x0c' => out.push_str(r"\f"),
            '\n' => out.push_str(r"\n"),
            '\r' => out.push_str(r"\r"),
            '\t' => out.push_str(r"\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}
