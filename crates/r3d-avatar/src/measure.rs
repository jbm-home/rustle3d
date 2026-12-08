//! Body measurements taken like a tailor would: stature from the floor, and
//! circumferences as a tape around the torso at a given height (the convex
//! hull of the horizontal section).

use std::collections::HashMap;

use glam::Vec3;
use r3d_geom::{DVec2, polygon};
use serde::{Deserialize, Serialize};

/// Measurements in centimetres.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Measurements {
    pub height_cm: f32,
    pub bust_cm: f32,
    pub waist_cm: f32,
    pub hips_cm: f32,
    /// Height of the waist (the narrowest girth) above the floor.
    pub waist_height_cm: f32,
}

/// Bands of the torso, as fractions of the stature, where the waist
/// (smallest) and hips (largest) girths are searched, in [`SAMPLES`]
/// sections; the hips also in [`HIPS_BELOW`] more sections below theirs,
/// down to 0.40: a baby's hips are lower (0.46), an adult's torso parts
/// into the legs above 0.45.
const WAIST_BAND: (f32, f32) = (0.57, 0.66);
const HIPS_BAND: (f32, f32) = (0.47, 0.56);
const SAMPLES: usize = 20;
const HIPS_BELOW: usize = 15;

/// Torso girth (cm) at height `y`: the tape length around the section
/// loop that surrounds the body's vertical axis (arms and hands are
/// separate loops and are ignored).
pub fn girth_at(positions: &[Vec3], triangles: &[[u32; 3]], y: f32, axis_x: f32) -> Option<f32> {
    torso_hull(positions, triangles, y, axis_x).map(|hull| polygon::perimeter(&hull) as f32 * 100.0)
}

/// The width (m, along x) of the torso's section at height `y` (see
/// [`girth_at`]).
fn width_at(positions: &[Vec3], triangles: &[[u32; 3]], y: f32) -> Option<f32> {
    let hull = torso_hull(positions, triangles, y, 0.0)?;
    let (lo, hi) = hull.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| {
        (lo.min(p.x), hi.max(p.x))
    });
    Some((hi - lo) as f32)
}

/// The convex hull (x, z; m) of the section loop at height `y` that
/// surrounds the body's vertical axis at `axis_x`.
fn torso_hull(
    positions: &[Vec3],
    triangles: &[[u32; 3]],
    y: f32,
    axis_x: f32,
) -> Option<Vec<DVec2>> {
    // Each crossed mesh edge gives one section point; triangles link them.
    let key = |a: u32, b: u32| if a < b { (a, b) } else { (b, a) };
    let mut point: HashMap<(u32, u32), DVec2> = HashMap::new();
    let mut links: HashMap<(u32, u32), Vec<(u32, u32)>> = HashMap::new();
    for t in triangles {
        let mut crossed = Vec::with_capacity(2);
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let (pa, pb) = (positions.get(a as usize)?, positions.get(b as usize)?);
            if (pa.y > y) != (pb.y > y) {
                let s = (y - pa.y) / (pb.y - pa.y);
                let p = pa.lerp(*pb, s);
                let k = key(a, b);
                point.insert(k, DVec2::new(p.x as f64, p.z as f64));
                crossed.push(k);
            }
        }
        if let [k1, k2] = crossed[..] {
            links.entry(k1).or_default().push(k2);
            links.entry(k2).or_default().push(k1);
        }
    }
    // Walk connected components into loops of points.
    let mut seen = std::collections::HashSet::new();
    let mut best: Option<(f64, Vec<DVec2>)> = None;
    for start in links.keys() {
        if seen.contains(start) {
            continue;
        }
        let mut stack = vec![*start];
        let mut pts = Vec::new();
        while let Some(k) = stack.pop() {
            if !seen.insert(k) {
                continue;
            }
            if let Some(p) = point.get(&k) {
                pts.push(*p);
            }
            stack.extend(links.get(&k).into_iter().flatten().copied());
        }
        if pts.len() < 3 {
            continue;
        }
        let cx = pts.iter().map(|p| p.x).sum::<f64>() / pts.len() as f64;
        let hull = polygon::convex_hull(&pts);
        // The torso loop is the one around the vertical axis.
        let inside = polygon::contains(&hull, DVec2::new(axis_x as f64, centroid_z(&hull)));
        if inside {
            let distance = (cx - axis_x as f64).abs();
            if best.as_ref().is_none_or(|(d, _)| distance < *d) {
                best = Some((distance, hull));
            }
        }
    }
    best.map(|(_, hull)| hull)
}

