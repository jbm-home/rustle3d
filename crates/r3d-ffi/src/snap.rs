//! Snapping on the board: a pointer near something worth landing on (a
//! corner, an edge's middle, where two lines cross, an edge, a
//! construction line, a symmetry axis), level or upright with a point it
//! lines up with, or square or parallel to an edge drawn, lands exactly
//! there, and the board says why (`kind`, shown as a hint).

use r3d_core::{PointId, Project};
use r3d_geom::DVec2;

/// Where a pointer lands, and why.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Landing {
    pub at: DVec2,
    /// `point`, `midpoint`, `crossing`, `edge`, `guide`, `axis`,
    /// `horizontal`, `vertical`, `perpendicular`, `parallel` or `free`.
    pub kind: &'static str,
    /// The points it is level or upright with (one, or two where their
    /// dotted lines cross).
    pub from: Vec<DVec2>,
    /// The edge it is square or parallel to, as its two ends.
    pub reference: Option<(DVec2, DVec2)>,
}

/// The nearest point to `p` on the line through `a` and `b`.
fn on_line(p: DVec2, a: DVec2, b: DVec2) -> DVec2 {
    let d = b - a;
    let len2 = d.length_squared();
    if len2 == 0.0 {
        return a;
    }
    a + d * ((p - a).dot(d) / len2)
}

/// How far `p` is from the line through `a` and `b`.
pub(crate) fn distance_to_line(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    on_line(p, a, b).distance(p)
}

