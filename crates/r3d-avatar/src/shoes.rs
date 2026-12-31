//! Shoes on the built-in body (spec 81).
//!
//! The body pack holds each pair on its own body. On another one at rest, a
//! shoe goes where its foot went: by the affine map nearest, in least
//! squares, to what the foot's skin did, kept level (a foot leans a little,
//! its sole on the floor does not); then by what that map leaves of the
//! skin around, blended by inverse distance (D. Shepard, "A
//! two-dimensional interpolation function for irregularly-spaced data",
//! ACM National Conference 1968), so that its heel and its
//! collar follow the foot's, but up and down less and less towards the
//! sole, which stays flat. In a pose it goes on with its foot,
//! which is one bone; a boot's leg goes with the lower leg, and bends at
//! the ankle as the skin does (linear blending). The body stands on the soles: the floor is lowered by
//! their height, and everything measured from the bare feet stays.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use glam::{DMat3, DVec3, Vec3};
use r3d_core::ShoeStyle;
use r3d_geom::winding::Winding;

use crate::model::BodyModel;
use crate::pack::{Influences, Shoe};
use crate::skeleton::SOLE_HEIGHT_M;

/// A vertex this much on a bone moves as the bone does.
const ALONE: f32 = 0.999;

/// How high low shoes reach on the pack's own body (m), and how far over a
/// boot's top the skin it follows goes.
const COLLAR_M: f32 = 0.12;
const OVER_M: f32 = 0.02;

/// How high the foot alone reaches there, below its ankle (m).
const FOOT_M: f64 = 0.07;

/// The side of the cells a foot's skin is gathered in, to follow its shape
/// (m), and how far around a point they are blended: less, the toes show
/// through the shoe's shape; more, a man's heel comes out of it.
const CELL_M: f64 = 0.007;
const NEAR_M: f64 = 0.012;

/// Where the skin of a foot, its middle at `from`, went: the map nearest in
/// least squares.
struct Moved {
    from: DVec3,
    to: DVec3,
    turn: DMat3,
}

impl Moved {
    /// Of points that went from the first to the second of each pair, each
    /// counting for its weight; if `level`, what is level stays so.
    fn nearest(pairs: &[(DVec3, DVec3, f64)], level: bool) -> Option<Self> {
        let n = pairs.iter().map(|p| p.2).sum::<f64>();
        let from = pairs.iter().map(|p| p.0 * p.2).sum::<DVec3>() / n;
        let to = pairs.iter().map(|p| p.1 * p.2).sum::<DVec3>() / n;
        // Σ u uᵀ and Σ v uᵀ, u and v from the middles.
        let (mut own, mut across) = (DMat3::ZERO, DMat3::ZERO);
        for (a, b, w) in pairs {
            let (u, v) = ((*a - from) * w.sqrt(), (*b - to) * w.sqrt());
            own += DMat3::from_cols(u * u.x, u * u.y, u * u.z);
            across += DMat3::from_cols(v * u.x, v * u.y, v * u.z);
        }
        let mut turn = across * own.inverse();
        if level {
            // Heights by heights alone.
            turn.x_axis.y = 0.0;
            turn.z_axis.y = 0.0;
            turn.y_axis.y = across.y_axis.y / own.y_axis.y;
        }
        (turn.is_finite() && from.is_finite() && to.is_finite()).then_some(Self { from, to, turn })
    }

    fn apply(&self, p: DVec3) -> DVec3 {
        self.to + self.turn * (p - self.from)
    }

    fn place(&self, p: Vec3) -> Vec3 {
        self.apply(p.as_dvec3()).as_vec3()
    }
}

/// The body's vertices `of`, each with its weight, at `a` and at `b`.
fn pairs(of: &[(u32, f64)], a: &[Vec3], b: &[Vec3]) -> Option<Vec<(DVec3, DVec3, f64)>> {
    of.iter()
        .map(|(i, w)| {
            let at = |p: &[Vec3]| p.get(*i as usize).map(|p| p.as_dvec3());
            Some((at(a)?, at(b)?, *w))
        })
        .collect()
}

