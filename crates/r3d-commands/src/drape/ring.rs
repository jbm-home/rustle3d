//! Pieces around the neck and the head (spec 80): each part has its own
//! axis, and the pieces side by side around it start as one ring, as wide
//! as they are together.
//!
//! Around the body's axis, a choker's reach took in the shoulders and its
//! ends started up to 29 cm apart; its seam then closed across the neck
//! instead of around it, and the band fell to the floor.

use glam::{DVec2, Vec2, Vec3};
use r3d_geom::polygon;

use super::{DEFAULT_HEIGHT_M, SECTION_SAMPLES, SECTION_STEP, Section, largest};

/// A ring starts at least this far from the skin (m).
const CLEARANCE_M: f32 = 0.002;
/// The widest ring looked for, past the section it goes around (m).
const WIDEST_M: f32 = 1.0;
/// Height between two levels of a ring (m).
const LEVEL_M: f32 = 0.005;
/// Pieces shorter together than this part of the section they are on do
/// not go round: they start at their own offset.
const GOES_ROUND: f32 = 0.5;
/// A ring too short to go round where it is placed starts up to this much
/// higher, where the part is thinner (m): the base of the neck spreads
/// into the shoulders.
const HIGHER_M: f32 = 0.06;
/// On a dome, a level rises at least this part of the cloth's length.
const LEAST_RISE: f32 = 0.1;
/// Body points farther than this from the neck's axis are the shoulders
/// or the jaw, on an adult (m).
const NECK_REACH_M: f32 = 0.09;
/// The same around the head's axis: more than any head and its hair.
const HEAD_REACH_M: f32 = 0.35;
/// How far a hat leans back (rad): higher on the forehead than behind.
const HAT_TILT: f32 = 0.16;
/// Without an avatar: where the neck and the head are (fractions of the
/// stature) and how far they reach (m).
const DEFAULT_NECK: (f32, f32) = (0.86, 0.055);
const DEFAULT_HEAD: (f32, f32) = (0.95, 0.09);

/// A body as it stands (m), as far as its neck and its head go.
pub struct Upright<'a> {
    pub positions: &'a [Vec3],
    pub triangles: &'a [[u32; 3]],
    /// The joints at the roots of the neck and of the head.
    pub neck: Vec3,
    pub head: Vec3,
}

impl Upright<'_> {
    pub fn height(&self) -> f32 {
        self.positions.iter().map(|p| p.y).fold(0.0, f32::max)
    }
}

/// A part of the body with an axis of its own, and what reaches how far
/// from it.
pub struct Axis {
    /// A point of it (m); the head's middle.
    pub at: Vec3,
    up: Vec3,
    /// The front, square to `up`.
    front: Vec3,
    /// The body's triangles near it.
    skin: Vec<[Vec3; 3]>,
    /// Points farther than this are another part of the body (m).
    reach: f32,
    /// Its reach without a body.
    default: f32,
}

impl Axis {
    pub fn neck(body: Option<&Upright>) -> Self {
        match body {
            Some(b) => {
                let scale = b.height() / DEFAULT_HEIGHT_M;
                Self::new(b.neck, b.head - b.neck, Some(b), NECK_REACH_M * scale)
            }
            None => Self::without_body(DEFAULT_NECK, Vec3::Y),
        }
    }

    pub fn head(body: Option<&Upright>) -> Self {
        let up = Vec3::new(0.0, HAT_TILT.cos(), -HAT_TILT.sin());
        let Some(b) = body else {
            return Self::without_body(DEFAULT_HEAD, up);
        };
        // The middle of the skull: of what is above half-way from the
        // head's joint to the crown.
        let half = (b.head.y + b.height()) / 2.0;
        let (lo, hi) = b
            .positions
            .iter()
            .filter(|p| p.y > half)
            .fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| {
                (lo.min(*p), hi.max(*p))
            });
        let at = Vec3::new((lo.x + hi.x) / 2.0, half, (lo.z + hi.z) / 2.0);
        Self::new(at, up, Some(b), HEAD_REACH_M)
    }

    fn without_body((at, reach): (f32, f32), up: Vec3) -> Self {
        let mut axis = Self::new(Vec3::Y * at * DEFAULT_HEIGHT_M, up, None, 0.0);
        axis.default = reach;
        axis
    }

    fn new(at: Vec3, up: Vec3, body: Option<&Upright>, reach: f32) -> Self {
        let up = up.normalize_or(Vec3::Y);
        let mut axis = Self {
            at,
            up,
            front: Vec3::Z.reject_from_normalized(up).normalize_or(Vec3::Z),
            skin: Vec::new(),
            reach,
            default: 0.0,
        };
        if let Some(body) = body {
            axis.skin = body
                .triangles
                .iter()
                .filter_map(|t| {
                    let [a, b, c] = t.map(|i| body.positions.get(i as usize).copied());
                    Some([a?, b?, c?])
                })
                .filter(|t| t.iter().any(|p| axis.off(*p) < reach))
                .collect();
        }
        axis
    }

    /// The tape around the part at the axis's point at height `y` (m).
    pub fn girth(&self, y: f32) -> f32 {
        Section::new(self.section(self.point(y))).perimeter()
    }

    /// How far `p` is from the axis (m).
    fn off(&self, p: Vec3) -> f32 {
        (p - self.at).reject_from_normalized(self.up).length()
    }

    /// The point of the axis at height `y` (m).
    fn point(&self, y: f32) -> Vec3 {
        self.at + self.up * ((y - self.at.y) / self.up.y.max(0.1))
    }

    /// Where a point of a section around `centre` is, `p` being across and
    /// to the front of it.
    fn placed(&self, centre: Vec3, p: Vec2) -> Vec3 {
        centre + self.up.cross(self.front) * p.x + self.front * p.y
    }

    /// How far a tape around the part, square to its axis at `centre`, is
    /// from the axis in each direction (m); 0 all round past its end.
    fn section(&self, centre: Vec3) -> [f32; SECTION_SAMPLES] {
        if self.skin.is_empty() {
            return [self.default; SECTION_SAMPLES];
        }
        let side = self.up.cross(self.front);
        let mut points: Vec<DVec2> = Vec::new();
        for t in &self.skin {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                let (da, db) = ((a - centre).dot(self.up), (b - centre).dot(self.up));
                if (da > 0.0) != (db > 0.0) {
                    let p = a.lerp(b, da / (da - db)) - centre;
                    let q = Vec2::new(p.dot(side), p.dot(self.front));
                    points.push(q.clamp_length_max(self.reach).as_dvec2());
                }
            }
        }
        let hull = polygon::convex_hull(&points);
        if !polygon::contains(&hull, DVec2::ZERO) {
            return [0.0; SECTION_SAMPLES];
        }
        std::array::from_fn(|i| {
            let (sin, cos) = (i as f32 * SECTION_STEP).sin_cos();
            let ray = DVec2::new(f64::from(sin), f64::from(cos));
            hull.iter()
                .zip(hull.iter().cycle().skip(1))
                .filter_map(|(a, b)| {
                    let e = *b - *a;
                    let across = ray.perp_dot(e);
                    let along = a.perp_dot(e) / across;
                    let share = a.perp_dot(ray) / across;
                    (across.abs() > 1e-12 && along > 0.0 && (-1e-9..=1.0 + 1e-9).contains(&share))
                        .then_some(along)
                })
                .fold(0.0, f64::max) as f32
        })
    }
}