/// The nearest point to `p` on a polyline.
fn on_polyline(p: DVec2, pts: &[DVec2]) -> Option<DVec2> {
    pts.windows(2)
        .filter_map(|w| match w {
            [a, b] => {
                let d = *b - *a;
                let len2 = d.length_squared();
                let t = if len2 > 0.0 {
                    ((p - *a).dot(d) / len2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                Some(*a + d * t)
            }
            _ => None,
        })
        .min_by(|x, y| x.distance(p).total_cmp(&y.distance(p)))
}

/// Where the segments `a0`–`a1` and `b0`–`b1` cross (`a_line`, `b_line`:
/// that one is a whole line, not a segment).
fn crossing(
    (a0, a1, a_line): (DVec2, DVec2, bool),
    (b0, b1, b_line): (DVec2, DVec2, bool),
) -> Option<DVec2> {
    let (da, db) = (a1 - a0, b1 - b0);
    let den = da.perp_dot(db);
    if den.abs() < 1e-12 * da.length() * db.length() {
        return None;
    }
    let t = (b0 - a0).perp_dot(db) / den;
    let u = (b0 - a0).perp_dot(da) / den;
    let inside = |k: f64, line: bool| line || (-1e-9..=1.0 + 1e-9).contains(&k);
    (inside(t, a_line) && inside(u, b_line)).then(|| a0 + da * t)
}

/// Where two of the lines near `p` cross, if within `max_mm`: two
/// construction lines, a line and an edge, two edges (of different pieces
/// or apart on one; an edge's own corners are corners), symmetry axes.
fn crossing_near(
    p: DVec2,
    max_mm: f64,
    polylines: &[Vec<DVec2>],
    lines: &[(DVec2, DVec2)],
) -> Option<DVec2> {
    // Each candidate: a segment or a whole line, and what it belongs to.
    let mut parts: Vec<((DVec2, DVec2, bool), usize)> = Vec::new();
    for (k, pts) in polylines.iter().enumerate() {
        for w in pts.windows(2) {
            if let [a, b] = w
                && on_polyline(p, &[*a, *b]).is_some_and(|q| q.distance(p) <= 2.0 * max_mm)
            {
                parts.push(((*a, *b, false), k));
            }
        }
    }
    for (k, (a, b)) in lines.iter().enumerate() {
        if distance_to_line(p, *a, *b) <= 2.0 * max_mm {
            parts.push(((*a, *b, true), polylines.len() + k));
        }
    }
    let mut best: Option<DVec2> = None;
    for (i, (a, owner_a)) in parts.iter().enumerate() {
        for (b, owner_b) in parts.iter().skip(i + 1) {
            if owner_a == owner_b {
                continue;
            }
            if let Some(c) = crossing(*a, *b)
                && c.distance(p) <= max_mm
                && best.is_none_or(|x| c.distance(p) < x.distance(p))
            {
                best = Some(c);
            }
        }
    }
    best
}

/// What a point being placed lines up with, besides the document.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Aim<'a> {
    /// Points to land on like corners (the outline being drawn).
    pub points: &'a [DVec2],
    /// Points to stay level or upright with (picked up, placed).
    pub align: &'a [DVec2],
    /// The point the new edge leaves from, for square and parallel.
    pub from: Option<DVec2>,
    /// Straight edges the new edge may be square (the first) or parallel
    /// to, as their two ends.
    pub refs: &'a [(DVec2, DVec2)],
    /// A corner not to land on (the one being dragged).
    pub skip: Option<PointId>,
}

/// A line the pointer may land on because of what it lines up with:
/// level or upright with a point, square or parallel to an edge.
#[derive(Clone, Copy, Debug)]
struct Inference {
    origin: DVec2,
    /// Unit direction.
    dir: DVec2,
    kind: &'static str,
    /// The point it is level or upright with.
    level_with: Option<DVec2>,
    /// The edge it is square or parallel to.
    reference: Option<(DVec2, DVec2)>,
}

impl Inference {
    fn foot(&self, p: DVec2) -> DVec2 {
        self.origin + self.dir * (p - self.origin).dot(self.dir)
    }
}

/// The inference lines of `aim`: level and upright with each point to
/// align with; square to the first reference and parallel to each, from
/// `aim.from` (unless level or upright says the same).
fn inferences(aim: &Aim<'_>) -> Vec<Inference> {
    let mut out = Vec::new();
    for a in aim.align {
        for (kind, dir) in [("horizontal", DVec2::X), ("vertical", DVec2::Y)] {
            out.push(Inference {
                origin: *a,
                dir,
                kind,
                level_with: Some(*a),
                reference: None,
            });
        }
    }
    let Some(from) = aim.from else {
        return out;
    };
    let levelled = aim.align.iter().any(|a| a.distance(from) < 1e-9);
    for (k, (r0, r1)) in aim.refs.iter().enumerate() {
        let Some(d) = (*r1 - *r0).try_normalize() else {
            continue;
        };
        let axis = d.x.abs() < 1e-9 || d.y.abs() < 1e-9;
        if axis && levelled {
            continue;
        }
        let mut kinds = vec![("parallel", d)];
        if k == 0 {
            kinds.push(("perpendicular", d.perp()));
        }
        for (kind, dir) in kinds {
            out.push(Inference {
                origin: from,
                dir,
                kind,
                level_with: None,
                reference: Some((*r0, *r1)),
            });
        }
    }
    out
}

/// Where two inference lines cross.
fn cross(a: &Inference, b: &Inference) -> Option<DVec2> {
    let den = a.dir.perp_dot(b.dir);
    if den.abs() < 1e-9 {
        return None;
    }
    let t = (b.origin - a.origin).perp_dot(b.dir) / den;
    Some(a.origin + a.dir * t)
}

/// A landing on one inference line, or on two where they cross.
fn inferred(at: DVec2, kind: &'static str, lines: &[&Inference]) -> Landing {
    Landing {
        at,
        kind,
        from: lines.iter().filter_map(|i| i.level_with).collect(),
        reference: lines.iter().find_map(|i| i.reference),
    }
}

/// Where `p` lands within `max_mm`: on a corner (but `aim.skip`) or a
/// point of `aim.points`, an edge's middle, where two lines cross, where
/// two inference lines cross, on one inference line (where it crosses an
/// edge or a line, if near), on an edge, a construction line or a
/// symmetry axis; otherwise where it is.
pub(crate) fn land(project: &Project, p: DVec2, max_mm: f64, aim: &Aim<'_>) -> Landing {
    let plain = |at: DVec2, kind: &'static str| Landing {
        at,
        kind,
        from: Vec::new(),
        reference: None,
    };
    let near = |q: DVec2| q.distance(p) <= max_mm;
    let nearest = |a: &DVec2, b: &DVec2| a.distance(p).total_cmp(&b.distance(p));
    // 1. Corners and the outline's points, then the middles of edges.
    let corner = project
        .points()
        .iter()
        .filter(|(id, _)| Some(**id) != aim.skip)
        .map(|(_, pt)| pt.pos)
        .chain(aim.points.iter().copied())
        .filter(|q| near(*q))
        .min_by(nearest);
    if let Some(at) = corner {
        return plain(at, "point");
    }
    let polylines: Vec<Vec<DVec2>> = project
        .edges()
        .iter()
        .filter(|(_, e)| aim.skip.is_none_or(|s| e.start != s && e.end != s))
        .filter_map(|(id, _)| project.edge_polyline(*id))
        .collect();
    let middle = polylines
        .iter()
        .filter_map(|pts| halfway(pts).filter(|m| near(*m)))
        .min_by(nearest);
    if let Some(at) = middle {
        return plain(at, "midpoint");
    }
    let whole_lines: Vec<(DVec2, DVec2)> = project
        .guides()
        .values()
        .map(|g| (g.a, g.b))
        .chain(
            project
                .panels()
                .values()
                .filter_map(|panel| panel.symmetry.as_ref())
                .map(|sym| (sym.origin, sym.origin + sym.dir)),
        )
        .collect();
    if let Some(at) = crossing_near(p, max_mm, &polylines, &whole_lines) {
        return plain(at, "crossing");
    }
    // 2. Inference lines: two crossing near, else the nearest one.
    let all = inferences(aim);
    let mut close: Vec<&Inference> = all.iter().filter(|i| near(i.foot(p))).collect();
    close.sort_by(|a, b| nearest(&a.foot(p), &b.foot(p)));
    let mut level: Option<Landing> = None;
    'pairs: for (i, a) in close.iter().enumerate() {
        for b in close.iter().skip(i + 1) {
            if let Some(c) = cross(a, b).filter(|c| near(*c)) {
                level = Some(inferred(c, a.kind, &[*a, *b]));
                break 'pairs;
            }
        }
    }
    let double = level.is_some();
    if level.is_none()
        && let Some(i) = close.first()
    {
        level = Some(inferred(i.foot(p), i.kind, &[*i]));
    }
    // 3. Lines: edges, construction lines, axes.
    let mut lines: Vec<(&'static str, DVec2)> = Vec::new();
    for pts in &polylines {
        if let Some(q) = on_polyline(p, pts) {
            lines.push(("edge", q));
        }
    }
    for g in project.guides().values() {
        lines.push(("guide", on_line(p, g.a, g.b)));
    }
    for panel in project.panels().values() {
        if let Some(sym) = &panel.symmetry {
            lines.push(("axis", on_line(p, sym.origin, sym.origin + sym.dir)));
        }
    }
    let line = lines
        .into_iter()
        .filter(|(_, q)| near(*q))
        .min_by(|a, b| nearest(&a.1, &b.1));
    match (level, line) {
        // On an inference line and on a line: where they cross, if near.
        (Some(l), Some((kind, q))) if !double => {
            let along = close.first().copied();
            match along.and_then(|i| meet(i, p, q)).filter(|c| near(*c)) {
                Some(at) => Landing { at, kind, ..l },
                None => l,
            }
        }
        (Some(l), _) => l,
        (None, Some((kind, at))) => plain(at, kind),
        (None, None) => plain(p, "free"),
    }
}

