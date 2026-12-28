//! The outline of a facing (docs/specs/78-facings-and-lapels.md): the part
//! of a piece within a width of a run of its outline, bounded by the run,
//! the piece's own outline at its two ends and a line parallel to the run.

use r3d_core::FacingPart;
use r3d_core::measure::EdgeGeometry;
use r3d_geom::fit::fit_parts;
use r3d_geom::{CubicBez, DVec2, polygon};

/// A curve is read at points this far apart at most (mm).
const STEP_MM: f64 = 3.0;
/// How far the inner line's curves may lie from the exact parallel (mm).
const FIT_MM: f64 = 0.2;
/// The most curves one edge's parallel is drawn with.
const MOST_PARTS: usize = 8;
/// Stretches of the inner line shorter than this are left out (mm).
const SLIVER_MM: f64 = 0.5;
/// Places closer than this are one (mm).
const SAME_MM: f64 = 0.01;
/// How much nearer the run than the width the inner line may come (mm).
const NEARER_MM: f64 = 0.5;
/// Where the run turns into the piece, the inner line goes on straight to a
/// corner, at most this many widths from the run's.
const MOST_MITRE: f64 = 4.0;
/// The inner line goes on straight past the run's ends to meet the piece's
/// outline, at most this many widths.
const MOST_PAST: f64 = 3.0;

/// Why a piece has no facing of the width asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unfit {
    /// The run turns too tightly for a line that far from it.
    TooTight,
    /// The inner line would leave the piece.
    TooNarrow,
}

/// One edge of a facing.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Traced {
    pub part: FacingPart,
    /// The piece's edge it was made from: its rank in the run (`Sewn`,
    /// `Inner`) or in the rest of the outline.
    pub of: usize,
    pub curve: EdgeGeometry,
}

impl Traced {
    pub fn start(&self) -> DVec2 {
        start(&self.curve)
    }
}

fn start(g: &EdgeGeometry) -> DVec2 {
    match g {
        EdgeGeometry::Line(a, _) => *a,
        EdgeGeometry::Cubic(c) => c.p0,
    }
}

fn end(g: &EdgeGeometry) -> DVec2 {
    match g {
        EdgeGeometry::Line(_, b) => *b,
        EdgeGeometry::Cubic(c) => c.p3,
    }
}

fn eval(g: &EdgeGeometry, t: f64) -> DVec2 {
    match g {
        EdgeGeometry::Line(a, b) => a.lerp(*b, t),
        EdgeGeometry::Cubic(c) => c.eval(t),
    }
}

/// The unit direction at `t`, read on the curve itself where a handle lies
/// on its end point.
fn heading(g: &EdgeGeometry, t: f64) -> DVec2 {
    const H: f64 = 1e-3;
    let exact = match g {
        EdgeGeometry::Line(a, b) => *b - *a,
        EdgeGeometry::Cubic(c) => c.tangent(t),
    };
    exact.try_normalize().unwrap_or_else(|| {
        (eval(g, (t + H).min(1.0)) - eval(g, (t - H).max(0.0))).normalize_or_zero()
    })
}

fn stretch(g: &EdgeGeometry, from: f64, to: f64) -> EdgeGeometry {
    match g {
        EdgeGeometry::Line(..) => EdgeGeometry::Line(eval(g, from), eval(g, to)),
        EdgeGeometry::Cubic(c) => EdgeGeometry::Cubic(c.sub(from, to)),
    }
}

fn reversed(g: &EdgeGeometry) -> EdgeGeometry {
    match g {
        EdgeGeometry::Line(a, b) => EdgeGeometry::Line(*b, *a),
        EdgeGeometry::Cubic(c) => EdgeGeometry::Cubic(c.reversed()),
    }
}