fn centroid_z(hull: &[DVec2]) -> f64 {
    hull.iter().map(|p| p.y).sum::<f64>() / hull.len().max(1) as f64
}

fn extreme_girth(
    positions: &[Vec3],
    triangles: &[[u32; 3]],
    height: f32,
    band: (f32, f32),
    below: usize,
    largest: bool,
) -> (f32, f32) {
    // (girth, height) of the extreme section.
    let girths = (0..SAMPLES + below).filter_map(|k| {
        let i = k as f32 - below as f32;
        let y = (band.0 + (band.1 - band.0) * i / (SAMPLES - 1) as f32) * height;
        girth_at(positions, triangles, y, 0.0).map(|g| (g, y))
    });
    if largest {
        girths.fold((0.0, 0.0), |a, b| if b.0 > a.0 { b } else { a })
    } else {
        girths.fold((f32::MAX, 0.0), |a, b| if b.0 < a.0 { b } else { a })
    }
}

/// Heights above the floor (m) that lower garments are drafted and
/// placed from (the waist's is in [`Measurements`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Heights {
    /// The hips: the largest girth.
    pub hips: f32,
    /// The crotch: where the torso parts into the legs. `None` if the legs
    /// are not apart below the hips.
    pub crotch: Option<f32>,
}

/// Where the legs part: below it, no section loop goes around the body's
/// vertical axis. Searched between this fraction of the stature (the
/// thighs) and the hips.
const THIGHS: f32 = 0.35;

/// Find the hips and the crotch of a body (positions in metres, feet at
/// y = 0).
pub fn heights(positions: &[Vec3], triangles: &[[u32; 3]]) -> Heights {
    let height = positions.iter().map(|p| p.y).fold(0.0, f32::max);
    let hips = extreme_girth(positions, triangles, height, HIPS_BAND, HIPS_BELOW, true).1;
    let torso = |y: f32| girth_at(positions, triangles, y, 0.0).is_some();
    let (mut apart, mut joined) = (THIGHS * height, hips);
    let crotch = (!torso(apart) && torso(joined)).then(|| {
        // Bisection to 0.1 mm.
        while joined - apart > 1e-4 {
            let mid = (apart + joined) / 2.0;
            if torso(mid) {
                joined = mid;
            } else {
                apart = mid;
            }
        }
        joined
    });
    Heights { hips, crotch }
}

/// Anatomical reference points of the mesh, found once on the base body;
/// morph targets move them along with the body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Landmarks {
    /// The bust apex (most forward point of the chest) on each side.
    pub bust: [u32; 2],
}

/// Where the underbust is searched below the bust apex, as fractions of
/// the stature, in steps of [`FOLD_STEP`].
const FOLD_SEARCH: f32 = 0.06;
const FOLD_STEP: f32 = 0.0025;

/// The height (m) under the breast at `apex_y`: going down from the apex,
/// the girth drops fast under the breast, then slowly down to the waist;
/// the fold is where it first drops less than half as fast as it did at
/// its fastest (interpolated between sections, so that it moves smoothly
/// with the body). Our own method.
pub fn fold_height(positions: &[Vec3], triangles: &[[u32; 3]], apex_y: f32, height: f32) -> f32 {
    let steps = (FOLD_SEARCH / FOLD_STEP).round() as usize;
    let girths: Vec<(f32, f32)> = (0..=steps)
        .map_while(|i| {
            let y = apex_y - FOLD_STEP * height * i as f32;
            Some((girth_at(positions, triangles, y, 0.0)?, y))
        })
        .collect();
    // Each drop between two sections, at the height between them.
    let drops: Vec<(f32, f32)> = girths
        .windows(2)
        .map(|w| (w[0].0 - w[1].0, (w[0].1 + w[1].1) / 2.0))
        .collect();
    let Some((steepest, fastest)) = drops
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.0.total_cmp(&b.1.0))
        .map(|(i, d)| (i, d.0))
    else {
        return apex_y;
    };
    let half = fastest / 2.0;
    drops
        .windows(2)
        .skip(steepest)
        .find(|w| w[1].0 < half)
        .map(|w| {
            let ((d0, y0), (d1, y1)) = (w[0], w[1]);
            let t = if d0 > d1 {
                (d0 - half) / (d0 - d1)
            } else {
                0.0
            };
            y0 + (y1 - y0) * t
        })
        .or(drops.last().map(|d| d.1))
        .unwrap_or(apex_y)
}

