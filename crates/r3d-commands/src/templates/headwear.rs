//! A choker, a beret and a bucket hat (spec 80), drafted from the girth of
//! the avatar's neck, or of its head with its hair, where they are worn.

use std::f64::consts::PI;

use r3d_core::Around;
use r3d_geom::DVec2;

use super::{Draft, Piece, Sizes, mm, p, stretch};
use crate::drape::WornAt;
use crate::error::CommandError;

/// A choker's height, and a beret's band's (mm).
const CHOKER_MM: f64 = 20.0;
const BAND_MM: f64 = 30.0;
/// Gores in a crown. The more there are, the rounder: down the sides of a
/// gore the cloth is longer than down its middle, by 13 % on a sixth of a
/// disc, and the seams of six stood out as the corners of a hexagon.
const GORES: usize = 8;
/// How much farther out than its band a beret reaches, how long its
/// underside is and what its top has beyond a flat disc (mm).
const BERET_OUT_MM: f64 = 45.0;
const BERET_UNDER_MM: f64 = 55.0;
const BERET_SLACK_MM: f64 = 10.0;
/// A bucket hat's brim: its depth, and its hem over the head's girth.
const BRIM_MM: f64 = 60.0;
const BRIM_FLARE: f64 = 1.3;
/// Its side, up to where the crown turns in, and its girth there over the
/// head's.
const SIDE_MM: f64 = 60.0;
const SIDE_TAPER: f64 = 0.92;
/// How much higher than a band its line sits (cm): its brim comes down
/// over the eyebrows otherwise.
const BUCKET_UP_CM: f64 = 1.5;
/// How far a brim's hem is bowed in the middle of a gore (mm):
/// straight hems make a polygon.
const HEM_BOW_MM: f64 = 5.0;

/// An outline's point (mm) and the curve of the edge leaving it.
type Corner = (DVec2, Option<[DVec2; 2]>);

/// A band in one piece around the neck, closed behind.
pub(super) fn choker(d: &mut Draft, s: &Sizes, worn: &WornAt) -> Result<(), CommandError> {
    let band = band(d, mm("girth_cm", s.girth_cm)?, CHOKER_MM)?;
    d.place(&band, Around::Neck, 0.0, worn.height_cm + CHOKER_MM / 20.0)
}

/// Gores widening from a band, then closing to a point.
pub(super) fn beret(d: &mut Draft, s: &Sizes, worn: &WornAt) -> Result<(), CommandError> {
    let girth = mm("girth_cm", s.girth_cm)?;
    let half = |girth: f64| girth / GORES as f64 / 2.0;
    let out = girth / (2.0 * PI) + BERET_OUT_MM;
    let (low, rim) = (half(girth), half(2.0 * PI * out));
    let top = BERET_UNDER_MM + out + BERET_SLACK_MM;
    let side = [
        (
            p(low, 0.0),
            Some([
                p(low + 0.6 * (rim - low), 0.35 * BERET_UNDER_MM),
                p(rim, 0.6 * BERET_UNDER_MM),
            ]),
        ),
        (
            p(rim, BERET_UNDER_MM),
            Some([
                p(rim, BERET_UNDER_MM + 0.15 * out),
                p(0.3 * rim, top - 0.3 * out),
            ]),
        ),
        (p(0.0, top), None),
    ];
    let band_top = worn.height_cm + BAND_MM / 20.0;
    let gores = crown(d, &side, 0.0, band_top)?;
    let band = band(d, girth, BAND_MM)?;
    d.interface(band.id)?;
    d.place(&band, Around::Head, 0.0, band_top)?;
    // The band's top runs from the back round by the left, each gore on
    // its own stretch of it.
    let top_edge = band.edge(2)?;
    for (gore, angle) in &gores {
        let middle = girth * (0.5 - angle / 360.0);
        d.sew_sides(
            stretch(gore.edge(0)?, None, None, false),
            stretch(
                top_edge,
                Some((middle - low).max(0.0)),
                Some((middle + low).min(girth)),
                true,
            ),
        )?;
    }
    Ok(())
}

