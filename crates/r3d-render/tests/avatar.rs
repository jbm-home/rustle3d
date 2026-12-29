//! The avatar's parts (specs 51 and 52): the dress form plain, the
//! built-in body in a skin tone textured with its eyes in their sockets,
//! its eyebrows and eyelashes, and its hair.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code

use glam::Vec3;
use r3d_avatar::model::{BodyModel, BodyShape};
use r3d_core::{Hair, Skin};
use r3d_render::Mesh;
use r3d_render::avatar::{Appearance, Kind, parts};

fn builtin(model: &BodyModel) -> Mesh {
    let mut mesh = Mesh {
        positions: model.positions(&BodyShape::default()),
        indices: model.triangles().iter().flatten().copied().collect(),
        ..Default::default()
    };
    mesh.recompute_normals();
    mesh
}

#[test]
fn the_built_in_body_wears_its_skin_and_has_eyes() {
    let model = BodyModel::shared().unwrap();
    let body = builtin(model);
    let form = parts(None, &body, Appearance::default());
    assert_eq!(form.len(), 1);
    assert_eq!(form[0].kind, Kind::Plain(Skin::Mannequin));

    let skin = parts(
        None,
        &body,
        Appearance {
            skin: Skin::Brown,
            hair: Hair::default(),
            masculine: false,
            ..Default::default()
        },
    );
    // No hair: the eyebrows and eyelashes only.
    let kinds: Vec<Kind> = skin.iter().map(|p| p.kind).collect();
    assert_eq!(
        kinds,
        [Kind::Skin, Kind::Eye, Kind::Eye, Kind::Hair, Kind::Hair]
    );
    let textured = &skin[0].mesh;
    assert_eq!(textured.uvs.len(), textured.positions.len());
    assert_eq!(textured.normals.len(), textured.positions.len());
    assert!(
        textured
            .uvs
            .iter()
            .flatten()
            .all(|c| (0.0..=1.0).contains(c))
    );
    // Each eye sits in the face: high up, in front, on its own side,
    // about 2.4 cm across.
    let height = body.positions.iter().map(|p| p.y).fold(0.0, f32::max);
    for (eye, side) in skin[1..3].iter().zip([1.0, -1.0]) {
        let p = &eye.mesh.positions;
        let centre = p.iter().copied().sum::<Vec3>() / p.len() as f32;
        assert!(centre.y > 0.9 * height && centre.z > 0.0, "{centre}");
        assert!(centre.x * side > 0.01, "{centre}");
        let (lo, hi) = p.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), q| {
            (lo.min(*q), hi.max(*q))
        });
        let width = (hi - lo).x;
        assert!(width > 0.015 && width < 0.035, "{width}");
    }
}

#[test]
fn another_body_is_its_tone_plain() {
    let mut imported = Mesh {
        positions: vec![Vec3::ZERO, Vec3::X, Vec3::Y],
        indices: vec![0, 1, 2],
        ..Default::default()
    };
    imported.recompute_normals();
    let out = parts(
        None,
        &imported,
        Appearance {
            skin: Skin::Dark,
            hair: Hair {
                style: r3d_core::Hairstyle::Afro,
                colour: r3d_core::HairColour::Black,
            },
            masculine: true,
            ..Default::default()
        },
    );
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].kind, Kind::Plain(Skin::Dark));
    assert!(out[0].image.is_none());
}
