//! Bustiers over a walk (spec 82), for both solvers' tests.
#![allow(dead_code, clippy::unwrap_used)] // each test file uses part of it

use glam::Vec3;
use r3d_commands::actions::AvatarMotion;
use r3d_commands::drape::{Animation, DEFAULT_SPACING_MM, Drape, Form, build};
use r3d_commands::{Session, Step};
use r3d_core::EdgeId;
use r3d_sim::Solver;
use serde_json::{Value, json};

pub fn run(s: &mut Session, v: Value) -> Value {
    s.run_step(&Step::from_value(v).unwrap()).unwrap()
}

/// Bust, waist, hips and the underbust, if typed (cm).
pub const BODIES: [(&str, [f64; 3], Option<f64>); 4] = [
    ("34", [82.0, 65.0, 90.0], None),
    ("38", [90.0, 73.0, 98.0], None),
    ("38 D", [90.0, 73.0, 98.0], Some(70.0)),
    ("46", [106.0, 90.0, 114.0], None),
];

pub fn bustier((_, [bust, waist, hips], under): (&str, [f64; 3], Option<f64>)) -> Session {
    let mut s = Session::new(r3d_core::Project::new("t"));
    run(
        &mut s,
        json!({"type": "avatar.set", "body": {"masculinity": 0, "height_cm": 168,
            "bust_cm": bust, "waist_cm": waist, "hips_cm": hips}}),
    );
    if let Some(cm) = under {
        run(
            &mut s,
            json!({"type": "avatar.set_measures", "measures": {"underbust": cm}}),
        );
    }
    run(
        &mut s,
        json!({"type": "template.apply", "template": "bustier"}),
    );
    s
}

/// The free edges at the top of the pieces.
fn top_edges(s: &Session) -> Vec<EdgeId> {
    let p = s.project();
    let zipped = |e: &EdgeId| {
        let mut zips = p.zippers().values();
        zips.any(|z| z.stretches().any(|s| s.edges.contains(e)))
    };
    let mut out = Vec::new();
    for (id, panel) in p.panels() {
        let around = p.panel_bounding_box(*id).unwrap();
        let middle = (around.min.y + around.max.y) / 2.0;
        let free = panel.contour.iter().copied();
        out.extend(free.filter(|e| {
            p.seams_of(*e).next().is_none()
                && !zipped(e)
                && p.point(p.edge(*e).unwrap().start).unwrap().pos.y > middle
        }));
    }
    out
}

/// How far the top edge has gone (m), relative to the skin it settled on.
#[derive(Debug, Clone, Copy)]
pub struct Slip {
    /// Once the walk is over, the body standing as before it: its farthest
    /// point, and how much lower the whole edge is.
    pub after: f32,
    pub drop: f32,
    /// During the walk: the farthest point of the front's and the middle
    /// back's top, and of the pieces under the arms, which press on them.
    pub walking: f32,
    pub under_arms: f32,
    /// How much it came down before the walk, from where it was put.
    pub settling: f32,
}

/// Drape for 1.5 s, walk for `walk_s`, then stand still, starting from
/// positions moved by up to 1 mm, differently for each `seed`.
pub fn walk<S: Solver>(
    s: &Session,
    seed: u32,
    walk_s: f32,
    solver: impl FnOnce(r3d_sim::SimScene) -> S,
) -> (Slip, Drape, Vec<Vec3>) {
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let mut drape = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    let walking = Animation::starting(AvatarMotion::Walk.into(), 0.0);
    let end = walking.start + walk_s;
    // The walk as far as `end`, then back to rest.
    let motion = {
        let walk = form.body_motion(&walking).unwrap();
        let stop = form
            .body_motion(&Animation {
                stop: Some(end),
                ..walking.clone()
            })
            .unwrap();
        let steps = (walk_s * walk.fps).round() as usize;
        let intro = (0..steps).map(|k| walk.at(walk.start + k as f32 / walk.fps));
        r3d_sim::motion::BodyMotion {
            intro: intro.chain(stop.intro).collect(),
            cycle: Vec::new(),
            ..walk
        }
    };
    drape.scene.motion = Some(motion.clone());
    let mut state = seed.wrapping_mul(0x9E37_79B9) | 1;
    let mut nudge = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (state as f32 / u32::MAX as f32 - 0.5) * 2e-3
    };
    if seed > 0 {
        for p in &mut drape.scene.particles {
            p.position += Vec3::new(nudge(), nudge(), nudge());
        }
    }
    let mut top: Vec<(usize, bool)> = Vec::new();
    for e in top_edges(s) {
        let mut panels = s.project().panels().values();
        let side = panels.any(|p| p.contour.contains(&e) && p.name.starts_with("Side"));
        top.extend(drape.edges[&e].iter().map(|i| (*i, side)));
    }
    let height = |x: &[Vec3]| top.iter().map(|(i, _)| x[*i].y).sum::<f32>() / top.len() as f32;
    let start: Vec<Vec3> = drape.scene.particles.iter().map(|p| p.position).collect();
    let mut solver = solver(drape.scene.clone());
    let settle = (walking.start * 60.0).round() as u32;
    for _ in 0..settle {
        solver.step(1.0 / 60.0).unwrap();
    }
    let settled = solver.positions().to_vec();
    let on: Vec<_> = top
        .iter()
        .map(|(i, _)| form.nearest_skin(settled[*i], None).unwrap().0)
        .collect();
    let mut slip = Slip {
        after: 0.0,
        drop: 0.0,
        walking: 0.0,
        under_arms: 0.0,
        settling: height(&start) - height(&settled),
    };
    let walked = (walk_s * 60.0) as u32;
    for frame in 1..=walked + 120 {
        solver.step(1.0 / 60.0).unwrap();
        if frame % 10 != 0 || frame > walked {
            continue;
        }
        let bones = motion.at((settle + frame) as f32 / 60.0);
        for ((i, side), on) in top.iter().zip(&on) {
            let place = on.motion(&bones).unwrap().apply(settled[*i]);
            let gone = place.distance(solver.positions()[*i]);
            let most = if *side {
                &mut slip.under_arms
            } else {
                &mut slip.walking
            };
            *most = most.max(gone);
        }
    }
    let x = solver.positions().to_vec();
    slip.drop = height(&settled) - height(&x);
    let gone = top.iter().map(|(i, _)| settled[*i].distance(x[*i]));
    slip.after = gone.fold(0.0, f32::max);
    (slip, drape, x)
}