/// One level of a ring.
struct Level {
    centre: Vec3,
    section: Section,
}

/// The surface the pieces side by side around an axis start on.
pub struct Ring<'a> {
    axis: &'a Axis,
    /// Height of its lowest level as the pieces are placed (m).
    low: f32,
    levels: Vec<Level>,
}

impl<'a> Ring<'a> {
    /// The ring of the pieces reaching from height `low` to `high` as they
    /// are placed, as long together as `length` says at a height (all m).
    /// Pieces that do not go round start `offset` from the skin. Its
    /// bottom is where the pieces say; from there up it rises as the cloth
    /// does, less where the ring narrows (the gores of a hat).
    pub fn new(
        axis: &'a Axis,
        (low, high): (f32, f32),
        length: &dyn Fn(f32) -> f32,
        offset: f32,
    ) -> Self {
        let steps = ((high - low) / LEVEL_M).ceil().max(1.0) as usize;
        let mut centre = axis.point(low);
        let own = length(low);
        let fits = |up: f32| {
            let skin = axis.section(centre + axis.up * up);
            own >= Section::new(skin.map(|r| r + CLEARANCE_M)).perimeter()
        };
        let goes_round = own >= GOES_ROUND * Section::new(axis.section(centre)).perimeter();
        if goes_round && !fits(0.0) {
            let higher = (1..=(HIGHER_M / LEVEL_M) as usize)
                .map(|k| k as f32 * LEVEL_M)
                .find(|up| fits(*up));
            centre += axis.up * higher.unwrap_or(0.0);
        }
        let mut levels: Vec<Level> = Vec::with_capacity(steps + 1);
        for k in 0..=steps {
            let nominal = (low + k as f32 * LEVEL_M).min(high);
            let own = length(nominal);
            let around = |centre: Vec3| Self::around(axis.section(centre), own, offset);
            let mut section = around(centre + axis.up * if k == 0 { 0.0 } else { LEVEL_M });
            if let Some(below) = levels.last() {
                let narrower =
                    (section.perimeter() - below.section.perimeter()) / std::f32::consts::TAU;
                let rise = (LEVEL_M * LEVEL_M - narrower * narrower)
                    .max(0.0)
                    .sqrt()
                    .max(LEAST_RISE * LEVEL_M);
                centre += axis.up * rise;
                section = around(centre);
            }
            levels.push(Level { centre, section });
        }
        Self { axis, low, levels }
    }

    /// `skin` widened evenly until its perimeter is `length`, or as little
    /// as the ring may start from the skin.
    fn around(skin: [f32; SECTION_SAMPLES], length: f32, offset: f32) -> Section {
        let wider = |gap: f32| Section::new(skin.map(|r| r + gap));
        if length < GOES_ROUND * wider(0.0).perimeter() {
            return wider(offset);
        }
        wider(largest(
            |gap| wider(gap).perimeter() <= length,
            CLEARANCE_M,
            WIDEST_M,
        ))
    }

    /// Where the cloth `along` the ring (m) from `angle` (rad, 0 in front)
    /// starts, placed at height `y`.
    pub fn place(&self, y: f32, angle: f32, along: f32) -> Vec3 {
        let u = ((y - self.low) / LEVEL_M).max(0.0);
        let k = (u.floor() as usize).min(self.levels.len().saturating_sub(2));
        let at = |k: usize| {
            self.levels.get(k).map(|l| {
                let from = angle / std::f32::consts::TAU * l.section.perimeter();
                self.axis
                    .placed(l.centre, l.section.point(0.0, from + along))
            })
        };
        match (at(k), at(k + 1)) {
            (Some(a), Some(b)) => a.lerp(b, (u - k as f32).clamp(0.0, 1.0)),
            (Some(a), None) => a,
            _ => self.axis.point(y),
        }
    }
}