/// The parameters an edge is read at.
fn readings(g: &EdgeGeometry) -> Vec<f64> {
    let n = match g {
        EdgeGeometry::Line(..) => 1,
        EdgeGeometry::Cubic(c) => (c.arc_length(0.01) / STEP_MM).ceil().clamp(8.0, 2000.0) as usize,
    };
    (0..=n).map(|k| k as f64 / n as f64).collect()
}

/// A corner of the inner line, and the rank in the run of the edge the
/// stretch after it is parallel to.
type Vertex = (DVec2, usize);

/// The facing `width` mm wide along `run`, `rest` being the rest of the
/// piece's outline, both in contour order (counter-clockwise). `parts`: how
/// many curves the parallel of each edge of the run had, which it keeps, or
/// more if it needs them; exactly as many when `exactly`.
pub(crate) fn trace(
    run: &[EdgeGeometry],
    rest: &[EdgeGeometry],
    width: f64,
    parts: &[usize],
    exactly: bool,
) -> Result<Vec<Traced>, Unfit> {
    let line = without_loops(parallel(run, width)?);
    let (Some((first, _)), Some((last, end_of))) = (line.first(), line.last()) else {
        return Err(Unfit::TooTight);
    };
    let (Some(head), Some(tail)) = (
        run.first().map(|g| heading(g, 0.0)),
        run.last().map(|g| heading(g, 1.0)),
    ) else {
        return Err(Unfit::TooTight);
    };
    // Longer at both ends, to meet the outline.
    let past = width * MOST_PAST;
    let mut long: Vec<Vertex> = vec![(*first - head * past, line.first().map_or(0, |v| v.1))];
    long.extend(&line);
    long.push((*last + tail * past, *end_of));

    let outline: Vec<Vec<(f64, DVec2)>> = rest
        .iter()
        .map(|g| readings(g).into_iter().map(|t| (t, eval(g, t))).collect())
        .collect();
    let from_end = meeting(outline.iter().map(Vec::as_slice).enumerate(), &long);
    let back: Vec<Vec<(f64, DVec2)>> = outline
        .iter()
        .map(|side| side.iter().rev().copied().collect())
        .collect();
    let from_start = meeting(back.iter().map(Vec::as_slice).enumerate().rev(), &long);
    let (Some(e), Some(s)) = (from_end, from_start) else {
        return Err(Unfit::TooNarrow);
    };
    if (e.edge, e.t) >= (s.edge, s.t) || s.along >= e.along {
        return Err(Unfit::TooNarrow);
    }

    let mut out: Vec<Traced> = run
        .iter()
        .enumerate()
        .map(|(of, curve)| Traced {
            part: FacingPart::Sewn,
            of,
            curve: *curve,
        })
        .collect();
    let mut side = |part, of: usize, from: f64, to: f64| {
        if let Some(curve) = rest.get(of).map(|g| stretch(g, from, to))
            && start(&curve).distance(end(&curve)) > SAME_MM
        {
            out.push(Traced { part, of, curve });
        }
    };
    for k in 0..e.edge {
        side(FacingPart::End, k, 0.0, 1.0);
    }
    side(FacingPart::End, e.edge, 0.0, e.t);
    let meets = (
        rest.get(s.edge).map(|g| eval(g, s.t)),
        rest.get(e.edge).map(|g| eval(g, e.t)),
    );
    let (Some(at_start), Some(at_end)) = meets else {
        return Err(Unfit::TooNarrow);
    };
    let inner = between(&long, (s.along, at_start), (e.along, at_end));
    check(&inner, run, rest, width)?;
    let mut drawn = Vec::new();
    for (of, points) in &inner {
        let asked = parts.get(*of).copied().unwrap_or(1).max(1);
        let straight = matches!(run.get(*of), Some(EdgeGeometry::Line(..)));
        drawn.extend(
            curves(points, straight, asked, exactly)
                .into_iter()
                .map(|curve| (*of, curve)),
        );
    }
    out.extend(drawn.iter().rev().map(|(of, curve)| Traced {
        part: FacingPart::Inner,
        of: *of,
        curve: reversed(curve),
    }));
    let mut side = |of: usize, from: f64, to: f64| {
        if let Some(curve) = rest.get(of).map(|g| stretch(g, from, to))
            && start(&curve).distance(end(&curve)) > SAME_MM
        {
            out.push(Traced {
                part: FacingPart::Start,
                of,
                curve,
            });
        }
    };
    side(s.edge, s.t, 1.0);
    for k in s.edge + 1..rest.len() {
        side(k, 0.0, 1.0);
    }
    let loop_of: Vec<DVec2> = out
        .iter()
        .flat_map(|e| {
            let ts = readings(&e.curve);
            let n = ts.len() - 1;
            ts.into_iter().take(n).map(|t| eval(&e.curve, t))
        })
        .collect();
    if !polygon::is_simple(&loop_of) || polygon::signed_area(&loop_of) <= 0.0 {
        return Err(Unfit::TooNarrow);
    }
    Ok(out)
}