/// A foot of a body: its bones, and how it lies at rest from the pack's own
/// body.
struct Foot {
    bone: u8,
    /// The lower leg's bone.
    leg: u8,
    /// Where the skin's cells are on the pack's own body, how much each
    /// counts, and how far `at_rest` leaves them from their place.
    left_over: Vec<(DVec3, f64, DVec3)>,
    at_rest: Moved,
}

impl Foot {
    /// The foot with the skin `skin`.
    fn find(model: &BodyModel, skin: &[(u32, f64)], rest: &[Vec3], side: &str) -> Option<Self> {
        let name = format!("foot_{side}");
        let bone = model.bones().iter().position(|b| b.name == name)?;
        let leg = u8::try_from(model.bones().get(bone)?.parent?).ok()?;
        let bone = u8::try_from(bone).ok()?;
        let around = pairs(skin, model.base(), rest)?;
        let foot: Vec<_> = around.iter().filter(|p| p.0.y < FOOT_M).copied().collect();
        let at_rest = Moved::nearest(&foot, true)?;
        Some(Self {
            bone,
            leg,
            left_over: left_over(&around, &at_rest),
            at_rest,
        })
    }

    /// Where a point of the pack goes at rest.
    fn place(&self, p: Vec3) -> Vec3 {
        let from = p.as_dvec3();
        let (mut sum, mut total) = (DVec3::ZERO, 0.0);
        for (at, area, by) in &self.left_over {
            let w = area / (at.distance_squared(from) + NEAR_M * NEAR_M).powi(2);
            sum += *by * w;
            total += w;
        }
        let mut by = sum / total;
        by.y *= (from.y / FOOT_M).clamp(0.0, 1.0);
        self.at_rest.place(p) + by.as_vec3()
    }

    /// How the foot and the lower leg went from `rest` to `posed`.
    fn went(&self, model: &BodyModel, rest: &[Vec3], posed: &[Vec3]) -> Option<[Moved; 2]> {
        let went = |bone: u8| {
            let own: Vec<(u32, f64)> = (0u32..)
                .zip(model.weights())
                .filter(|(_, w)| w.bones[0] == bone && w.weights[0] > ALONE)
                .map(|(i, _)| (i, 1.0))
                .collect();
            Moved::nearest(&pairs(&own, rest, posed)?, false)
        };
        Some([went(self.bone)?, went(self.leg)?])
    }
}

/// What `map` leaves of `skin`, by cell of it.
fn left_over(skin: &[(DVec3, DVec3, f64)], map: &Moved) -> Vec<(DVec3, f64, DVec3)> {
    let mut cells: BTreeMap<[i64; 3], (DVec3, f64, DVec3)> = BTreeMap::new();
    for (from, to, area) in skin {
        let key = (*from / CELL_M).floor().as_i64vec3().to_array();
        let cell = cells.entry(key).or_default();
        cell.0 += *from * *area;
        cell.1 += area;
        cell.2 += (*to - map.apply(*from)) * *area;
    }
    cells
        .into_values()
        .filter(|(_, area, _)| *area > 0.0)
        .map(|(at, area, by)| (at / area, area, by / area))
        .collect()
}

/// The skin of the feet up to `collar` (m), left then right, each
/// vertex with the area around it (m²): the toes, finely meshed, count no
/// more than the heel.
fn skin(model: &BodyModel, collar: f32) -> [Vec<(u32, f64)>; 2] {
    let base = model.base();
    let mut area = vec![0.0; base.len()];
    for t in model.triangles() {
        let at = |i: u32| base.get(i as usize).copied().unwrap_or_default();
        let [a, b, c] = t.map(at);
        if a.y.min(b.y).min(c.y) > collar {
            continue;
        }
        let third = f64::from((b - a).cross(c - a).length()) / 6.0;
        for v in t {
            if let Some(area) = area.get_mut(*v as usize) {
                *area += third;
            }
        }
    }
    let (left, right) = (0u32..)
        .zip(area)
        .filter(|(v, _)| base.get(*v as usize).is_some_and(|p| p.y < collar))
        .partition(|(v, _)| base.get(*v as usize).is_some_and(|p| p.x > 0.0));
    [left, right]
}

/// The feet of the built-in body, left and right.
struct Feet([Foot; 2]);

