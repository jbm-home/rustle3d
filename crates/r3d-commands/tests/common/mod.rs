//! Shared by the integration tests: the A-line skirt template.
#![allow(dead_code, clippy::unwrap_used)] // each test file uses part of it

use r3d_commands::{Session, Step};
use serde_json::{Value, json};

/// Ids (JSON strings) of a panel, its points and its contour edges, in
/// drawing order (edge k leaves point k).
pub struct Piece {
    pub panel: Value,
    pub points: Vec<Value>,
    pub edges: Vec<Value>,
}

/// The panel called `name`.
pub fn piece(s: &Session, name: &str) -> Piece {
    let p = s.project();
    let (id, panel) = p.panels().iter().find(|(_, pn)| pn.name == name).unwrap();
    Piece {
        panel: json!(id.to_string()),
        points: panel
            .contour
            .iter()
            .map(|e| json!(p.edge(*e).unwrap().start.to_string()))
            .collect(),
        edges: panel.contour.iter().map(|e| json!(e.to_string())).collect(),
    }
}

/// Draft the A-line skirt, 60 cm long, and return its front: points
/// hem left, hem right, waist right, waist left; edges hem, right side,
/// waist, left side.
pub fn a_line_skirt(s: &mut Session) -> Piece {
    let step = json!({"type": "template.apply", "template": "a_line_skirt",
        "sizes": {"length_cm": 60}});
    s.run_step(&Step::from_value(step).unwrap()).unwrap();
    piece(s, "Front")
}

/// The standard women's M body.
pub fn women_m(s: &mut Session) {
    let body = json!({"type": "avatar.set", "preset": "Women M",
        "body": {"masculinity": 0, "height_cm": 168, "bust_cm": 90, "waist_cm": 73, "hips_cm": 98}});
    s.run_step(&Step::from_value(body).unwrap()).unwrap();
}

/// A strapless tube dress too loose to stay up, sewn at the sides; its
/// front's and back's top edges.
pub fn tube() -> (Session, [r3d_core::EdgeId; 2]) {
    let step =
        |s: &mut Session, v: serde_json::Value| s.run_step(&Step::from_value(v).unwrap()).unwrap();
    let mut s = Session::new(r3d_core::Project::new("t"));
    women_m(&mut s);
    let mut tops = Vec::new();
    let mut sides = Vec::new();
    for (name, x, angle) in [("Front", 0.0, 0), ("Back", 700.0, 180)] {
        let out = step(
            &mut s,
            json!({"type": "panel.create_rect", "name": name, "origin": [x, 0],
                   "width": 520, "height": 800}),
        );
        let id: r3d_core::PanelId = out["created"][0].as_str().unwrap().parse().unwrap();
        step(
            &mut s,
            json!({"type": "panel.place", "panel": id, "angle_deg": angle, "top_cm": 128}),
        );
        let c = s.project().panel(id).unwrap().contour.clone();
        tops.push(c[2]);
        sides.push([c[1], c[3]]);
    }
    for (a, b) in [(sides[0][1], sides[1][0]), (sides[0][0], sides[1][1])] {
        step(
            &mut s,
            json!({"type": "seam.add", "a": {"edge": a}, "b": {"edge": b}}),
        );
    }
    (s, [tops[0], tops[1]])
}

/// The particles of garment `inner` (as numbered in the scene's
/// triangles) that show past garment `outer` from the front or the back, between
/// heights `low` and `high` (m) and within 10 cm of the median plane: in
/// front of the outer cloth's frontmost surface at their height and
/// across, or behind its backmost one, by more than a millimetre.
pub fn seen_through(
    scene: &r3d_sim::SimScene,
    x: &[glam::Vec3],
    inner: u16,
    outer: u16,
    low: f32,
    high: f32,
) -> Vec<usize> {
    let mut garment = vec![u16::MAX; x.len()];
    for t in &scene.triangles {
        for v in t.vertices {
            garment[v as usize] = t.garment;
        }
    }
    // Where the outer cloth is along z at (px, py), on the side of `front`.
    let surface = |px: f32, py: f32, front: bool| {
        let mut best: Option<f32> = None;
        for t in scene.triangles.iter().filter(|t| t.garment == outer) {
            let [a, b, c] = t.vertices.map(|v| x[v as usize]);
            if (a.z > 0.0) != front {
                continue;
            }
            let (e1, e2) = (b - a, c - a);
            let den = e1.x * e2.y - e2.x * e1.y;
            if den.abs() < 1e-12 {
                continue;
            }
            let (qx, qy) = (px - a.x, py - a.y);
            let s = (qx * e2.y - e2.x * qy) / den;
            let r = (e1.x * qy - qx * e1.y) / den;
            if s < 0.0 || r < 0.0 || s + r > 1.0 {
                continue;
            }
            let z = a.z + s * e1.z + r * e2.z;
            best = Some(best.map_or(z, |m: f32| if front { m.max(z) } else { m.min(z) }));
        }
        best
    };
    x.iter()
        .zip(&garment)
        .enumerate()
        .filter(|(_, (p, g))| **g == inner && (low..high).contains(&p.y) && p.x.abs() < 0.1)
        .filter(|(_, (p, _))| {
            let front = p.z > 0.0;
            surface(p.x, p.y, front).is_some_and(|z| {
                if front {
                    p.z > z + 0.001
                } else {
                    p.z < z - 0.001
                }
            })
        })
        .map(|(i, _)| i)
        .collect()
}

