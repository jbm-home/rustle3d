//! The sizes of a DXF-AAMA pattern by a grade rule table (docs/specs/86):
//! each point of a line names a rule, how far it moves from the drawn size
//! in every other.

use std::collections::BTreeMap;

use r3d_core::{EdgeId, InternalLineId, PathSegment, Project};
use r3d_geom::fit::{Fitted, fit_polyline};
use r3d_geom::{CubicBez, DVec2};

use super::EXPORT_TOLERANCE_MM;
use crate::import::{Path, PieceGrade, segment};
use crate::rul::{RuleTable, Shifts};

/// How far a graded outline may be from the file's points (mm), in the
/// drawn size and, on top, how far its other sizes may be from theirs.
const FIT_MM: f64 = 0.05;
const SIZES_MM: f64 = 0.03;
/// A rule's text belongs to the point this near (mm).
const AT_MM: f64 = 0.1;

// ---------------------------------------------------------------- export

/// A point of a line: where it is in each size.
pub(super) type Row = Vec<DVec2>;

/// The rules of a pattern being written, numbered from 1 as they come.
pub(super) struct Rules {
    pub base: usize,
    numbers: BTreeMap<Shifts, usize>,
    pub list: Vec<Shifts>,
}

impl Rules {
    pub fn new(base: usize) -> Self {
        Self {
            base,
            numbers: BTreeMap::new(),
            list: Vec::new(),
        }
    }

    /// The number of the rule that moves a point as `row` does.
    pub fn number(&mut self, row: &Row) -> usize {
        let from = row.get(self.base).copied().unwrap_or_default();
        let hundredths = |v: f64| (v * 100.0).round() as i64;
        let shifts: Shifts = row
            .iter()
            .map(|p| [hundredths(p.x - from.x), hundredths(p.y - from.y)])
            .collect();
        *self.numbers.entry(shifts.clone()).or_insert_with(|| {
            self.list.push(shifts);
            self.list.len()
        })
    }
}

/// Lines and curves in every size, sampled at the same places of each:
/// the points after the first.
fn sampled(curves: &[Option<CubicBez>], ends: &[DVec2]) -> Vec<Row> {
    let Some(curves) = curves.iter().copied().collect::<Option<Vec<_>>>() else {
        return vec![ends.to_vec()];
    };
    let n = curves
        .iter()
        .map(|c| c.flatten_segment_count(EXPORT_TOLERANCE_MM))
        .max()
        .unwrap_or(1);
    (1..=n)
        .map(|k| curves.iter().map(|c| c.eval(k as f64 / n as f64)).collect())
        .collect()
}

/// The points of a closed line of edges in every size.
pub(super) fn ring(sizes: &[Project], edges: &[EdgeId]) -> Option<Vec<Row>> {
    let mut out = Vec::new();
    for id in edges {
        let mut starts = Row::new();
        let mut ends = Row::new();
        let mut curves = Vec::new();
        for p in sizes {
            let edge = p.edge(*id)?;
            let (a, b) = (p.point(edge.start)?.pos, p.point(edge.end)?.pos);
            curves.push(match edge.curve {
                r3d_core::EdgeCurve::Line => None,
                r3d_core::EdgeCurve::Cubic { c1, c2 } => Some(CubicBez::new(a, c1, c2, b)),
            });
            starts.push(a);
            ends.push(b);
        }
        out.push(starts);
        let mut rows = sampled(&curves, &ends);
        rows.pop(); // the end comes with the next edge
        out.extend(rows);
    }
    Some(out)
}

/// The points of an internal line in every size.
pub(super) fn line(sizes: &[Project], id: InternalLineId) -> Option<Vec<Row>> {
    let lines = sizes
        .iter()
        .map(|p| p.internal_line(id))
        .collect::<Option<Vec<_>>>()?;
    let mut from: Row = lines.iter().map(|l| l.start).collect();
    let mut out = vec![from.clone()];
    for k in 0..lines.first()?.segments.len() {
        let mut ends = Row::new();
        let mut curves = Vec::new();
        for (l, a) in lines.iter().zip(&from) {
            let s = l.segments.get(k)?;
            curves.push(match s {
                PathSegment::Line { .. } => None,
                PathSegment::Cubic { c1, c2, to } => Some(CubicBez::new(*a, *c1, *c2, *to)),
            });
            ends.push(s.end());
        }
        out.extend(sampled(&curves, &ends));
        from = ends;
    }
    Some(out)
}