/// The run moved `width` to its left, the cloth's side, edge by edge: past a
/// corner that opens the line, both sides go on straight until they meet;
/// at one that closes it, they cross.
fn parallel(run: &[EdgeGeometry], width: f64) -> Result<Vec<Vertex>, Unfit> {
    let mut out: Vec<Vertex> = Vec::new();
    let mut before: Option<DVec2> = None;
    for (k, g) in run.iter().enumerate() {
        let (into, away) = (heading(g, 0.0), heading(g, 1.0));
        let from = start(g) + into.perp() * width;
        if let Some(along) = before
            && let Some((last, _)) = out.last().copied()
        {
            if last.distance(from) < SAME_MM {
                out.pop();
            } else if along.perp_dot(into) < 0.0 {
                // Half the turn, by its tangent.
                let half = (1.0 - along.dot(into)).max(0.0) / along.perp_dot(into).abs();
                if half.hypot(1.0) > MOST_MITRE {
                    return Err(Unfit::TooTight);
                }
                let corner = last + along * (width * half);
                out.push((corner, k));
            }
        }
        let ts = readings(g);
        out.extend(
            ts.into_iter()
                .map(|t| (eval(g, t) + heading(g, t).perp() * width, k)),
        );
        before = Some(away);
    }
    Ok(out)
}

/// The place along `a`–`b` and along `c`–`d` (0–1) where they cross.
fn crossing(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> Option<(f64, f64)> {
    let (u, v) = (b - a, d - c);
    let det = u.perp_dot(v);
    if det == 0.0 {
        return None;
    }
    let t = (c - a).perp_dot(v) / det;
    let s = (c - a).perp_dot(u) / det;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&s)).then_some((t, s))
}

/// `line` without the loops it makes where it crosses itself: at the
/// corners that close it, and in hollows tighter than the width.
fn without_loops(line: Vec<Vertex>) -> Vec<Vertex> {
    let mut out: Vec<Vertex> = Vec::with_capacity(line.len());
    let mut at = line.first().copied();
    let mut i = 0;
    while let (Some((a, label)), Some((b, _))) = (at, line.get(i + 1).copied()) {
        out.push((a, label));
        // The first crossing on the way, with the furthest stretch there.
        let crossed = line
            .windows(2)
            .enumerate()
            .skip(i + 2)
            .filter_map(|(j, w)| {
                let [(c, _), (d, of)] = [w.first()?, w.last()?].map(|v| *v);
                let label = w.first().map_or(of, |v| v.1);
                let (t, _) = crossing(a, b, c, d)?;
                Some((t, j, label))
            })
            .min_by(|x, y| x.0.total_cmp(&y.0).then(y.1.cmp(&x.1)));
        match crossed {
            Some((t, j, label)) => {
                at = Some((a.lerp(b, t), label));
                i = j;
            }
            None => {
                i += 1;
                at = line.get(i).copied();
            }
        }
    }
    out.extend(at);
    out
}

