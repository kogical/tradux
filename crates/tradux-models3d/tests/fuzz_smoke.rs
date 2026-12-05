//! Fuzz-smoke tests ensuring all 3D mesh decoders handle malformed inputs without panicking.

#![cfg(feature = "all")]

use std::io::Cursor;

use tradux_core::Decoder;
use tradux_models3d::glb::GlbDecoder;
use tradux_models3d::gltf::GltfDecoder;
use tradux_models3d::obj::ObjDecoder;
use tradux_models3d::off::OffDecoder;
use tradux_models3d::ply::PlyDecoder;
use tradux_models3d::stl::StlDecoder;

const ADVERSARIAL_INPUTS: &[&[u8]] = &[
    b"",
    b"\x00",
    b"\xff\xfe\xfd\xfc",
    b"   \n\t\r\n  ",
    b"glTF\x02\x00\x00\x00\x0c\x00\x00\x00",
    b"glTF\x02\x00\x00\x00\xff\xff\xff\xff\x04\x00\x00\x00JSON{}",
    b"{}",
    b"{\"asset\":{\"version\":\"2.0\"}}",
    b"{\"asset\":{\"version\":\"2.0\"},\"buffers\":[{\"byteLength\":12,\"uri\":\"external.bin\"}]}",
    b"{\"asset\":{\"version\":\"2.0\"},\"buffers\":[{\"byteLength\":12,\"uri\":\"data:application/octet-stream;base64,!!!\"}]}",
    b"OFF\n999999999 999999999 0\n",
    b"OFF\n1 1 0\n0 0 0\n3 0 1 2\n",
    b"OFF\n1 0 0\nNaN inf -inf\n",
    b"STNOFF\n1 1 0\n0 0 0\n",
    b"ply\nformat binary_little_endian 1.0\nelement vertex 999999999\nproperty float x\nend_header\n",
    b"ply\nformat ascii 1.0\nelement vertex 1\nproperty float x\nproperty float y\nproperty float z\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n0 0 0\n3 0 1 2\n",
    b"v 0 0 0\nf 1 2 999\n",
    b"v NaN 0 0\nf 1 1 1\n",
    b"solid broken\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\n",
    b"binary stl header truncated",
];

#[test]
fn decoders_never_panic_on_malformed_inputs() {
    let decoders: Vec<Box<dyn Decoder>> = vec![
        Box::new(ObjDecoder::new()),
        Box::new(StlDecoder::new()),
        Box::new(PlyDecoder::new()),
        Box::new(GltfDecoder::new()),
        Box::new(GlbDecoder::new()),
        Box::new(OffDecoder::new()),
    ];

    for decoder in &decoders {
        for input in ADVERSARIAL_INPUTS {
            let mut cursor = Cursor::new(*input);
            let _ = decoder.decode(&mut cursor);
        }
    }
}

#[test]
fn gltf_and_glb_reject_each_other() {
    let gltf_json = br#"{"asset":{"version":"2.0"}}"#;
    let mut c1 = Cursor::new(gltf_json.as_slice());
    assert!(GlbDecoder::new().decode(&mut c1).is_err());

    let glb_header = b"glTF\x02\x00\x00\x00\x0c\x00\x00\x00";
    let mut c2 = Cursor::new(glb_header.as_slice());
    assert!(GltfDecoder::new().decode(&mut c2).is_err());
}
