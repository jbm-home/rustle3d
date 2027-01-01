//! A hoop skirt (spec 88): gores sewn side by side, each crossed by the
//! hoops' channels, hanging from a waistband.

use std::f64::consts::PI;

use r3d_core::{Around, HoopMaterial, Hoops};
use r3d_geom::DVec2;

use super::{Draft, Piece, Sizes, WAISTBAND_MM, line_side, mm, p, stretch, whole};
use crate::commands::{HoopAdd, waist_height_cm};
use crate::error::{CommandError, Invalid};
use crate::spec::CommandSpec;

/// How many hoops, the hem's included.
pub(super) const HOOP_COUNT: (u32, u32) = (3, 6);
/// The gores, half of them on each half of the waistband.
const GORES: usize = 8;
/// A skirt widens by at most this much for its length: steeper, its cloth
/// would lie nearly flat.
const STEEPEST: f64 = 0.8;

/// Where the skirt is cut across a gore: at the waist, then at each hoop.
#[derive(Clone, Copy, Debug)]
struct Ring {
    /// Half the gore's width, straight across (mm).
    half: f64,
    /// How high its ends are on the gore (mm).
    y: f64,
    /// Half the angle of the arc it is cut along.
    turn: f64,
}

impl Ring {
    fn right(&self) -> DVec2 {
        p(self.half, self.y)
    }

    fn left(&self) -> DVec2 {
        p(-self.half, self.y)
    }

    /// The arc's controls from its left end to its right one.
    fn arc(&self) -> [DVec2; 2] {
        let radius = self.half / self.turn.sin();
        let reach = 4.0 / 3.0 * (self.turn / 2.0).tan() * radius;
        let (sin, cos) = self.turn.sin_cos();
        [
            self.left() + p(cos, -sin) * reach,
            self.right() - p(cos, sin) * reach,
        ]
    }
}

/// The rings of a skirt `len` long down its cloth, from a waist to a hem of
/// these radii (mm), evenly spaced down it: between two hoops the cloth is
/// drawn straight, a cone from the waist to the hem. Not a bell: nearly
/// flat over the hips, it turned inside out as the avatar walked (spec 88).
fn rings(waist: f64, hem: f64, len: f64, hoops: Hoops) -> Result<Vec<Ring>, CommandError> {
    let n = f64::from(hoops.count);
    let slant = len / n;
    // The sine of the cone's half angle.
    let slope = (hem - waist) / len;
    if slope > STEEPEST || slope <= 0.0 {
        let most = waist + len * STEEPEST;
        let range = Invalid::Range((waist / 5.0).ceil(), (most / 5.0).floor());
        return Err(CommandError::invalid("hem_cm", range));
    }
    let turn = (PI / GORES as f64 * slope).max(1e-3);
    let mut out: Vec<Ring> = Vec::new();
    for k in 0..=hoops.count {
        let radius = waist + (hem - waist) * f64::from(k) / n;
        let arc = 2.0 * PI * radius / GORES as f64;
        let half = arc / (2.0 * turn) * turn.sin();
        let y = out.last().map_or(0.0, |above| {
            let out = half - above.half;
            above.y - (slant * slant - out * out).max(0.0).sqrt()
        });
        out.push(Ring { half, y, turn });
    }
    Ok(out)
}