/// Where inference line `i` meets the line through `q`, the foot of `p`
/// on a line (perpendicular to `q − p` there; or, `p` on it, `i` at `p`).
fn meet(i: &Inference, p: DVec2, q: DVec2) -> Option<DVec2> {
    let n = q - p;
    if n.length_squared() < 1e-18 {
        return Some(i.foot(p));
    }
    cross(
        i,
        &Inference {
            origin: q,
            dir: n.perp().normalize(),
            ..*i
        },
    )
}

/// The point halfway along a polyline.
fn halfway(pts: &[DVec2]) -> Option<DVec2> {
    let total: f64 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut walked = 0.0;
    for w in pts.windows(2) {
        let len = w[0].distance(w[1]);
        if walked + len >= total / 2.0 && len > 0.0 {
            return Some(w[0].lerp(w[1], (total / 2.0 - walked) / len));
        }
        walked += len;
    }
    pts.first().copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use r3d_commands::{Session, Step};
    use serde_json::json;

    fn square() -> Session {
        let mut s = Session::new(Project::new("t"));
        let step = json!({"type": "panel.create_rect", "width": 100, "height": 100});
        s.run_step(&Step::from_value(step).unwrap()).unwrap();
        let step = json!({"type": "guide.add", "a": [0, 300], "b": [10, 300]});
        s.run_step(&Step::from_value(step).unwrap()).unwrap();
        s
    }

    #[test]
    fn lands_on_corners_middles_lines_and_levels() {
        let s = square();
        let p = s.project();
        let l = land(p, DVec2::new(98.0, 3.0), 5.0, &Aim::default());
        assert_eq!((l.kind, l.at), ("point", DVec2::new(100.0, 0.0)));
        let l = land(p, DVec2::new(52.0, 2.0), 5.0, &Aim::default());
        assert_eq!((l.kind, l.at), ("midpoint", DVec2::new(50.0, 0.0)));
        let l = land(p, DVec2::new(30.0, 3.0), 5.0, &Aim::default());
        assert_eq!((l.kind, l.at), ("edge", DVec2::new(30.0, 0.0)));
        let l = land(p, DVec2::new(400.0, 302.0), 5.0, &Aim::default());
        assert_eq!((l.kind, l.at), ("guide", DVec2::new(400.0, 300.0)));
        let l = land(
            p,
            DVec2::new(400.0, 203.0),
            5.0,
            &Aim {
                align: &[DVec2::new(250.0, 200.0)],
                ..Aim::default()
            },
        );
        assert_eq!((l.kind, l.at), ("horizontal", DVec2::new(400.0, 200.0)));
        let l = land(p, DVec2::new(400.0, 250.0), 5.0, &Aim::default());
        assert_eq!(l.kind, "free");
        // Level with a point and on the guide: where they cross.
        let l = land(
            p,
            DVec2::new(252.0, 298.0),
            5.0,
            &Aim {
                align: &[DVec2::new(250.0, 0.0)],
                ..Aim::default()
            },
        );
        assert_eq!((l.kind, l.at), ("guide", DVec2::new(250.0, 300.0)));
    }

    #[test]
    fn lands_where_two_lines_cross() {
        let mut s = square();
        let step = json!({"type": "guide.add", "a": [400, 0], "b": [410, 500]});
        s.run_step(&Step::from_value(step).unwrap()).unwrap();
        let p = s.project();
        // Two construction lines: (400, 0)–(410, 500) meets y = 300 at
        // x = 406.
        let l = land(p, DVec2::new(404.0, 302.0), 5.0, &Aim::default());
        assert_eq!(l.kind, "crossing");
        assert!(l.at.distance(DVec2::new(406.0, 300.0)) < 1e-9, "{:?}", l.at);
        // A line across an edge: x = 400 + y / 50 meets the square's
        // top (y = 100)? No: x = 402 is outside it. The level line
        // y = 300 meets nothing of the square either; its side x = 100
        // extended is not a line. Nothing to cross there.
        let l = land(p, DVec2::new(100.0, 297.0), 5.0, &Aim::default());
        assert_eq!(l.kind, "guide");
        // An edge's own corner is a corner, not a crossing.
        let l = land(p, DVec2::new(97.0, 97.0), 5.0, &Aim::default());
        assert_eq!(l.kind, "point");
    }
    #[test]
    fn lands_where_two_levels_cross_and_square_or_parallel() {
        let s = square();
        let p = s.project();
        // Level with one point, upright with another: the fourth corner.
        let (a, b) = (DVec2::new(500.0, 600.0), DVec2::new(700.0, 400.0));
        let aim = Aim {
            align: &[a, b],
            ..Aim::default()
        };
        let l = land(p, DVec2::new(703.0, 597.0), 5.0, &aim);
        assert_eq!((l.kind, l.at), ("horizontal", DVec2::new(700.0, 600.0)));
        assert_eq!(l.from, vec![a, b]);
        // Square to the previous edge, from its end.
        let (r0, r1) = (DVec2::new(400.0, 400.0), DVec2::new(500.0, 500.0));
        let aim = Aim {
            from: Some(r1),
            refs: &[
                (r0, r1),
                (DVec2::new(800.0, 400.0), DVec2::new(800.0, 450.0)),
            ],
            ..Aim::default()
        };
        let l = land(p, DVec2::new(551.0, 451.0), 5.0, &aim);
        assert_eq!(l.kind, "perpendicular");
        assert!(l.at.distance(DVec2::new(550.0, 450.0)) < 1e-9, "{:?}", l.at);
        assert_eq!(l.reference, Some((r0, r1)));
        // Parallel to an upright edge, from the end of the previous one.
        let l = land(p, DVec2::new(502.0, 650.0), 5.0, &aim);
        assert_eq!(l.kind, "parallel");
        assert!(l.at.distance(DVec2::new(500.0, 650.0)) < 1e-9, "{:?}", l.at);
        // The outline's own points draw the pointer in.
        let aim = Aim {
            points: &[DVec2::new(600.0, 600.0)],
            ..Aim::default()
        };
        let l = land(p, DVec2::new(603.0, 598.0), 5.0, &aim);
        assert_eq!((l.kind, l.at), ("point", DVec2::new(600.0, 600.0)));
    }
}
