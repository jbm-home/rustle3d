//! A bustier (spec 82): seven pieces with princess seams, or five with a
//! dart under each breast, each unfolded from the strips of the avatar's
//! torso it covers, so that the two sides of a seam have the length of the
//! line they share on the body; and a band around each arm if asked.

use glam::DVec3;
use r3d_avatar::fit::Fit as BodyFit;
use r3d_avatar::torso::{Line, Torso};
use r3d_core::{Around, Bodice, Body, EdgeId, NeckShape, Neckline, Shaping};
use r3d_geom::DVec2;

use super::{Draft, Piece, Sizes, avatar_of, mm, p};
use crate::commands::{BoneAdd, SeamSideSpec};
use crate::drape::strap::out_of_arm;
use crate::error::CommandError;
use crate::fit::tape_out;
use crate::spec::CommandSpec;

/// How high the cups reach over the bust's apex, how high the middle of
/// the front does, and how far under the armpits the sides stay (m):
/// higher, a walking arm presses their top edge down.
const CUP_UP: f64 = 0.065;
const DIP_UP: f64 = 0.025;
const UNDER_ARM: f64 = 0.075;
/// How much lower than the sides the back's middle is (m).
const BACK_DOWN: f64 = 0.02;
/// How wide the bands around the arms are, and how much longer than a tape
/// over the arm (mm).
const BAND_MM: f64 = 70.0;
const BAND_EASE_MM: f64 = 45.0;
/// Rows a strip is unfolded in, between two of its knots.
const ROWS: usize = 6;
/// Samples across a strip's width.
const ACROSS: usize = 12;

/// A line down the bodice: at each of [`Strip`]'s knots from the hem up,
/// its height and where it crosses (m).
struct Seam([(f64, Line); KNOTS]);

/// The hem, the waist, under the breasts, the apex and the top.
const KNOTS: usize = 5;
/// The apex's knot: a dart's point.
const APEX: usize = 3;
/// How much a front with darts is taken in at its cups' top (mm): cut as
/// the body is, with no seam up to it, it came away from it in a walk.
const GRIP_MM: f64 = 4.0;
/// How far inside the outline a line across a piece ends (mm).
const LINE_IN_MM: f64 = 1.0;

impl Seam {
    /// Height and share of the half section `row` rows up.
    fn at(&self, torso: &Torso, row: usize) -> Option<(f64, f64)> {
        let (k, t) = (row / ROWS, (row % ROWS) as f64 / ROWS as f64);
        let (y0, l0) = *self.0.get(k)?;
        let (y1, l1) = self.0.get(k + 1).copied().unwrap_or((y0, l0));
        let y = y0 + (y1 - y0) * t;
        let line = match (l0, l1) {
            (Line::Front(a), Line::Front(b)) => Line::Front(a + (b - a) * t),
            (Line::Back(a), Line::Back(b)) => Line::Back(a + (b - a) * t),
            _ => l0,
        };
        Some((y, torso.share(y, line)?))
    }
}

/// How much wider or narrower than the body the cloth is cut at a height.
struct Fit {
    waist: (f64, f64),
    bust: (f64, f64),
}

impl Fit {
    fn at(&self, y: f64) -> f64 {
        let t = ((y - self.waist.0) / (self.bust.0 - self.waist.0)).clamp(0.0, 1.0);
        self.waist.1 + (self.bust.1 - self.waist.1) * t
    }
}

/// The two sides (mm) of the strip of the torso between two seams, row by
/// row from the hem.
struct Strip {
    left: Vec<DVec2>,
    right: Vec<DVec2>,
}

/// One row on the body: its ends and its length along the body (m).
struct Row {
    ends: [DVec3; 2],
    width: f64,
}

