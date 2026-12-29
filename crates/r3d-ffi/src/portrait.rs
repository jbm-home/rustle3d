//! Pictures of the avatar's head in each hairstyle (spec 61) and with each
//! face (spec 62), of its feet in each kind of shoes (spec 81), for the body's settings, and as it is, for its line in
//! the right panel (spec 63): the project's own body, skin and hair
//! colour, seen three-quarter from the front.

use glam::Vec3;
use r3d_core::{Face, Hair, Hairstyle, ShoeStyle, Shoes};
use r3d_render::avatar::Appearance;
use r3d_render::offscreen::{PNG_FORMAT, render_png};
use r3d_render::{Draw, Gpu, Mesh, OrbitCamera, Printed, Target, Theme, ViewRenderer3d};

/// How a picture frames the head: how far below its top it reaches (m),
/// the room above it (m), half its width at the head (m), and the
/// camera's turn from the front (radians).
struct Frame {
    below_top: f32,
    above_top: f32,
    half_width: f32,
    yaw: f32,
}

/// The hairstyles: the head and the top of the shoulders, so long hair
/// and braids show, room for a high style and the afro's breadth; the
/// back of a ponytail or a braid shows beside the face.
const HAIR: Frame = Frame {
    below_top: 0.27,
    above_top: 0.04,
    half_width: 0.1,
    yaw: 0.9,
};

/// The faces: the head and the top of the neck, the face in
/// three-quarter view, its nose and chin in profile.
const FACES: Frame = Frame {
    below_top: 0.21,
    above_top: 0.0,
    half_width: 0.07,
    yaw: 0.45,
};

/// The body's line in the right panel, a picture as small as an icon: the
/// head and its hair fill it.
const LINE: Frame = Frame {
    below_top: 0.235,
    above_top: 0.02,
    half_width: 0.08,
    yaw: 0.45,
};

/// A square PNG of `size` pixels of `body`'s head as it looks.
pub(crate) fn head(
    gpu: &Gpu,
    body: &Mesh,
    appearance: Appearance,
    size: u32,
) -> Result<Option<Vec<u8>>, String> {
    Ok(heads(gpu, &[(body, appearance)], size, &LINE)?.pop())
}

/// One square PNG of `size` pixels per hairstyle, in [`Hairstyle::ALL`]'s
/// order, of `body` dressed as `appearance` but for its hairstyle.
pub(crate) fn hairstyles(
    gpu: &Gpu,
    body: &Mesh,
    appearance: Appearance,
    size: u32,
) -> Result<Vec<(Hairstyle, Vec<u8>)>, String> {
    let shots: Vec<(&Mesh, Appearance)> = Hairstyle::ALL
        .iter()
        .map(|style| {
            let hair = Hair {
                style: *style,
                ..appearance.hair
            };
            (body, Appearance { hair, ..appearance })
        })
        .collect();
    let pictures = heads(gpu, &shots, size, &HAIR)?;
    Ok(Hairstyle::ALL.into_iter().zip(pictures).collect())
}

/// One square PNG of `size` pixels per face (spec 62), of each of
/// `bodies` (the same body with each face) dressed as `appearance` but
/// without hair, which a fringe would hide the face behind.
pub(crate) fn faces(
    gpu: &Gpu,
    bodies: &[(Face, Mesh)],
    appearance: Appearance,
    size: u32,
) -> Result<Vec<(Face, Vec<u8>)>, String> {
    let look = Appearance {
        hair: Hair {
            style: Hairstyle::None,
            ..appearance.hair
        },
        ..appearance
    };
    let shots: Vec<(&Mesh, Appearance)> = bodies.iter().map(|(_, b)| (b, look)).collect();
    let pictures = heads(gpu, &shots, size, &FACES)?;
    Ok(bodies.iter().map(|(f, _)| *f).zip(pictures).collect())
}

/// The ankle's height, of the body's: what a picture of the feet reaches.
const ANKLE: f32 = 0.075;

/// One square PNG of `size` pixels per kind of shoes, in
/// [`ShoeStyle::ALL`]'s order: the feet of `body`, dressed as `appearance`
/// but for its shoes, from the side of the left one.
pub(crate) fn shoes(
    gpu: &Gpu,
    body: &Mesh,
    appearance: Appearance,
    size: u32,
) -> Result<Vec<(ShoeStyle, Vec<u8>)>, String> {
    let top = body.positions.iter().map(|p| p.y).fold(0.0, f32::max);
    let feet = body.positions.iter().filter(|p| p.y < ANKLE * top);
    let (lo, hi) = feet.fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| {
        (lo.min(*p), hi.max(*p))
    });
    if lo.x > hi.x {
        return Err("empty body".to_owned());
    }
    let camera = OrbitCamera {
        pitch: 0.35,
        ..OrbitCamera::framing(lo, hi, 0.9)
    };
    let shots: Vec<(&Mesh, Appearance)> = ShoeStyle::ALL
        .iter()
        .map(|style| {
            let shoes = Shoes {
                style: *style,
                ..appearance.shoes
            };
            (
                body,
                Appearance {
                    shoes,
                    ..appearance
                },
            )
        })
        .collect();
    let pictures = pictures(gpu, &shots, size, &camera)?;
    Ok(ShoeStyle::ALL.into_iter().zip(pictures).collect())
}

/// One square PNG of `size` pixels per shot: the head of its body, as it
/// looks, framed as `frame` says on the first body.
fn heads(
    gpu: &Gpu,
    shots: &[(&Mesh, Appearance)],
    size: u32,
    frame: &Frame,
) -> Result<Vec<Vec<u8>>, String> {
    let Some((body, _)) = shots.first() else {
        return Ok(Vec::new());
    };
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
        centre.x - frame.half_width,
        top - frame.below_top,
        centre.z - frame.half_width,
    );
    let hi = Vec3::new(
        centre.x + frame.half_width,
        top + frame.above_top,
        centre.z + frame.half_width,
    );
    let camera = OrbitCamera {
        pitch: 0.05,
        ..OrbitCamera::framing(lo, hi, frame.yaw)
    };
    pictures(gpu, shots, size, &camera)
}

/// One square PNG of `size` pixels per shot: its body, as it looks, seen by
/// `camera`.
fn pictures(
    gpu: &Gpu,
    shots: &[(&Mesh, Appearance)],
    size: u32,
    camera: &OrbitCamera,
) -> Result<Vec<Vec<u8>>, String> {
    let theme = Theme::LIGHT;
    let mut renderer = ViewRenderer3d::new(gpu, PNG_FORMAT);
    shots
        .iter()
        .map(|(body, look)| {
            // The head as it is, not under a hat of the project's.
            let bare = Appearance {
                hatted: false,
                ..*look
            };
            let parts = r3d_render::avatar::parts(None, body, bare);
            renderer.floor = r3d_render::avatar::floor(&parts);
            let draws: Vec<Draw<'_>> = parts
                .iter()
                .map(|part| Draw {
                    mesh: &part.mesh,
                    material: part.material(&theme),
                    print: part.image.as_ref().map(|(key, texture)| Printed {
                        key: *key,
                        texture,
                        openwork: false,
                    }),
                    relief: None,
                    overlays: &[],
                })
                .collect();
            render_png(gpu, size, size, |view| {
                let target = Target {
                    view,
                    width: size,
                    height: size,
                };
                renderer.render(gpu, target, camera, &draws, &theme);
            })
            .map_err(|e| e.to_string())
        })
        .collect()
}