/// The points `lists` gives for each size, when every size has as many.
/// Else those of size `base`, moved as the nearest place of `outline`.
pub(super) fn rows(lists: &[Vec<DVec2>], base: usize, outline: &[Row]) -> Vec<Row> {
    let Some(drawn) = lists.get(base) else {
        return Vec::new();
    };
    if lists.iter().all(|l| l.len() == drawn.len()) {
        return (0..drawn.len())
            .map(|k| lists.iter().filter_map(|l| l.get(k).copied()).collect())
            .collect();
    }
    let ring: Vec<DVec2> = outline
        .iter()
        .filter_map(|r| r.get(base).copied())
        .collect();
    let shifts: Vec<Row> = outline
        .iter()
        .map(|r| {
            let from = r.get(base).copied().unwrap_or_default();
            r.iter().map(|p| *p - from).collect()
        })
        .collect();
    drawn
        .iter()
        .map(|p| {
            shift_near(*p, &ring, &shifts)
                .iter()
                .map(|s| *p + *s)
                .collect()
        })
        .collect()
}

/// How the place of the closed line `ring` nearest to `p` moves in each
/// size, `shifts` being how its points do.
fn shift_near(p: DVec2, ring: &[DVec2], shifts: &[Row]) -> Row {
    let n = ring.len();
    let mut best = (f64::INFINITY, Row::new());
    for (i, (a, from)) in ring.iter().zip(shifts).enumerate() {
        let j = (i + 1) % n;
        let (Some(b), Some(to)) = (ring.get(j), shifts.get(j)) else {
            continue;
        };
        let ab = *b - *a;
        let t = if ab.length_squared() > 0.0 {
            ((p - *a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let d = (*a + ab * t).distance(p);
        if d < best.0 {
            best = (d, from.iter().zip(to).map(|(f, g)| f.lerp(*g, t)).collect());
        }
    }
    best.1
}

// ---------------------------------------------------------------- import

/// The rule a text names: `# 12`, or `# 12, 3` with an alternate one.
pub(super) fn reference(text: &str) -> Option<i64> {
    text.trim()
        .strip_prefix('#')?
        .split(|c: char| c == ',' || c.is_whitespace())
        .find(|w| !w.is_empty())?
        .parse()
        .ok()
}

/// How a piece reads the table: which way its rules' X and Y point, and by
/// how much the pattern is enlarged.
pub(super) struct Reading<'a> {
    pub table: &'a RuleTable,
    pub axes: [DVec2; 2],
    pub scale: f64,
}

impl Reading<'_> {
    fn shifts(&self, rule: i64) -> Option<Row> {
        let [x, y] = self.axes;
        let rule = self.table.rules.get(&rule)?;
        Some(
            rule.iter()
                .map(|s| (x * s.x + y * s.y) * self.scale)
                .collect(),
        )
    }

    /// How each point of the closed line `pts` moves, from the rules
    /// written at `marks`; between two, in proportion to the way from one
    /// to the other. `None` when no rule is on the line.
    fn along(&self, pts: &[DVec2], marks: &[(DVec2, i64)]) -> Option<Vec<Row>> {
        let mut known: Vec<Option<Row>> = vec![None; pts.len()];
        for (at, rule) in marks {
            for (p, slot) in pts.iter().zip(&mut known) {
                if slot.is_none() && p.distance(*at) <= AT_MM {
                    *slot = self.shifts(*rule);
                }
            }
        }
        let n = pts.len();
        let ruled: Vec<usize> = (0..n).filter(|i| known[*i].is_some()).collect();
        let first = *ruled.first()?;
        let mut out: Vec<Row> = known
            .iter()
            .map(|k| k.clone().unwrap_or_default())
            .collect();
        for (k, &from) in ruled.iter().enumerate() {
            let to = ruled.get(k + 1).copied().unwrap_or(first + n);
            // The way from `from` to each point up to `to`.
            let mut way = vec![0.0];
            for i in from..to {
                let step = pts[i % n].distance(pts[(i + 1) % n]);
                way.push(way[way.len() - 1] + step);
            }
            let whole = way[way.len() - 1];
            let (a, b) = (out[from].clone(), out[to % n].clone());
            for (i, w) in (from..to).zip(&way).skip(1) {
                let t = if whole > 0.0 { w / whole } else { 0.0 };
                out[i % n] = a.iter().zip(&b).map(|(a, b)| a.lerp(*b, t)).collect();
            }
        }
        Some(out)
    }

    /// The piece's outline `pts` as edges, and how they move from size to
    /// size: by the rules on it, else (a sewing line without any) by those
    /// of the cutting line `cut`. `None` without either.
    pub fn outline(
        &self,
        pts: &[DVec2],
        cut: &[DVec2],
        turns: &[DVec2],
        marks: &[(DVec2, i64)],
    ) -> Option<(Path, PieceGrade)> {
        let shifts = self.along(pts, marks).or_else(|| {
            let shifts = self.along(cut, marks)?;
            Some(pts.iter().map(|p| shift_near(*p, cut, &shifts)).collect())
        })?;
        let n = pts.len();
        let mut corners: Vec<usize> = (0..n)
            .filter(|&i| turns.iter().any(|t| t.distance(pts[i]) < 0.01))
            .collect();
        if corners.is_empty() {
            corners = fit_polyline(pts, true, FIT_MM)
                .iter()
                .map(|f| nearest(pts, f.start()))
                .collect();
            corners.sort_unstable();
            corners.dedup();
        }
        let first = *corners.first()?;
        let mut out = Fit {
            pts,
            shifts: &shifts,
            segments: Vec::new(),
            grade: PieceGrade::default(),
        };
        for (k, &from) in corners.iter().enumerate() {
            let to = corners.get(k + 1).copied().unwrap_or(first + n);
            let run: Vec<usize> = (from..=to).map(|i| i % n).collect();
            out.run(&run);
        }
        let path = Path {
            start: pts[first],
            segments: out.segments,
        };
        Some((path, out.grade))
    }
}

fn nearest(pts: &[DVec2], p: DVec2) -> usize {
    (0..pts.len())
        .min_by(|a, b| pts[*a].distance(p).total_cmp(&pts[*b].distance(p)))
        .unwrap_or(0)
}

/// An outline being fitted, in every size at once.
struct Fit<'a> {
    pts: &'a [DVec2],
    shifts: &'a [Row],
    segments: Vec<PathSegment>,
    grade: PieceGrade,
}

