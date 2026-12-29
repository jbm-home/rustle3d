//! Lace (spec 84): how open the cloth is at each point. The built-in motif
//! is drawn by our own code (flowers and leaves on vines, over a net);
//! images come from the project folder (decoded elsewhere, `r3d-io`).

use std::f64::consts::{PI, TAU};
use std::sync::OnceLock;

use glam::DVec2;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::print::{MAX_REPEAT_MM, MIN_REPEAT_MM, Texture, image_path_ok};

/// A lace's motif: what draws it, and how big one repeat is on the fabric
/// (along the grain).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Lace {
    pub source: LaceSource,
    /// Width of one repeat across the grain (mm).
    pub width_mm: f64,
    /// Height of one repeat along the grain (mm); none: the image's
    /// proportions (square for the built-in).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_mm: Option<f64>,
}

/// Where a lace's motif comes from.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LaceSource {
    /// A motif drawn by our code.
    Builtin(LaceMotif),
    /// A PNG or JPEG file, relative to the project folder: open where it
    /// is transparent, or where it is dark when it has no transparency.
    Image(String),
}

/// The motifs the app ships.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum LaceMotif {
    /// Flowers and leaves on vines, over a net.
    Floral,
}

impl LaceMotif {
    /// The repeat it is drawn for (mm): its net has 2 mm meshes there.
    pub fn default_repeat_mm(self) -> f64 {
        match self {
            LaceMotif::Floral => FLORAL_MM,
        }
    }
}

impl Default for Lace {
    /// What a lace shows until told otherwise.
    fn default() -> Self {
        Self {
            source: LaceSource::Builtin(LaceMotif::Floral),
            width_mm: FLORAL_MM,
            height_mm: None,
        }
    }
}

impl Lace {
    /// Are its values within their ranges and its path inside the project?
    pub fn is_valid(&self) -> bool {
        let repeat = |v: f64| (MIN_REPEAT_MM..=MAX_REPEAT_MM).contains(&v);
        repeat(self.width_mm)
            && self.height_mm.is_none_or(repeat)
            && match &self.source {
                LaceSource::Builtin(_) => true,
                LaceSource::Image(path) => image_path_ok(path),
            }
    }
}

/// One repeat of the floral motif as drawn, each way (mm).
const FLORAL_MM: f64 = 48.0;
/// Its side (pixels): thirteen to a millimetre, three to a thread of the
/// net.
const FLORAL_PIXELS: u32 = 640;
/// Samples per pixel side, averaged.
const SUPERSAMPLE: u32 = 2;
/// How much of the light the close stitches inside a petal stop.
const FILLING: f64 = 0.85;

/// How far `p` is from `q` over the repeated motif (mm).
fn from(q: DVec2, p: DVec2) -> DVec2 {
    let d = p - q;
    d - (d / FLORAL_MM).round() * FLORAL_MM
}

/// The net: hexagonal meshes 2 mm wide, threads about 0.3 mm thick.
fn net(p: DVec2) -> f64 {
    const HALF_THREAD: f64 = 0.16;
    // Two centres to a cell, 28 rows to a repeat.
    let cell = DVec2::new(2.0, FLORAL_MM / 14.0);
    let centres = [DVec2::ZERO, cell / 2.0].map(|o| {
        let q = (p - o) / cell;
        p - o - q.round() * cell
    });
    let [a, b] = centres;
    let from_centre = if a.length_squared() <= b.length_squared() {
        a
    } else {
        b
    };
    // The nearest side: halfway to one of the six centres around.
    let q = from_centre.abs();
    let slanted = cell / 2.0;
    let side = (1.0 - q.x).min(slanted.length() / 2.0 - q.dot(slanted) / slanted.length());
    if side < HALF_THREAD { 1.0 } else { 0.0 }
}