/// Gores, each with its share of the brim, stiffened all over.
pub(super) fn bucket_hat(d: &mut Draft, s: &Sizes, worn: &WornAt) -> Result<(), CommandError> {
    let girth = mm("girth_cm", s.girth_cm)?;
    let half = girth / GORES as f64 / 2.0;
    let crown_top = girth * SIDE_TAPER / (2.0 * PI);
    let turn = p(half * SIDE_TAPER, BRIM_MM + SIDE_MM);
    let tip = p(0.0, turn.y + crown_top);
    let side = [
        (p(half * BRIM_FLARE, 0.0), None),
        (p(half, BRIM_MM), None),
        (
            turn,
            Some([
                p(turn.x * 0.95, turn.y + 0.2 * crown_top),
                p(turn.x * 0.4, tip.y - 0.35 * crown_top),
            ]),
        ),
        (tip, None),
    ];
    // How high the brim's hem is under the head's line, flared as it is.
    let out = girth * (BRIM_FLARE - 1.0) / (2.0 * PI);
    let drop = (BRIM_MM * BRIM_MM - out * out).max(0.0).sqrt();
    let bottom = worn.height_cm + BUCKET_UP_CM - drop / 10.0;
    for (gore, _) in crown(d, &side, HEM_BOW_MM, bottom)? {
        d.interface(gore.id)?;
    }
    Ok(())
}

/// A band `length` long sewn to itself.
fn band(d: &mut Draft, length: f64, height: f64) -> Result<Piece, CommandError> {
    let half = length / 2.0;
    let band = d.panel(
        "Band",
        &[
            (p(-half, 0.0), None),
            (p(half, 0.0), None),
            (p(half, height), None),
            (p(-half, height), None),
        ],
    )?;
    d.sew(band.edge(1)?, band.edge(3)?)?;
    Ok(band)
}

/// Gores alike, sewn side by side around the head from `bottom_cm`
/// above the floor, a seam in front and one behind: `side` is their right
/// one, from the bottom up to the tip, `bow` how far their bottom edge is
/// bowed down (mm). Each with its angle, −180 to 180°.
fn crown(
    d: &mut Draft,
    side: &[Corner],
    bow: f64,
    bottom_cm: f64,
) -> Result<Vec<(Piece, f64)>, CommandError> {
    let flip = |q: DVec2| p(-q.x, q.y);
    // Counter-clockwise: the bottom, the right side up, the left one down.
    let edges = side.len().saturating_sub(1);
    let mut outline: Vec<Corner> = Vec::new();
    outline.extend(side.first().map(|(q, _)| {
        // A cubic's middle is three quarters of the way to its handles.
        let handle = |x: f64| p(x, q.y - bow / 0.75);
        let hem = (bow > 0.0).then(|| [handle(-0.4 * q.x), handle(0.4 * q.x)]);
        (flip(*q), hem)
    }));
    outline.extend(side.iter().take(edges).copied());
    for pair in side.windows(2).rev() {
        if let [(_, curve), (above, _)] = pair {
            outline.push((flip(*above), curve.map(|[a, b]| [flip(b), flip(a)])));
        }
    }
    let height = side.last().map_or(0.0, |(q, _)| q.y);
    let mut gores = Vec::new();
    for k in 0..GORES {
        let angle = (k as f64 + 0.5) * 360.0 / GORES as f64 - 180.0;
        let gore = d.panel(&format!("Gore {}", k + 1), &outline)?;
        let at = angle.rem_euclid(360.0);
        d.place(&gore, Around::Head, at, bottom_cm + height / 10.0)?;
        gores.push((gore, angle));
    }
    for ((gore, _), (next, _)) in gores.iter().zip(gores.iter().cycle().skip(1)) {
        for e in 1..=edges {
            d.sew(gore.edge(e)?, next.edge(2 * edges + 1 - e)?)?;
        }
    }
    Ok(gores)
}