impl Landmarks {
    /// Locate the landmarks on a neutral body (metres, feet at y = 0).
    /// The bust apex is searched from 0.69 of the stature up: from 0.64,
    /// the belly of the women's M body, as far forward as its bust, was
    /// taken for it on an imported copy of it, and its bust measured 75 cm
    /// for 90.
    pub fn find(positions: &[Vec3]) -> Self {
        let height = positions.iter().map(|p| p.y).fold(0.0, f32::max);
        let apex = |side: f32| {
            positions
                .iter()
                .enumerate()
                .filter(|(_, p)| {
                    p.x * side > 0.02
                        && p.x * side < 0.15
                        && p.y > 0.69 * height
                        && p.y < 0.78 * height
                })
                .max_by(|(_, a), (_, b)| a.z.total_cmp(&b.z))
                .map_or(0, |(i, _)| i as u32)
        };
        Self {
            bust: [apex(1.0), apex(-1.0)],
        }
    }
}

/// A section this much smaller than the one just above it marks where
/// the arms parted from the torso.
const ARMS_DROP: f32 = 0.15;
/// A section narrower than this fraction of the one just above, when its
/// girth dropped ([`ARMS_DROP`]), left the arms: a baby's narrows to 0.61
/// of its width there, under large breasts (cup target at 2) a woman's
/// to 0.72.
const ARMS_NARROW: f32 = 0.66;
/// How far below the bust apex the arms are looked for, as a fraction of
/// the stature, in steps of [`ARMS_STEP`].
const ARMS_SEARCH: f32 = 0.05;
const ARMS_STEP: f32 = 0.005;

/// The bust girth (cm) at the apex height `y`. On a baby the apexes are
/// level with the armpits: the section there takes the arms in, and the
/// chest is measured just below them, where the section first drops
/// ([`ARMS_DROP`]) and narrows ([`ARMS_NARROW`]): the arms left it.
/// Under large breasts the section drops as much, but stays wider.
fn bust_girth(positions: &[Vec3], triangles: &[[u32; 3]], y: f32, height: f32) -> f32 {
    let at = |y: f32| girth_at(positions, triangles, y, 0.0);
    let wide = |y: f32| width_at(positions, triangles, y).unwrap_or_default();
    let mut above = (at(y).unwrap_or_default(), wide(y));
    let steps = (ARMS_SEARCH / ARMS_STEP).round() as usize;
    for k in 1..=steps {
        let below = y - ARMS_STEP * k as f32 * height;
        let Some(g) = at(below) else {
            break;
        };
        let w = wide(below);
        if g < (1.0 - ARMS_DROP) * above.0 && w < ARMS_NARROW * above.1 {
            return g;
        }
        above = (g, w);
    }
    at(y).unwrap_or_default()
}

/// Measure a body (positions in metres, feet at y = 0). The bust is taken
/// over the bust apex, like a tailor's tape.
pub fn measure(positions: &[Vec3], triangles: &[[u32; 3]], landmarks: &Landmarks) -> Measurements {
    let height = positions.iter().map(|p| p.y).fold(0.0, f32::max);
    let bust_y = landmarks
        .bust
        .iter()
        .filter_map(|i| positions.get(*i as usize))
        .map(|p| p.y)
        .sum::<f32>()
        / 2.0;
    let waist = extreme_girth(positions, triangles, height, WAIST_BAND, 0, false);
    Measurements {
        height_cm: height * 100.0,
        bust_cm: bust_girth(positions, triangles, bust_y, height),
        waist_cm: waist.0,
        hips_cm: extreme_girth(positions, triangles, height, HIPS_BAND, HIPS_BELOW, true).0,
        waist_height_cm: waist.1 * 100.0,
    }
}
