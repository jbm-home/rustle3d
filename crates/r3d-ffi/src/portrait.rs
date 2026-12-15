//! Pictures of the avatar's head in each hairstyle, for the Body panel's
//! appearance side (spec 61): the project's own body, skin and hair
//! colour, seen three-quarter from the front.

use glam::Vec3;
use r3d_core::{Hair, Hairstyle};
use r3d_render::avatar::Appearance;
use r3d_render::offscreen::{PNG_FORMAT, render_png};
use r3d_render::{Draw, Gpu, Mesh, OrbitCamera, Printed, Target, Theme, ViewRenderer3d};

/// How far below the top of the head a picture reaches (m): the head and
/// the top of the shoulders, so long hair and braids show.
const BELOW_TOP_M: f32 = 0.27;
/// Room above the head (m), for a high style.
const ABOVE_TOP_M: f32 = 0.04;
/// Half the picture's width at the head (m): the afro's breadth.
const HALF_WIDTH_M: f32 = 0.1;
/// The camera's turn from the front (radians): the back of a ponytail or a
/// braid shows beside the face.
const YAW: f32 = 0.9;

/// One square PNG of `size` pixels per hairstyle, in [`Hairstyle::ALL`]'s
/// order, of `body` dressed as `appearance` but for its hairstyle.
pub(crate) fn hairstyles(
    gpu: &Gpu,
    body: &Mesh,
    appearance: Appearance,
    size: u32,
) -> Result<Vec<(Hairstyle, Vec<u8>)>, String> {
    let top = body
        .positions
        .iter()
        .map(|p| p.y)
        .fold(f32::NEG_INFINITY, f32::max);
    if !top.is_finite() {
        return Err("empty body".to_owned());
    }
    // The head's centre across: the body's points near its top.
    let head: Vec<Vec3> = body
        .positions
        .iter()
        .filter(|p| p.y > top - 0.1)
        .copied()
        .collect();
    let centre = head.iter().copied().sum::<Vec3>() / head.len().max(1) as f32;
    let lo = Vec3::new(
        centre.x - HALF_WIDTH_M,
        top - BELOW_TOP_M,
        centre.z - HALF_WIDTH_M,
    );
    let hi = Vec3::new(
        centre.x + HALF_WIDTH_M,
        top + ABOVE_TOP_M,
        centre.z + HALF_WIDTH_M,
    );
    let camera = OrbitCamera {
        pitch: 0.05,
        ..OrbitCamera::framing(lo, hi, YAW)
    };
    let theme = Theme::LIGHT;
    let mut renderer = ViewRenderer3d::new(gpu, PNG_FORMAT);
    Hairstyle::ALL
        .into_iter()
        .map(|style| {
            let look = Appearance {
                hair: Hair {
                    style,
                    ..appearance.hair
                },
                ..appearance
            };
            let parts = r3d_render::avatar::parts(body, look);
            let draws: Vec<Draw<'_>> = parts
                .iter()
                .map(|part| Draw {
                    mesh: &part.mesh,
                    material: part.material(&theme),
                    print: part
                        .image
                        .as_ref()
                        .map(|(key, texture)| Printed { key: *key, texture }),
                    relief: None,
                })
                .collect();
            let png = render_png(gpu, size, size, |view| {
                let target = Target {
                    view,
                    width: size,
                    height: size,
                };
                renderer.render(gpu, target, &camera, &draws, &theme);
            })
            .map_err(|e| e.to_string())?;
            Ok((style, png))
        })
        .collect()
}