impl Feet {
    /// Of a body with its vertices at `rest`, to put `shoe` on.
    fn find(model: &BodyModel, shoe: &Shoe, rest: &[Vec3]) -> Option<Self> {
        if rest.len() != model.weights().len() {
            return None;
        }
        let top = shoe.solid.iter().map(|p| p.y).fold(0.0, f32::max);
        let collar = if top > COLLAR_M {
            top + OVER_M
        } else {
            COLLAR_M
        };
        let [left, right] = skin(model, collar);
        Some(Self([
            Foot::find(model, &left, rest, "l")?,
            Foot::find(model, &right, rest, "r")?,
        ]))
    }

    /// The foot in the shoe a point of the pack is on.
    fn of(&self, p: Vec3) -> &Foot {
        let [left, right] = &self.0;
        if p.x > 0.0 { left } else { right }
    }

    /// The points of the pack `points` at rest.
    fn place(&self, points: &[Vec3]) -> Vec<Vec3> {
        points.iter().map(|p| self.of(*p).place(*p)).collect()
    }
}

fn asset(model: &BodyModel, style: ShoeStyle) -> Option<&Shoe> {
    model.look().shoe(style.asset()?)
}

/// A pair as it is drawn on a body.
#[derive(Debug, Clone)]
pub struct Drawn<'a> {
    pub shoe: &'a Shoe,
    pub points: Vec<Vec3>,
}

/// A pair on a body at rest: the feet, and where its drawn points go.
struct Worn {
    style: ShoeStyle,
    rest: Vec<Vec3>,
    feet: Feet,
    points: Vec<Vec3>,
}

/// The pair `style` on the body at `rest`, kept until another is asked for:
/// a motion draws the same one in every picture, and putting it on takes up
/// to 12 ms.
fn worn(model: &BodyModel, shoe: &Shoe, style: ShoeStyle, rest: &[Vec3]) -> Option<Arc<Worn>> {
    static LAST: Mutex<Option<Arc<Worn>>> = Mutex::new(None);
    let last = LAST.lock().ok().and_then(|l| l.clone());
    if let Some(last) = last.filter(|l| l.style == style && l.rest == rest) {
        return Some(last);
    }
    let feet = Feet::find(model, shoe, rest)?;
    let made = Arc::new(Worn {
        style,
        rest: rest.to_vec(),
        points: feet.place(&shoe.points),
        feet,
    });
    if let Ok(mut last) = LAST.lock() {
        *last = Some(made.clone());
    }
    Some(made)
}

/// The pair `style` on the built-in body, its vertices at `rest`, or moved
/// from there to `posed`; none barefoot or on another body.
pub fn drawn(rest: &[Vec3], posed: Option<&[Vec3]>, style: ShoeStyle) -> Option<Drawn<'static>> {
    let model = BodyModel::shared().ok()?;
    let shoe = asset(model, style)?;
    let worn = worn(model, shoe, style, rest)?;
    let points = match posed {
        None => worn.points.clone(),
        Some(posed) => {
            let [left, right] = &worn.feet.0;
            let left = left.went(model, rest, posed)?;
            let right = right.went(model, rest, posed)?;
            let went = shoe.points.iter().zip(&shoe.on_foot);
            worn.points
                .iter()
                .zip(went)
                .map(|(p, (own, on_foot))| {
                    let [foot, leg] = if own.x > 0.0 { &left } else { &right };
                    if *on_foot >= 1.0 {
                        foot.place(*p)
                    } else {
                        leg.place(*p).lerp(foot.place(*p), *on_foot)
                    }
                })
                .collect()
        }
    };
    Some(Drawn { shoe, points })
}

/// A body in shoes as the cloth meets it: its skin without what the shoes
/// hold, then the shoes, closed.
#[derive(Debug, Clone)]
pub struct Shod {
    pub positions: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
    pub weights: Vec<Influences>,
    /// How many of the positions are the body's own, the first ones.
    pub skin: usize,
}

