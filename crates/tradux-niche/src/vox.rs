//! `MagicaVoxel` `.vox` codec (`vox`).
//!
//! Decodes `MagicaVoxel` voxel models into face-culled [`tradux_core::Media::Mesh3d`]
//! triangle meshes (one [`tradux_core::Mesh`] and [`tradux_core::Material3d`] per
//! active palette colour) and encodes [`tradux_core::Media::Mesh3d`] scenes back
//! into `.vox` via surface voxelisation.
//!
//! # Specification
//!
//! Implemented clean-room from the public `MagicaVoxel` VOX file format specification:
//! <https://github.com/ephtracy/voxel-model/blob/master/MagicaVoxel-file-format-vox.txt>

use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Medium;

/// Static format descriptor for `MagicaVoxel` `.vox`.
pub static FORMAT_INFO: FormatInfo = FormatInfo {
    id: FormatId::new("vox"),
    name: "MagicaVoxel VOX",
    medium: Medium::Mesh3d,
    extensions: &["vox"],
    mime_types: &["application/octet-stream"],
    lossless: false,
};

#[cfg(feature = "vox-decode")]
mod decode {
    use std::collections::BTreeMap;

    use tradux_core::Decoder;
    use tradux_core::Error;
    use tradux_core::FormatId;
    use tradux_core::FormatInfo;
    use tradux_core::Material3d;
    use tradux_core::Media;
    use tradux_core::Mesh;
    use tradux_core::Mesh3d;
    use tradux_core::ReadSeek;
    use tradux_core::Result;

    use super::FORMAT_INFO;
    use crate::util::read_bounded;

    /// Maximum grid dimension per axis accepted during decoding.
    const MAX_DIM: u32 = 256;

    /// Decoder for `MagicaVoxel` `.vox` files into face-culled [`Media::Mesh3d`].
    #[derive(Debug, Default, Clone, Copy)]
    pub struct VoxDecoder;

    impl VoxDecoder {
        /// Construct a new [`VoxDecoder`].
        #[must_use]
        pub const fn new() -> Self {
            Self
        }
    }

    impl Decoder for VoxDecoder {
        fn format(&self) -> &FormatInfo {
            &FORMAT_INFO
        }

        fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
            let data = read_bounded(src, "vox")?;
            let model = parse_vox(&data)?;
            let scene = voxels_to_mesh3d(&model);
            Ok(Media::mesh3d(scene))
        }
    }

    struct VoxModel {
        voxels: BTreeMap<(u8, u8, u8), u8>,
        palette: [[u8; 4]; 256],
    }

    fn read_u32_le(data: &[u8], offset: usize) -> Result<u32> {
        let slice = data
            .get(offset..offset + 4)
            .ok_or_else(|| Error::decode(FormatId::new("vox"), "unexpected end of VOX stream"))?;
        Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
    }

    fn default_palette() -> [[u8; 4]; 256] {
        let mut pal = [[0_u8; 4]; 256];
        for (idx, entry) in pal.iter_mut().enumerate().skip(1) {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "idx is in 1..=255 so modulo results fit in u8"
            )]
            {
                let r = (((idx * 37) % 256) as u8).max(32);
                let g = (((idx * 73) % 256) as u8).max(32);
                let b = (((idx * 139) % 256) as u8).max(32);
                *entry = [r, g, b, 255];
            }
        }
        pal
    }

    fn parse_vox(data: &[u8]) -> Result<VoxModel> {
        if data.len() < 20 {
            return Err(Error::decode(
                FormatId::new("vox"),
                "VOX file too short for header and MAIN chunk",
            ));
        }
        if &data[0..4] != b"VOX " {
            return Err(Error::decode(
                FormatId::new("vox"),
                "missing 'VOX ' magic header",
            ));
        }
        let version = read_u32_le(data, 4)?;
        if version == 0 {
            return Err(Error::decode(FormatId::new("vox"), "invalid VOX version 0"));
        }
        if &data[8..12] != b"MAIN" {
            return Err(Error::decode(
                FormatId::new("vox"),
                "root chunk is not MAIN",
            ));
        }
        let main_content = read_u32_le(data, 12)? as usize;
        let main_children = read_u32_le(data, 16)? as usize;
        let children_start = 20_usize.checked_add(main_content).ok_or_else(|| {
            Error::decode(FormatId::new("vox"), "MAIN chunk content size overflow")
        })?;
        let children_end = children_start.checked_add(main_children).ok_or_else(|| {
            Error::decode(FormatId::new("vox"), "MAIN chunk children size overflow")
        })?;
        if children_end > data.len() {
            return Err(Error::decode(
                FormatId::new("vox"),
                "MAIN chunk extends past end of file",
            ));
        }

        let mut size = None;
        let mut voxels = BTreeMap::new();
        let mut palette = default_palette();
        let mut pos = children_start;

        while pos < children_end {
            if children_end - pos < 12 {
                return Err(Error::decode(
                    FormatId::new("vox"),
                    "truncated chunk header",
                ));
            }
            let chunk_id = &data[pos..pos + 4];
            let content_size = read_u32_le(data, pos + 4)? as usize;
            let child_size = read_u32_le(data, pos + 8)? as usize;
            let content_start = pos + 12;
            let content_end = content_start.checked_add(content_size).ok_or_else(|| {
                Error::decode(FormatId::new("vox"), "chunk content size overflow")
            })?;
            let next_pos = content_end.checked_add(child_size).ok_or_else(|| {
                Error::decode(FormatId::new("vox"), "chunk children size overflow")
            })?;
            if next_pos > children_end {
                return Err(Error::decode(
                    FormatId::new("vox"),
                    "chunk extends past MAIN boundary",
                ));
            }

            let content = &data[content_start..content_end];
            parse_chunk(chunk_id, content, &mut size, &mut voxels, &mut palette)?;
            pos = next_pos;
        }

        if size.is_none() {
            return Err(Error::decode(
                FormatId::new("vox"),
                "VOX file missing required SIZE chunk",
            ));
        }

        Ok(VoxModel { voxels, palette })
    }

    fn parse_chunk(
        chunk_id: &[u8],
        content: &[u8],
        size: &mut Option<(u32, u32, u32)>,
        voxels: &mut BTreeMap<(u8, u8, u8), u8>,
        palette: &mut [[u8; 4]; 256],
    ) -> Result<()> {
        match chunk_id {
            b"SIZE" => {
                if content.len() < 12 {
                    return Err(Error::decode(
                        FormatId::new("vox"),
                        "SIZE chunk shorter than 12 bytes",
                    ));
                }
                let sx = read_u32_le(content, 0)?;
                let sy = read_u32_le(content, 4)?;
                let sz = read_u32_le(content, 8)?;
                if sx == 0 || sy == 0 || sz == 0 || sx > MAX_DIM || sy > MAX_DIM || sz > MAX_DIM {
                    return Err(Error::decode(
                        FormatId::new("vox"),
                        format!(
                            "SIZE dimensions ({sx}, {sy}, {sz}) out of valid 1..={MAX_DIM} range"
                        ),
                    ));
                }
                *size = Some((sx, sy, sz));
            }
            b"XYZI" => {
                if content.len() < 4 {
                    return Err(Error::decode(
                        FormatId::new("vox"),
                        "XYZI chunk shorter than 4 bytes",
                    ));
                }
                let count = read_u32_le(content, 0)? as usize;
                let required = count
                    .checked_mul(4)
                    .and_then(|n| n.checked_add(4))
                    .ok_or_else(|| {
                        Error::decode(FormatId::new("vox"), "XYZI voxel count overflow")
                    })?;
                if content.len() < required {
                    return Err(Error::decode(
                        FormatId::new("vox"),
                        "XYZI chunk truncated before all voxels",
                    ));
                }
                for chunk in content[4..required].as_chunks::<4>().0 {
                    let (x, y, z, color_idx) = (chunk[0], chunk[1], chunk[2], chunk[3]);
                    if color_idx != 0 {
                        voxels.insert((x, y, z), color_idx);
                    }
                }
            }
            b"RGBA" => {
                if content.len() < 256 * 4 {
                    return Err(Error::decode(
                        FormatId::new("vox"),
                        "RGBA chunk shorter than 1024 bytes",
                    ));
                }
                for i in 0..255 {
                    let base = i * 4;
                    palette[i + 1] = [
                        content[base],
                        content[base + 1],
                        content[base + 2],
                        content[base + 3],
                    ];
                }
            }
            _ => {}
        }
        Ok(())
    }

    type FaceDef = ([i16; 3], [f32; 3], [[f32; 3]; 4]);

    /// Face definitions: (neighbor delta, outward normal, 4 CCW quad corners relative to (x,y,z)).
    const FACES: [FaceDef; 6] = [
        // -X
        (
            [-1, 0, 0],
            [-1.0, 0.0, 0.0],
            [
                [0.0, 0.0, 0.0],
                [0.0, 0.0, 1.0],
                [0.0, 1.0, 1.0],
                [0.0, 1.0, 0.0],
            ],
        ),
        // +X
        (
            [1, 0, 0],
            [1.0, 0.0, 0.0],
            [
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [1.0, 1.0, 1.0],
                [1.0, 0.0, 1.0],
            ],
        ),
        // -Y
        (
            [0, -1, 0],
            [0.0, -1.0, 0.0],
            [
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 0.0, 1.0],
                [0.0, 0.0, 1.0],
            ],
        ),
        // +Y
        (
            [0, 1, 0],
            [0.0, 1.0, 0.0],
            [
                [0.0, 1.0, 0.0],
                [0.0, 1.0, 1.0],
                [1.0, 1.0, 1.0],
                [1.0, 1.0, 0.0],
            ],
        ),
        // -Z
        (
            [0, 0, -1],
            [0.0, 0.0, -1.0],
            [
                [0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [1.0, 1.0, 0.0],
                [1.0, 0.0, 0.0],
            ],
        ),
        // +Z
        (
            [0, 0, 1],
            [0.0, 0.0, 1.0],
            [
                [0.0, 0.0, 1.0],
                [1.0, 0.0, 1.0],
                [1.0, 1.0, 1.0],
                [0.0, 1.0, 1.0],
            ],
        ),
    ];

    fn has_neighbor(voxels: &BTreeMap<(u8, u8, u8), u8>, x: u8, y: u8, z: u8, d: [i16; 3]) -> bool {
        let nx = i16::from(x) + d[0];
        let ny = i16::from(y) + d[1];
        let nz = i16::from(z) + d[2];
        if !(0..=255).contains(&nx) || !(0..=255).contains(&ny) || !(0..=255).contains(&nz) {
            return false;
        }
        #[expect(
            clippy::cast_sign_loss,
            clippy::cast_possible_truncation,
            reason = "nx, ny, nz are verified to be in 0..=255"
        )]
        let key = (nx as u8, ny as u8, nz as u8);
        voxels.contains_key(&key)
    }

    fn voxels_to_mesh3d(model: &VoxModel) -> Mesh3d {
        let mut by_color: BTreeMap<u8, Mesh> = BTreeMap::new();

        for (&(x, y, z), &color_idx) in &model.voxels {
            let mesh = by_color.entry(color_idx).or_default();
            let fx = f32::from(x);
            let fy = f32::from(y);
            let fz = f32::from(z);

            for (delta, normal, corners) in &FACES {
                if has_neighbor(&model.voxels, x, y, z, *delta) {
                    continue;
                }
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "voxel mesh vertex count stays well below u32::MAX"
                )]
                let base = mesh.positions.len() as u32;
                for c in corners {
                    mesh.positions.push([fx + c[0], fy + c[1], fz + c[2]]);
                    mesh.normals.push(*normal);
                }
                mesh.indices.extend_from_slice(&[
                    base,
                    base + 1,
                    base + 2,
                    base,
                    base + 2,
                    base + 3,
                ]);
            }
        }

        let mut meshes = Vec::with_capacity(by_color.len());
        let mut materials = Vec::with_capacity(by_color.len());

        for (mat_idx, (color_idx, mut mesh)) in by_color.into_iter().enumerate() {
            let rgba = model.palette[usize::from(color_idx)];
            let mut mat = Material3d::default();
            mat.name = Some(format!("vox_color_{color_idx}"));
            mat.base_color = [
                f32::from(rgba[0]) / 255.0,
                f32::from(rgba[1]) / 255.0,
                f32::from(rgba[2]) / 255.0,
                f32::from(rgba[3]) / 255.0,
            ];
            materials.push(mat);

            mesh.name = Some(format!("vox_mesh_{color_idx}"));
            mesh.material_index = Some(mat_idx);
            meshes.push(mesh);
        }

        Mesh3d::new(meshes, materials)
    }
}

