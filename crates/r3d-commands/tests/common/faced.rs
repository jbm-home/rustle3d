//! A square-necked dress with its facing, and a lining sewn to the
//! facing's other edge (docs/specs/68), for the CPU and the GPU.
#![allow(dead_code, clippy::unwrap_used, clippy::indexing_slicing)]

use std::collections::{BTreeMap, BTreeSet};

use glam::{DVec2, Vec3};
use r3d_commands::drape::Drape;
use r3d_commands::{Session, Step};
use r3d_core::{EdgeCurve, Project};
use r3d_sim::untangle::crosses;
use serde_json::{Value, json};

use super::common::{Piece, piece, women_m};

/// How far the facing goes from the neckline (mm).
const FACING_MM: f64 = 60.0;

pub fn run(s: &mut Session, v: Value) -> Value {
    let step = Step::from_value(v.clone()).unwrap();
    s.run_step(&step).unwrap_or_else(|e| panic!("{v}: {e}"))
}

/// How the pieces under the dress are drawn on the board.
#[derive(Clone, Copy, Debug)]
pub enum Drawn {
    /// Over the dress's pieces.
    InPlace,
    /// Mirrored, turned and far from them.
    Elsewhere,
}

impl Drawn {
    fn at(self, p: DVec2) -> [f64; 2] {
        match self {
            Drawn::InPlace => p.to_array(),
            Drawn::Elsewhere => (DVec2::from_angle(0.7).rotate(DVec2::new(-p.x, p.y))
                + DVec2::new(3000.0, 500.0))
            .to_array(),
        }
    }

    /// An outline from its corners and curves (the one leaving each).
    fn draw(self, s: &mut Session, name: &str, pts: &[(DVec2, Option<[DVec2; 2]>)]) -> Piece {
        let segments: Vec<Value> = (0..pts.len())
            .map(|k| {
                let to = self.at(pts[(k + 1) % pts.len()].0);
                match pts[k].1 {
                    None => json!({"kind": "line", "to": to}),
                    Some([a, b]) => {
                        json!({"kind": "cubic", "c1": self.at(a), "c2": self.at(b), "to": to})
                    }
                }
            })
            .collect();
        run(
            s,
            json!({"type": "panel.create_path", "name": name,
                   "start": self.at(pts[0].0), "segments": segments}),
        );
        // Drawn mirrored, its outline is stored turned round: found again
        // by its corners.
        let drawn = piece(s, name);
        let p = s.project();
        let edges = (0..pts.len())
            .map(|k| {
                let (a, b) = (
                    DVec2::from_array(self.at(pts[k].0)),
                    DVec2::from_array(self.at(pts[(k + 1) % pts.len()].0)),
                );
                let ends = |e: &Value| {
                    let e = p.edge(e.as_str().unwrap().parse().unwrap()).unwrap();
                    [e.start, e.end].map(|id| p.point(id).unwrap().pos)
                };
                drawn
                    .edges
                    .iter()
                    .find(|e| {
                        let [c, d] = ends(e);
                        (c.distance(a) < 1e-6 && d.distance(b) < 1e-6)
                            || (c.distance(b) < 1e-6 && d.distance(a) < 1e-6)
                    })
                    .unwrap()
                    .clone()
            })
            .collect();
        Piece { edges, ..drawn }
    }
}

/// Sew edge `b` to edge `a`, both drawn from the same corner to the same
/// one.
fn sew(s: &mut Session, a: &Value, b: &Value, drawn: Drawn, goes: Option<&str>) {
    // A mirrored outline is stored running the other way.
    let mut step = json!({"type": "seam.add", "a": {"edge": a},
        "b": {"edge": b, "reversed": matches!(drawn, Drawn::Elsewhere)}});
    if let Some(goes) = goes {
        step["b_goes"] = json!(goes);
    }
    run(s, step);
}