/// Where the outline meets the inner line.
#[derive(Clone, Copy, Debug)]
struct Meeting {
    /// The edge of the rest of the outline, and the place on it.
    edge: usize,
    t: f64,
    /// Along the inner line: the stretch, and the place on it.
    along: (usize, f64),
}

/// The first place where the outline, walked along `sides`, meets `line`.
fn meeting<'a>(
    sides: impl Iterator<Item = (usize, &'a [(f64, DVec2)])>,
    line: &[Vertex],
) -> Option<Meeting> {
    for (edge, side) in sides {
        for w in side.windows(2) {
            let [(t0, a), (t1, b)] = w else { continue };
            let met = line
                .windows(2)
                .enumerate()
                .filter_map(|(k, w)| {
                    let [(c, _), (d, _)] = w else { return None };
                    let (t, s) = crossing(*a, *b, *c, *d)?;
                    Some((t, (k, s)))
                })
                .min_by(|x, y| x.0.total_cmp(&y.0));
            if let Some((t, along)) = met {
                return Some(Meeting {
                    edge,
                    t: t0 + (t1 - t0) * t,
                    along,
                });
            }
        }
    }
    None
}

/// The inner line from one meeting to the other, cut where it passes from
/// the parallel of one edge of the run to the next one's.
fn between(
    line: &[Vertex],
    from: ((usize, f64), DVec2),
    to: ((usize, f64), DVec2),
) -> Vec<(usize, Vec<DVec2>)> {
    let ((first, _), start) = from;
    let ((last, _), end) = to;
    let label = |k: usize| line.get(k).map_or(0, |v| v.1);
    let mut out: Vec<(usize, Vec<DVec2>)> = vec![(label(first), vec![start])];
    for (k, (p, of)) in line.iter().enumerate().take(last + 1).skip(first + 1) {
        if let Some((now, points)) = out.last_mut() {
            points.push(*p);
            if now != of && k <= last {
                out.push((*of, vec![*p]));
            }
        }
    }
    if let Some((_, points)) = out.last_mut() {
        points.push(end);
    }
    // Slivers go to the stretch next to them.
    let length = |points: &[DVec2]| -> f64 { points.windows(2).map(|w| w[0].distance(w[1])).sum() };
    let mut kept: Vec<(usize, Vec<DVec2>)> = Vec::new();
    let mut carried: Option<DVec2> = None;
    for (of, mut points) in out {
        if length(&points) < SLIVER_MM {
            let at = points.first().copied();
            carried = carried.or(at);
            continue;
        }
        if let (Some(at), Some(p)) = (carried.take(), points.first_mut()) {
            *p = at;
        }
        kept.push((of, points));
    }
    if carried.is_some()
        && let Some(p) = kept.last_mut().and_then(|(_, points)| points.last_mut())
    {
        *p = end;
    }
    kept
}

/// The inner line stays on the piece, and no nearer to the run than the
/// width.
fn check(
    inner: &[(usize, Vec<DVec2>)],
    run: &[EdgeGeometry],
    rest: &[EdgeGeometry],
    width: f64,
) -> Result<(), Unfit> {
    let read =
        |g: &EdgeGeometry| -> Vec<DVec2> { readings(g).into_iter().map(|t| eval(g, t)).collect() };
    let sewn: Vec<DVec2> = run.iter().flat_map(read).collect();
    let mut outline = sewn.clone();
    outline.extend(rest.iter().flat_map(read));
    outline.dedup_by(|a, b| a.distance(*b) < 1e-9);
    let points: Vec<DVec2> = inner
        .iter()
        .flat_map(|(_, points)| points)
        .copied()
        .collect();
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return Err(Unfit::TooNarrow);
    };
    let near_run = |p: DVec2| {
        sewn.windows(2)
            .map(|w| r3d_geom::fit::distance_to_segment(p, w[0], w[1]))
            .fold(f64::MAX, f64::min)
    };
    for w in points.windows(2) {
        let n = (w[0].distance(w[1]) / (4.0 * STEP_MM)).ceil().max(1.0) as usize;
        for p in (0..n).map(|k| w[0].lerp(w[1], k as f64 / n as f64)) {
            if near_run(p) < width - NEARER_MM {
                return Err(Unfit::TooTight);
            }
            let at_end = p.distance(*first).min(p.distance(*last)) < SLIVER_MM;
            if !at_end && !polygon::contains(&outline, p) {
                return Err(Unfit::TooNarrow);
            }
        }
    }
    Ok(())
}