#[cfg(feature = "vox-encode")]
mod encode {
    use std::collections::BTreeMap;
    use std::io;

    use tradux_core::Cost;
    use tradux_core::Encoder;
    use tradux_core::Error;
    use tradux_core::FormatInfo;
    use tradux_core::Lossiness;
    use tradux_core::Media;
    use tradux_core::Medium;
    use tradux_core::Mesh3d;
    use tradux_core::Result;

    use super::FORMAT_INFO;

    /// Target maximum grid dimension when voxelising arbitrary meshes.
    const MAX_VOXEL_DIM: f32 = 64.0;

    /// Encoder from [`Media::Mesh3d`] to `MagicaVoxel` `.vox` via surface voxelisation.
    #[derive(Debug, Default, Clone, Copy)]
    pub struct VoxEncoder;

    impl VoxEncoder {
        /// Construct a new [`VoxEncoder`].
        #[must_use]
        pub const fn new() -> Self {
            Self
        }
    }

    impl Encoder for VoxEncoder {
        fn format(&self) -> &FormatInfo {
            &FORMAT_INFO
        }

        fn lossiness(&self, _media: &Media) -> Lossiness {
            Lossiness::lossy(
                Cost::LOSSY,
                vec!["voxelisation quantises arbitrary 3D meshes onto an integer voxel grid"],
            )
        }

        fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
            let Media::Mesh3d { scene, .. } = media else {
                return Err(Error::IncompatibleMedium {
                    expected: Medium::Mesh3d,
                    actual: media.medium(),
                });
            };
            let bytes = encode_vox(scene);
            dst.write_all(&bytes)?;
            Ok(())
        }
    }

    fn channel_to_u8(v: f32) -> u8 {
        let scaled = (v.clamp(0.0, 1.0) * 255.0).round();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "scaled is clamped to 0.0..=255.0"
        )]
        {
            scaled as u8
        }
    }

    fn encode_vox(scene: &Mesh3d) -> Vec<u8> {
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        let mut has_vertices = false;

        for mesh in &scene.meshes {
            for p in &mesh.positions {
                has_vertices = true;
                for axis in 0..3 {
                    if p[axis].is_finite() {
                        min[axis] = min[axis].min(p[axis]);
                        max[axis] = max[axis].max(p[axis]);
                    }
                }
            }
        }

        let mut voxels: BTreeMap<(u8, u8, u8), u8> = BTreeMap::new();
        let mut color_to_index: BTreeMap<[u8; 4], u8> = BTreeMap::new();
        let mut palette = [[0_u8; 4]; 256];
        let mut next_color_idx: u8 = 1;

        if has_vertices && min[0].is_finite() && max[0].is_finite() {
            let extent = [
                (max[0] - min[0]).max(1.0),
                (max[1] - min[1]).max(1.0),
                (max[2] - min[2]).max(1.0),
            ];
            let max_extent = extent[0].max(extent[1]).max(extent[2]);
            let (origin, scale) = if max_extent <= MAX_VOXEL_DIM {
                ([min[0].floor(), min[1].floor(), min[2].floor()], 1.0_f32)
            } else {
                (min, (MAX_VOXEL_DIM - 1.0) / max_extent)
            };

            for mesh in &scene.meshes {
                let rgba = mesh
                    .material_index
                    .and_then(|idx| scene.materials.get(idx))
                    .map_or([255, 255, 255, 255], |mat| {
                        [
                            channel_to_u8(mat.base_color[0]),
                            channel_to_u8(mat.base_color[1]),
                            channel_to_u8(mat.base_color[2]),
                            channel_to_u8(mat.base_color[3]),
                        ]
                    });

                let color_idx = *color_to_index.entry(rgba).or_insert_with(|| {
                    let assigned = next_color_idx;
                    palette[usize::from(assigned)] = rgba;
                    next_color_idx = next_color_idx.saturating_add(1);
                    assigned
                });

                for tri in mesh.indices.as_chunks::<3>().0 {
                    let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                    let (Some(&p0), Some(&p1), Some(&p2)) = (
                        mesh.positions.get(i0),
                        mesh.positions.get(i1),
                        mesh.positions.get(i2),
                    ) else {
                        continue;
                    };
                    let n = mesh.normals.get(i0).copied().unwrap_or([0.0, 0.0, 0.0]);
                    voxelize_triangle(p0, p1, p2, n, origin, scale, color_idx, &mut voxels);
                }
            }
        }

        serialize_vox(&voxels, &palette)
    }

    fn serialize_vox(voxels: &BTreeMap<(u8, u8, u8), u8>, palette: &[[u8; 4]; 256]) -> Vec<u8> {
        let (sx, sy, sz) = if voxels.is_empty() {
            (1_u32, 1_u32, 1_u32)
        } else {
            let mut mx = 0_u8;
            let mut my = 0_u8;
            let mut mz = 0_u8;
            for &(x, y, z) in voxels.keys() {
                mx = mx.max(x);
                my = my.max(y);
                mz = mz.max(z);
            }
            (u32::from(mx) + 1, u32::from(my) + 1, u32::from(mz) + 1)
        };

        let mut children = Vec::new();
        children.extend_from_slice(b"SIZE");
        children.extend_from_slice(&12_u32.to_le_bytes());
        children.extend_from_slice(&0_u32.to_le_bytes());
        children.extend_from_slice(&sx.to_le_bytes());
        children.extend_from_slice(&sy.to_le_bytes());
        children.extend_from_slice(&sz.to_le_bytes());

        #[expect(
            clippy::cast_possible_truncation,
            reason = "voxel count fits in u32 on a <=256^3 grid"
        )]
        let voxel_count = voxels.len() as u32;
        let xyzi_size = 4 + voxel_count * 4;
        children.extend_from_slice(b"XYZI");
        children.extend_from_slice(&xyzi_size.to_le_bytes());
        children.extend_from_slice(&0_u32.to_le_bytes());
        children.extend_from_slice(&voxel_count.to_le_bytes());
        for (&(x, y, z), &c) in voxels {
            children.extend_from_slice(&[x, y, z, c]);
        }

        children.extend_from_slice(b"RGBA");
        children.extend_from_slice(&1024_u32.to_le_bytes());
        children.extend_from_slice(&0_u32.to_le_bytes());
        for entry in palette.iter().skip(1) {
            children.extend_from_slice(entry);
        }
        children.extend_from_slice(&[0, 0, 0, 0]);

        let mut out = Vec::with_capacity(20 + children.len());
        out.extend_from_slice(b"VOX ");
        out.extend_from_slice(&150_u32.to_le_bytes());
        out.extend_from_slice(b"MAIN");
        out.extend_from_slice(&0_u32.to_le_bytes());
        #[expect(
            clippy::cast_possible_truncation,
            reason = "VOX children payload size fits in u32"
        )]
        let children_len = children.len() as u32;
        out.extend_from_slice(&children_len.to_le_bytes());
        out.extend_from_slice(&children);
        out
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "internal voxeliser helper keeps triangle coordinates and grid parameters explicit"
    )]
    fn voxelize_triangle(
        p0: [f32; 3],
        p1: [f32; 3],
        p2: [f32; 3],
        normal: [f32; 3],
        origin: [f32; 3],
        scale: f32,
        color_idx: u8,
        voxels: &mut BTreeMap<(u8, u8, u8), u8>,
    ) {
        let to_grid = |p: [f32; 3]| -> [f32; 3] {
            [
                (p[0] - origin[0]) * scale,
                (p[1] - origin[1]) * scale,
                (p[2] - origin[2]) * scale,
            ]
        };
        let g0 = to_grid(p0);
        let g1 = to_grid(p1);
        let g2 = to_grid(p2);

        let e01 = dist(g0, g1);
        let e12 = dist(g1, g2);
        let e20 = dist(g2, g0);
        let max_edge = e01.max(e12).max(e20);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "steps is clamped to 1..=128"
        )]
        let steps = (max_edge.ceil() as u32).clamp(1, 128);

        // Shift slightly inward along the face normal and pull sample points
        // slightly toward the triangle centroid so voxel-face boundaries stay
        // inside their owning voxel cell.
        let bias = [-0.25 * normal[0], -0.25 * normal[1], -0.25 * normal[2]];
        let centroid = [
            (g0[0] + g1[0] + g2[0]) / 3.0,
            (g0[1] + g1[1] + g2[1]) / 3.0,
            (g0[2] + g1[2] + g2[2]) / 3.0,
        ];
        let inset = 0.01_f32;

        #[expect(
            clippy::cast_precision_loss,
            reason = "steps is at most 128 so u32 -> f32 is exact"
        )]
        let denom = steps as f32;
        for i in 0..=steps {
            for j in 0..=(steps - i) {
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "i and j are at most 128 so u32 -> f32 is exact"
                )]
                let (u, v) = (i as f32 / denom, j as f32 / denom);
                let w = 1.0 - u - v;
                let rx = w * g0[0] + u * g1[0] + v * g2[0];
                let ry = w * g0[1] + u * g1[1] + v * g2[1];
                let rz = w * g0[2] + u * g1[2] + v * g2[2];
                let px = rx + (centroid[0] - rx) * inset + bias[0];
                let py = ry + (centroid[1] - ry) * inset + bias[1];
                let pz = rz + (centroid[2] - rz) * inset + bias[2];
                if let (Some(vx), Some(vy), Some(vz)) = (coord(px), coord(py), coord(pz)) {
                    voxels.insert((vx, vy, vz), color_idx);
                }
            }
        }
    }

    fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
        let dx = a[0] - b[0];
        let dy = a[1] - b[1];
        let dz = a[2] - b[2];
        (dx * dx + dy * dy + dz * dz).sqrt()
    }

    fn coord(v: f32) -> Option<u8> {
        if !v.is_finite() {
            return None;
        }
        let clamped = v.floor().clamp(0.0, 255.0);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped is in 0.0..=255.0"
        )]
        Some(clamped as u8)
    }
}

#[cfg(feature = "vox-decode")]
pub use decode::VoxDecoder;
#[cfg(feature = "vox-encode")]
pub use encode::VoxEncoder;
