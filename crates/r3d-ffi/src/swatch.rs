//! Pictures of the fabrics for the fabric panel (spec 05): a few
//! centimetres of each, hanging in folds, in its usual colour with its own
//! relief and sheen, as the 3D view draws them.

use glam::Vec3;
use r3d_core::{Fabric, ReliefSource};
use r3d_render::offscreen::{PNG_FORMAT, render_png};
use r3d_render::{
    Draw, Gpu, Material, Mesh, OrbitCamera, Printed, ReliefMap, Target, Theme, ViewRenderer3d,
};

/// Width of cloth a picture shows (m): little enough for the ribs of a
/// corduroy or a twill to show.
const SHOWN: f32 = 0.06;
/// The cloth drawn, as a share of the picture: past its edges.
const MARGIN: f32 = 1.5;
/// How much larger than life the cloth stands in the view: 1 m across.
const SCALE: f32 = 1.0 / SHOWN;
/// Quads each way.
const GRID: usize = 160;
/// Height of the picture's centre (m): well above the view's floor.
const CENTRE: f32 = 2.0;

/// One square PNG of `size` pixels per fabric, in [`Fabric::ALL`]'s order.
pub(crate) fn fabrics(gpu: &Gpu, size: u32) -> Result<Vec<(Fabric, Vec<u8>)>, String> {
    let theme = Theme::LIGHT;
    let camera = OrbitCamera {
        pitch: 0.0,
        ..OrbitCamera::framing(
            Vec3::new(-0.35, CENTRE - 0.35, 0.0),
            Vec3::new(0.35, CENTRE + 0.35, 0.0),
            0.0,
        )
    };
    let bar = bar();
    let mut renderer = ViewRenderer3d::new(gpu, PNG_FORMAT);
    Fabric::ALL
        .into_iter()
        .enumerate()
        .map(|(i, fabric)| {
            let cloth = cloth(fabric);
            let relief = fabric.relief();
            let map = match relief.source {
                ReliefSource::Weave(weave) => Some(r3d_core::relief::weave(weave)),
                ReliefSource::Images(_) => None,
            };
            let motif = (fabric == Fabric::Lace)
                .then(|| r3d_core::lace::builtin(r3d_core::LaceMotif::Floral, fabric.look().rgb));
            let material = Material::fabric(fabric, None);
            let mut draws = vec![Draw {
                mesh: &cloth,
                material: match &motif {
                    Some(t) => material.printed(t.mean_rgb()),
                    None => material,
                },
                print: motif.as_ref().map(|texture| Printed {
                    key: i as u64,
                    texture,
                    openwork: true,
                }),
                relief: map.as_ref().map(|texture| ReliefMap {
                    key: i as u64,
                    texture,
                    strength: relief.strength as f32,
                    roughness: fabric.look().roughness,
                }),
                overlays: &[],
            }];
            if fabric.look().openness > 0.0 {
                draws.push(Draw {
                    mesh: &bar,
                    material: Material::matte([0.2, 0.2, 0.24, 1.0], [0.0; 4], 0.0),
                    print: None,
                    relief: None,
                    overlays: &[],
                });
            }
            let png = render_png(gpu, size, size, |view| {
                let target = Target {
                    view,
                    width: size,
                    height: size,
                };
                renderer.render(gpu, target, &camera, &draws, &theme);
            })
            .map_err(|e| e.to_string())?;
            Ok((fabric, png))
        })
        .collect()
}

/// Width of a fold of `fabric` (m): the stiffer it is for its weight, the
/// wider, after its bending length (the cube root of the two's ratio,
/// Peirce 1930), kept to what a picture can show.
fn fold_width(fabric: Fabric) -> f32 {
    let p = r3d_commands::drape::fabric_preset(fabric).params();
    let length = (p.bending / (p.density * 9.81)).cbrt();
    (length * 1.1).clamp(0.013, 0.045)
}

/// `fabric` hanging in folds that widen toward the bottom.
fn cloth(fabric: Fabric) -> Mesh {
    let fold = fold_width(fabric);
    let repeat = fabric.relief().repeat_mm(1.0).as_vec2() / 1000.0;
    let motif = r3d_core::LaceMotif::Floral.default_repeat_mm() as f32 / 1000.0;
    let half = SHOWN * MARGIN * 0.5;
    let step = 2.0 * half / GRID as f32;
    // The cloth's depth at (x, y), metres from the picture's centre.
    let depth = |x: f32, y: f32| {
        let spread = 1.0 - 2.5 * y;
        let a = std::f32::consts::TAU * (x / spread + 0.12 * y) / fold;
        fold * 0.16 * (a.sin() + 0.3 * (0.53 * a + 1.0).sin())
    };
    let mut mesh = Mesh::default();
    for j in 0..=GRID {
        let y = j as f32 * step - half;
        // Length of cloth from the row's start: its threads follow folds.
        let mut along = 0.0;
        let mut last = depth(-half, y);
        for i in 0..=GRID {
            let x = i as f32 * step - half;
            let z = depth(x, y);
            if i > 0 {
                along += step.hypot(z - last);
            }
            last = z;
            mesh.positions
                .push(Vec3::new(x, y, z) * SCALE + Vec3::new(0.0, CENTRE, 0.0));
            mesh.relief_uvs.push([along / repeat.x, -y / repeat.y]);
            mesh.uvs.push([along / motif, -y / motif]);
        }
    }
    let row = GRID as u32 + 1;
    for j in 0..GRID as u32 {
        for i in 0..GRID as u32 {
            let a = j * row + i;
            mesh.indices
                .extend([a, a + 1, a + row + 1, a, a + row + 1, a + row]);
        }
    }
    mesh.recompute_normals();
    mesh
}

/// A dark bar behind a sheer cloth, to see through it.
fn bar() -> Mesh {
    let mut mesh = Mesh {
        positions: [(-0.16, -1.0), (0.16, -1.0), (0.16, 1.0), (-0.16, 1.0)]
            .map(|(x, y)| Vec3::new(x, CENTRE + y, -0.35))
            .to_vec(),
        indices: vec![0, 1, 2, 0, 2, 3],
        ..Default::default()
    };
    mesh.recompute_normals();
    mesh
}
