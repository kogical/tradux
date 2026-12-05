//! Geomview Object File Format (`.off`) 3D mesh codec.
//!
//! Clean-room implementation based on the public Geomview OFF specification:
//! <http://www.geomview.org/docs/html/OFF.html>
//!
//! Supports standard `OFF` as well as normal (`NOFF`), texture-coordinate
//! (`STOFF`), color (`COFF`), homogeneous (`4OFF`), and combined prefixes
//! (`[ST][C][N][4]OFF`).

#[cfg(feature = "off-encode")]
use std::io::Write;

#[cfg(feature = "off-encode")]
use tradux_core::Cost;
#[cfg(feature = "off-decode")]
use tradux_core::Decoder;
#[cfg(feature = "off-encode")]
use tradux_core::Encoder;
#[cfg(any(feature = "off-decode", feature = "off-encode"))]
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
#[cfg(feature = "off-encode")]
use tradux_core::Lossiness;
#[cfg(any(feature = "off-decode", feature = "off-encode"))]
use tradux_core::Media;
use tradux_core::Medium;
#[cfg(feature = "off-decode")]
use tradux_core::Mesh;
#[cfg(feature = "off-decode")]
use tradux_core::Mesh3d;
#[cfg(feature = "off-decode")]
use tradux_core::Metadata;
#[cfg(feature = "off-decode")]
use tradux_core::ReadSeek;
#[cfg(any(feature = "off-decode", feature = "off-encode"))]
use tradux_core::Result;

#[cfg(feature = "off-encode")]
use crate::common::expect_mesh3d;
#[cfg(feature = "off-encode")]
use crate::common::validate_mesh;

/// Static format descriptor for Geomview Object File Format (OFF).
#[must_use]
pub const fn format_info() -> FormatInfo {
    FormatInfo {
        id: FormatId::new("off"),
        name: "Geomview OFF",
        medium: Medium::Mesh3d,
        extensions: &["off"],
        mime_types: &["model/vnd.off", "text/plain"],
        lossless: true,
    }
}

/// Pure-Rust decoder for Geomview OFF (`.off`) files.
#[cfg(feature = "off-decode")]
#[derive(Debug, Clone)]
pub struct OffDecoder {
    info: FormatInfo,
}

#[cfg(feature = "off-decode")]
impl OffDecoder {
    /// Construct a new [`OffDecoder`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            info: format_info(),
        }
    }
}

#[cfg(feature = "off-decode")]
impl Default for OffDecoder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "off-decode")]
#[derive(Debug, Clone, Copy)]
struct OffHeaderFlags(u8);

#[cfg(feature = "off-decode")]
impl OffHeaderFlags {
    const UVS: u8 = 1 << 0;
    const COLORS: u8 = 1 << 1;
    const NORMALS: u8 = 1 << 2;
    const HOMOGENEOUS: u8 = 1 << 3;

    const fn has(self, flag: u8) -> bool {
        (self.0 & flag) != 0
    }
}

#[cfg(feature = "off-decode")]
fn parse_off_header(token: &str) -> Result<OffHeaderFlags> {
    let prefix = token.strip_suffix("OFF").ok_or_else(|| {
        Error::decode(
            FormatId::new("off"),
            format!("invalid OFF header `{token}`"),
        )
    })?;

    let mut rest = prefix;
    let mut bits = 0_u8;
    if let Some(after) = rest.strip_prefix("ST") {
        rest = after;
        bits |= OffHeaderFlags::UVS;
    }
    if let Some(after) = rest.strip_prefix('C') {
        rest = after;
        bits |= OffHeaderFlags::COLORS;
    }
    if let Some(after) = rest.strip_prefix('N') {
        rest = after;
        bits |= OffHeaderFlags::NORMALS;
    }
    if let Some(after) = rest.strip_prefix('4') {
        rest = after;
        bits |= OffHeaderFlags::HOMOGENEOUS;
    }

    if !rest.is_empty() {
        return Err(Error::decode(
            FormatId::new("off"),
            format!("unsupported OFF header variant `{token}`"),
        ));
    }

    Ok(OffHeaderFlags(bits))
}

#[cfg(feature = "off-decode")]
fn next_non_empty_line<'a>(lines: &mut impl Iterator<Item = &'a str>) -> Option<&'a str> {
    for raw in lines {
        let stripped = raw.split('#').next().unwrap_or(raw).trim();
        if !stripped.is_empty() {
            return Some(stripped);
        }
    }
    None
}

#[cfg(feature = "off-decode")]
fn parse_f32(tok: Option<&str>, ctx: &str) -> Result<f32> {
    let raw = tok.ok_or_else(|| {
        Error::decode(FormatId::new("off"), format!("unexpected end of OFF {ctx}"))
    })?;
    let val: f32 = raw.parse().map_err(|_| {
        Error::decode(
            FormatId::new("off"),
            format!("invalid float `{raw}` in OFF {ctx}"),
        )
    })?;
    if !val.is_finite() {
        return Err(Error::decode(
            FormatId::new("off"),
            format!("non-finite float `{raw}` in OFF {ctx}"),
        ));
    }
    Ok(val)
}