/// A flower's threads at `d` from its centre: none outside it. Petals with
/// a corded edge and slits for veins, around a rosette with a ring of holes.
fn flower(d: DVec2, radius: f64, petals: f64) -> Option<f64> {
    let q = d / radius;
    let (r, angle) = (q.length(), q.y.atan2(q.x));
    // From the nearest petal's middle, −1 to 1 across it.
    let petal = TAU / petals;
    let across = 2.0 * ((angle / petal) - (angle / petal).round());
    let lobe = (0.5 * PI * across).cos();
    let edge = 0.62 + 0.38 * lobe.powf(0.6);
    if r > edge {
        return None;
    }
    let rosette = 0.3 + 0.1 * (1.0 - lobe);
    let hole = {
        let step = TAU / 8.0;
        let to = (angle / step).round() * step;
        q.distance(DVec2::from_angle(to) * 0.2) < 0.055
    };
    // Three veins to a petal, fanning out.
    let vein = [0.0, 0.42, -0.42]
        .into_iter()
        .any(|v| ((across - v) * petal / 2.0 * r).abs() < 0.022);
    let open = if r < rosette {
        hole
    } else {
        r < rosette + 0.05 || (vein && r > 0.5 && r < 0.8 * edge)
    };
    Some(if open {
        0.0
    } else if edge - r < 0.07 || (rosette - r < 0.05 && r < rosette) || across.abs() > 0.93 {
        1.0
    } else {
        FILLING
    })
}

/// A leaf's threads at `d` from its middle, `half` long each way along
/// `angle`: a corded edge and open veins.
fn leaf(d: DVec2, angle: f64, half: f64) -> Option<f64> {
    let q = DVec2::from_angle(-angle).rotate(d);
    let along = q.x / half;
    let edge = 0.36 * half * (1.0 - along * along);
    let inside = edge - q.y.abs();
    if along.abs() >= 1.0 || inside < 0.0 {
        return None;
    }
    Some(if inside < 0.4 {
        1.0
    } else if q.y.abs() < 0.2 || (q.y.abs() - 0.7 * (q.x.rem_euclid(1.6))).abs() < 0.13 {
        0.0
    } else {
        FILLING
    })
}

/// How much of the light the floral motif stops at `p` (mm).
fn floral(p: DVec2) -> f64 {
    const HALF: f64 = FLORAL_MM / 2.0;
    const SWAY: f64 = 5.0;
    let turn = TAU / FLORAL_MM;
    // Two vines a half repeat apart, the second half a repeat lower.
    [DVec2::ZERO, DVec2::splat(HALF)]
        .into_iter()
        .find_map(|shift| {
            let p = p - shift;
            let at = |x: f64, y: f64| from(DVec2::new(x, y), p);
            let leaves = [
                (17.5, 25.6, 0.5),
                (6.5, 22.4, 0.5 + PI),
                (17.5, 46.4, -0.5),
                (6.5, 1.6, PI - 0.5),
                // A sprig between the vines.
                (40.5, 12.0, 0.0),
                (48.5, 12.0, 0.0),
            ];
            let half = |x: f64| if x > 40.0 { 3.4 } else { 6.2 };
            let stem = || {
                let t = p.y * turn;
                let off = from(DVec2::new(12.0 + SWAY * t.sin(), 0.0), DVec2::new(p.x, 0.0)).x;
                let slope = SWAY * turn * t.cos();
                (off.abs() / (1.0 + slope * slope).sqrt() < 0.4).then_some(1.0)
            };
            flower(at(17.0, 12.0), 9.0, 6.0)
                .or_else(|| flower(at(7.0, 36.0), 5.0, 5.0))
                .or_else(|| flower(at(44.5, 12.0), 2.8, 5.0))
                .or_else(|| {
                    leaves
                        .iter()
                        .find_map(|(x, y, angle)| leaf(at(*x, *y), *angle, half(*x)))
                })
                .or_else(stem)
        })
        .unwrap_or_else(|| net(p))
}