/// The dress; its neckline faced, the facing never placed; `lined`: with a
/// lining from the facing's other edge down.
pub fn faced_dress(drawn: Drawn, lined: bool) -> Session {
    let mut s = Session::new(Project::new("Faced"));
    women_m(&mut s);
    run(
        &mut s,
        json!({"type": "template.apply", "template": "dress",
               "neckline": {"shape": "square", "depth_cm": 15}}),
    );
    let mut sides = Vec::new();
    for name in ["Front", "Back"] {
        let base = piece(&s, name);
        let outline = outline(&s, &base);
        // Edges: 0 hem, 1–2 a side, 3 armhole, 4 shoulder, 5.. neckline,
        // shoulder, armhole, side.
        let m = outline.len() - 10;
        let (tip_r, neck_r) = (outline[4].0, outline[5].0);
        let (neck_l, tip_l) = (outline[6 + m].0, outline[7 + m].0);
        let right = neck_r + (tip_r - neck_r).normalize() * FACING_MM;
        let left = neck_l + (tip_l - neck_l).normalize() * FACING_MM;
        let low = outline[5..=6 + m]
            .iter()
            .map(|p| p.0.y)
            .fold(f64::MAX, f64::min)
            - if name == "Back" { 20.0 } else { 0.0 }
            - FACING_MM;
        let mut pts = vec![(right, None)];
        pts.extend_from_slice(&outline[5..6 + m]);
        pts.push((neck_l, None));
        let under = [
            (left, None),
            (DVec2::new(left.x, low), None),
            (DVec2::new(right.x, low), None),
        ];
        pts.extend(under);
        let facing = drawn.draw(&mut s, &format!("Facing {name}"), &pts);
        for k in 0..=m {
            sew(
                &mut s,
                &base.edges[5 + k],
                &facing.edges[1 + k],
                drawn,
                Some("under"),
            );
        }
        let lining = lined.then(|| {
            let mut pts = outline[..5].to_vec();
            pts[0].0.y += 30.0;
            pts[1].0.y += 30.0;
            pts.push((right, None));
            pts.push((DVec2::new(right.x, low), None));
            pts.push((DVec2::new(left.x, low), None));
            pts.push((left, None));
            pts.extend_from_slice(&outline[7 + m..]);
            let lining = drawn.draw(&mut s, &format!("Lining {name}"), &pts);
            // Along the facing's other edge, side by side with it: from
            // `right` down, across and up to `left`.
            let n = facing.edges.len();
            for (k, l) in [(n - 1, 5), (n - 2, 6), (n - 3, 7)] {
                run(
                    &mut s,
                    json!({"type": "seam.add", "a": {"edge": facing.edges[k]},
                           "b": {"edge": lining.edges[l], "reversed": true}}),
                );
            }
            lining
        });
        sides.push((m, facing, lining));
    }
    let [(m, f, lf), (_, b, lb)] = &sides[..] else {
        panic!("two sides")
    };
    let across = |s: &mut Session, a: &Value, b: &Value| {
        run(
            s,
            json!({"type": "seam.add", "a": {"edge": a}, "b": {"edge": b, "reversed": true}}),
        );
    };
    across(&mut s, &f.edges[0], &b.edges[2]);
    across(&mut s, &f.edges[2 + m], &b.edges[0]);
    if let (Some(lf), Some(lb)) = (lf, lb) {
        // Under the dress as the facing is, or under the facing.
        let over = match drawn {
            Drawn::InPlace => piece(&s, "Front").panel,
            Drawn::Elsewhere => f.panel.clone(),
        };
        run(
            &mut s,
            json!({"type": "panel.set_layer", "panels": [lf.panel, lb.panel], "under": over}),
        );
        // Sides, then what is left of the shoulders.
        for (x, y) in [(1, 11), (2, 10), (4, 8), (8, 4), (10, 2), (11, 1)] {
            across(&mut s, &lf.edges[x], &lb.edges[y]);
        }
    }
    s
}

/// The dress, its neckline faced by `facing.add`, the two facings sewn
/// together at the shoulders.
pub fn made_facings() -> Session {
    let mut s = Session::new(Project::new("Made"));
    women_m(&mut s);
    run(
        &mut s,
        json!({"type": "template.apply", "template": "dress"}),
    );
    let ends = ["Front", "Back"].map(|name| {
        let base = piece(&s, name);
        let m = base.edges.len() - 10;
        run(
            &mut s,
            json!({"type": "facing.add", "edges": base.edges[5..=5 + m]}),
        );
        let facing = piece(&s, &format!("{name} facing"));
        let last = facing.edges.len() - 1;
        [facing.edges[1 + m].clone(), facing.edges[last].clone()]
    });
    let [[a, b], [c, d]] = &ends;
    for (x, y) in [(a, d), (b, c)] {
        run(
            &mut s,
            json!({"type": "seam.add", "a": {"edge": x}, "b": {"edge": y, "reversed": true}}),
        );
    }
    s
}