#[cfg(feature = "off-decode")]
fn parse_usize(tok: Option<&str>, ctx: &str) -> Result<usize> {
    let raw = tok.ok_or_else(|| {
        Error::decode(FormatId::new("off"), format!("unexpected end of OFF {ctx}"))
    })?;
    raw.parse().map_err(|_| {
        Error::decode(
            FormatId::new("off"),
            format!("invalid integer `{raw}` in OFF {ctx}"),
        )
    })
}

#[cfg(feature = "off-decode")]
impl Decoder for OffDecoder {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut raw_bytes = Vec::new();
        src.read_to_end(&mut raw_bytes)?;
        let text = std::str::from_utf8(&raw_bytes)
            .map_err(|err| Error::decode(FormatId::new("off"), format!("invalid UTF-8: {err}")))?;

        let mut lines = text.lines();
        let first_line = next_non_empty_line(&mut lines)
            .ok_or_else(|| Error::decode(FormatId::new("off"), "empty OFF input"))?;

        let mut first_tokens = first_line.split_whitespace();
        let header_tok = first_tokens
            .next()
            .ok_or_else(|| Error::decode(FormatId::new("off"), "missing OFF header"))?;
        let flags = parse_off_header(header_tok)?;

        // Counts may appear on the same line as the header or on the next non-empty line.
        let (n_vertices, n_faces) = if let Some(nv_tok) = first_tokens.next() {
            let nv = parse_usize(Some(nv_tok), "counts")?;
            let nf = parse_usize(first_tokens.next(), "counts")?;
            let _ne = parse_usize(first_tokens.next(), "counts")?;
            (nv, nf)
        } else {
            let counts_line = next_non_empty_line(&mut lines)
                .ok_or_else(|| Error::decode(FormatId::new("off"), "missing OFF counts line"))?;
            let mut count_tokens = counts_line.split_whitespace();
            let nv = parse_usize(count_tokens.next(), "counts")?;
            let nf = parse_usize(count_tokens.next(), "counts")?;
            let _ne = parse_usize(count_tokens.next(), "counts")?;
            (nv, nf)
        };

        if n_vertices == 0 {
            return Err(Error::decode(
                FormatId::new("off"),
                "OFF mesh contains zero vertices",
            ));
        }

        let (positions, normals, uvs) = parse_off_vertices(&mut lines, n_vertices, flags)?;
        let indices = parse_off_faces(&mut lines, n_faces, positions.len())?;

        let mut mesh = Mesh::new(positions, indices);
        mesh.normals = normals;
        mesh.uvs = uvs;
        Ok(Media::Mesh3d {
            scene: Mesh3d::new(vec![mesh], Vec::new()),
            metadata: Metadata::default(),
        })
    }
}

#[cfg(feature = "off-decode")]
type OffVertexBuffers = (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>);

#[cfg(feature = "off-decode")]
fn parse_off_vertices<'a>(
    lines: &mut impl Iterator<Item = &'a str>,
    n_vertices: usize,
    flags: OffHeaderFlags,
) -> Result<OffVertexBuffers> {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();

    for _ in 0..n_vertices {
        let line = next_non_empty_line(lines)
            .ok_or_else(|| Error::decode(FormatId::new("off"), "truncated OFF vertex list"))?;
        let mut toks = line.split_whitespace();
        let mut px = parse_f32(toks.next(), "vertex x")?;
        let mut py = parse_f32(toks.next(), "vertex y")?;
        let mut pz = parse_f32(toks.next(), "vertex z")?;
        if flags.has(OffHeaderFlags::HOMOGENEOUS) {
            let pw = parse_f32(toks.next(), "vertex w")?;
            if pw != 0.0 {
                px /= pw;
                py /= pw;
                pz /= pw;
            }
        }
        positions.push([px, py, pz]);

        // Geomview OFF vertex attribute order: xyz [Nx Ny Nz] [R G B A] [S T].
        if flags.has(OffHeaderFlags::NORMALS) {
            let nx = parse_f32(toks.next(), "vertex nx")?;
            let ny = parse_f32(toks.next(), "vertex ny")?;
            let nz = parse_f32(toks.next(), "vertex nz")?;
            normals.push([nx, ny, nz]);
        }
        if flags.has(OffHeaderFlags::COLORS) {
            let _cr = parse_f32(toks.next(), "vertex color r")?;
            let _cg = parse_f32(toks.next(), "vertex color g")?;
            let _cb = parse_f32(toks.next(), "vertex color b")?;
            let _ca = parse_f32(toks.next(), "vertex color a")?;
        }
        if flags.has(OffHeaderFlags::UVS) {
            let tu = parse_f32(toks.next(), "vertex u")?;
            let tv = parse_f32(toks.next(), "vertex v")?;
            uvs.push([tu, tv]);
        }
    }

    Ok((positions, normals, uvs))
}