pub(super) fn hoop_skirt(d: &mut Draft, s: &Sizes, hoops: Hoops) -> Result<(), CommandError> {
    let (low, high) = HOOP_COUNT;
    if !(low..=high).contains(&hoops.count) {
        let range = Invalid::Range(f64::from(low), f64::from(high));
        return Err(CommandError::invalid("count", range));
    }
    let waist = mm("waist_cm", s.waist_cm)?;
    // The band lies across the waist; the skirt starts under it.
    let len = mm("length_cm", s.length_cm)? - WAISTBAND_MM / 2.0;
    super::positive("length_cm", len)?;
    let hem = mm("hem_cm", s.hem_cm)? / 2.0;
    let rings = rings(waist / (2.0 * PI), hem, len, hoops)?;
    let bottom = rings.last().map_or(0.0, |r| r.y);
    let rings: Vec<Ring> = rings
        .into_iter()
        .map(|r| Ring {
            y: r.y - bottom,
            ..r
        })
        .collect();
    let (Some(top), Some(low)) = (rings.first(), rings.last()) else {
        return Err(CommandError::internal("a hoop skirt without hoops"));
    };
    let n = rings.len() - 1;
    // Edges: 0 the hem, 1 to n up the right side, n + 1 the waist, then n
    // down the left side.
    let mut outline = vec![(low.left(), Some(low.arc()))];
    outline.extend(rings.iter().skip(1).rev().map(|r| (r.right(), None)));
    let [a, b] = top.arc();
    outline.push((top.right(), Some([b, a])));
    outline.extend(rings.iter().take(n).map(|r| (r.left(), None)));
    let mut gores: Vec<(Piece, f64)> = Vec::new();
    for k in 0..GORES {
        let angle = (k as f64 + 0.5) * 360.0 / GORES as f64;
        let angle = if angle > 180.0 { angle - 360.0 } else { angle };
        gores.push((d.panel(&format!("Gore {}", k + 1), &outline)?, angle));
    }
    for ((a, _), (b, _)) in gores.iter().zip(gores.iter().cycle().skip(1)) {
        for k in 1..=n {
            d.sew(a.edge(k)?, b.edge(2 * n + 2 - k)?)?;
        }
    }
    // The hem's hoop first, on the hem itself.
    for (k, ring) in rings.iter().enumerate().skip(1).rev() {
        let mut sides = Vec::new();
        for (gore, _) in &gores {
            sides.push(if k == n {
                whole(gore.edge(0)?)
            } else {
                line_side(d.line(gore, ring.left(), &[(ring.right(), Some(ring.arc()))])?)
            });
        }
        d.created.extend(
            HoopAdd {
                sides,
                material: None,
            }
            .apply(d.tx)?
            .created,
        );
    }
    let half = waist / 2.0;
    let band_top = waist_height_cm(d.tx.project())? + WAISTBAND_MM / 20.0;
    let mut bands = Vec::new();
    for (name, middle) in [("Waistband front", 0.0), ("Waistband back", 180.0)] {
        let band = d.panel(
            name,
            &[
                (p(-half / 2.0, 0.0), None),
                (p(half / 2.0, 0.0), None),
                (p(half / 2.0, WAISTBAND_MM), None),
                (p(-half / 2.0, WAISTBAND_MM), None),
            ],
        )?;
        d.interface(band.id)?;
        d.place(&band, Around::Body, middle, band_top)?;
        for (gore, angle) in &gores {
            let from_middle = (angle - middle + 540.0).rem_euclid(360.0) - 180.0;
            if from_middle.abs() > 90.0 {
                continue;
            }
            let at = half * (from_middle + 90.0) / 180.0;
            let width = waist / GORES as f64;
            d.sew_sides(
                stretch(
                    band.edge(0)?,
                    Some((at - width / 2.0).max(0.0)),
                    Some((at + width / 2.0).min(half)),
                    false,
                ),
                stretch(gore.edge(n + 1)?, None, None, true),
            )?;
        }
        bands.push(band);
    }
    if let [front, back] = bands.as_slice() {
        d.sew(front.edge(1)?, back.edge(3)?)?;
        d.sew(front.edge(3)?, back.edge(1)?)?;
        // The steel's weight would stretch the band down over the hips.
        let tape = HoopAdd {
            sides: vec![whole(front.edge(0)?), whole(back.edge(0)?)],
            material: Some(HoopMaterial::Tape),
        };
        d.created.extend(tape.apply(d.tx)?.created);
    }
    for (gore, angle) in &gores {
        d.place(gore, Around::Body, *angle, band_top - WAISTBAND_MM / 10.0)?;
    }
    Ok(())
}
