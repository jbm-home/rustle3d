//! Slash and spread: a piece opened along lines from one edge to another,
//! its parts turned about the ends that stay or moved apart, and the two
//! edges drawn again in one curve each (docs/specs/83-freeze-slash-spread.md).
//! General pattern-making knowledge; the curves are least-squares cubics
//! with their end tangents given (Schneider 1990, as in `r3d_geom::fit`).

use std::collections::BTreeMap;

use r3d_core::measure::{EdgeGeometry, LENGTH_TOLERANCE_MM};
use r3d_core::{EdgeId, PanelId, PointId, Project};
use r3d_geom::{CubicBez, DVec2, polygon};

/// Places read along a redrawn edge.
const SAMPLES: usize = 64;
/// Rounds of matching the places read with those on the curve.
const ROUNDS: usize = 6;
/// A redrawn line this close to straight stays a line (mm).
const STRAIGHT_MM: f64 = 0.01;
/// Places looked at along a slash, to see that it stays on the piece.
const ALONG_SLASH: usize = 40;
/// The widest a slash may turn open (radians).
const WIDEST: f64 = std::f64::consts::FRAC_PI_2;

/// A line cut from the edge that opens to the one that stays (mm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Slash {
    pub open: DVec2,
    pub stay: DVec2,
}

/// A turn about the origin, then a move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Motion {
    turn: DVec2,
    by: DVec2,
}

impl Motion {
    const STILL: Self = Self {
        turn: DVec2::X,
        by: DVec2::ZERO,
    };

    fn about(centre: DVec2, angle: f64) -> Self {
        let turn = DVec2::from_angle(angle);
        Self {
            turn,
            by: centre - turn.rotate(centre),
        }
    }

    fn apply(&self, p: DVec2) -> DVec2 {
        self.turn.rotate(p) + self.by
    }

    /// `first`, then this one.
    fn after(&self, first: &Self) -> Self {
        Self {
            turn: self.turn.rotate(first.turn),
            by: self.apply(first.by),
        }
    }

    fn curve(&self, c: &CubicBez) -> CubicBez {
        let [a, b, d, e] = [c.p0, c.p1, c.p2, c.p3].map(|p| self.apply(p));
        CubicBez::new(a, b, d, e)
    }
}

/// What is asked for.
#[derive(Clone, Debug)]
pub(crate) struct Request {
    pub panel: PanelId,
    pub open: EdgeId,
    pub stay: EdgeId,
    /// Where each slash starts and ends, as shares of the two edges'
    /// lengths, in the order the outline walks the edge that opens.
    pub shares: Vec<(f64, f64)>,
    /// How far each opens (mm).
    pub mm: f64,
    /// Opened by as much all along, rather than turned about its end.
    pub parallel: bool,
}

/// Why it cannot be done.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum NoSpread {
    /// A slash leaves the piece.
    Leaves,
    /// A slash goes through a hole.
    Hole,
    /// A slash would open wider than this (mm).
    TooWide(f64),
    /// An edge or a point is missing.
    Missing,
}

/// The piece opened, in one size.
#[derive(Clone, Debug)]
pub(crate) struct Spread {
    pub points: BTreeMap<PointId, DVec2>,
    pub curves: BTreeMap<EdgeId, CubicBez>,
    /// The edges that were straight and still are.
    pub straight: Vec<EdgeId>,
    pub slashes: Vec<Slash>,
    /// Each part's motion, in the order the outline walks the edge that
    /// opens.
    parts: Vec<Motion>,
}

impl Spread {
    /// Where what lies at `p` on the piece goes: with its part.
    pub fn moved(&self, p: DVec2) -> DVec2 {
        let past = |s: &&Slash| (s.open - s.stay).perp_dot(p - s.stay) > 0.0;
        let part = self.slashes.iter().filter(past).count();
        self.parts.get(part).map_or(p, |m| m.apply(p))
    }
}

pub(crate) fn cubic(g: EdgeGeometry) -> CubicBez {
    match g {
        EdgeGeometry::Line(a, b) => CubicBez::line(a, b),
        EdgeGeometry::Cubic(c) => c,
    }
}

