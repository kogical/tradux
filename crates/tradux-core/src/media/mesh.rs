//! Universal 3D mesh and scene representation.

/// Physically based material descriptor for a [`Mesh`].
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Material3d {
    /// Optional material name.
    pub name: Option<String>,
    /// Linear RGBA base colour factor (`[r, g, b, a]`).
    pub base_color: [f32; 4],
    /// Metallic factor in `0.0..=1.0`.
    pub metallic: f32,
    /// Roughness factor in `0.0..=1.0`.
    pub roughness: f32,
}

impl Default for Material3d {
    fn default() -> Self {
        Self {
            name: None,
            base_color: [1.0, 1.0, 1.0, 1.0],
            metallic: 0.0,
            roughness: 1.0,
        }
    }
}

/// A single indexed triangle mesh.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct Mesh {
    /// Optional mesh name.
    pub name: Option<String>,
    /// Vertex positions (`[x, y, z]`).
    pub positions: Vec<[f32; 3]>,
    /// Optional per-vertex normals (`[nx, ny, nz]`).
    pub normals: Vec<[f32; 3]>,
    /// Optional per-vertex texture coordinates (`[u, v]`).
    pub uvs: Vec<[f32; 2]>,
    /// Triangle vertex indices (every 3 indices define a triangle).
    pub indices: Vec<u32>,
    /// Optional index into [`Mesh3d::materials`].
    pub material_index: Option<usize>,
}

impl Mesh {
    /// Construct a [`Mesh`] from vertex positions and triangle indices.
    #[must_use]
    pub const fn new(positions: Vec<[f32; 3]>, indices: Vec<u32>) -> Self {
        Self {
            name: None,
            positions,
            normals: Vec::new(),
            uvs: Vec::new(),
            indices,
            material_index: None,
        }
    }
}

/// Universal 3D scene consisting of meshes and materials (OBJ, STL, PLY, glTF, ...).
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct Mesh3d {
    /// Meshes in the scene.
    pub meshes: Vec<Mesh>,
    /// Materials referenced by [`Mesh::material_index`].
    pub materials: Vec<Material3d>,
}

impl Mesh3d {
    /// Construct a [`Mesh3d`] scene from meshes and materials.
    #[must_use]
    pub const fn new(meshes: Vec<Mesh>, materials: Vec<Material3d>) -> Self {
        Self { meshes, materials }
    }
}