/// The dress, its neckline sewn to a facing and to a whole lining, in one
/// seam, each put under what is there already.
pub fn lined_neckline(drawn: Drawn) -> Session {
    let mut s = faced_dress(drawn, false);
    let mut linings = Vec::new();
    for name in ["Front", "Back"] {
        let base = piece(&s, name);
        let outline = outline(&s, &base);
        let m = outline.len() - 10;
        let mut pts = outline.clone();
        pts[0].0.y += 30.0;
        pts[1].0.y += 30.0;
        let lining = drawn.draw(&mut s, &format!("Lining {name}"), &pts);
        for k in 5..=5 + m {
            sew(
                &mut s,
                &base.edges[k],
                &lining.edges[k],
                drawn,
                Some("under"),
            );
        }
        linings.push(lining);
    }
    let [f, b] = &linings[..] else {
        panic!("two sides")
    };
    let (n, m) = (f.edges.len(), b.edges.len());
    for k in [1, 2, 4] {
        for (x, y) in [(k, m - k), (n - k, k)] {
            run(
                &mut s,
                json!({"type": "seam.add", "a": {"edge": f.edges[x]},
                       "b": {"edge": b.edges[y], "reversed": true}}),
            );
        }
    }
    s
}

/// A piece's corners, and the curve leaving each.
fn outline(s: &Session, base: &Piece) -> Vec<(DVec2, Option<[DVec2; 2]>)> {
    let p = s.project();
    base.edges
        .iter()
        .map(|e| {
            let e = p.edge(e.as_str().unwrap().parse().unwrap()).unwrap();
            let curve = match e.curve {
                EdgeCurve::Line => None,
                EdgeCurve::Cubic { c1, c2 } => Some([c1, c2]),
            };
            (p.point(e.start).unwrap().pos, curve)
        })
        .collect()
}

/// The shirt template, a facing drawn on one of its fronts, the button's
/// or (`hole`) the buttonhole's, and the step that sews it under.
pub fn faced_shirt(hole: bool) -> (Session, Value) {
    let mut s = Session::new(Project::new("Shirt"));
    women_m(&mut s);
    run(
        &mut s,
        json!({"type": "template.apply", "template": "shirt"}),
    );
    let front = {
        let (l, r) = (piece(&s, "Front left"), piece(&s, "Front right"));
        let b = s.project().buttons().values().find(|b| {
            let on = b.panel.to_string();
            b.panel != b.hole.panel && (l.panel == on.as_str() || r.panel == on.as_str())
        });
        let b = b.unwrap();
        let id = if hole { b.hole.panel } else { b.panel }.to_string();
        if l.panel == id.as_str() { l } else { r }
    };
    // Its longest upright edge near the middle: the front edge.
    let p = s.project();
    let (edge, a, b) = front
        .edges
        .iter()
        .map(|e| {
            let g = p.edge(e.as_str().unwrap().parse().unwrap()).unwrap();
            let at = |id| p.point(id).unwrap().pos;
            (e.clone(), at(g.start), at(g.end))
        })
        .filter(|(_, a, b)| (a.x - b.x).abs() < 1e-6)
        .max_by(|x, y| x.1.distance(x.2).total_cmp(&y.1.distance(y.2)))
        .unwrap();
    let outline = p
        .panel_outline(front.panel.as_str().unwrap().parse().unwrap())
        .unwrap();
    let mean = outline.iter().map(|q| q.x).sum::<f64>() / outline.len() as f64;
    let (x, low) = (if mean > a.x { a.x } else { a.x - 50.0 }, a.y.min(b.y));
    run(
        &mut s,
        json!({"type": "panel.create_rect", "name": "Facing", "origin": [x, low],
               "width": 50, "height": a.distance(b)}),
    );
    let facing = piece(&s, "Facing");
    let p = s.project();
    let side = facing
        .edges
        .iter()
        .find(|e| {
            let g = p.edge(e.as_str().unwrap().parse().unwrap()).unwrap();
            [g.start, g.end]
                .iter()
                .all(|id| (p.point(*id).unwrap().pos.x - a.x).abs() < 1e-6)
        })
        .unwrap();
    let step = json!({"type": "seam.add", "a": {"edge": edge}, "b": {"edge": side},
                      "b_goes": "under"});
    (s, step)
}

