//! Round-trip `A -> B -> A` matrix tests for all 3D mesh formats in `tradux-models3d`.

#![cfg(feature = "all")]
#![expect(
    clippy::unwrap_used,
    reason = "integration tests unwrap fixture construction and assertions"
)]

use std::io::Cursor;

use tradux_core::ConversionGraph;
use tradux_core::Decoder;
use tradux_core::Encoder;
use tradux_core::FormatId;
use tradux_core::Material3d;
use tradux_core::Media;
use tradux_core::Mesh;
use tradux_core::Mesh3d;
use tradux_core::Metadata;
use tradux_core::Registry;
use tradux_models3d::glb::GlbEncoder;
use tradux_models3d::gltf::GltfEncoder;
use tradux_models3d::obj::ObjEncoder;
use tradux_models3d::off::OffDecoder;
use tradux_models3d::off::OffEncoder;
use tradux_models3d::ply::PlyDecoder;
use tradux_models3d::ply::PlyEncoder;
use tradux_models3d::register_all;
use tradux_models3d::stl::StlDecoder;
use tradux_models3d::stl::StlEncoder;
use tradux_test_harness::MatrixRunner;
use tradux_test_harness::RoundTripClass;
use tradux_test_harness::Sample;

const PROVENANCE: &str = "self-generated, MIT OR Apache-2.0";

fn tetrahedron_media() -> Media {
    let positions = vec![
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.5, 1.0, 0.0],
        [0.5, 0.5, 1.0],
    ];
    let indices = vec![
        0, 2, 1, // bottom
        0, 1, 3, // front
        1, 2, 3, // right
        2, 0, 3, // left
    ];
    let mesh = Mesh::new(positions, indices);
    Media::Mesh3d {
        scene: Mesh3d::new(vec![mesh], Vec::new()),
        metadata: Metadata::default(),
    }
}

