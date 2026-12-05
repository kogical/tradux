//! Shared helpers for 3D mesh encoders.

use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::Mesh;
use tradux_core::Mesh3d;
use tradux_core::Result;

/// Extract a [`Mesh3d`] reference from `media`, returning
/// [`Error::IncompatibleMedium`] for any other media variant.
pub(crate) fn expect_mesh3d(media: &Media) -> Result<&Mesh3d> {
    match media {
        Media::Mesh3d { scene, .. } => Ok(scene),
        other => Err(Error::IncompatibleMedium {
            expected: Medium::Mesh3d,
            actual: other.medium(),
        }),
    }
}

/// Validate that a [`Mesh`] has well-formed triangle indices and attribute lengths.
pub(crate) fn validate_mesh(format: &'static str, mesh: &Mesh) -> Result<()> {
    if !mesh.indices.len().is_multiple_of(3) {
        return Err(Error::encode(
            FormatId::new(format),
            format!(
                "mesh index count {} is not a multiple of 3",
                mesh.indices.len()
            ),
        ));
    }
    if !mesh.normals.is_empty() && mesh.normals.len() != mesh.positions.len() {
        return Err(Error::encode(
            FormatId::new(format),
            format!(
                "mesh normal count {} does not match position count {}",
                mesh.normals.len(),
                mesh.positions.len()
            ),
        ));
    }
    if !mesh.uvs.is_empty() && mesh.uvs.len() != mesh.positions.len() {
        return Err(Error::encode(
            FormatId::new(format),
            format!(
                "mesh UV count {} does not match position count {}",
                mesh.uvs.len(),
                mesh.positions.len()
            ),
        ));
    }
    let vert_count = mesh.positions.len();
    for &idx in &mesh.indices {
        if (idx as usize) >= vert_count {
            return Err(Error::encode(
                FormatId::new(format),
                format!("vertex index {idx} out of bounds for {vert_count} vertices"),
            ));
        }
    }
    Ok(())
}