/// The edges of the pieces under the dress through its cloth, and the
/// other way round, but next to their seams, the cloth being at `x`.
pub fn crossings(drape: &Drape, x: &[Vec3]) -> usize {
    crossings_by_pair(drape, x).values().sum()
}

/// [`crossings`] between each two layers.
pub fn crossings_by_pair(drape: &Drape, x: &[Vec3]) -> BTreeMap<[i8; 2], usize> {
    let mut tier = vec![0i8; x.len()];
    for p in &drape.pieces {
        for i in p.particles.clone() {
            tier[i] = p.tier;
        }
    }
    let near = |a: usize, b: usize| x[a].distance(x[b]) < 1e-3;
    let tris: Vec<[usize; 3]> = drape
        .scene
        .triangles
        .iter()
        .map(|t| t.vertices.map(|v| v as usize))
        .collect();
    let edges: BTreeSet<[usize; 2]> = tris
        .iter()
        .flat_map(|t| [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]])
        .map(|[a, b]| [a.min(b), a.max(b)])
        .collect();
    let mut out = BTreeMap::new();
    for [p, q] in &edges {
        let (lo, hi) = (x[*p].min(x[*q]), x[*p].max(x[*q]));
        let through = tris.iter().filter(|t| tier[t[0]] != tier[*p]).filter(|t| {
            let c = t.map(|i| x[i]);
            c[0].min(c[1]).min(c[2]).cmple(hi).all()
                && c[0].max(c[1]).max(c[2]).cmpge(lo).all()
                && !t.iter().any(|i| near(*i, *p) || near(*i, *q))
                && crosses(x[*p], x[*q], c)
        });
        for t in through {
            let (a, b) = (tier[t[0]], tier[*p]);
            *out.entry([a.min(b), a.max(b)]).or_default() += 1;
        }
    }
    out
}

/// How many points of the pieces under or over the dress are on the wrong
/// side of the piece they start on, the cloth being at `x`.
pub fn wrong_side(drape: &Drape, x: &[Vec3]) -> usize {
    let mut wrong = 0;
    for p in drape.pieces.iter().filter(|p| p.tier != 0) {
        let Some(host) = drape.seats.get(&p.panel).map(|s| s.host) else {
            continue;
        };
        let on = drape.pieces.iter().find(|o| o.panel == host).unwrap();
        let tris: Vec<[Vec3; 3]> = on
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| x[on.particles.start + i as usize]))
            .collect();
        for i in p.particles.clone() {
            // The nearest triangle, by its centre.
            let near = tris
                .iter()
                .min_by(|a, b| {
                    let d = |t: &[Vec3; 3]| ((t[0] + t[1] + t[2]) / 3.0).distance_squared(x[i]);
                    d(a).total_cmp(&d(b))
                })
                .unwrap();
            let n = (near[1] - near[0])
                .cross(near[2] - near[0])
                .normalize_or_zero();
            let c = (near[0] + near[1] + near[2]) / 3.0;
            let d = (x[i] - c).dot(n) * -f32::from(p.tier.signum());
            // Past a hem or beside a fold, a triangle's plane tells nothing.
            if d > 0.004 && c.distance(x[i]) < 0.02 {
                wrong += 1;
            }
        }
    }
    wrong
}