fn cube_with_attrs_media() -> Media {
    // 6 faces * 4 vertices = 24 vertices, 12 triangles, with normals and UVs.
    let faces: &[([f32; 3], [[f32; 3]; 4])] = &[
        (
            [0.0, 0.0, 1.0],
            [
                [0.0, 0.0, 1.0],
                [1.0, 0.0, 1.0],
                [1.0, 1.0, 1.0],
                [0.0, 1.0, 1.0],
            ],
        ),
        (
            [0.0, 0.0, -1.0],
            [
                [1.0, 0.0, 0.0],
                [0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [1.0, 1.0, 0.0],
            ],
        ),
        (
            [0.0, 1.0, 0.0],
            [
                [0.0, 1.0, 1.0],
                [1.0, 1.0, 1.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
            ],
        ),
        (
            [0.0, -1.0, 0.0],
            [
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 0.0, 1.0],
                [0.0, 0.0, 1.0],
            ],
        ),
        (
            [1.0, 0.0, 0.0],
            [
                [1.0, 0.0, 1.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [1.0, 1.0, 1.0],
            ],
        ),
        (
            [-1.0, 0.0, 0.0],
            [
                [0.0, 0.0, 0.0],
                [0.0, 0.0, 1.0],
                [0.0, 1.0, 1.0],
                [0.0, 1.0, 0.0],
            ],
        ),
    ];
    let quad_uvs = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];

    let mut positions = Vec::with_capacity(24);
    let mut normals = Vec::with_capacity(24);
    let mut uvs = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);

    for (face_idx, (normal, verts)) in faces.iter().enumerate() {
        let base = u32::try_from(face_idx * 4).unwrap();
        positions.extend_from_slice(verts);
        normals.extend_from_slice(&[*normal; 4]);
        uvs.extend_from_slice(&quad_uvs);
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    let mut mesh = Mesh::new(positions, indices);
    mesh.normals = normals;
    mesh.uvs = uvs;

    Media::Mesh3d {
        scene: Mesh3d::new(vec![mesh], Vec::new()),
        metadata: Metadata::default(),
    }
}

fn named_pbr_cube_media() -> Media {
    let Media::Mesh3d { mut scene, .. } = cube_with_attrs_media() else {
        unreachable!();
    };
    scene.meshes[0].name = Some("UnitCube".to_owned());
    scene.meshes[0].material_index = Some(0);
    let mut mat = Material3d::default();
    mat.name = Some("Copper".to_owned());
    mat.base_color = [0.75, 0.45, 0.25, 1.0];
    mat.metallic = 0.875;
    mat.roughness = 0.25;
    scene.materials.push(mat);

    Media::Mesh3d {
        scene,
        metadata: Metadata::default(),
    }
}

fn encode_with(encoder: &dyn Encoder, media: &Media) -> Vec<u8> {
    let mut out = Vec::new();
    encoder.encode(media, &mut out).unwrap();
    out
}

fn build_samples() -> Vec<Sample> {
    let tetra = tetrahedron_media();
    let cube = cube_with_attrs_media();
    let pbr_cube = named_pbr_cube_media();

    vec![
        // Tetrahedron (positions only) in every format.
        Sample::new(
            "tetra",
            "obj",
            encode_with(&ObjEncoder::new(), &tetra),
            PROVENANCE,
        ),
        Sample::new(
            "tetra",
            "stl",
            encode_with(&StlEncoder::new(), &tetra),
            PROVENANCE,
        ),
        Sample::new(
            "tetra",
            "ply",
            encode_with(&PlyEncoder::new(), &tetra),
            PROVENANCE,
        ),
        Sample::new(
            "tetra",
            "gltf",
            encode_with(&GltfEncoder::new(), &tetra),
            PROVENANCE,
        ),
        Sample::new(
            "tetra",
            "glb",
            encode_with(&GlbEncoder::new(), &tetra),
            PROVENANCE,
        ),
        Sample::new(
            "tetra",
            "off",
            encode_with(&OffEncoder::new(), &tetra),
            PROVENANCE,
        ),
        // Cube with normals + UVs in every lossless geometry format.
        Sample::new(
            "cube",
            "obj",
            encode_with(&ObjEncoder::new(), &cube),
            PROVENANCE,
        ),
        Sample::new(
            "cube",
            "ply",
            encode_with(&PlyEncoder::new(), &cube),
            PROVENANCE,
        ),
        Sample::new(
            "cube",
            "gltf",
            encode_with(&GltfEncoder::new(), &cube),
            PROVENANCE,
        ),
        Sample::new(
            "cube",
            "glb",
            encode_with(&GlbEncoder::new(), &cube),
            PROVENANCE,
        ),
        Sample::new(
            "cube",
            "off",
            encode_with(&OffEncoder::new(), &cube),
            PROVENANCE,
        ),
        // Named PBR cube in glTF and GLB.
        Sample::new(
            "pbr_cube",
            "gltf",
            encode_with(&GltfEncoder::new(), &pbr_cube),
            PROVENANCE,
        ),
        Sample::new(
            "pbr_cube",
            "glb",
            encode_with(&GlbEncoder::new(), &pbr_cube),
            PROVENANCE,
        ),
    ]
}

#[test]
fn round_trip_matrix_all_formats() {
    let mut registry = Registry::new();
    register_all(&mut registry);
    let graph = ConversionGraph::new(registry);

    let samples = build_samples();

    let targets: Vec<FormatId> = ["obj", "stl", "ply", "gltf", "glb", "off"]
        .into_iter()
        .map(FormatId::new)
        .collect();

    let runner = MatrixRunner::new(&graph);
    let report = runner.run_matrix(&samples, &targets);

    assert!(
        !report.entries.is_empty(),
        "matrix report should contain entries"
    );
    let failures: Vec<_> = report.failures().collect();
    assert!(
        failures.is_empty(),
        "matrix round-trip failures:\n{failures:#?}"
    );
    assert!(report.all_passed());

    // Verify lossless geometry pairs achieve ByteIdentical or FixedPoint on canonical meshes.
    let lossless_geom = ["obj", "ply", "gltf", "glb", "off"];
    for entry in &report.entries {
        if entry.sample == "cube"
            && lossless_geom.contains(&entry.from.as_str())
            && lossless_geom.contains(&entry.via.as_str())
        {
            assert!(
                matches!(
                    entry.class,
                    RoundTripClass::ByteIdentical | RoundTripClass::FixedPoint
                ),
                "expected ByteIdentical or FixedPoint for {} -> {} ({}), got {:?}: {:?}",
                entry.from,
                entry.via,
                entry.sample,
                entry.class,
                entry.detail,
            );
        }

        // glTF <-> GLB must be ByteIdentical/FixedPoint even with names and PBR materials.
        if entry.sample == "pbr_cube"
            && (entry.via.as_str() == "gltf" || entry.via.as_str() == "glb")
        {
            assert!(
                matches!(
                    entry.class,
                    RoundTripClass::ByteIdentical | RoundTripClass::FixedPoint
                ),
                "expected ByteIdentical or FixedPoint for pbr_cube {} -> {}, got {:?}",
                entry.from,
                entry.via,
                entry.class,
            );
        }
    }
}

#[test]
fn ascii_stl_and_ply_and_quad_off_decode() {
    // ASCII STL tetrahedron.
    let ascii_stl = b"solid tetra
  facet normal 0 0 -1
    outer loop
      vertex 0 0 0
      vertex 0.5 1 0
      vertex 1 0 0
    endloop
  endfacet
endsolid tetra
";
    let mut cursor = Cursor::new(ascii_stl.as_slice());
    let Media::Mesh3d { scene, .. } = StlDecoder::new().decode(&mut cursor).unwrap() else {
        panic!("expected Mesh3d");
    };
    assert_eq!(scene.meshes.len(), 1);
    assert_eq!(scene.meshes[0].indices.len(), 3);

    // ASCII PLY with a quad face (fan-triangulated into 2 triangles).
    let ascii_ply = b"ply
format ascii 1.0
element vertex 4
property float x
property float y
property float z
element face 1
property list uchar int vertex_indices
end_header
0 0 0
1 0 0
1 1 0
0 1 0
4 0 1 2 3
";
    let mut cursor = Cursor::new(ascii_ply.as_slice());
    let Media::Mesh3d { scene, .. } = PlyDecoder::new().decode(&mut cursor).unwrap() else {
        panic!("expected Mesh3d");
    };
    assert_eq!(scene.meshes[0].positions.len(), 4);
    assert_eq!(scene.meshes[0].indices, vec![0, 1, 2, 0, 2, 3]);

    // Geomview COFF with comments, quad face, and face color suffix.
    let coff = b"# comment line
COFF
4 1 0 # inline comment
0 0 0 1.0 0.0 0.0 1.0
1 0 0 0.0 1.0 0.0 1.0
1 1 0 0.0 0.0 1.0 1.0
0 1 0 1.0 1.0 1.0 1.0
4 0 1 2 3 0.5 0.5 0.5 1.0
";
    let mut cursor = Cursor::new(coff.as_slice());
    let Media::Mesh3d { scene, .. } = OffDecoder::new().decode(&mut cursor).unwrap() else {
        panic!("expected Mesh3d");
    };
    assert_eq!(scene.meshes[0].positions.len(), 4);
    assert_eq!(scene.meshes[0].indices, vec![0, 1, 2, 0, 2, 3]);
}
