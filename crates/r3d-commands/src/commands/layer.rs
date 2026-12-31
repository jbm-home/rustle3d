//! Which pieces of a garment lie under or over the others (spec 68): a
//! facing or a lining under the main cloth, a band over it.

use std::collections::BTreeSet;

use r3d_core::{Button, MAX_TIER, Panel, PanelId, Placement, Project, Transaction};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::seam::sharers;
use super::{get_panel, mirror_family};
use crate::drape::{Fronts, seats};
use crate::error::{CommandError, Invalid};
use crate::spec::{CommandOutput, CommandSpec, Described};

/// Which side of another piece a piece goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Goes {
    /// Nearer the body: a facing, a lining.
    Under,
    /// Farther out: a band, a trim.
    Over,
}

impl Goes {
    /// Where `piece` lies from `other`, two pieces of one garment; none
    /// when both lie together.
    pub(crate) fn between(piece: &Panel, other: &Panel) -> Option<Self> {
        match piece.tier.cmp(&other.tier) {
            std::cmp::Ordering::Less => Some(Goes::Under),
            std::cmp::Ordering::Equal => None,
            std::cmp::Ordering::Greater => Some(Goes::Over),
        }
    }
}

/// Put `panels`, with the pieces they mirror and their copies, under or
/// over `other`: on the nearest layer there that none of `there`, nor a
/// piece sewn to the same stretch as one of them, lies on.
pub(super) fn put_beside(
    tx: &mut Transaction<'_>,
    panels: &[PanelId],
    goes: Goes,
    other: PanelId,
    there: &[PanelId],
) -> Result<(), CommandError> {
    let (field, step) = match goes {
        Goes::Under => ("under", -1),
        Goes::Over => ("over", 1),
    };
    let p = tx.project();
    let on = get_panel(p, other)?;
    let moved = families(p, panels)?;
    for id in &moved {
        if *id == other {
            return Err(CommandError::invalid(field, Invalid::OwnLayer));
        }
        if get_panel(p, *id)?.garment != on.garment {
            return Err(CommandError::invalid(field, Invalid::OtherGarment));
        }
    }
    let taken: BTreeSet<i8> = sharers(p, &moved)
        .iter()
        .chain(there)
        .filter(|id| !moved.contains(id))
        .filter_map(|id| Some(p.panel(*id)?.tier))
        .collect();
    let mut tier = on.tier + step;
    while taken.contains(&tier) {
        tier += step;
    }
    if !(-MAX_TIER..=MAX_TIER).contains(&tier) {
        return Err(CommandError::invalid(field, Invalid::TooManyLayers));
    }
    for id in moved {
        let panel = get_panel(tx.project(), id)?;
        if panel.tier != tier {
            tx.put_panel(id, Panel { tier, ..panel });
        }
    }
    Ok(())
}

/// Place the pieces under or over others that are not placed yet where one
/// they are sewn to is: they drape with it.
pub(crate) fn settle_layers(tx: &mut Transaction<'_>) {
    loop {
        let p = tx.project();
        let found = p.panels().iter().find_map(|(id, panel)| {
            if panel.tier == 0 || panel.placement.is_some() {
                return None;
            }
            let place = sewn_to(p, *id).find_map(|other| p.panel(other)?.placement)?;
            let placement = Some(Placement {
                centre_x_mm: None,
                ..place
            });
            Some((
                *id,
                Panel {
                    placement,
                    ..panel.clone()
                },
            ))
        });
        let Some((id, panel)) = found else {
            return;
        };
        tx.put_panel(id, panel);
    }
}

/// The other pieces of its garment that piece `id` is sewn to.
pub(super) fn sewn_to(p: &Project, id: PanelId) -> impl Iterator<Item = PanelId> {
    let garment = p.panel(id).map(|x| x.garment);
    p.seams().values().filter_map(move |s| {
        let other = match (p.side_panel(&s.a)?, p.side_panel(&s.b)?) {
            (a, b) if a == id => b,
            (a, b) if b == id => a,
            _ => return None,
        };
        (other != id && p.panel(other).map(|x| x.garment) == garment).then_some(other)
    })
}

/// A piece between a button and its buttonhole that nothing tells which of
/// the two it goes with, if any: the pieces are of two garments, or each
/// has buttonholes for the other's buttons ([`Fronts::of`]).
pub(crate) fn between_buttons(p: &Project) -> Option<PanelId> {
    if p.buttons().is_empty() || p.panels().values().all(|x| x.tier == 0) {
        return None;
    }
    let seats = seats(p);
    let fronts = Fronts::of(p, &seats);
    let buttoned: Vec<&Button> = p
        .buttons()
        .values()
        .filter(|b| b.panel != b.hole.panel && !fronts.iter().any(|f| f.closed_by(b)))
        .collect();
    seats.iter().find_map(|(id, seat)| {
        let under = p.panel(*id)?.tier < 0;
        let caught = buttoned.iter().any(|b| {
            // The buttonhole's piece lies over the button's.
            let (host, at) = if under {
                (b.hole.panel, b.hole.at)
            } else {
                (b.panel, b.at)
            };
            host == seat.host && seat.covers(p, *id, at)
        });
        caught.then_some(*id)
    })
}

/// `panels` with the pieces they mirror and their linked copies.
fn families(p: &Project, panels: &[PanelId]) -> Result<Vec<PanelId>, CommandError> {
    let mut out = Vec::new();
    for id in panels {
        get_panel(p, *id)?;
        out.extend(mirror_family(p, *id));
    }
    out.sort_unstable();
    out.dedup();
    Ok(out)
}

/// Put pieces under or over another piece of their garment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PanelSetLayer {
    /// Pieces of one garment (a facing's front and back).
    pub panels: Vec<PanelId>,
    /// The piece they go under, nearer the body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub under: Option<PanelId>,
    /// Or the piece they go over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub over: Option<PanelId>,
}

impl Described for PanelSetLayer {
    const SUMMARY: &'static str = "Put pieces `under` another piece of their garment (a facing, a lining) or `over` it (a band, a trim); with neither, back with the main cloth. Pieces sewn to the same edge lie on different layers: it takes the nearest free one on that side. Sewn to that piece, they start on it when the garment drapes, wherever they are drawn (mirrored or not), and stay on their side of it; no panel.place is needed. Linked mirror copies follow. seam.add does the same in one step with `b_goes`. Garments worn over each other are ordered by garment.set_layer.";
}

impl CommandSpec for PanelSetLayer {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        if self.panels.is_empty() {
            return Err(CommandError::invalid("panels", Invalid::Empty));
        }
        match (self.under, self.over) {
            (Some(other), None) => put_beside(tx, &self.panels, Goes::Under, other, &[])?,
            (None, Some(other)) => put_beside(tx, &self.panels, Goes::Over, other, &[])?,
            (None, None) => {
                for id in families(tx.project(), &self.panels)? {
                    let panel = get_panel(tx.project(), id)?;
                    if panel.tier != 0 {
                        tx.put_panel(id, Panel { tier: 0, ..panel });
                    }
                }
            }
            (Some(_), Some(_)) => return Err(CommandError::invalid("over", Invalid::Format)),
        }
        Ok(CommandOutput::default())
    }
}
