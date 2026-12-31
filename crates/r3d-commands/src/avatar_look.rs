//! The avatar's look in the 3D exports (specs 51 and 52): its parts (see
//! [`r3d_avatar::look::parts`]) and a material for each image, its
//! pixels as PNG.

use glam::Vec3;
use r3d_avatar::look::{Appearance, Keyed, Kind, Part, parts};
use r3d_core::Project;
use r3d_io::scene3d::TextureAlpha;

use crate::drape::Form;

/// A material of the exported avatar.
pub(crate) struct LookMaterial {
    pub name: &'static str,
    /// The colour without an image (sRGB `0xRRGGBB`).
    pub rgb: u32,
    pub roughness: f32,
    pub double_sided: bool,
    pub alpha: TextureAlpha,
    /// The image, PNG.
    pub png: Option<Vec<u8>>,
    /// Its normal map, PNG, at the image's coordinates.
    pub relief: Option<Vec<u8>>,
}

/// The avatar `form` standing at `positions`, as the project says it
/// looks: its parts, each with its material's index into the
/// materials (the two eyes share theirs).
pub(crate) fn export_look(
    project: &Project,
    form: &Form,
    positions: &[Vec3],
) -> (Vec<(Part, usize)>, Vec<LookMaterial>) {
    let mut materials: Vec<(Option<u64>, LookMaterial)> = Vec::new();
    let mut out = Vec::new();
    for part in parts_of(project, form, positions) {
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

fn parts_of(project: &Project, form: &Form, positions: &[Vec3]) -> Vec<Part> {
    let normals = r3d_avatar::model::vertex_normals(positions, &form.triangles);
    parts(
        Some(&form.positions),
        positions,
        &normals,
        &form.triangles,
        Appearance::of(project),
    )
}

/// Where the points of each of [`export_look`]'s parts are with the avatar
/// standing at `positions`.
pub(crate) fn part_positions(
    project: &Project,
    form: &Form,
    positions: &[Vec3],
) -> Vec<Vec<[f32; 3]>> {
    parts_of(project, form, positions)
        .iter()
        .map(|part| part.positions.iter().map(|p| p.to_array()).collect())
        .collect()
}

fn material(project: &Project, part: &Part) -> LookMaterial {
    let png = |image: &Option<Keyed>| image.as_ref().map(|(_, t)| r3d_io::texture::encode_png(t));
    let (roughness, double_sided, alpha) = match part.kind {
        Kind::Plain(_) | Kind::Skin => (0.7, false, TextureAlpha::Unused),
        Kind::Eye => (0.15, false, TextureAlpha::Unused),
        Kind::Hair => (0.45, true, TextureAlpha::CutOut),
        Kind::Shoe => (0.45, true, TextureAlpha::Unused),
    };
    LookMaterial {
        name: part.name,
        rgb: crate::drape::avatar_rgb(project),
        roughness,
        double_sided,
        alpha,
        png: png(&part.image),
        relief: png(&part.relief),
    }
}
