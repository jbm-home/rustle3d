//! Underwear painted on the built-in body's skin image (spec 58).
//!
//! Each piece is a region of the model's reference body (the adult
//! feminine base body, at rest), bounded by lines placed on its
//! landmarks: the waist, hips, crotch, bust apexes, underbust, knees.
//! Every body is a deformation of that surface, so a region painted on
//! the skin image sits at the same place on every size, sex and age, and
//! follows the skin when the body moves. Each texel of the image is taken
//! to its point on the reference body (the body's triangles drawn in the
//! image's coordinates) and tested there, so the lines cross the image's
//! seams without a break. Our own construction, from general knowledge of
//! underwear cuts.

use glam::Vec3;
use r3d_core::Texture;
use r3d_core::underwear::{Piece, UnderwearColour};

use crate::files::Kept;
use crate::look::{to_linear, to_srgb};
use crate::measure;
use crate::model::{BodyModel, BodyShape};

/// What the body wears, `auto` resolved and hidden pieces left out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Worn {
    pub top: Option<Piece>,
    pub bottom: Option<Piece>,
    pub colour: UnderwearColour,
}

impl Worn {
    /// What the project's avatar wears (nothing when it is hidden).
    pub fn of(avatar: &r3d_core::Avatar) -> Self {
        let u = avatar.underwear;
        if !u.shown {
            return Self::default();
        }
        let (top, bottom) = u.worn(&avatar.body);
        Self {
            top,
            bottom,
            colour: u.colour,
        }
    }

    pub fn is_bare(&self) -> bool {
        self.top.is_none() && self.bottom.is_none()
    }

    /// A number that changes with what is worn.
    pub fn key(&self) -> u64 {
        let piece = |p: Option<Piece>| match p {
            None => 0u64,
            Some(Piece::Bra) => 1,
            Some(Piece::Briefs) => 2,
            Some(Piece::Boxers) => 3,
        };
        let colour = UnderwearColour::ALL
            .iter()
            .position(|c| *c == self.colour)
            .unwrap_or_default() as u64;
        piece(self.top) | piece(self.bottom) << 2 | colour << 4
    }
}

/// The side of the masks (texels): the skin images'.
const SIZE: u32 = 1024;

/// How much darker the elastic bands are (linear light).
const BAND_SHADE: f32 = 0.72;

/// A piece's region on the skin image: per texel, how much of it the
/// piece covers and how much of that is an elastic band (0..255).
#[derive(Debug)]
struct Mask {
    cover: Vec<u8>,
    band: Vec<u8>,
}

/// The skin image `skin` with `worn` painted on it.
pub fn dress(skin: &Texture, worn: Worn) -> Texture {
    let mut out = skin.clone();
    let masks: Vec<&Mask> = [worn.top, worn.bottom]
        .into_iter()
        .flatten()
        .filter_map(mask)
        .collect();
    if masks.is_empty() || skin.width == 0 || skin.height == 0 {
        return out;
    }
    let rgb = worn.colour.rgb();
    let fabric = [rgb >> 16, rgb >> 8, rgb].map(|c| to_linear((c & 0xFF) as u8));
    for (i, px) in out.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (i as u32 % skin.width, i as u32 / skin.width);
        let at = ((y * SIZE / skin.height) * SIZE + x * SIZE / skin.width) as usize;
        let (mut cover, mut band) = (0.0f32, 0.0f32);
        for m in &masks {
            let c = f32::from(m.cover.get(at).copied().unwrap_or(0)) / 255.0;
            let b = f32::from(m.band.get(at).copied().unwrap_or(0)) / 255.0;
            if c > cover {
                band = b;
            }
            cover = cover.max(c);
        }
        if cover <= 0.0 {
            continue;
        }
        let shade = 1.0 - (1.0 - BAND_SHADE) * band;
        for c in 0..3 {
            let under = to_linear(px[c]);
            px[c] = to_srgb(under + (fabric[c] * shade - under) * cover);
        }
    }
    out
}

/// A piece's mask, made once.
fn mask(piece: Piece) -> Option<&'static Mask> {
    static MASKS: [Kept<Mask>; 3] = [Kept::new(), Kept::new(), Kept::new()];
    let slot = match piece {
        Piece::Bra => &MASKS[0],
        Piece::Briefs => &MASKS[1],
        Piece::Boxers => &MASKS[2],
    };
    slot.get_or(|| {
        let model = BodyModel::shared().map_err(drop)?;
        let reference = Reference::of(model).ok_or(())?;
        Ok::<_, ()>(paint(&reference, piece, model))
    })
    .ok()
}