impl Fit<'_> {
    /// Edges through the points `run` (indices), the same in every size.
    fn run(&mut self, run: &[usize]) {
        let pts: Vec<DVec2> = run.iter().map(|i| self.pts[*i]).collect();
        let mut from = 0;
        let mut fitted = fit_polyline(&pts, false, FIT_MM);
        if fitted.len() > 1
            && let Some(one) = one_curve(&pts)
        {
            fitted = vec![Fitted::Cubic(one)];
        }
        for f in fitted {
            // An edge that ends between two points (a long straight part):
            // the line is taken in two at the nearer.
            let Some(end) = (from + 1..pts.len()).find(|k| pts[*k].distance(f.end()) < 1e-6) else {
                let rest = &pts[from + 1..pts.len() - 1];
                let k = from + 1 + nearest(rest, f.end());
                self.run(&run[from..=k]);
                self.run(&run[k..]);
                return;
            };
            let part = &run[from..=end];
            from = end;
            match self.graded(&f, part) {
                Ok(handles) => {
                    self.segments.push(segment(&f));
                    self.grade.points.push(self.shifts[part[0]].clone());
                    self.grade.handles.push(handles);
                }
                // One edge cannot follow its points in every size: two.
                Err(k) => {
                    self.run(&part[..=k]);
                    self.run(&part[k..]);
                }
            }
        }
    }

    /// How the handles of edge `f`, through the points `part`, move in each
    /// size (none for a straight one). The move of a curve is itself a
    /// curve of the same kind: its two ends are known, its handles are
    /// those nearest the points' moves (least squares). When a point is
    /// still off, which one.
    fn graded(&self, f: &Fitted, part: &[usize]) -> Result<Vec<[DVec2; 2]>, usize> {
        let last = part.len() - 1;
        let t: Vec<f64> = part.iter().map(|i| param(f, self.pts[*i])).collect();
        let (from, to) = (&self.shifts[part[0]], &self.shifts[part[last]]);
        let mut handles = Vec::new();
        let mut worst = (SIZES_MM, None);
        for k in 0..from.len() {
            let (a, b) = (from[k], to[k]);
            let shift = |i: usize| self.shifts[part[i]][k];
            let curve = match f {
                Fitted::Line(..) => CubicBez::line(a, b),
                Fitted::Cubic(_) => {
                    let inner = (1..last).map(|i| (t[i], shift(i)));
                    let c = through(a, b, inner);
                    handles.push([c.p1, c.p2]);
                    c
                }
            };
            for (i, t) in t.iter().enumerate().take(last).skip(1) {
                let off = curve.eval(*t).distance(shift(i));
                if off > worst.0 {
                    worst = (off, Some(i));
                }
            }
        }
        worst.1.map_or(Ok(handles), Err)
    }
}

