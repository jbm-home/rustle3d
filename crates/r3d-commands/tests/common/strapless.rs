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

/// A bustier on a body, cut as `bodice` says.
pub fn bustier(
    (_, [bust, waist, hips], under): (&str, [f64; 3], Option<f64>),
    bodice: Value,
) -> Session {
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
        json!({"type": "template.apply", "template": "bustier", "bodice": bodice}),
    );
    s
}

/// The free edges at the top of the pieces, the bands around the arms left
/// out.
fn top_edges(s: &Session) -> Vec<EdgeId> {
    let p = s.project();
    let zipped = |e: &EdgeId| {
        let mut zips = p.zippers().values();
        zips.any(|z| z.stretches().any(|s| s.edges.contains(e)))
    };
    let mut out = Vec::new();
    for (id, panel) in p.panels() {
        if panel.name.starts_with("Band") {
            continue;
        }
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

/// Whether a top edge is under an arm: a side piece's, or on a front in one
/// piece, the one that ends at the side seam.
fn under_arm(s: &Session, e: EdgeId) -> bool {
    let p = s.project();
    let piece = |e: EdgeId| p.panel(p.edge(e).unwrap().panel).unwrap();
    let ends = |e: EdgeId| {
        let e = p.edge(e).unwrap();
        [e.start, e.end]
    };
    let on_side_back = |near: EdgeId| {
        p.seams_of(near)
            .filter_map(|id| p.seams().get(&id))
            .flat_map(|seam| [&seam.a, &seam.b])
            .flat_map(|side| &side.edges)
            .any(|e| piece(*e).name.starts_with("Side back"))
    };
    let own = piece(e);
    own.name.starts_with("Side")
        || own.name == "Front"
            && own.contour.iter().any(|near| {
                *near != e && ends(*near).iter().any(|q| ends(e).contains(q)) && on_side_back(*near)
            })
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
    /// How far a band around an arm ends from where it settled on it, its
    /// outermost point; how far out that point was (m).
    pub band: f32,
    pub band_out: f32,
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
        let side = under_arm(s, e);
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
        band: 0.0,
        band_out: 0.0,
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
    // Each band by the point farthest out over its arm.
    for piece in &drape.pieces {
        if s.project()
            .panel(piece.panel)
            .unwrap()
            .name
            .starts_with("Band")
        {
            let out = |x: &[Vec3]| {
                let of = x[piece.particles.clone()].iter().copied();
                of.max_by(|a, b| a.x.abs().total_cmp(&b.x.abs())).unwrap()
            };
            slip.band = slip.band.max(out(&settled).distance(out(&x)));
            slip.band_out = out(&settled).x.abs();
        }
    }
    (slip, drape, x)
}
