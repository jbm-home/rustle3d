//! The avatar's look in the 3D exports (specs 51 and 52): its parts (see
//! [`r3d_avatar::look::parts`]) and a material for each image, its
//! pixels as PNG.

use glam::Vec3;
use r3d_avatar::look::{Appearance, Kind, Part, parts};
use r3d_core::Project;

/// A material of the exported avatar.
pub(crate) struct LookMaterial {
    pub name: &'static str,
    /// The colour without an image (sRGB `0xRRGGBB`).
    pub rgb: u32,
    pub roughness: f32,
    pub double_sided: bool,
    pub alpha_mask: bool,
    /// The image, PNG.
    pub png: Option<Vec<u8>>,
}

/// The avatar standing at `positions` (`triangles`), as the project says
/// it looks: its parts, each with its material's index into the
/// materials (the two eyes share theirs).
pub(crate) fn export_look(
    project: &Project,
    positions: &[Vec3],
    triangles: &[[u32; 3]],
) -> (Vec<(Part, usize)>, Vec<LookMaterial>) {
    let normals = r3d_avatar::model::vertex_normals(positions, triangles);
    let mut materials: Vec<(Option<u64>, LookMaterial)> = Vec::new();
    let mut out = Vec::new();
    for part in parts(positions, &normals, triangles, Appearance::of(project)) {
        let key = part.image.as_ref().map(|(k, _)| *k);
        let index = match materials
            .iter()
            .position(|(k, m)| *k == key && m.name == part.name)
        {
            Some(i) => i,
            None => {
                materials.push((key, material(project, &part)));
                materials.len() - 1
            }
        };
        out.push((part, index));
    }
    (out, materials.into_iter().map(|(_, m)| m).collect())
}

/// Where the points of each of [`export_look`]'s parts are with the avatar
/// standing at `positions`.
pub(crate) fn part_positions(
    project: &Project,
    positions: &[Vec3],
    triangles: &[[u32; 3]],
) -> Vec<Vec<[f32; 3]>> {
    let normals = r3d_avatar::model::vertex_normals(positions, triangles);
    parts(positions, &normals, triangles, Appearance::of(project))
        .iter()
        .map(|part| part.positions.iter().map(|p| p.to_array()).collect())
        .collect()
}

fn material(project: &Project, part: &Part) -> LookMaterial {
    let png = part
        .image
        .as_ref()
        .map(|(_, t)| r3d_io::texture::encode_png(t));
    let (roughness, double_sided, alpha_mask) = match part.kind {
        Kind::Plain(_) | Kind::Skin => (0.7, false, false),
        Kind::Eye => (0.15, false, false),
        Kind::Hair => (0.45, true, true),
    };
    LookMaterial {
        name: part.name,
        rgb: crate::drape::avatar_rgb(project),
        roughness,
        double_sided,
        alpha_mask,
        png,
    }
}