/// The curve through all of `pts`, when one is enough: what was drawn as one
/// comes back as one, where a fit that also guesses its end directions from
/// the points takes several.
fn one_curve(pts: &[DVec2]) -> Option<CubicBez> {
    const ROUNDS: usize = 24;
    /// Longer runs, or further off than this after a few rounds: several.
    const MOST: usize = 2_000;
    const FAR_MM: f64 = 20.0 * FIT_MM;
    let (a, b) = (*pts.first()?, *pts.last()?);
    let inner = pts.get(1..pts.len() - 1).filter(|i| i.len() <= MOST)?;
    // First by their number along the line, then by where they are on it.
    let mut t: Vec<f64> = (1..pts.len() - 1)
        .map(|i| i as f64 / (pts.len() - 1) as f64)
        .collect();
    for round in 0..ROUNDS {
        let c = through(a, b, t.iter().copied().zip(inner.iter().copied()));
        let f = Fitted::Cubic(c);
        t = inner.iter().map(|p| param(&f, *p)).collect();
        let off = t.iter().zip(inner).map(|(t, p)| c.eval(*t).distance(*p));
        let off = off.fold(0.0, f64::max);
        // In their order: a curve that turns back is not the line's.
        if off <= FIT_MM && t.is_sorted() {
            return Some(c);
        }
        if round >= 4 && off > FAR_MM {
            return None;
        }
    }
    None
}

/// Where along `f` the point `p` is (0–1).
fn param(f: &Fitted, p: DVec2) -> f64 {
    const STEPS: u32 = 64;
    match f {
        Fitted::Line(a, b) => {
            let ab = *b - *a;
            if ab.length_squared() > 0.0 {
                ((p - *a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
            } else {
                0.0
            }
        }
        Fitted::Cubic(c) => {
            let off = |t: f64| c.eval(t).distance_squared(p);
            let mut t = (0..=STEPS)
                .map(|k| f64::from(k) / f64::from(STEPS))
                .min_by(|a, b| off(*a).total_cmp(&off(*b)))
                .unwrap_or(0.0);
            let mut step = 1.0 / f64::from(STEPS);
            while step > 1e-7 {
                step /= 2.0;
                for s in [t - step, t + step] {
                    if (0.0..=1.0).contains(&s) && off(s) < off(t) {
                        t = s;
                    }
                }
            }
            t
        }
    }
}

/// The cubic from `a` to `b` nearest the points given with their place
/// along it; an even one when they do not tell.
fn through(a: DVec2, b: DVec2, inner: impl Iterator<Item = (f64, DVec2)>) -> CubicBez {
    let (mut m11, mut m12, mut m22) = (0.0, 0.0, 0.0);
    let (mut r1, mut r2) = (DVec2::ZERO, DVec2::ZERO);
    for (t, p) in inner {
        let u = 1.0 - t;
        let (w1, w2) = (3.0 * u * u * t, 3.0 * u * t * t);
        // What is left with p1 at `a` and p2 at `b`.
        let rest = p - a * (u * u * (u + 3.0 * t)) - b * (t * t * (t + 3.0 * u));
        m11 += w1 * w1;
        m12 += w1 * w2;
        m22 += w2 * w2;
        r1 += rest * w1;
        r2 += rest * w2;
    }
    let det = m11 * m22 - m12 * m12;
    if det < 1e-6 {
        return CubicBez::line(a, b);
    }
    let c1 = a + (r1 * m22 - r2 * m12) / det;
    let c2 = b + (r2 * m11 - r1 * m12) / det;
    CubicBez::new(a, c1, c2, b)
}