/// The parameter of `c` at a share of its length.
fn param(c: &CubicBez, share: f64) -> f64 {
    c.param_at_length(
        share * c.arc_length(LENGTH_TOLERANCE_MM),
        LENGTH_TOLERANCE_MM,
    )
}

/// Open the piece of `request` as it is drawn in `p`.
pub(crate) fn spread(p: &Project, request: &Request) -> Result<Spread, NoSpread> {
    use NoSpread::Missing;
    let panel = p.panel(request.panel).ok_or(Missing)?;
    let curve = |e: EdgeId| p.edge_geometry(e).map(cubic).ok_or(Missing);
    let (open, stay) = (curve(request.open)?, curve(request.stay)?);
    let cuts: Vec<(f64, f64)> = request
        .shares
        .iter()
        .map(|(a, b)| (param(&open, *a), param(&stay, *b)))
        .collect();
    let slashes: Vec<Slash> = cuts
        .iter()
        .map(|(a, b)| Slash {
            open: open.eval(*a),
            stay: stay.eval(*b),
        })
        .collect();
    let outline = p.panel_outline(request.panel).ok_or(Missing)?;
    let holes = p.hole_outlines(request.panel);
    for s in &slashes {
        let mut along =
            (1..ALONG_SLASH).map(|k| s.open.lerp(s.stay, k as f64 / ALONG_SLASH as f64));
        if !along.clone().all(|q| polygon::contains(&outline, q)) {
            return Err(NoSpread::Leaves);
        }
        if along.any(|q| holes.iter().any(|h| polygon::contains(h, q))) {
            return Err(NoSpread::Hole);
        }
    }

    // How each part moves next to the one before it, by a share of the
    // whole opening.
    let opening = |s: &Slash, share: f64| -> Result<Motion, NoSpread> {
        let arm = s.open - s.stay;
        if request.parallel {
            return Ok(Motion {
                by: arm.perp().normalize_or_zero() * request.mm * share,
                ..Motion::STILL
            });
        }
        let half = request.mm / 2.0 / arm.length();
        if half.is_nan() || half > (WIDEST / 2.0).sin() {
            return Err(NoSpread::TooWide(2.0 * arm.length() * (WIDEST / 2.0).sin()));
        }
        Ok(Motion::about(s.stay, 2.0 * half.asin() * share))
    };
    let n = slashes.len();
    // The outline from the edge that opens to the one that stays, then on.
    let at = |e: EdgeId| panel.contour.iter().position(|x| *x == e).ok_or(Missing);
    let (from, len) = (at(request.open)?, panel.contour.len());
    let steps = (at(request.stay)? + len - from) % len;
    let walk = |lo: usize, hi: usize| {
        (lo..hi).filter_map(move |k| panel.contour.get((from + k) % len).copied())
    };
    let (last, first): (Vec<EdgeId>, Vec<EdgeId>) =
        (walk(1, steps).collect(), walk(steps + 1, len).collect());
    let reflected = |edges: &[EdgeId]| {
        panel
            .symmetry
            .as_ref()
            .is_some_and(|s| s.edges.iter().any(|[_, r]| edges.contains(r)))
    };
    // What does not move: the axis of a symmetric piece; the larger part of
    // a piece cut once; else the middle, half of the slash there opening on
    // each side.
    let (base, halved) = if reflected(&last) {
        (n, false)
    } else if reflected(&first) {
        (0, false)
    } else if let [s] = &slashes[..] {
        let mut part = Vec::new();
        part.push(s.open);
        open.sub(cuts.first().map_or(0.0, |c| c.0), 1.0)
            .flatten_into(0.1, &mut part);
        for e in &last {
            p.edge_geometry(*e).ok_or(Missing)?.flatten_into(&mut part);
        }
        stay.sub(0.0, cuts.first().map_or(1.0, |c| c.1))
            .flatten_into(0.1, &mut part);
        let larger = polygon::signed_area(&part) * 2.0 > polygon::signed_area(&outline);
        (usize::from(larger), false)
    } else {
        (n / 2, n % 2 == 1)
    };
    let mut parts = vec![Motion::STILL; n + 1];
    if halved && let Some(s) = slashes.get(base) {
        // The parts either side of the middle slash.
        parts[base] = opening(s, -0.5)?;
        parts[base + 1] = opening(s, 0.5)?;
    }
    for k in (base + 1 + usize::from(halved))..=n {
        parts[k] = parts[k - 1].after(&opening(&slashes[k - 1], 1.0)?);
    }
    for k in (0..base).rev() {
        parts[k] = parts[k + 1].after(&opening(&slashes[k], -1.0)?);
    }

    // The two edges, drawn again; the others go with their part.
    let mut curves = BTreeMap::new();
    let mut straight = Vec::new();
    let mut redraw = |edge: EdgeId, whole: &CubicBez, at: Vec<f64>, by: Vec<Motion>| {
        let was_line = matches!(p.edge_geometry(edge), Some(EdgeGeometry::Line(..)));
        let c = redrawn(whole, &at, &by, !request.parallel);
        if was_line && is_straight(&c) {
            straight.push(edge);
        }
        curves.insert(edge, c);
    };
    redraw(
        request.open,
        &open,
        cuts.iter().map(|c| c.0).collect(),
        parts.clone(),
    );
    redraw(
        request.stay,
        &stay,
        cuts.iter().rev().map(|c| c.1).collect(),
        parts.iter().rev().copied().collect(),
    );
    for (edges, motion) in [(&last, parts[n]), (&first, parts[0])] {
        for e in edges {
            if matches!(p.edge_geometry(*e), Some(EdgeGeometry::Line(..))) {
                straight.push(*e);
            }
            curves.insert(*e, motion.curve(&curve(*e)?));
        }
    }
    for hole in &panel.holes {
        for e in hole {
            let c = curve(*e)?;
            let middle = c.eval(0.5);
            let past = |s: &&Slash| (s.open - s.stay).perp_dot(middle - s.stay) > 0.0;
            let motion = parts[slashes.iter().filter(past).count()];
            if matches!(p.edge_geometry(*e), Some(EdgeGeometry::Line(..))) {
                straight.push(*e);
            }
            curves.insert(*e, motion.curve(&c));
        }
    }
    let mut points = BTreeMap::new();
    for (id, c) in &curves {
        let e = p.edge(*id).ok_or(Missing)?;
        points.insert(e.start, c.p0);
        points.insert(e.end, c.p3);
    }
    Ok(Spread {
        points,
        curves,
        straight,
        slashes,
        parts,
    })
}