/// The reference body and the heights the pieces are placed from (m).
struct Reference {
    positions: Vec<Vec3>,
    /// Each vertex's weight on the arms' bones (0..1).
    arm: Vec<f32>,
    waist: f32,
    crotch: f32,
    knee: f32,
    apex: Vec3,
    underbust: f32,
    /// The torso's middle (z) between front and back, by centimetre of
    /// height.
    middle: Vec<f32>,
}

impl Reference {
    fn of(model: &BodyModel) -> Option<Self> {
        let shaped = model.shaped(&BodyShape::default());
        let positions = shaped.positions;
        let triangles = model.triangles();
        let measured = measure::measure(&positions, triangles, model.landmarks());
        let crotch = measure::heights(&positions, triangles).crotch?;
        let joint = |name: &str| {
            let bone = model.bones().iter().find(|b| b.name == name)?;
            shaped.joints.get(bone.head as usize).copied()
        };
        let knee = joint("shin_l")?.y;
        let apex = *positions.get(*model.landmarks().bust.first()? as usize)?;
        let apex = Vec3::new(apex.x.abs(), apex.y, apex.z);
        let height = positions.iter().map(|p| p.y).fold(0.0, f32::max);
        let underbust = measure::fold_height(&positions, triangles, apex.y, height);
        let arms: Vec<bool> = model
            .bones()
            .iter()
            .map(|b| {
                ["upper_arm", "forearm", "hand"]
                    .iter()
                    .any(|n| b.name.starts_with(n))
            })
            .collect();
        let arm = model
            .weights()
            .iter()
            .map(|w| {
                w.bones
                    .iter()
                    .zip(w.weights)
                    .filter(|(b, _)| arms.get(usize::from(**b)).copied().unwrap_or(false))
                    .map(|(_, w)| w)
                    .sum()
            })
            .collect();
        let bins = (height * 100.0).ceil() as usize + 1;
        let mut span = vec![(f32::MAX, f32::MIN); bins];
        // Each vertex counts for the centimetres within 2.5 cm of it: the
        // mesh is too sparse for a section of one centimetre to always
        // have its front and its back.
        for p in positions.iter().filter(|p| p.x.abs() < 0.06) {
            let at = (p.y * 100.0).round() as i64;
            for bin in (at - 2).max(0)..=at + 2 {
                if let Some(s) = span.get_mut(bin as usize) {
                    *s = (s.0.min(p.z), s.1.max(p.z));
                }
            }
        }
        // Heights the torso's middle strip misses (between the legs) take
        // the nearest one's.
        let found: Vec<(usize, f32)> = span
            .iter()
            .enumerate()
            .filter(|(_, (lo, hi))| lo <= hi)
            .map(|(i, (lo, hi))| (i, (lo + hi) / 2.0))
            .collect();
        let middle = (0..bins)
            .map(|i| {
                found
                    .iter()
                    .min_by_key(|(f, _)| f.abs_diff(i))
                    .map_or(0.0, |(_, m)| *m)
            })
            .collect();
        Some(Self {
            positions,
            arm,
            waist: measured.waist_height_cm / 100.0,
            crotch,
            knee,
            apex,
            underbust,
            middle,
        })
    }

