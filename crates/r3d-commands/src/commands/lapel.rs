//! Lapels (`docs/specs/78-facings-and-lapels.md`): a front folded back along
//! a roll line, with the facing on it.

use std::collections::BTreeMap;

use r3d_core::{AnyId, EdgeId, Lapel, Panel, PanelId, PointId, Project, Transaction};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::derived::split_followed;
use super::{editable_panel, get_panel};
use crate::drape::{NoFold, folded, on_flap, roll_line, seats};
use crate::error::{CommandError, Invalid, finite};
use crate::spec::{CommandOutput, CommandSpec, Described};

/// A roll line's end this near a corner is that corner (mm).
const CORNER_MM: f64 = 1.0;

/// One end of a roll line, on the piece's outline.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LapelEnd {
    pub edge: EdgeId,
    /// From the edge's start, along it (mm).
    pub at_mm: f64,
}

/// Fold a front back into a lapel.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LapelAdd {
    pub panel: PanelId,
    /// Where the front starts to fold, on its front edge (the break point).
    pub from: LapelEnd,
    /// Where the fold ends, on the neckline or the shoulder.
    pub to: LapelEnd,
    /// Worn folded (default), or flat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folded: Option<bool>,
}

impl Described for LapelAdd {
    const SUMMARY: &'static str = "Give a front a lapel: along a straight roll line between two points of its outline (`from` on the front edge, `to` on the neckline or the shoulder), the smaller part folds back outwards when draped, with the facing sewn to it, which then shows. Face the front first (facing.add), at least as wide as the lapel; both ends get a point there, on the facing too. The line follows its two points in every size; a linked mirror copy folds too. Refused: `invalid.no_flap` when the line leaves the piece or cuts nothing off, `invalid.lapel_partly_faced` when a facing covers only a part of the lapel, `invalid.lapel_buttoned` when a closed button holds the lapel itself to another piece (start the roll line at the top button closed, open the buttons above it, or `folded: false`). A piece has one lapel: another replaces it. Returns the points added.";
}

/// Which corner of its piece an end is, if it is near one.
fn corner(p: &Project, end: LapelEnd) -> Option<PointId> {
    let (edge, len) = (p.edge(end.edge)?, p.edge_length(end.edge)?);
    if end.at_mm <= CORNER_MM {
        Some(edge.start)
    } else if end.at_mm >= len - CORNER_MM {
        Some(edge.end)
    } else {
        None
    }
}

impl CommandSpec for LapelAdd {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let panel = editable_panel(tx, self.panel)?;
        if panel.symmetry.is_some() {
            return Err(CommandError::invalid("panel", Invalid::Symmetric));
        }
        for (field, end) in [("from", self.from), ("to", self.to)] {
            finite(field, &[end.at_mm])?;
            if !panel.contour.contains(&end.edge) {
                return Err(CommandError::invalid(field, Invalid::OtherPanel));
            }
            let len = tx.project().edge_length(end.edge).unwrap_or_default();
            if !(0.0..=len).contains(&end.at_mm) {
                return Err(CommandError::invalid(field, Invalid::OutsideEdge(len)));
            }
        }
        if self.from.edge == self.to.edge {
            return Err(CommandError::invalid("to", Invalid::NoFlap));
        }
        let ends = [self.from, self.to].map(|end| (end, corner(tx.project(), end)));
        let at: BTreeMap<EdgeId, Vec<f64>> = ends
            .iter()
            .filter(|(_, corner)| corner.is_none())
            .map(|(end, _)| (end.edge, vec![end.at_mm]))
            .collect();
        let points = split_followed(tx, &at)?.points;
        let added: BTreeMap<EdgeId, PointId> = at.into_keys().zip(points.iter().copied()).collect();
        let point = |(end, corner): (LapelEnd, Option<PointId>)| {
            corner
                .or_else(|| added.get(&end.edge).copied())
                .ok_or_else(|| CommandError::internal("the roll line's end has no point"))
        };
        let [from, to] = ends.map(point);
        let (from, to) = (from?, to?);
        if from == to {
            return Err(CommandError::invalid("to", Invalid::NoFlap));
        }
        let panel = get_panel(tx.project(), self.panel)?;
        let lapel = Some(Lapel {
            from,
            to,
            folded: self.folded.unwrap_or(true),
        });
        tx.put_panel(self.panel, Panel { lapel, ..panel });
        fault_of(tx.project(), self.panel)
            .map_or(Ok(()), |why| Err(CommandError::invalid("panel", why)))?;
        Ok(CommandOutput::created(
            points.into_iter().map(AnyId::from).collect(),
        ))
    }
}

