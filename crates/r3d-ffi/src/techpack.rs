//! The tech pack's pictures in the app: the garment as the 3D view shows it
//! now, from the front and the back (`docs/specs/23-production.md`).

use r3d_commands::techpack::{ExportTechPack, Image};
use r3d_render::offscreen::{PNG_FORMAT, render_png};
use r3d_render::{Draw, Gpu, Material, Mesh, OrbitCamera, Target, Theme, ViewRenderer3d};

use crate::cloth::ClothPiece;

/// Size of each picture (pixels, portrait).
const VIEW: (u32, u32) = (900, 1200);

/// What the 3D view shows: the cloth with its materials, the lines drawn
/// on it and the body.
#[derive(Debug, Default)]
pub(crate) struct Dressed {
    pub cloth: Vec<(ClothPiece, Material)>,
    pub lines: Vec<Mesh>,
    /// Buttons and zippers on the cloth.
    pub trims: Vec<(Mesh, Material)>,
    pub body: Option<Mesh>,
    /// Where the body's vertices are at rest, when it moved.
    pub rest: Option<Vec<glam::Vec3>>,
    pub appearance: r3d_render::avatar::Appearance,
}

/// The front and the back of `dressed`, framed on the cloth and captioned
/// with `request`'s labels; none without cloth.
pub(crate) fn views(
    gpu: &Gpu,
    dressed: &Dressed,
    request: &ExportTechPack,
) -> Result<Vec<Image>, String> {
    let mut points = dressed
        .cloth
        .iter()
        .flat_map(|(p, _)| p.mesh.positions.iter());
    let Some(first) = points.next() else {
        return Ok(Vec::new());
    };
    let (lo, hi) = points.fold((*first, *first), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
    let theme = Theme::LIGHT;
    let avatar = dressed
        .body
        .as_ref()
        .map(|body| r3d_render::avatar::parts(dressed.rest.as_deref(), body, dressed.appearance))
        .unwrap_or_default();
    let mut draws: Vec<Draw<'_>> = avatar
        .iter()
        .map(|part| Draw {
            mesh: &part.mesh,
            material: part.material(&theme),
            print: part
                .image
                .as_ref()
                .map(|(key, texture)| r3d_render::print::Printed {
                    key: *key,
                    texture,
                    openwork: false,
                }),
            relief: None,
            overlays: &[],
        })
        .collect();
    draws.extend(dressed.cloth.iter().map(|(piece, material)| Draw {
        mesh: &piece.mesh,
        material: *material,
        print: piece.printed(),
        relief: piece.relief_map(),
        overlays: &piece.overlays,
    }));
    draws.extend(dressed.lines.iter().map(|mesh| Draw {
        mesh,
        material: Material::matte(theme.panel_line, theme.panel_line, 0.0),
        print: None,
        relief: None,
        overlays: &[],
    }));
    draws.extend(dressed.trims.iter().map(|(mesh, material)| Draw {
        mesh,
        material: *material,
        print: None,
        relief: None,
        overlays: &[],
    }));
    let mut renderer = ViewRenderer3d::new(gpu, PNG_FORMAT);
    renderer.floor = r3d_render::avatar::floor(&avatar);
    let (width, height) = VIEW;
    [
        (0.0, request.label("front")),
        (std::f32::consts::PI, request.label("back")),
    ]
    .into_iter()
    .map(|(yaw, caption)| {
        let camera = OrbitCamera::framing(lo, hi, yaw);
        let png = render_png(gpu, width, height, |view| {
            let target = Target {
                view,
                width,
                height,
            };
            renderer.render(gpu, target, &camera, &draws, &theme);
        })
        .map_err(|e| e.to_string())?;
        Image::from_png(&png, caption).map_err(|e| e.to_string())
    })
    .collect()
}