impl Shod {
    /// The built-in body at rest, its vertices at `body`, in shoes; none
    /// barefoot.
    pub fn new(model: &BodyModel, body: &[Vec3], style: ShoeStyle) -> Option<Self> {
        let shoe = asset(model, style)?;
        let feet = Feet::find(model, shoe, body)?;
        let solid = feet.place(&shoe.solid);
        let inside = Winding::new(&solid, &shoe.solid_triangles);
        let (lo, hi) = solid.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| {
            (lo.min(*p), hi.max(*p))
        });
        let mut held: Vec<bool> = body
            .iter()
            .map(|p| p.cmpge(lo).all() && p.cmple(hi).all() && inside.inside(*p))
            .collect();
        for v in &shoe.hidden {
            if let Some(h) = held.get_mut(*v as usize) {
                *h = true;
            }
        }
        let bare = |t: &&[u32; 3]| !t.iter().all(|v| held.get(*v as usize) == Some(&true));
        let mut triangles: Vec<[u32; 3]> = model.triangles().iter().filter(bare).copied().collect();
        let first = body.len() as u32;
        triangles.extend(shoe.solid_triangles.iter().map(|t| t.map(|i| i + first)));
        let mut weights = model.weights().to_vec();
        weights.extend(shoe.solid.iter().zip(&shoe.solid_on_foot).map(|(p, on)| {
            let foot = feet.of(*p);
            Influences {
                bones: [foot.bone, if *on < 1.0 { foot.leg } else { 0 }, 0, 0],
                weights: [*on, 1.0 - on, 0.0, 0.0],
            }
        }));
        let mut positions = body.to_vec();
        positions.extend(solid);
        Some(Self {
            positions,
            triangles,
            weights,
            skin: body.len(),
        })
    }

    /// The shoes' points.
    pub fn shoes(&self) -> &[Vec3] {
        self.positions.get(self.skin..).unwrap_or_default()
    }

    /// The height of the floor (m), the bare feet at 0: minus the sole's
    /// height.
    pub fn floor(&self) -> f32 {
        self.shoes().iter().map(|p| p.y).fold(0.0, f32::min)
    }

    /// The points under the shoes (bone, rest position).
    pub fn soles(&self) -> Vec<(usize, Vec3)> {
        let floor = self.floor();
        self.shoes()
            .iter()
            .zip(self.weights.iter().skip(self.skin))
            .filter(|(p, _)| p.y < floor + SOLE_HEIGHT_M)
            .map(|(p, w)| (usize::from(w.bones[0]), *p))
            .collect()
    }
}