/// How many times an edge of a garment goes through a triangle of another
/// in `scene`, its particles at `x`.
pub fn crossings_between(scene: &r3d_sim::SimScene, x: &[glam::Vec3]) -> usize {
    const CELL: f32 = 0.06;
    let cells = |a: glam::Vec3, b: glam::Vec3| {
        let [lo, hi] = [a, b].map(|p| (p / CELL).floor().as_ivec3());
        (lo.x..=hi.x).flat_map(move |i| {
            (lo.y..=hi.y).flat_map(move |j| (lo.z..=hi.z).map(move |k| glam::IVec3::new(i, j, k)))
        })
    };
    let mut grid = std::collections::HashMap::<glam::IVec3, Vec<usize>>::new();
    let mut edges = std::collections::BTreeSet::new();
    for (k, t) in scene.triangles.iter().enumerate() {
        let [a, b, c] = t.vertices.map(|v| x[v as usize]);
        for cell in cells(a.min(b).min(c), a.max(b).max(c)) {
            grid.entry(cell).or_default().push(k);
        }
        for i in 0..3 {
            let (p, q) = (t.vertices[i], t.vertices[(i + 1) % 3]);
            edges.insert((p.min(q), p.max(q), t.garment));
        }
    }
    edges
        .iter()
        .map(|(p, q, garment)| {
            let (a, b) = (x[*p as usize], x[*q as usize]);
            let mut near: Vec<usize> = cells(a.min(b), a.max(b))
                .filter_map(|c| grid.get(&c))
                .flatten()
                .copied()
                .collect();
            near.sort_unstable();
            near.dedup();
            near.iter()
                .map(|k| &scene.triangles[*k])
                .filter(|t| t.garment != *garment)
                .filter(|t| r3d_sim::untangle::crosses(a, b, t.vertices.map(|v| x[v as usize])))
                .count()
        })
        .sum()
}

/// A T-shirt on the women's M body, its neckline bound in a red contrast
/// cloth, the strip `length_pct` of the neckline (none: unbound); the
/// binding.
pub fn bound_t_shirt(length_pct: Option<f64>) -> Session {
    let mut s = Session::new(r3d_core::Project::new("t"));
    women_m(&mut s);
    s.run_step(
        &Step::from_value(json!({"type": "template.apply", "template": "t_shirt"})).unwrap(),
    )
    .unwrap();
    let garment = json!(piece_garment(&s, "Front").to_string());
    let mut step = |v: Value| s.run_step(&Step::from_value(v).unwrap()).unwrap();
    let cloth = step(
        json!({"type": "garment.add_cloth", "garment": garment, "name": "Trim",
        "panels": []}),
    )["created"][0]
        .clone();
    step(
        json!({"type": "garment.set_color", "garment": garment, "cloth": cloth,
        "color": "#C81E1E"}),
    );
    let neck = json!(neckline(&s).to_string());
    if let Some(pct) = length_pct {
        s.run_step(
            &Step::from_value(json!({"type": "binding.add", "sides": [{"edge": neck}],
                "follow": true, "cloth": cloth, "length_pct": pct}))
            .unwrap(),
        )
        .unwrap();
    }
    s
}

fn piece_garment(s: &Session, name: &str) -> r3d_core::GarmentId {
    let mut panels = s.project().panels().values();
    panels.find(|p| p.name == name).unwrap().garment
}

/// The front's free edge highest on the board: a neckline.
pub fn neckline(s: &Session) -> r3d_core::EdgeId {
    let p = s.project();
    let front = p.panels().values().find(|p| p.name == "Front").unwrap();
    let height = |e: &r3d_core::EdgeId| p.edge_geometry(*e).unwrap().point_at_length(1.0).0.y;
    *front
        .contour
        .iter()
        .filter(|e| p.seams_of(**e).next().is_none())
        .max_by(|a, b| height(a).total_cmp(&height(b)))
        .unwrap()
}