fn rows(torso: &Torso, fit: &Fit, a: &Seam, b: &Seam) -> Option<Vec<Row>> {
    (0..=(KNOTS - 1) * ROWS)
        .map(|row| {
            let ((ya, sa), (yb, sb)) = (a.at(torso, row)?, b.at(torso, row)?);
            let points = (0..=ACROSS)
                .map(|i| {
                    let t = i as f64 / ACROSS as f64;
                    torso.at(ya + (yb - ya) * t, sa + (sb - sa) * t)
                })
                .collect::<Option<Vec<_>>>()?;
            let length: f64 = points.windows(2).map(|w| w[0].distance(w[1])).sum();
            Some(Row {
                ends: [*points.first()?, *points.last()?],
                width: length * fit.at((ya + yb) / 2.0),
            })
        })
        .collect()
}

/// The third corner of a triangle on `from`–`to`, `a` from `from` and `b`
/// from `to`, on the left of the way from one to the other.
fn corner(from: DVec2, to: DVec2, a: f64, b: f64) -> DVec2 {
    let way = to - from;
    let l = way.length().max(1e-9);
    let along = (a * a - b * b + l * l) / (2.0 * l);
    let up = (a * a - along * along).max(0.0).sqrt();
    from + way / l * along + way.perp() / l * up
}

impl Strip {
    /// The strip laid flat: every row and both sides keep their lengths.
    fn unfold(rows: &[Row]) -> Strip {
        let first = rows.first().map_or(0.0, |r| r.width);
        let (mut left, mut right) = (vec![DVec2::ZERO], vec![p(first, 0.0)]);
        for w in rows.windows(2) {
            let [low, high] = w else { continue };
            let (Some(&a), Some(&b)) = (left.last(), right.last()) else {
                continue;
            };
            let chord = |r: &Row| r.ends[0].distance(r.ends[1]);
            let across = (low.width + high.width) / (chord(low) + chord(high)).max(1e-9);
            let diagonal = low.ends[0].distance(high.ends[1]) * across;
            let b1 = corner(a, b, diagonal, low.ends[1].distance(high.ends[1]));
            let a1 = corner(a, b1, low.ends[0].distance(high.ends[0]), high.width);
            left.push(a1);
            right.push(b1);
        }
        let mut strip = Strip { left, right };
        strip.straighten();
        strip
    }

    /// Turn it so that its middle goes straight up, and to mm.
    fn straighten(&mut self) {
        let middle = |k: Option<(&DVec2, &DVec2)>| k.map_or(DVec2::ZERO, |(a, b)| (*a + *b) / 2.0);
        let low = middle(self.left.first().zip(self.right.first()));
        let high = middle(self.left.last().zip(self.right.last()));
        let up = (high - low).normalize_or(DVec2::Y);
        for q in self.left.iter_mut().chain(&mut self.right) {
            let v = *q - low;
            *q = p(v.dot(-up.perp()), v.dot(up)) * 1000.0;
        }
    }

    /// The front's middle piece: `rows` are its left half's. Its middle is
    /// straight, its side keeps its length.
    fn whole(rows: &[Row]) -> Strip {
        let mut y = 0.0;
        let mut right: Vec<DVec2> = Vec::new();
        for (i, row) in rows.iter().enumerate() {
            if let Some(below) = i.checked_sub(1).and_then(|j| rows.get(j)) {
                let (l, out) = (below.ends[1].distance(row.ends[1]), row.width - below.width);
                y += (l * l - out * out).max(0.0).sqrt();
            }
            right.push(p(row.width, y) * 1000.0);
        }
        Strip {
            left: right.iter().map(|q| p(-q.x, q.y)).collect(),
            right,
        }
    }
}

type Vertex = (DVec2, Option<[DVec2; 2]>);