/// How high the soles of `style` lift `body`, the built-in one at rest
/// (m); 0 barefoot.
pub fn sole_height(model: &BodyModel, body: &[Vec3], style: ShoeStyle) -> f32 {
    let lowest = || {
        let shoe = asset(model, style)?;
        let feet = Feet::find(model, shoe, body)?;
        let solid = feet.place(&shoe.solid);
        Some(solid.iter().map(|p| p.y).fold(0.0, f32::min))
    };
    lowest().map_or(0.0, |y| -y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fit::{fit, fitted_body};
    use r3d_core::Body;

    fn bodies() -> Vec<(&'static str, Vec<Vec3>)> {
        let model = BodyModel::shared().unwrap();
        let adult = |masculinity, height_cm, bust_cm, waist_cm, hips_cm| Body {
            masculinity,
            height_cm,
            bust_cm,
            waist_cm,
            hips_cm,
            age_years: None,
        };
        let child = |age, height_cm, bust_cm, waist_cm, hips_cm| Body {
            age_years: Some(age),
            ..adult(0.0, height_cm, bust_cm, waist_cm, hips_cm)
        };
        let bodies = [
            ("woman 34", adult(0.0, 168.0, 80.0, 63.0, 88.0)),
            ("woman 42", adult(0.0, 168.0, 96.0, 80.0, 104.0)),
            ("woman 54", adult(0.0, 168.0, 128.0, 115.0, 134.0)),
            ("small woman", adult(0.0, 150.0, 84.0, 68.0, 90.0)),
            ("man", adult(1.0, 180.0, 100.0, 88.0, 100.0)),
            ("tall man", adult(1.0, 196.0, 118.0, 108.0, 116.0)),
            ("child of 4", child(4.0, 104.0, 56.0, 53.0, 58.0)),
            ("baby", child(0.5, 68.0, 44.0, 43.0, 45.0)),
        ];
        // A fit takes seconds in debug: one thread each.
        std::thread::scope(|s| {
            bodies
                .map(|(name, b)| {
                    s.spawn(move || (name, fitted_body(model, &fit(model, &b)).positions))
                })
                .map(|t| t.join().unwrap())
                .into()
        })
    }

    /// On every body the sole is flat on its floor, the bare foot's skin
    /// left out is all in the shoe or under it, and what is left does not
    /// come through it.
    #[test]
    fn shoes_fit_every_body() {
        let model = BodyModel::shared().unwrap();
        let mut worst = 0.0f32;
        for (name, body) in bodies() {
            for style in &ShoeStyle::ALL[1..] {
                let shod = Shod::new(model, &body, *style).unwrap();
                let floor = shod.floor();
                assert!(
                    (-0.05..-0.001).contains(&floor),
                    "{name} {style:?}: {floor}"
                );
                assert!((sole_height(model, &body, *style) + floor).abs() < 1e-6);
                for left in [true, false] {
                    let mine: Vec<Vec3> = shod
                        .shoes()
                        .iter()
                        .filter(|p| (p.x > 0.0) == left)
                        .copied()
                        .collect();
                    let (lo, hi) = mine.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| {
                        (lo.min(*p), hi.max(*p))
                    });
                    // The lowest point of the heel and of the ball, on the
                    // inner and on the outer side.
                    let low = [(0.0, 0.3), (0.5, 0.8)].map(|(back, front)| {
                        [true, false].map(|inner| {
                            mine.iter()
                                .filter(|p| {
                                    let q = (**p - lo) / (hi - lo);
                                    (back..=front).contains(&q.z) && (q.x < 0.5) == inner
                                })
                                .map(|p| (p.y - floor) * 1e3)
                                .fold(f32::MAX, f32::min)
                        })
                    });
                    worst = low.iter().flatten().copied().fold(worst, f32::max);
                }
                // The skin still drawn below the shoes' opening is inside.
                let drawn = drawn(&body, None, *style).unwrap();
                let solid = Winding::new(
                    shod.shoes(),
                    &shod
                        .triangles
                        .iter()
                        .filter(|t| t[0] as usize >= shod.skin)
                        .map(|t| t.map(|i| i - shod.skin as u32))
                        .collect::<Vec<_>>(),
                );
                let hidden: std::collections::HashSet<u32> =
                    drawn.shoe.hidden.iter().copied().collect();
                let mut kept = vec![false; body.len()];
                for t in model.triangles() {
                    if !t.iter().all(|v| hidden.contains(v)) {
                        for v in t {
                            kept[*v as usize] = true;
                        }
                    }
                }
                // Skin still drawn well below the opening is in the shoe.
                let top = shod.shoes().iter().map(|p| p.y).fold(0.0, f32::max);
                let boot = drawn.shoe.on_foot.iter().any(|on| *on < 1.0);
                if boot {
                    let mut out = 0.0f32;
                    for t in model.triangles() {
                        if t.iter().all(|v| hidden.contains(v)) {
                            continue;
                        }
                        let [a, b, c] = t.map(|v| body[v as usize]);
                        for p in [
                            (a + b) / 2.0,
                            (b + c) / 2.0,
                            (c + a) / 2.0,
                            (a + b + c) / 3.0,
                        ] {
                            if p.y < top - 0.02 && !solid.inside(p) {
                                out = out.max(top - p.y);
                            }
                        }
                    }
                    assert!(
                        out == 0.0,
                        "{name} {style:?}: skin out {out} m below the top"
                    );
                }
                // The skin at the cut has the shoe around it: a wall
                // outwards from the middle of the opening.
                assert!(drawn.shoe.hidden.is_sorted());
                for left in [true, false] {
                    let cut: Vec<Vec3> = (0u32..)
                        .zip(&body)
                        .filter(|(i, p)| {
                            (p.x > 0.0) == left && kept[*i as usize] && hidden.contains(i)
                        })
                        .map(|(_, p)| *p)
                        .collect();
                    let middle = cut.iter().sum::<Vec3>() / cut.len() as f32;
                    let mut bare = cut.iter().filter(|p| {
                        let out = Vec3::new(p.x - middle.x, 0.0, p.z - middle.z).normalize();
                        !(0..=10).any(|k| solid.inside(**p + out * (k as f32 * 0.002)))
                    });
                    let first = bare.next();
                    assert!(first.is_none(), "{name} {style:?}: skin out at {first:?}");
                }
            }
        }
        assert!(worst < 2.0, "a sole {worst} mm off its floor");
    }
}