/// Fold a lapel, or lay it flat.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LapelSet {
    pub panel: PanelId,
    /// Worn folded, or flat as a jacket buttoned up.
    pub folded: bool,
}

impl Described for LapelSet {
    const SUMMARY: &'static str = "Wear a front's lapel folded back, or flat (a jacket buttoned up to the neck); a linked mirror copy's too. Folding is refused as in lapel.add.";
}

/// The drawn piece whose lapel piece `id` has: itself, or the one it
/// mirrors.
fn drawn(p: &Project, id: PanelId) -> Result<(PanelId, Lapel), CommandError> {
    let panel = get_panel(p, id)?;
    let source = panel.mirror_of.as_ref().map_or(id, |link| link.source);
    let lapel = get_panel(p, source)?.lapel;
    lapel
        .map(|lapel| (source, lapel))
        .ok_or(CommandError::invalid("panel", Invalid::NoLapel))
}

impl CommandSpec for LapelSet {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let (id, lapel) = drawn(tx.project(), self.panel)?;
        let panel = get_panel(tx.project(), id)?;
        let lapel = Some(Lapel {
            folded: self.folded,
            ..lapel
        });
        put_if_changed!(tx, panel, put_panel, id, Panel { lapel, ..panel });
        Ok(CommandOutput::default())
    }
}

/// Take a lapel away.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LapelRemove {
    pub panel: PanelId,
}

impl Described for LapelRemove {
    const SUMMARY: &'static str = "Take a front's lapel away, and its linked mirror copy's: the front lies flat again. The two points it was drawn between stay.";
}

impl CommandSpec for LapelRemove {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let (id, _) = drawn(tx.project(), self.panel)?;
        let panel = get_panel(tx.project(), id)?;
        tx.put_panel(
            id,
            Panel {
                lapel: None,
                ..panel
            },
        );
        Ok(CommandOutput::default())
    }
}

/// After a step: a lapel goes with the points its roll line was drawn
/// between.
pub(crate) fn settle_lapels(tx: &mut Transaction<'_>) {
    let p = tx.project();
    let lost: Vec<(PanelId, Panel)> = p
        .panels()
        .iter()
        .filter(|(id, panel)| {
            panel.lapel.is_some_and(|lapel| {
                let on = |point| p.point(point).is_some_and(|x| x.panel == **id);
                !on(lapel.from) || !on(lapel.to)
            })
        })
        .map(|(id, panel)| (*id, panel.clone()))
        .collect();
    for (id, panel) in lost {
        tx.put_panel(
            id,
            Panel {
                lapel: None,
                ..panel
            },
        );
    }
}

/// Why piece `id`'s lapel cannot be, if it cannot.
fn fault_of(p: &Project, id: PanelId) -> Option<Invalid> {
    let why = |e: NoFold| match e {
        NoFold::NoFlap => Invalid::NoFlap,
        NoFold::PartlyCovered => Invalid::LapelPartlyFaced,
    };
    if let Err(e) = roll_line(p, id)? {
        return Some(why(e));
    }
    if !p.panel(id)?.lapel?.folded {
        return None;
    }
    let buttoned = p
        .buttons()
        .values()
        .filter(|b| b.closed && b.panel != b.hole.panel)
        .flat_map(|b| [(b.panel, b.at), (b.hole.panel, b.hole.at)])
        .any(|(panel, at)| panel == id && on_flap(p, id, at));
    if buttoned {
        return Some(Invalid::LapelButtoned);
    }
    folded(p, &seats(p), id).err().map(why)
}

/// A lapel that cannot be as it is, and why.
pub(crate) fn lapel_fault(p: &Project) -> Option<Invalid> {
    p.panels()
        .iter()
        .filter(|(_, panel)| panel.lapel.is_some())
        .find_map(|(id, _)| fault_of(p, *id))
}
