#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)] // tests
//! The cloth itself, without body or sewing: how it folds and how it
//! moves (docs/physics.md, "Buckling" and "Air").

use std::collections::HashMap;

use glam::{DVec2, Vec2, Vec3};
use r3d_sim::scene::{Particle, Triangle};
use r3d_sim::{CpuSolver, FabricPreset, SimScene, Solver};

const SPACING: f64 = 25.0;

/// A sheet `width` × `length` (mm) hung by its top edge (the pattern's
/// highest points), placed by `place` from its pattern point (m).
fn hung(fabric: FabricPreset, width: f64, length: f64, place: impl Fn(Vec2) -> Vec3) -> SimScene {
    let corners = [
        DVec2::ZERO,
        DVec2::new(width, 0.0),
        DVec2::new(width, length),
        DVec2::new(0.0, length),
    ];
    let outline = r3d_geom::mesh::resample_closed(&corners, SPACING);
    let mesh = r3d_geom::mesh::mesh_panel(&outline, &[], &[], &[], SPACING).unwrap();
    let top = (length / 1000.0) as f32 - 1e-5;
    SimScene {
        particles: mesh
            .vertices
            .iter()
            .map(|v| {
                let rest = Vec2::new(v.x as f32, v.y as f32) / 1000.0;
                Particle {
                    position: place(rest),
                    rest,
                    pinned: rest.y > top,
                }
            })
            .collect(),
        triangles: mesh
            .triangles
            .iter()
            .map(|t| Triangle {
                vertices: *t,
                fabric: 0,
                garment: 0,
                warp: Vec2::Y,
            })
            .collect(),
        fabrics: vec![fabric.params()],
        ..SimScene::default()
    }
}

fn run(solver: &mut CpuSolver, seconds: f32) {
    for _ in 0..(seconds * 60.0) as u32 {
        solver.step(1.0 / 60.0).unwrap();
    }
}

/// The share of inner edges bent over 30 degrees.
fn creased(x: &[Vec3], triangles: &[Triangle]) -> f32 {
    let mut sides: HashMap<[u32; 2], Vec<Vec3>> = HashMap::new();
    for t in triangles {
        let v = t.vertices;
        let [a, b, c] = v.map(|i| x[i as usize]);
        let n = (b - a).cross(c - a);
        for k in 0..3 {
            let (a, b) = (v[k], v[(k + 1) % 3]);
            sides.entry([a.min(b), a.max(b)]).or_default().push(n);
        }
    }
    let inner: Vec<f32> = sides
        .values()
        .filter(|n| n.len() == 2)
        .map(|n| n[0].angle_between(n[1]).to_degrees())
        .collect();
    inner.iter().filter(|a| **a > 30.0).count() as f32 / inner.len() as f32
}

/// A silk curtain gathered to 70 % of its width hangs in folds to a
/// straight hem. While its threads held any compression it crumpled, and
/// its hem stayed caught up 5 cm and more.
#[test]
fn a_gathered_curtain_hangs_in_folds() {
    let scene = hung(FabricPreset::Silk, 1000.0, 700.0, |r| {
        let wide = 0.7 + 0.3 * ((0.7 - r.y) / 0.1).min(1.0);
        let uneven = ((r.x * 12.9898 + r.y * 78.233).sin() * 43758.547).fract() * 1e-3;
        Vec3::new((r.x - 0.5) * wide, r.y, uneven)
    });
    let triangles = scene.triangles.clone();
    let hem: Vec<usize> = (0..scene.particles.len())
        .filter(|i| scene.particles[*i].rest.y < 1e-5)
        .collect();
    let mut solver = CpuSolver::new(scene);
    run(&mut solver, 8.0);
    let x = solver.positions();
    let highest = hem.iter().map(|i| x[*i].y).fold(f32::MIN, f32::max);
    assert!(highest < 0.02, "the hem is caught up at {highest} m");
    let creased = creased(x, &triangles);
    assert!(
        creased < 0.11,
        "{:.1} % of the edges creased",
        creased * 100.0
    );
}

/// Cloth let go from the horizontal floats down and stops: the air holds
/// it. Without, every fabric swung 56 degrees past the vertical and for
/// six seconds.
#[test]
fn cloth_swings_little_in_the_air() {
    for fabric in [FabricPreset::Silk, FabricPreset::Cotton] {
        let scene = hung(fabric, 500.0, 500.0, |r| Vec3::new(r.x, 0.0, 0.5 - r.y));
        let tip = (0..scene.particles.len())
            .min_by(|a, b| {
                let far = |i: &usize| scene.particles[*i].rest.distance(Vec2::new(0.25, 0.0));
                far(a).total_cmp(&far(b))
            })
            .unwrap();
        let mut solver = CpuSolver::new(scene);
        let mut past = 0f32;
        let angle = |x: Vec3| x.z.atan2(-x.y).to_degrees();
        for _ in 0..180 {
            run(&mut solver, 1.01 / 60.0);
            past = past.max(-angle(solver.positions()[tip]));
        }
        assert!(
            (5.0..25.0).contains(&past),
            "{fabric:?}: {past} degrees past"
        );
        let left = angle(solver.positions()[tip]).abs();
        assert!(left < 5.0, "{fabric:?}: still {left} degrees out after 3 s");
    }
}
