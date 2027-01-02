//! Trims on the draped garment in the 3D view ([`r3d_geom::trims`]),
//! each with its material.

use glam::Vec3;
use r3d_geom::trims::{BUTTON_RGB, Trim, ZIPPER_RGB};

use crate::mesh::Mesh;
use crate::theme::hex;
use crate::view3d::Material;

/// A topstitch on the cloth: each stitch's two ends with the cloth's
/// normal, the thread's colour (`0xRRGGBB`) and width (m).
pub type Stitches = (Vec<[(Vec3, Vec3); 2]>, u32, f32);

/// Meshes and materials for `buttons` (centre on the cloth, the cloth's
/// normal there, radius; m), the closed stretches of `zippers` (points
/// on the cloth with its normal) and `stitches`, one mesh per topstitch.
pub fn meshes(
    buttons: &[(Vec3, Vec3, f32)],
    zippers: &[Vec<(Vec3, Vec3)>],
    stitches: &[Stitches],
) -> Vec<(Mesh, Material)> {
    let drawn = |rgb: u32, add: &dyn Fn(&mut Trim)| {
        let mut trim = Trim::default();
        add(&mut trim);
        let base = hex(rgb);
        (!trim.indices.is_empty()).then(|| (Mesh::from(trim), Material::matte(base, base, 0.0)))
    };
    let buttons = buttons
        .iter()
        .filter_map(|b| drawn(BUTTON_RGB, &|t| t.add_button(*b)));
    let zippers = zippers
        .iter()
        .filter_map(|z| drawn(ZIPPER_RGB, &|t| t.add_zipper(z)));
    let stitches = stitches.iter().filter_map(|(ends, rgb, width)| {
        drawn(*rgb, &|t| {
            for s in ends {
                t.add_stitch(s, *width);
            }
        })
    });
    buttons.chain(zippers).chain(stitches).collect()
}