#[cfg(feature = "off-decode")]
fn parse_off_faces<'a>(
    lines: &mut impl Iterator<Item = &'a str>,
    n_faces: usize,
    vert_count: usize,
) -> Result<Vec<u32>> {
    let mut indices = Vec::new();
    for _ in 0..n_faces {
        let line = next_non_empty_line(lines)
            .ok_or_else(|| Error::decode(FormatId::new("off"), "truncated OFF face list"))?;
        let mut toks = line.split_whitespace();
        let face_verts_count = parse_usize(toks.next(), "face vertex count")?;
        if face_verts_count < 3 {
            continue;
        }
        let mut face_verts = Vec::with_capacity(face_verts_count.min(16));
        for _ in 0..face_verts_count {
            let vi = parse_usize(toks.next(), "face vertex index")?;
            if vi >= vert_count {
                return Err(Error::decode(
                    FormatId::new("off"),
                    format!("OFF face vertex index {vi} out of bounds"),
                ));
            }
            let idx = u32::try_from(vi).map_err(|_| {
                Error::decode(FormatId::new("off"), "OFF vertex index exceeds u32::MAX")
            })?;
            face_verts.push(idx);
        }
        // Fan-triangulate polygon faces; trailing optional face color tokens are ignored.
        let v0 = face_verts[0];
        for pair in face_verts[1..].windows(2) {
            indices.push(v0);
            indices.push(pair[0]);
            indices.push(pair[1]);
        }
    }
    Ok(indices)
}

/// Pure-Rust encoder for Geomview OFF (`.off`) files.
#[cfg(feature = "off-encode")]
#[derive(Debug, Clone)]
pub struct OffEncoder {
    info: FormatInfo,
}

#[cfg(feature = "off-encode")]
impl OffEncoder {
    /// Construct a new [`OffEncoder`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            info: format_info(),
        }
    }
}

#[cfg(feature = "off-encode")]
impl Default for OffEncoder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "off-encode")]
impl Encoder for OffEncoder {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        let Media::Mesh3d { scene, .. } = media else {
            return Lossiness::lossless();
        };

        let mut reasons = Vec::new();
        if scene.meshes.len() > 1 {
            reasons.push("OFF merges multiple meshes into a single mesh");
            let any_normals = scene.meshes.iter().any(|m| !m.normals.is_empty());
            let all_normals = scene.meshes.iter().all(|m| !m.normals.is_empty());
            if any_normals && !all_normals {
                reasons.push("OFF drops per-vertex normals when only some meshes have them");
            }
            let any_uvs = scene.meshes.iter().any(|m| !m.uvs.is_empty());
            let all_uvs = scene.meshes.iter().all(|m| !m.uvs.is_empty());
            if any_uvs && !all_uvs {
                reasons.push("OFF drops texture coordinates when only some meshes have them");
            }
        }
        if scene.meshes.iter().any(|m| m.name.is_some()) {
            reasons.push("OFF does not support mesh names");
        }
        if !scene.materials.is_empty() || scene.meshes.iter().any(|m| m.material_index.is_some()) {
            reasons.push("OFF does not support materials");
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
                FormatId::new("off"),
                "cannot encode empty Mesh3d scene to OFF",
            ));
        }

        let mut total_vertices: usize = 0;
        let mut total_faces: usize = 0;
        for mesh in &scene.meshes {
            validate_mesh("off", mesh)?;
            total_vertices += mesh.positions.len();
            total_faces += mesh.indices.len() / 3;
        }

        if total_vertices == 0 {
            return Err(Error::encode(
                FormatId::new("off"),
                "cannot encode Mesh3d scene with zero vertices to OFF",
            ));
        }

        let include_normals = scene.meshes.iter().all(|m| !m.normals.is_empty());
        let include_uvs = scene.meshes.iter().all(|m| !m.uvs.is_empty());

        let header = match (include_uvs, include_normals) {
            (true, true) => "STNOFF",
            (true, false) => "STOFF",
            (false, true) => "NOFF",
            (false, false) => "OFF",
        };
        writeln!(dst, "{header}")?;
        writeln!(dst, "{total_vertices} {total_faces} 0")?;

        for mesh in &scene.meshes {
            for (i, &[x, y, z]) in mesh.positions.iter().enumerate() {
                write!(dst, "{x} {y} {z}")?;
                if include_normals {
                    let [nx, ny, nz] = mesh.normals[i];
                    write!(dst, " {nx} {ny} {nz}")?;
                }
                if include_uvs {
                    let [u, v] = mesh.uvs[i];
                    write!(dst, " {u} {v}")?;
                }
                writeln!(dst)?;
            }
        }

        let mut base_vertex: usize = 0;
        for mesh in &scene.meshes {
            for tri in mesh.indices.as_chunks::<3>().0 {
                writeln!(
                    dst,
                    "3 {} {} {}",
                    base_vertex + tri[0] as usize,
                    base_vertex + tri[1] as usize,
                    base_vertex + tri[2] as usize,
                )?;
            }
            base_vertex += mesh.positions.len();
        }

        Ok(())
    }
}