fn is_straight(c: &CubicBez) -> bool {
    let Some(along) = (c.p3 - c.p0).try_normalize() else {
        return false;
    };
    [c.p1, c.p2]
        .iter()
        .all(|q| along.perp_dot(*q - c.p0).abs() < STRAIGHT_MM)
}

/// `c` cut at the parameters `at`, its parts moved by `by`, as one smooth
/// curve through them and what opened between them; `exact`: as long as the
/// parts and the openings together, which a smooth curve cuts short.
fn redrawn(c: &CubicBez, at: &[f64], by: &[Motion], exact: bool) -> CubicBez {
    let mut line: Vec<DVec2> = Vec::new();
    let mut opened = 0.0;
    let mut lo = 0.0;
    for (k, motion) in by.iter().enumerate() {
        let hi = at.get(k).copied().unwrap_or(1.0);
        let part = motion.curve(&c.sub(lo, hi));
        opened += line.last().map_or(0.0, |q| q.distance(part.p0));
        line.push(part.p0);
        part.flatten_into(0.01, &mut line);
        lo = hi;
    }
    let (Some(first), Some(last)) = (by.first(), by.last()) else {
        return *c;
    };
    if first == last && by.iter().all(|m| m == first) {
        return first.curve(c);
    }
    let start = first.turn.rotate(c.tangent(0.0));
    let end = -last.turn.rotate(c.tangent(1.0));
    let fitted = fitted(&evenly(&line), start, end);
    if !exact {
        return fitted;
    }
    as_long(&fitted, c.arc_length(LENGTH_TOLERANCE_MM) + opened)
}