/// A jacket to be worn open, from the shirt's block in wool: no collar, no
/// front buttons, its fronts 7 cm apart, both faced and with a lapel about
/// 10 cm deep.
pub fn open_jacket(folded: bool) -> Session {
    let mut s = unbuttoned();
    let front = piece(&s, "Front left");
    let length = {
        let edge = front.edges[6].as_str().unwrap().parse().unwrap();
        s.project().edge_length(edge).unwrap()
    };
    run(
        &mut s,
        json!({"type": "edge.split", "edge": front.edges[6], "at_mm": 0.38 * length}),
    );
    let front = piece(&s, "Front left");
    // The front edge back from the middle, from the break point down; its
    // top out, for the lapel.
    for (k, by) in [(0, 35.0), (7, 35.0), (6, -50.0)] {
        let id = front.points[k].as_str().unwrap().parse().unwrap();
        let at = s.project().point(id).unwrap().pos;
        run(
            &mut s,
            json!({"type": "point.move", "point": front.points[k], "to": [at.x + by, at.y]}),
        );
    }
    face_fronts(&mut s);
    add_lapel(&mut s, folded);
    s
}

/// How a jacket's lapels are worn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lapels {
    None,
    Flat,
    Folded,
}

/// A buttoned jacket, from the shirt's block in wool: no collar, both
/// fronts faced; with lapels, buttoned up to where they start. For a chart's
/// `size`, or the women's M.
pub fn buttoned_jacket(lapels: Lapels, size: Option<[&str; 2]>) -> Session {
    let mut s = jacket(size);
    if lapels == Lapels::None {
        let front = piece(&s, "Front left");
        run(
            &mut s,
            json!({"type": "facing.add", "edges": front.edges[4..]}),
        );
        return s;
    }
    let front = piece(&s, "Front left");
    let edge = front.edges[6].as_str().unwrap().parse().unwrap();
    let length = s.project().edge_length(edge).unwrap();
    run(
        &mut s,
        json!({"type": "edge.split", "edge": front.edges[6], "at_mm": 0.38 * length}),
    );
    let front = piece(&s, "Front left");
    let at = |s: &Session, k: usize| {
        let id = front.points[k].as_str().unwrap().parse().unwrap();
        s.project().point(id).unwrap().pos
    };
    let (top, start) = (at(&s, 6), at(&s, 7));
    if lapels == Lapels::Folded {
        remove_buttons(&mut s, |y| y > start.y);
    }
    run(
        &mut s,
        json!({"type": "point.move", "point": front.points[6], "to": [top.x - 50.0, top.y]}),
    );
    face_fronts(&mut s);
    add_lapel(&mut s, lapels == Lapels::Folded);
    s
}

/// The shirt in wool without its collar and front buttons.
pub fn unbuttoned() -> Session {
    let mut s = jacket(None);
    remove_buttons(&mut s, |_| true);
    s
}

/// Take off the front buttons at the heights (mm) `chosen`.
fn remove_buttons(s: &mut Session, chosen: impl Fn(f64) -> bool) {
    let buttons: Vec<String> = s
        .project()
        .buttons()
        .iter()
        .filter(|(_, b)| b.panel != b.hole.panel && chosen(b.at.y))
        .map(|(id, _)| id.to_string())
        .collect();
    for button in buttons {
        run(s, json!({"type": "button.remove", "button": button}));
    }
}

/// The shirt in wool without its collar.
fn jacket(size: Option<[&str; 2]>) -> Session {
    let mut s = Session::new(Project::new("Jacket"));
    women_m(&mut s);
    if let Some([chart, size]) = size {
        let body = run(
            &mut s,
            json!({"type": "avatar.size_body", "chart": chart, "size": size}),
        );
        run(&mut s, json!({"type": "avatar.set", "body": body}));
    }
    run(
        &mut s,
        json!({"type": "template.apply", "template": "shirt"}),
    );
    run(
        &mut s,
        json!({"type": "garment.set_fabric", "fabric": "wool"}),
    );
    let collar = piece(&s, "Collar").panel;
    run(
        &mut s,
        json!({"type": "panel.delete", "panel": collar, "confirm": true}),
    );
    s
}

/// Both fronts faced, 11 cm wide, from the shoulder down to the hem.
pub fn face_fronts(s: &mut Session) {
    let front = piece(s, "Front left");
    run(
        s,
        json!({"type": "facing.add", "edges": front.edges[4..], "width_mm": 110}),
    );
}