/// A side's knots, each with the curve to the next one: through the rows,
/// tangent to them at the knots.
fn side(points: &[DVec2]) -> Vec<Vertex> {
    let tangent = |i: usize| {
        let near = |j: usize| points.get(j).copied();
        let (a, b) = (near(i.saturating_sub(1)), near(i + 1).or(near(i)));
        a.zip(b)
            .map_or(DVec2::Y, |(a, b)| (b - a).normalize_or(DVec2::Y))
    };
    (0..KNOTS)
        .filter_map(|k| {
            let i = k * ROWS;
            let at = *points.get(i)?;
            let curve = points.get(i..=i + ROWS).map(|part| {
                let third = part.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>() / 3.0;
                let end = part.last().copied().unwrap_or(at);
                [at + tangent(i) * third, end - tangent(i + ROWS) * third]
            });
            Some((at, curve))
        })
        .collect()
}

/// The outline of a strip, counter-clockwise from the hem's left end:
/// `top` goes from the right side's top to the left one's (none:
/// straight).
fn outline(strip: &Strip, top: &[Vertex]) -> Vec<Vertex> {
    let (left, mut right) = (side(&strip.left), side(&strip.right));
    let mut out: Vec<Vertex> = left.first().map(|(q, _)| (*q, None)).into_iter().collect();
    if let (Some(last), Some((_, curve))) = (right.last_mut(), top.first()) {
        last.1 = *curve;
    }
    out.append(&mut right);
    out.extend(top.iter().skip(1));
    out.extend(down(&left));
    out
}

/// The way down a side from its last knot, the first one left out: each
/// knot's curve is the one that came up to it.
fn down(side: &[Vertex]) -> impl Iterator<Item = Vertex> {
    side.windows(2).rev().filter_map(|pair| match pair {
        [(_, curve), (above, _)] => Some((*above, curve.map(|[a, b]| [b, a]))),
        _ => None,
    })
}

/// The outline of a front in one piece, counter-clockwise from the right
/// end of its middle's hem: up the right dart to the apex and down again,
/// up the side, along the top (`top` from the right peak to the left one)
/// and the same mirrored. `flank` is turned about the apex until the two
/// strips meet at the peak too, and a little more so that the top edge
/// grips: what then opens under the apex is the dart. `banded`: with a point where a band's stretch ends.
fn darted(centre: &Strip, flank: &Strip, top: &[Vertex], banded: bool) -> Option<Vec<Vertex>> {
    let apex = APEX * ROWS;
    let (pivot, from) = (*centre.right.get(apex)?, *flank.left.get(apex)?);
    let to_peak = *centre.right.last()? - pivot;
    let tighter = (GRIP_MM / to_peak.length().max(1e-9)).atan();
    let turn = DVec2::from_angle((*flank.left.last()? - from).angle_to(to_peak) + tighter);
    let turned = |side: &[DVec2]| -> Vec<DVec2> {
        let way = |q: &DVec2| pivot + turn.rotate(*q - from);
        side.iter().map(way).collect()
    };
    let (inner, outer) = (side(&centre.right), side(&turned(&flank.left)));
    let mut half: Vec<Vertex> = inner.get(..APEX)?.to_vec();
    half.extend(down(outer.get(..=APEX)?));
    half.push((outer.first()?.0, None));
    let mut flank = side(&turned(&flank.right));
    flank.last_mut()?.1 = None;
    half.append(&mut flank);
    let peak = top.first()?.0;
    if banded {
        half.push((band_end(peak, half.last()?.0), None));
    }
    // The left half: the right one walked back, the curve of each vertex
    // the one that came to it.
    let mut whole = half.clone();
    half.push((peak, None));
    whole.extend_from_slice(top);
    let flip = |q: DVec2| p(-q.x, q.y);
    whole.extend(down(&half).map(|(q, curve)| (flip(q), curve.map(|c| c.map(flip)))));
    whole.push((flip(half.first()?.0), None));
    Some(whole)
}

/// Where the stretch of the top edge a band is sewn to ends, from `seam`
/// towards `far`: `BAND_MM` along, or most of a shorter edge.
fn band_end(seam: DVec2, far: DVec2) -> DVec2 {
    let long = seam.distance(far).max(1e-9);
    seam.lerp(far, (BAND_MM / long).min(0.9))
}

