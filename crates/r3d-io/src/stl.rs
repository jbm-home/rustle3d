//! Binary STL export: the scene's triangles alone, in millimetres with Z
//! up, the usage of 3D-printing programs. The format has no names,
//! colours or texture coordinates; parts cut out by their image's alpha
//! (hair, eyelashes) are left out, as they would come out as solid
//! strips.

use crate::scene3d::{Scene3d, TextureAlpha};

/// The scene as a binary STL file. Triangles with a missing corner are
/// skipped.
pub fn to_stl(scene: &Scene3d) -> Vec<u8> {
    let cut_out = |material: usize| {
        scene
            .materials
            .get(material)
            .is_some_and(|m| m.alpha == TextureAlpha::CutOut)
    };
    let mut count = 0u32;
    let mut facets = Vec::new();
    for mesh in scene.pieces.iter().chain(&scene.avatar) {
        if cut_out(mesh.material) {
            continue;
        }
        for t in mesh.indices.as_chunks::<3>().0 {
            let corner = |i: u32| mesh.positions.get(i as usize).map(|p| printed(*p));
            let [Some(a), Some(b), Some(c)] = t.map(corner) else {
                continue;
            };
            let normal = (b - a).cross(c - a).normalize_or_zero();
            for v in [normal, a, b, c] {
                for x in v.to_array() {
                    facets.extend(x.to_le_bytes());
                }
            }
            // The attribute byte count, unused.
            facets.extend([0u8; 2]);
            count += 1;
        }
    }
    // A header that does not start with `solid`, which would pass for an
    // ASCII file.
    let mut out = b"Binary STL, millimetres, Z up".to_vec();
    out.resize(80, b' ');
    out.extend(count.to_le_bytes());
    out.extend(facets);
    out
}

/// A point in metres, Y up, as millimetres, Z up.
fn printed([x, y, z]: [f32; 3]) -> glam::Vec3 {
    glam::Vec3::new(x, -z, y) * 1000.0
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::gltf::tests::sample;
    use crate::model::{ModelFormat, read};

    #[test]
    fn triangles_stand_upright_in_millimetres() {
        let stl = to_stl(&sample());
        assert_eq!(stl.len(), 84 + 6 * 50);
        let m = read(&stl, ModelFormat::Stl).unwrap();
        assert_eq!(m.triangles.len(), 6);
        // The front's third corner, (1, 1, 0) in metres.
        assert!(m.positions.contains(&[1000.0, 0.0, 1000.0]));
        // The sample faces +Z, the front of the body: -Y once Z is up.
        let normal: Vec<f32> = stl[84..96]
            .chunks(4)
            .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
            .collect();
        assert_eq!(normal, [0.0, -1.0, 0.0]);
    }

    #[test]
    fn parts_cut_out_by_their_image_are_left_out() {
        let mut scene = sample();
        scene.materials[1].alpha = TextureAlpha::CutOut;
        let m = read(&to_stl(&scene), ModelFormat::Stl).unwrap();
        assert_eq!(m.triangles.len(), 4);
    }
}
