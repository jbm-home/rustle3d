//! Trims on the draped garment (specs 26 and 31), as the 3D view and the
//! 3D exports show them: buttons as small discs on the cloth, zippers as
//! a band along their closed stretch, topstitches as short strips of
//! thread.

use glam::Vec3;

/// A button's colour (sRGB `0xRRGGBB`): dark horn, readable on light and
/// dark fabrics.
pub const BUTTON_RGB: u32 = 0x2E_2925;
/// A zipper's teeth: brass.
pub const ZIPPER_RGB: u32 = 0xB8_862B;
/// Discs and bands sit this far off the cloth (m), as style lines do.
const LIFT_M: f32 = 0.002;
/// A zipper's band is this wide (m): both rows of teeth.
const ZIPPER_WIDTH_M: f32 = 0.008;
/// Stitches sit this far off the cloth (m): above the curved surface the
/// photos draw between the cloth's points.
const STITCH_LIFT_M: f32 = 0.001;
/// Corners of a button's disc.
const DISC_SIDES: u32 = 16;

/// Triangles lying on the cloth, with the cloth's normals.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trim {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    /// Counter-clockwise seen from outside.
    pub indices: Vec<u32>,
}

impl Trim {
    /// Add a button: a disc of `radius` lying on the surface at `centre`
    /// facing `normal`, lifted off it.
    pub fn add_button(&mut self, (centre, normal, radius): (Vec3, Vec3, f32)) {
        let n = normal.normalize_or(Vec3::Y);
        let (u, v) = n.any_orthonormal_pair();
        let middle = centre + n * LIFT_M;
        let first = self.positions.len() as u32;
        self.positions.push(middle);
        self.normals.push(n);
        for k in 0..DISC_SIDES {
            let a = k as f32 / DISC_SIDES as f32 * std::f32::consts::TAU;
            self.positions
                .push(middle + (u * a.cos() + v * a.sin()) * radius);
            self.normals.push(n);
            self.indices
                .extend([first, first + 1 + k, first + 1 + (k + 1) % DISC_SIDES]);
        }
    }

    /// Add a zipper's closed stretch along `line`, points on the cloth
    /// with its normal there.
    pub fn add_zipper(&mut self, line: &[(Vec3, Vec3)]) {
        self.add_ribbon(line, ZIPPER_WIDTH_M, LIFT_M);
    }

    /// Add a stitch of thread `width` wide between two points of the
    /// cloth.
    pub fn add_stitch(&mut self, ends: &[(Vec3, Vec3); 2], width: f32) {
        self.add_ribbon(ends, width, STITCH_LIFT_M);
    }

    /// Add a thin strip along a line drawn on a surface: `points` are the
    /// line's positions with the surface normal there. The strip is
    /// `width` wide and lifted by `lift` off the surface.
    pub fn add_ribbon(&mut self, points: &[(Vec3, Vec3)], width: f32, lift: f32) {
        if points.len() < 2 {
            return;
        }
        let first = self.positions.len() as u32;
        let at = |i: usize| {
            points
                .get(i.min(points.len() - 1))
                .map_or(Vec3::ZERO, |p| p.0)
        };
        for (i, (p, normal)) in points.iter().enumerate() {
            let along = at(i + 1) - at(i.saturating_sub(1));
            let side = along.cross(*normal).normalize_or_zero() * (width / 2.0);
            let base = *p + *normal * lift;
            self.positions.extend([base - side, base + side]);
            self.normals.extend([*normal, *normal]);
        }
        for i in 0..points.len() as u32 - 1 {
            let k = first + 2 * i;
            self.indices.extend([k, k + 1, k + 3, k, k + 3, k + 2]);
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::indexing_slicing)]
    use super::*;

    #[test]
    fn a_button_lies_on_the_cloth_facing_out() {
        let mut m = Trim::default();
        m.add_button((Vec3::ZERO, Vec3::Z, 0.01));
        assert!(m.positions.iter().all(|p| (p.z - LIFT_M).abs() < 1e-6));
        // Counter-clockwise seen from its normal.
        let [a, b, c] = [0, 1, 2].map(|i| m.positions[m.indices[i] as usize]);
        assert!((b - a).cross(c - a).dot(Vec3::Z) > 0.0);
    }

    #[test]
    fn trims_add_up_in_one_mesh() {
        let ends = [(Vec3::ZERO, Vec3::Y), (Vec3::X, Vec3::Y)];
        let mut m = Trim::default();
        m.add_stitch(&ends, 0.001);
        m.add_button((Vec3::ZERO, Vec3::Y, 0.01));
        m.add_stitch(&ends, 0.001);
        assert_eq!(m.positions.len(), 4 + 1 + DISC_SIDES as usize + 4);
        assert!(m.indices.iter().all(|i| (*i as usize) < m.positions.len()));
        assert_eq!(m.normals.len(), m.positions.len());
    }
}