/// The roll line, from the break point, a little over half way up, to the
/// middle of the neckline.
pub fn add_lapel(s: &mut Session, folded: bool) -> Value {
    let front = piece(s, "Front left");
    let length = |k: usize| {
        let edge = front.edges[k].as_str().unwrap().parse().unwrap();
        s.project().edge_length(edge).unwrap()
    };
    let along = 0.45 * length(4);
    // Cut there already, or not.
    let down = if front.edges.len() > 7 { 1.0 } else { 0.38 } * length(6);
    run(
        s,
        json!({"type": "lapel.add", "panel": front.panel, "folded": folded,
               "from": {"edge": front.edges[6], "at_mm": down},
               "to": {"edge": front.edges[4], "at_mm": along}}),
    )
}

/// How far the lapels are turned from folded flat on the front (degrees):
/// the median of a front's points more than 2 cm past its roll line, on the
/// side the most open.
pub fn lapel_opening(s: &Session, drape: &Drape, x: &[Vec3]) -> f32 {
    let p = s.project();
    let locator = r3d_commands::drape::Locator::new(drape);
    let mut widest = 0.0f32;
    for piece in &drape.pieces {
        let Some([a, b]) = p.lapel_line(piece.panel) else {
            continue;
        };
        let dir = (b - a).normalize();
        let past = |q: DVec2| dir.perp_dot(q - a);
        // The flap is the smaller part.
        let rest = |i: usize| drape.scene.particles[i].rest.as_dvec2() * 1000.0;
        let side = piece
            .particles
            .clone()
            .map(|i| past(rest(i)))
            .sum::<f64>()
            .signum();
        let mut angles = Vec::new();
        for i in piece.particles.clone() {
            let q = rest(i);
            let deep = -side * past(q);
            if deep <= 20.0 {
                continue;
            }
            let over = 2.0 * (a + dir * (q - a).dot(dir)) - q;
            let on = locator
                .position(piece.panel, (over / 1000.0).as_vec2(), x)
                .unwrap();
            let half = x[i].distance(on) / (deep as f32 / 500.0);
            angles.push(2.0 * half.min(1.0).asin().to_degrees());
        }
        angles.sort_by(f32::total_cmp);
        widest = widest.max(angles[angles.len() / 2]);
    }
    widest
}

/// The edges through cloth of another layer of the scene (the flaps have
/// their own), but next to the seams.
pub fn layer_crossings(drape: &Drape, x: &[Vec3]) -> usize {
    let mut tris: Vec<([usize; 3], u16)> = drape
        .scene
        .triangles
        .iter()
        .map(|t| (t.vertices.map(|v| v as usize), t.garment))
        .collect();
    let edges: BTreeMap<[usize; 2], u16> = tris
        .iter()
        .flat_map(|(t, g)| {
            [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]].map(|[a, b]| ([a.min(b), a.max(b)], *g))
        })
        .collect();
    // Triangles by where they start along x, to look only at those near.
    let along = |t: &[usize; 3]| {
        let c = t.map(|i| x[i].x);
        (c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]))
    };
    tris.sort_by(|(a, _), (b, _)| along(a).0.total_cmp(&along(b).0));
    let starts: Vec<f32> = tris.iter().map(|(t, _)| along(t).0).collect();
    let widest = tris
        .iter()
        .map(|(t, _)| along(t).1 - along(t).0)
        .fold(0.0, f32::max);
    let near = |a: usize, b: usize| x[a].distance(x[b]) < 1e-3;
    let mut out = 0;
    for ([p, q], g) in &edges {
        let (lo, hi) = (x[*p].min(x[*q]), x[*p].max(x[*q]));
        let first = starts.partition_point(|s| *s < lo.x - widest);
        let last = starts.partition_point(|s| *s <= hi.x);
        for (t, h) in &tris[first..last] {
            let c = t.map(|i| x[i]);
            if g != h
                && c[0].min(c[1]).min(c[2]).cmple(hi).all()
                && c[0].max(c[1]).max(c[2]).cmpge(lo).all()
                && !t.iter().any(|i| near(*i, *p) || near(*i, *q))
                && crosses(x[*p], x[*q], c)
            {
                out += 1;
            }
        }
    }
    out
}