/// The front's two sides, the left one first (drawn on the right): the
/// piece, its side seam's edges and the edge a band is sewn to.
type FrontSide<'a> = (&'a Piece, Vec<usize>, usize);

pub(super) fn bustier(
    d: &mut Draft,
    s: &Sizes,
    body: &Body,
    neckline: Option<Neckline>,
    bodice: Bodice,
) -> Result<(), CommandError> {
    let chest = mm("chest_cm", s.chest_cm)? / 1000.0;
    let waist = mm("waist_cm", s.waist_cm)? / 1000.0;
    let below = s.length_cm.unwrap_or_default().max(0.0) / 100.0;
    let ease = s.ease_cm.unwrap_or_default() / 100.0;
    let missing = || CommandError::internal("the body's torso was not found");
    let avatar = avatar_of(d.tx.project());
    let fitted = crate::queries::fitted(body, &avatar.measures)?;
    let torso =
        Torso::new(crate::queries::body_model()?, &fitted, below, CUP_UP).ok_or_else(missing)?;
    let t = &torso;
    let share = |y: f64, girth: f64| t.girth(y).map(|on| (y, (girth + ease) / on));
    let fit = Fit {
        waist: share(t.waist_y, waist).ok_or_else(missing)?,
        bust: share(t.apex_y, chest).ok_or_else(missing)?,
    };
    let side_top = t.armpit_y - UNDER_ARM;
    let x = t.apex_x;
    // On the sides and the back, nothing to follow between the waist and
    // the top.
    let hem = t.waist_y - below;
    let bust = |top: f64| [hem, t.waist_y, t.fold_y, t.apex_y, top];
    let plain = |top: f64| {
        let up = |k: f64| t.waist_y + (top - t.waist_y) * k / 3.0;
        [hem, t.waist_y, up(1.0), up(2.0), top]
    };
    let seam = |lines: [Line; KNOTS], ys: [f64; KNOTS]| {
        let mut at = [(0.0, Line::Side); KNOTS];
        for (slot, (y, line)) in at.iter_mut().zip(ys.into_iter().zip(lines)) {
            *slot = (y, line);
        }
        Seam(at)
    };
    let cup_top = t.apex_y + CUP_UP;
    let middle = seam([Line::CentreFront; KNOTS], bust(cup_top));
    let front = seam(
        [0.9, 0.7, 0.85, 1.0, 1.05].map(|k| Line::Front(k * x)),
        bust(cup_top),
    );
    let flank = seam([Line::Side; KNOTS], plain(side_top));
    let back_seam = seam(
        [0.75, 0.55, 0.65, 0.75, 0.8].map(|k| Line::Back(k * x)),
        plain(side_top - BACK_DOWN / 2.0),
    );
    let spine = seam([Line::CentreBack; KNOTS], plain(side_top - BACK_DOWN));

    let half = rows(t, &fit, &middle, &front).ok_or_else(missing)?;
    let centre_strip = Strip::whole(&half);
    let peak = centre_strip.right.last().copied().unwrap_or_default();
    let dip = p(0.0, peak.y - (CUP_UP - DIP_UP) * 1000.0);
    // Each cup's top leaves its peak almost level, then falls to the
    // middle.
    let arch = [p(0.6 * peak.x, peak.y + 4.0), p(0.2 * peak.x, dip.y + 14.0)];
    let [c1, c2] = arch;
    let flip = |q: DVec2| p(-q.x, q.y);
    let top = match neckline.map_or(NeckShape::Sweetheart, |n| n.shape) {
        NeckShape::Straight => vec![(peak, None)],
        _ => vec![(peak, Some(arch)), (dip, Some([flip(c2), flip(c1)]))],
    };
    // A piece's edges: 0 hem, then up the right side, the top and down the
    // left side. A seam and its bone go the whole way from the hem to the
    // top.
    let up: Vec<usize> = (1..KNOTS).collect();
    let down = |tops: usize| -> Vec<usize> { (KNOTS + tops..2 * KNOTS + tops - 1).collect() };
    let darts = bodice.shaping == Shaping::Darts;
    let banded = bodice.off_shoulder;
    let front_piece = if darts {
        let flank = Strip::unfold(&rows(t, &fit, &front, &flank).ok_or_else(missing)?);
        darted(&centre_strip, &flank, &top, banded).ok_or_else(missing)?
    } else {
        outline(&centre_strip, &top)
    };
    let centre = d.panel("Front", &front_piece)?;
    d.place(&centre, Around::Body, 0.0, cup_top * 100.0)?;

    // The left half's other pieces from the front to the back, each with a
    // mirror copy on the right. `banded`: the top's left end takes a band.
    let mut pair =
        |name: &str, a: &Seam, b: &Seam, banded: bool| -> Result<[Piece; 2], CommandError> {
            let rows = rows(t, &fit, a, b).ok_or_else(missing)?;
            let strip = Strip::unfold(&rows);
            // The piece's angle: its waist's.
            let angle = rows.get(ROWS).map_or(0.0, |r| {
                let q = (r.ends[0] + r.ends[1]) / 2.0;
                q.x.atan2(q.z).to_degrees()
            });
            let top_cm = rows
                .last()
                .map_or(0.0, |r| r.ends[0].y.max(r.ends[1].y) * 100.0);
            let top = match (strip.left.last(), strip.right.last()) {
                (Some(l), Some(r)) if banded => vec![(*r, None), (band_end(*l, *r), None)],
                _ => Vec::new(),
            };
            let left = d.panel(&format!("{name} left"), &outline(&strip, &top))?;
            let right = d.mirror(&left, &format!("{name} right"))?;
            d.place(&left, Around::Body, angle, top_cm)?;
            d.place(&right, Around::Body, 360.0 - angle, top_cm)?;
            Ok([left, right])
        };
    let side_front = if darts {
        None
    } else {
        Some(pair("Side front", &front, &flank, banded)?)
    };
    let side_back = &pair("Side back", &flank, &back_seam, false)?;
    let back = &pair("Back", &back_seam, &spine, banded)?;
    // The top edges of a piece that takes a band, and the band's.
    let tops = 1 + usize::from(banded);
    let band_edge = KNOTS + tops - 1;
    let front_sides: [FrontSide; 2] = if let Some([left, right]) = &side_front {
        for (side, on_centre) in [(left, up.clone()), (right, down(top.len()))] {
            d.seam_with_bone((&centre, &on_centre), (side, &down(tops)))?;
        }
        [left, right].map(|piece| (piece, up.clone(), band_edge))
    } else {
        // No seam crosses the bust: a bone up the middle keeps the cloth
        // from folding under it, an interfacing the cups' top from falling
        // forward.
        d.interface(centre.id)?;
        let low = centre_strip.right.first().map_or(0.0, |q| q.y);
        let high = top.last().map_or(0.0, |(q, _)| q.y);
        let line = d.line(
            &centre,
            p(0.0, low + LINE_IN_MM),
            &[(p(0.0, high - LINE_IN_MM), None)],
        )?;
        d.bone(SeamSideSpec {
            line: Some(line),
            ..SeamSideSpec::default()
        })?;
        // Up a dart, down it, the hem, up the side, along the top to the
        // peak; past the neckline, the same back.
        let run = |from: usize, n: usize| -> Vec<usize> { (from..from + n).collect() };
        let side = 2 * APEX + 1;
        let peak = side + KNOTS - 1 + tops;
        let left = peak + top.len();
        let hem = left + tops + KNOTS - 1;
        for dart in [0, hem + 1] {
            d.seam_with_bone(
                (&centre, &run(dart, APEX)),
                (&centre, &run(dart + APEX, APEX)),
            )?;
        }
        [
            (&centre, run(side, KNOTS - 1), peak - 1),
            (&centre, run(left + tops, KNOTS - 1), left),
        ]
    };
    for ((front, side, _), (side_back, back)) in front_sides.iter().zip(side_back.iter().zip(back))
    {
        d.seam_with_bone((front, side), (side_back, &down(1)))?;
        d.seam_with_bone((side_back, &up), (back, &down(tops)))?;
        let edge = d.run(back, &up)?;
        d.bone(edge)?;
    }
    if banded {
        let long = band_length(t, &fitted, &front, &back_seam).ok_or_else(missing)?;
        let arms = [
            ("Band left", Around::LeftArm),
            ("Band right", Around::RightArm),
        ];
        for ((name, around), ((front, _, edge), back)) in
            arms.into_iter().zip(front_sides.iter().zip(back))
        {
            let ends = [front.edge(*edge)?, back.edge(band_edge)?];
            d.arm_band(name, around, ends, long, t.armpit_y * 100.0)?;
        }
    }
    let [left, right] = back;
    let (a, b) = (d.run(left, &up)?, d.run(right, &up)?);
    d.zip(
        a,
        SeamSideSpec {
            reversed: Some(true),
            ..b
        },
    )
}