/// One stretch of the inner line, drawn.
fn curves(points: &[DVec2], straight: bool, parts: usize, exactly: bool) -> Vec<EdgeGeometry> {
    if straight {
        let ends = points.first().zip(points.last());
        return ends
            .map(|(a, b)| EdgeGeometry::Line(*a, *b))
            .into_iter()
            .collect();
    }
    let mut parts = parts;
    loop {
        let (cubics, error) = fit_parts(points, parts);
        if exactly || error <= FIT_MM || parts >= MOST_PARTS {
            return cubics
                .into_iter()
                .map(|c: CubicBez| EdgeGeometry::Cubic(c))
                .collect();
        }
        parts += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn line(a: [f64; 2], b: [f64; 2]) -> EdgeGeometry {
        EdgeGeometry::Line(a.into(), b.into())
    }

    fn cubic(p: [[f64; 2]; 4]) -> EdgeGeometry {
        let [a, b, c, d] = p.map(DVec2::from);
        EdgeGeometry::Cubic(CubicBez::new(a, b, c, d))
    }

    /// A front, 250 wide: its edge on the right, going up, then a hollow
    /// neckline to the shoulder.
    fn front() -> (Vec<EdgeGeometry>, Vec<EdgeGeometry>) {
        let run = vec![
            line([250.0, 0.0], [250.0, 500.0]),
            cubic([
                [250.0, 500.0],
                [200.0, 500.0],
                [170.0, 540.0],
                [170.0, 590.0],
            ]),
        ];
        let rest = vec![
            line([170.0, 590.0], [50.0, 560.0]),
            cubic([[50.0, 560.0], [60.0, 480.0], [40.0, 400.0], [0.0, 380.0]]),
            line([0.0, 380.0], [0.0, 0.0]),
            line([0.0, 0.0], [250.0, 0.0]),
        ];
        (run, rest)
    }

    fn parts(traced: &[Traced]) -> Vec<(FacingPart, usize)> {
        traced.iter().map(|t| (t.part, t.of)).collect()
    }

    /// How far the inner line's points are from the run.
    fn far(traced: &[Traced], run: &[EdgeGeometry]) -> Vec<f64> {
        let sewn: Vec<DVec2> = run
            .iter()
            .flat_map(|g| (0..=400).map(|k| eval(g, f64::from(k) / 400.0)))
            .collect();
        traced
            .iter()
            .filter(|t| t.part == FacingPart::Inner)
            .flat_map(|t| (0..=40).map(|k| eval(&t.curve, f64::from(k) / 40.0)))
            .map(|p| {
                sewn.windows(2)
                    .map(|w| r3d_geom::fit::distance_to_segment(p, w[0], w[1]))
                    .fold(f64::MAX, f64::min)
            })
            .collect()
    }

    #[test]
    fn a_facing_goes_from_the_hem_to_the_shoulder() {
        use FacingPart::{End, Inner, Sewn, Start};
        let (run, rest) = front();
        let traced = trace(&run, &rest, 60.0, &[], false).unwrap();
        let mut kinds = parts(&traced);
        kinds.dedup();
        assert_eq!(
            kinds,
            [
                (Sewn, 0),
                (Sewn, 1),
                (End, 0),
                (Inner, 1),
                (Inner, 0),
                (Start, 3)
            ]
        );
        for d in far(&traced, &run) {
            assert!((d - 60.0).abs() < 0.5, "{d}");
        }
        // Closed, each edge starting where the one before ends.
        for (a, b) in traced.iter().zip(traced.iter().skip(1).chain(&traced)) {
            assert!(end(&a.curve).distance(b.start()) < 0.05, "{a:?} {b:?}");
        }
    }

    #[test]
    fn a_rounded_corner_tighter_than_the_width_becomes_a_corner() {
        let run = vec![
            line([100.0, 0.0], [260.0, 0.0]),
            cubic([[260.0, 0.0], [282.0, 0.0], [300.0, 18.0], [300.0, 40.0]]),
            line([300.0, 40.0], [300.0, 400.0]),
        ];
        let rest = vec![
            line([300.0, 400.0], [-200.0, 400.0]),
            line([-200.0, 400.0], [-200.0, 0.0]),
            line([-200.0, 0.0], [100.0, 0.0]),
        ];
        // The hem goes on far past the run, level with the line above it.
        assert_eq!(
            trace(&run, &rest, 60.0, &[], false).unwrap_err(),
            Unfit::TooNarrow
        );
        let whole = [vec![rest[2], run[0]], run[1..].to_vec()].concat();
        let traced = trace(&whole, &rest[..2], 60.0, &[], false).unwrap();
        let inner: Vec<_> = traced
            .iter()
            .filter(|t| t.part == FacingPart::Inner)
            .map(|t| t.of)
            .collect();
        assert_eq!(inner, [3, 1, 0], "the round corner's own line is gone");
    }

    #[test]
    fn a_square_neckline_keeps_its_corners() {
        let run = vec![
            line([300.0, 600.0], [300.0, 450.0]),
            line([300.0, 450.0], [100.0, 450.0]),
            line([100.0, 450.0], [100.0, 600.0]),
        ];
        let rest = vec![
            line([100.0, 600.0], [0.0, 580.0]),
            line([0.0, 580.0], [0.0, 0.0]),
            line([0.0, 0.0], [400.0, 0.0]),
            line([400.0, 0.0], [400.0, 580.0]),
            line([400.0, 580.0], [300.0, 600.0]),
        ];
        let traced = trace(&run, &rest, 60.0, &[], false).unwrap();
        let corner = DVec2::new(40.0, 390.0);
        assert!(traced.iter().any(|t| t.start().distance(corner) < 1e-6));
        assert_eq!(
            trace(&run, &rest, 600.0, &[], false).unwrap_err(),
            Unfit::TooNarrow
        );
    }

    proptest! {
        #[test]
        fn the_inner_line_is_parallel(
            bow in -60.0..60.0f64, lean in -60.0..60.0f64, neck in 30.0..90.0f64,
            width in 20.0..90.0f64,
        ) {
            let run = vec![
                cubic([[400.0, 0.0], [400.0 + bow, 160.0], [400.0 - bow, 330.0], [400.0 + lean, 500.0]]),
                cubic([[400.0 + lean, 500.0], [400.0 + lean - neck, 500.0],
                    [300.0 + lean, 540.0], [300.0 + lean, 600.0]]),
            ];
            let rest = vec![
                line([300.0 + lean, 600.0], [0.0, 560.0]),
                line([0.0, 560.0], [0.0, 0.0]),
                line([0.0, 0.0], [400.0, 0.0]),
            ];
            let traced = trace(&run, &rest, width, &[], false).unwrap();
            for d in far(&traced, &run) {
                // No nearer; further only where the line turns a corner.
                prop_assert!(d > width - 0.5 && d < width * 1.5, "{d} for {width}");
            }
            // Drawn again with the same number of curves, the same line.
            let mut count = vec![0; 2];
            for t in traced.iter().filter(|t| t.part == FacingPart::Inner) {
                count[t.of] += 1;
            }
            let again = trace(&run, &rest, width, &count, true).unwrap();
            prop_assert_eq!(parts(&again), parts(&traced));
        }
    }
}