/// How much of the light the floral motif stops, pixel by pixel (0–255):
/// the same in every colour, so drawn once.
fn floral_cover() -> &'static [u8] {
    static DRAWN: OnceLock<Vec<u8>> = OnceLock::new();
    DRAWN.get_or_init(|| {
        let step = FLORAL_MM / f64::from(FLORAL_PIXELS * SUPERSAMPLE);
        let mut out = Vec::with_capacity((FLORAL_PIXELS * FLORAL_PIXELS) as usize);
        for y in 0..FLORAL_PIXELS {
            for x in 0..FLORAL_PIXELS {
                let mut sum = 0.0;
                for sy in 0..SUPERSAMPLE {
                    for sx in 0..SUPERSAMPLE {
                        let at = |p: u32, s: u32| (f64::from(p * SUPERSAMPLE + s) + 0.5) * step;
                        sum += floral(DVec2::new(at(x, sx), at(y, sy)));
                    }
                }
                let mean = sum / f64::from(SUPERSAMPLE * SUPERSAMPLE);
                out.push((mean * 255.0).round() as u8);
            }
        }
        out
    })
}

fn in_colour(rgb: u32, cover: impl Iterator<Item = u8>) -> Vec<u8> {
    let [_, r, g, b] = rgb.to_be_bytes();
    cover.flat_map(|a| [r, g, b, a]).collect()
}

/// One repeat of a built-in motif in `rgb` (sRGB `0xRRGGBB`): the cloth's
/// colour everywhere, its alpha how much of the light the lace stops.
pub fn builtin(motif: LaceMotif, rgb: u32) -> Texture {
    match motif {
        LaceMotif::Floral => Texture {
            width: FLORAL_PIXELS,
            height: FLORAL_PIXELS,
            rgba: in_colour(rgb, floral_cover().iter().copied()),
        },
    }
}

/// The same from the user's image: open where it is transparent, or, when
/// nothing in it is, the darker the more open.
pub fn from_image(image: &Texture, rgb: u32) -> Texture {
    let pixels = image.rgba.as_chunks::<4>().0;
    let cut = pixels.iter().any(|p| p[3] < 255);
    let cover = pixels.iter().map(|[r, g, b, a]| {
        if cut {
            *a
        } else {
            // Rec. 709 luma.
            let luma = 0.2126 * f32::from(*r) + 0.7152 * f32::from(*g) + 0.0722 * f32::from(*b);
            luma.round() as u8
        }
    });
    Texture {
        width: image.width,
        height: image.height,
        rgba: in_colour(rgb, cover),
    }
}

/// The share of the light a motif lets through, on average.
pub fn mean_openness(texture: &Texture) -> f64 {
    let pixels = texture.rgba.as_chunks::<4>().0;
    let cover: u64 = pixels.iter().map(|p| u64::from(p[3])).sum();
    1.0 - cover as f64 / (255.0 * pixels.len().max(1) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Fabric;

    #[test]
    fn the_floral_tiles_and_is_as_open_as_the_fabric_says() {
        let t = builtin(LaceMotif::Floral, 0x102030);
        assert_eq!(&t.rgba[..3], &[0x10, 0x20, 0x30]);
        let open = mean_openness(&t);
        let look = f64::from(Fabric::Lace.look().openness);
        assert!((open - look).abs() < 0.01, "{open} vs {look}");
        for k in 0..40 {
            let along = f64::from(k) * 1.17;
            for p in [DVec2::new(0.0, along), DVec2::new(along, 0.0)] {
                let next = p + DVec2::new(FLORAL_MM, -FLORAL_MM);
                assert_eq!(floral(p + 1e-6), floral(next + 1e-6), "{p}");
            }
        }
    }

    #[test]
    fn an_image_opens_by_its_transparency_else_by_its_darkness() {
        let image = |rgba: Vec<u8>| Texture {
            width: 2,
            height: 1,
            rgba,
        };
        let cut = from_image(&image(vec![0, 0, 0, 255, 255, 255, 255, 40]), 0xFF0000);
        assert_eq!(cut.rgba, [255, 0, 0, 255, 255, 0, 0, 40]);
        let grey = from_image(&image(vec![0, 0, 0, 255, 255, 255, 255, 255]), 0xFF0000);
        assert_eq!(grey.rgba, [255, 0, 0, 0, 255, 0, 0, 255]);
        assert!((mean_openness(&grey) - 0.5).abs() < 1e-9);
    }
}