    /// How far `p` is in front of the torso's middle, eased to 0 (back)
    /// .. 1 (front) over a few centimetres.
    fn front(&self, p: Vec3) -> f32 {
        let i = ((p.y * 100.0).max(0.0) as usize).min(self.middle.len().saturating_sub(1));
        let middle = self.middle.get(i).copied().unwrap_or(0.0);
        smooth((p.z - middle) / 0.04 + 0.5)
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A piece's region at a point: how far inside it is (m, negative
/// outside), and how far inside its elastic bands (positive inside one).
struct Region {
    inside: f32,
    band: f32,
}

/// Distance above a line `y = f(x)` of slope `s`, measured across it.
fn above(y: f32, line: f32, slope: f32) -> f32 {
    (y - line) / (1.0 + slope * slope).sqrt()
}

/// Inside of several limits, each with its band's width: the nearest
/// limit decides.
fn within(limits: &[(f32, f32)]) -> Region {
    let (mut inside, mut band) = (f32::MAX, f32::MIN);
    for (d, width) in limits {
        inside = inside.min(*d);
        band = band.max(width - d);
    }
    Region { inside, band }
}

/// A curve from `y0` at `x0` to `y1` at `x1` (|x|), shaped by `power`,
/// with its slope.
fn curve(x: f32, (x0, y0): (f32, f32), (x1, y1): (f32, f32), power: f32) -> (f32, f32) {
    let t = ((x - x0) / (x1 - x0)).clamp(0.0, 1.0);
    let y = y0 + (y1 - y0) * t.powf(power);
    let slope = if t > 0.0 && t < 1.0 {
        (y1 - y0) * power * t.powf(power - 1.0) / (x1 - x0)
    } else {
        0.0
    };
    (y, slope)
}

impl Reference {
    fn region(&self, piece: Piece, p: Vec3) -> Region {
        let (x, y) = (p.x.abs(), p.y);
        let front = self.front(p);
        let (waist, crotch) = (self.waist, self.crotch);
        match piece {
            Piece::Briefs => {
                let top = crotch + 0.62 * (waist - crotch);
                let gusset = (0.025, crotch - 0.012);
                // The leg opening rises from the crotch to the hip, high in
                // front, low at the back (over the buttocks).
                let (yf, sf) = curve(x, gusset, (0.17, top - 0.045), 0.7);
                let (yb, sb) = curve(x, gusset, (0.17, top - 0.065), 1.8);
                let leg = yb + (yf - yb) * front;
                let slope = sb + (sf - sb) * front;
                within(&[(top - y, 0.02), (above(y, leg, slope), 0.008)])
            }
            Piece::Boxers => {
                let top = crotch + 0.8 * (waist - crotch);
                let hem = crotch - 0.33 * (crotch - self.knee);
                within(&[(top - y, 0.03), (y - hem, 0.008)])
            }
            Piece::Bra => {
                let (apex, under) = (self.apex, self.underbust);
                let bottom = under - 0.02;
                let back = bottom + 0.05;
                // The cups' top: low between them, over the apex, down to
                // the band at the side.
                let (mid, ms) = curve(x, (0.012, under + 0.02), (apex.x, apex.y + 0.05), 0.6);
                let (side, ss) = curve(x, (apex.x, apex.y + 0.05), (apex.x + 0.09, back), 1.4);
                let (cup, cs) = if x < apex.x { (mid, ms) } else { (side, ss) };
                let line = back + (cup - back) * front;
                let slope = cs * front;
                let body = within(&[(y - bottom, 0.012), (-above(y, line, slope), 0.006)]);
                // A strap over each shoulder, from the cup to the band.
                let strap_x = apex.x + 0.005;
                let strap = within(&[
                    (0.006 - (x - strap_x).abs(), 0.02),
                    (y - bottom, 0.0),
                    (apex.y + 0.3 - y, 0.0),
                ]);
                if strap.inside > body.inside {
                    Region {
                        inside: strap.inside,
                        band: 1.0,
                    }
                } else {
                    body
                }
            }
        }
    }
}

/// A piece's mask: the reference body's triangles drawn in the skin
/// image's coordinates, each texel tested at its point on the body, the
/// edges eased over a texel's size there; texels off the body take
/// their neighbours' values, so the image's filtering does not bleed
/// skin along its seams.
fn paint(reference: &Reference, piece: Piece, model: &BodyModel) -> Mask {
    let n = (SIZE * SIZE) as usize;
    let mut cover = vec![0.0f32; n];
    let mut band = vec![0.0f32; n];
    let mut drawn = vec![false; n];
    let look = model.look();
    let size = SIZE as f32;
    for t in &look.triangles {
        let corner = |k: usize| {
            let i = *t.get(k)? as usize;
            let v = *look.vertices.get(i)? as usize;
            let uv = look.uvs.get(i)?;
            Some((
                [uv[0] * size, uv[1] * size],
                *reference.positions.get(v)?,
                reference.arm.get(v).copied().unwrap_or(0.0),
            ))
        };
        let (Some(a), Some(b), Some(c)) = (corner(0), corner(1), corner(2)) else {
            continue;
        };
        let area = (b.0[0] - a.0[0]) * (c.0[1] - a.0[1]) - (c.0[0] - a.0[0]) * (b.0[1] - a.0[1]);
        if area.abs() < 1e-9 {
            continue;
        }
        // A texel's size on the body.
        let texel = ((b.1 - a.1).cross(c.1 - a.1).length() / area.abs()).sqrt();
        let lo = |i: usize| a.0[i].min(b.0[i]).min(c.0[i]).floor().max(0.0) as u32;
        let hi = |i: usize| (a.0[i].max(b.0[i]).max(c.0[i]).ceil() as u32).min(SIZE - 1);
        for ty in lo(1)..=hi(1) {
            for tx in lo(0)..=hi(0) {
                let (px, py) = (tx as f32 + 0.5, ty as f32 + 0.5);
                let wb =
                    ((px - a.0[0]) * (c.0[1] - a.0[1]) - (c.0[0] - a.0[0]) * (py - a.0[1])) / area;
                let wc =
                    ((b.0[0] - a.0[0]) * (py - a.0[1]) - (px - a.0[0]) * (b.0[1] - a.0[1])) / area;
                let wa = 1.0 - wb - wc;
                let eps = -0.02;
                if wa < eps || wb < eps || wc < eps {
                    continue;
                }
                let p = a.1 * wa + b.1 * wb + c.1 * wc;
                let arm = a.2 * wa + b.2 * wb + c.2 * wc;
                let r = reference.region(piece, p);
                let on_body = smooth((0.5 - arm) / 0.1 + 0.5);
                let i = (ty * SIZE + tx) as usize;
                if let (Some(cv), Some(bd), Some(dr)) =
                    (cover.get_mut(i), band.get_mut(i), drawn.get_mut(i))
                {
                    *cv = (r.inside / texel + 0.5).clamp(0.0, 1.0) * on_body;
                    *bd = (r.band / texel + 0.5).clamp(0.0, 1.0);
                    *dr = true;
                }
            }
        }
    }
    bleed(&mut cover, &mut band, &mut drawn, 4);
    let to_u8 = |v: Vec<f32>| v.into_iter().map(|c| (c * 255.0).round() as u8).collect();
    Mask {
        cover: to_u8(cover),
        band: to_u8(band),
    }
}

/// Grows the drawn texels `passes` texels out, each new one the mean of
/// its drawn neighbours.
fn bleed(cover: &mut [f32], band: &mut [f32], drawn: &mut [bool], passes: usize) {
    let side = SIZE as usize;
    for _ in 0..passes {
        let mut grown = Vec::new();
        for i in 0..drawn.len() {
            if drawn.get(i).copied().unwrap_or(true) {
                continue;
            }
            let (x, y) = (i % side, i / side);
            let near = [
                (x > 0).then(|| i - 1),
                (x + 1 < side).then(|| i + 1),
                (y > 0).then(|| i - side),
                (y + 1 < side).then(|| i + side),
            ];
            let (mut c, mut b, mut k) = (0.0, 0.0, 0.0);
            for j in near.into_iter().flatten() {
                if drawn.get(j).copied().unwrap_or(false) {
                    c += cover.get(j).copied().unwrap_or(0.0);
                    b += band.get(j).copied().unwrap_or(0.0);
                    k += 1.0;
                }
            }
            if k > 0.0 {
                grown.push((i, c / k, b / k));
            }
        }
        for (i, c, b) in grown {
            if let (Some(cv), Some(bd), Some(dr)) =
                (cover.get_mut(i), band.get_mut(i), drawn.get_mut(i))
            {
                *cv = c;
                *bd = b;
                *dr = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn covered(piece: Piece) -> usize {
        mask(piece)
            .unwrap()
            .cover
            .iter()
            .filter(|c| **c > 128)
            .count()
    }

    #[test]
    fn each_piece_covers_part_of_the_body() {
        let n = (SIZE * SIZE) as usize;
        let (bra, briefs, boxers) = (
            covered(Piece::Bra),
            covered(Piece::Briefs),
            covered(Piece::Boxers),
        );
        assert!(bra > n / 200 && bra < n / 10, "{bra}");
        assert!(briefs > n / 200 && briefs < boxers, "{briefs} {boxers}");
        assert!(boxers < n / 5, "{boxers}");
    }

    #[test]
    fn the_colour_lies_where_the_piece_is() {
        let skin = Texture {
            width: SIZE,
            height: SIZE,
            rgba: vec![200; (SIZE * SIZE * 4) as usize],
        };
        let worn = Worn {
            top: None,
            bottom: Some(Piece::Briefs),
            colour: UnderwearColour::Navy,
        };
        let dressed = dress(&skin, worn);
        let changed = dressed
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[2] < 150)
            .count();
        assert!(
            changed > 0 && changed < (SIZE * SIZE) as usize / 10,
            "{changed}"
        );
        assert_ne!(Worn::default().key(), worn.key());
    }
}