/// [`SAMPLES`] + 1 places evenly along a line.
fn evenly(line: &[DVec2]) -> Vec<DVec2> {
    let total: f64 = line.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut out = Vec::with_capacity(SAMPLES + 1);
    let mut gone = 0.0;
    for w in line.windows(2) {
        let l = w[0].distance(w[1]);
        while out.len() < SAMPLES {
            let next = total * out.len() as f64 / SAMPLES as f64;
            if next > gone + l || l <= 0.0 {
                break;
            }
            out.push(w[0].lerp(w[1], (next - gone) / l));
        }
        gone += l;
    }
    out.extend(line.last());
    out
}

/// The cubic nearest to `q`, from its first place to its last, leaving
/// along `start` and coming in from `end` (unit vectors).
fn fitted(q: &[DVec2], start: DVec2, end: DVec2) -> CubicBez {
    let (Some(a), Some(b)) = (q.first().copied(), q.last().copied()) else {
        return CubicBez::line(DVec2::ZERO, DVec2::ZERO);
    };
    let third = a.distance(b) / 3.0;
    let mut c = CubicBez::new(a, a + start * third, b + end * third, b);
    let n = (q.len() - 1).max(1) as f64;
    let mut at: Vec<f64> = (0..q.len()).map(|k| k as f64 / n).collect();
    for _ in 0..ROUNDS {
        // Least squares in the two handles' lengths.
        let (mut m, mut r) = ([0.0; 3], [0.0; 2]);
        for (q, t) in q.iter().zip(&at) {
            let s = 1.0 - t;
            let (b1, b2) = (3.0 * s * s * t, 3.0 * s * t * t);
            let (u, v) = (start * b1, end * b2);
            let off = *q - a * (s * s * s + b1) - b * (t * t * t + b2);
            m[0] += u.dot(u);
            m[1] += u.dot(v);
            m[2] += v.dot(v);
            r[0] += u.dot(off);
            r[1] += v.dot(off);
        }
        let det = m[0] * m[2] - m[1] * m[1];
        let (x, y) = (
            (r[0] * m[2] - r[1] * m[1]) / det,
            (m[0] * r[1] - m[1] * r[0]) / det,
        );
        let sound = |l: f64| l.is_finite() && l > third * 1e-3 && l < third * 30.0;
        if !(sound(x) && sound(y)) {
            break;
        }
        c = CubicBez::new(a, a + start * x, b + end * y, b);
        for (k, t) in at.iter_mut().enumerate() {
            *t = param(&c, k as f64 / n);
        }
    }
    c
}

/// `c` made `length` long: its handles longer or shorter, both in
/// proportion; where that is not enough (a line bent back to nearly
/// straight), its ends turned a little too, to the side it lies on.
fn as_long(c: &CubicBez, length: f64) -> CubicBez {
    /// The most the handles are made longer.
    const LONGER: f64 = 1.5;
    let measured = |c: &CubicBez| c.arc_length(LENGTH_TOLERANCE_MM);
    if (measured(c) - length).abs() < LENGTH_TOLERANCE_MM {
        return *c;
    }
    let with = |s: f64, turn: f64| {
        let end =
            |from: DVec2, to: DVec2, by: f64| from + DVec2::from_angle(by).rotate(to - from) * s;
        CubicBez::new(c.p0, end(c.p0, c.p1, turn), end(c.p3, c.p2, -turn), c.p3)
    };
    let until = |made: &dyn Fn(f64) -> CubicBez| {
        let (mut lo, mut hi) = (0.0, 1.0);
        for _ in 0..40 {
            let mid = (lo + hi) / 2.0;
            if measured(&made(mid)) < length {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        made((lo + hi) / 2.0)
    };
    if measured(&with(LONGER, 0.0)) >= length {
        return until(&|k| with(k * LONGER, 0.0));
    }
    let side = (c.p3 - c.p0).perp_dot(c.eval(0.5) - c.p0).signum();
    until(&|k| with(1.0, side * k * WIDEST / 2.0))
}
