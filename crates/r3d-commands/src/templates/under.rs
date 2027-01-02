//! What is worn under a skirt to hold it open (spec 88): which skirt it
//! goes under, and how long it is then.

use std::f64::consts::PI;

use r3d_core::{Around, GarmentId, Panel, PanelId, Project};

use super::{Sizes, Template, avatar_of, round1};
use crate::commands::waist_height_cm;
use crate::error::CommandError;

/// A garment around the body that hangs lower than this much of the
/// waist's height is a skirt or a gown, not a top.
const SKIRT_REACHES: f64 = 0.65;
/// Pieces whose bottoms are this close to the lowest are its hem's (mm).
const HEM_MM: f64 = 100.0;
/// How much shorter than the skirt over it (cm).
const SHORTER_CM: f64 = 5.0;
/// A petticoat opens a skirt at least this wide at its hem, for the hips.
const PETTICOAT_OPENS: f64 = 1.5;
/// A piece placed this close to the waist hangs from it (mm).
const FROM_WAIST_MM: f64 = 100.0;

/// The skirt worn over what is drafted.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Over {
    /// Its rank among the garments, 0 next to the body.
    pub layer: u32,
    /// How long it hangs from the waist.
    length_cm: f64,
}

/// The innermost skirt of `p` wide enough at its hem for `template` in
/// `sizes` to go under it: none for a template worn on its own.
pub(crate) fn skirt_over(
    p: &Project,
    template: Template,
    sizes: Sizes,
) -> Result<Option<Over>, CommandError> {
    let waist_cm = waist_height_cm(p)?;
    let sizes = sizes.resolve(template, &avatar_of(p), waist_cm);
    let widest = 10.0
        * match template {
            Template::HoopSkirt => sizes.hem_cm.unwrap_or_default() * PI,
            Template::Petticoat => sizes.hips_cm.unwrap_or_default() * PETTICOAT_OPENS,
            _ => return Ok(None),
        };
    let waist = waist_cm * 10.0;
    let order = p.garments_by_layer();
    Ok((0u32..).zip(order).find_map(|(layer, garment)| {
        // One that is not draped covers nothing.
        p.garments().get(&garment).filter(|g| g.draped)?;
        let (low, width) = hem(p, garment, waist)?;
        (low < waist * SKIRT_REACHES && width >= widest).then_some(Over {
            layer,
            length_cm: (waist - low) / 10.0,
        })
    }))
}

/// How high `garment`'s lowest pieces around the body end and how wide
/// they are together (mm).
fn hem(p: &Project, garment: GarmentId, waist: f64) -> Option<(f64, f64)> {
    let pieces: Vec<(f64, f64)> = p
        .panels()
        .iter()
        .filter(|(_, panel)| panel.garment == garment)
        .filter_map(|(id, panel)| bottom(p, *id, panel, waist))
        .collect();
    let low = pieces.iter().map(|(y, _)| *y).reduce(f64::min)?;
    let hem = pieces.iter().filter(|(y, _)| *y <= low + HEM_MM);
    Some((low, hem.map(|(_, width)| width).sum()))
}

/// How high a piece around the body ends and how wide it is (mm).
fn bottom(p: &Project, id: PanelId, panel: &Panel, waist: f64) -> Option<(f64, f64)> {
    let place = panel.placement.filter(|at| at.around == Around::Body)?;
    let b = p.panel_bounding_box(id)?;
    let size = b.max - b.min;
    let top = place.top_cm * 10.0;
    // Down its middle when it hangs from the waist: half a circle skirt is
    // taller than it hangs, its waist curving down between its ends.
    let hangs = if (top - waist).abs() < FROM_WAIST_MM {
        down_the_middle(&p.panel_outline(id)?, (b.min.x + b.max.x) / 2.0)?
    } else {
        size.y
    };
    Some((top - hangs, size.x))
}

/// How tall `outline` is at `x`.
fn down_the_middle(outline: &[r3d_geom::DVec2], x: f64) -> Option<f64> {
    let next = outline.iter().cycle().skip(1);
    let heights = outline.iter().zip(next).filter_map(|(a, b)| {
        let across = (a.x <= x) != (b.x <= x);
        across.then(|| a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x))
    });
    let (low, high) = heights.fold((f64::MAX, f64::MIN), |(l, h), y| (l.min(y), h.max(y)));
    (high > low).then_some(high - low)
}

impl Sizes {
    /// Its length, when none is given, following the skirt `over` it.
    pub(crate) fn under(self, over: Option<Over>, usual_cm: Option<f64>) -> Sizes {
        let follows = over.map(|o| round1(o.length_cm - SHORTER_CM));
        let length = follows.map(|l| usual_cm.map_or(l, |u| l.min(u)));
        Sizes {
            length_cm: self.length_cm.or(length),
            ..self
        }
    }
}