/// The length (mm) of the band over the left arm, from the middle of what
/// it is sewn to on the front to the back's.
fn band_length(t: &Torso, fit: &BodyFit, front: &Seam, back: &Seam) -> Option<f64> {
    let top = KNOTS - 1;
    let end = |seam: &Seam, way: f64| {
        let (y, share) = seam.at(t, top * ROWS)?;
        let around = way * BAND_MM / 2000.0 / (t.girth(y)? / 2.0);
        Some(t.at(y, share + around)?.as_vec3())
    };
    let ends = [end(front, 1.0)?, end(back, 1.0)?];
    let model = crate::queries::body_model().ok()?;
    let body = r3d_avatar::fit::fitted_body(model, fit);
    let up = out_of_arm(Around::LeftArm)?;
    let tape = tape_out(Some((&body.positions, model.triangles())), ends, up);
    Some(f64::from(tape.on_body) * 1000.0 + BAND_EASE_MM)
}

impl Draft<'_, '_> {
    /// A band around an arm, sewn by its ends to a front's and a back's
    /// edge, as wide as they are.
    fn arm_band(
        &mut self,
        name: &str,
        around: Around,
        ends: [EdgeId; 2],
        long: f64,
        top_cm: f64,
    ) -> Result<(), CommandError> {
        let project = self.tx.project();
        let [f, b] = ends.map(|e| project.edge_length(e).unwrap_or_default() / 2.0);
        let band = self.panel(
            name,
            &[
                (p(-f, 0.0), None),
                (p(f, 0.0), None),
                (p(b, long), None),
                (p(-b, long), None),
            ],
        )?;
        self.place(&band, around, 0.0, top_cm)?;
        let [front, back] = ends;
        self.sew(front, band.edge(0)?)?;
        self.sew(back, band.edge(2)?)
    }

    /// Two runs of edges sewn together, both seen from outside side by
    /// side, with a bone along the seam.
    fn seam_with_bone(
        &mut self,
        (a, on_a): (&Piece, &[usize]),
        (b, on_b): (&Piece, &[usize]),
    ) -> Result<(), CommandError> {
        let (a, b) = (self.run(a, on_a)?, self.run(b, on_b)?);
        self.sew_sides(
            a.clone(),
            SeamSideSpec {
                reversed: Some(true),
                ..b
            },
        )?;
        self.bone(a)
    }

    fn bone(&mut self, side: SeamSideSpec) -> Result<(), CommandError> {
        let out = BoneAdd {
            side,
            material: None,
            end_mm: None,
        }
        .apply(self.tx)?;
        self.created.extend(out.created);
        Ok(())
    }
}
