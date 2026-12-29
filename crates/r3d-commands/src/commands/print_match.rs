//! Prints matched across seams (`docs/specs/79-matched-prints.md`): which
//! piece's print goes on from which, and where.

use r3d_core::seam::polyline_length;
use r3d_core::{
    ButtonId, GarmentId, Panel, PanelId, PrintMatch, PrintPlacement, Project, SeamId, Transaction,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::garment::garment;
use super::get_panel;
use crate::error::{CommandError, Invalid, finite};
use crate::matched::{between, report, usual};
use crate::spec::{CommandOutput, CommandSpec, Described};

/// Say what the print of piece `id` follows; nothing when it is gone.
fn follow(tx: &mut Transaction<'_>, id: PanelId, follows: Option<PrintMatch>) {
    let Some(panel) = tx.project().panel(id).cloned() else {
        return;
    };
    let print = PrintPlacement {
        follows,
        ..panel.print
    };
    put_if_changed!(tx, panel, put_panel, id, Panel { print, ..panel });
}

/// Make a piece's print go on from another piece's.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PanelMatchPrint {
    /// The piece that follows: its print is shifted.
    pub panel: PanelId,
    /// The piece it follows, sewn or buttoned to it.
    pub to: PanelId,
    /// The seam they are matched on; omitted: the one between them that is
    /// seen most, else their buttons.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seam: Option<SeamId>,
    /// Or the button they are matched at (two fronts, which are not sewn).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub button: Option<ButtonId>,
    /// Where along the seam's side a, from its start (mm); omitted: its
    /// middle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_mm: Option<f64>,
}

impl Described for PanelMatchPrint {
    const SUMMARY: &'static str = "Match a piece's print (checks, stripes, a motif) to the piece it is sewn or buttoned to: `panel` is shifted on the cloth, never turned, by the smallest shift that shows the same place of the print on both at one point of their seam. Away from that point the print parts as the two edges and their grains do. The shift is worked out again after every change, in every size; the piece's own shift (panel.set_print_placement) waits meanwhile, its turn still counts. A piece follows one other at most: another match replaces it. Refused: `invalid.no_print`, `invalid.other_cloth` when the two are not cut in the same cloth, `invalid.not_beside` when they are neither sewn nor buttoned together there, `invalid.print_loop` when `to` already follows `panel`. garment.match_prints does a whole garment, print.check measures.";
}

/// Whether `at` is between `a` and `b`.
fn joins(p: &Project, at: &PrintMatch, a: PanelId, b: PanelId) -> bool {
    p.meeting(at)
        .is_some_and(|m| m.iter().all(|(id, _)| *id == a || *id == b))
}

impl CommandSpec for PanelMatchPrint {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let p = tx.project();
        for id in [self.panel, self.to] {
            get_panel(p, id)?;
        }
        if self.panel == self.to {
            return Err(CommandError::invalid("to", Invalid::OnePiece));
        }
        let cloth = p.cloth_ref(self.panel);
        if cloth != p.cloth_ref(self.to) {
            return Err(CommandError::invalid("to", Invalid::OtherCloth));
        }
        if p.cloth_of(self.panel).is_none_or(|c| c.motif().is_none()) {
            return Err(CommandError::invalid("panel", Invalid::NoPrint));
        }
        let (field, at) = match (self.seam, self.button) {
            (Some(_), Some(_)) => return Err(CommandError::invalid("button", Invalid::Format)),
            (Some(id), None) => {
                if !p.seams().contains_key(&id) {
                    return Err(CommandError::not_found(id));
                }
                ("seam", Some(PrintMatch::middle(id)))
            }
            (None, Some(id)) => {
                if !p.buttons().contains_key(&id) {
                    return Err(CommandError::not_found(id));
                }
                ("button", Some(PrintMatch::Button { id }))
            }
            (None, None) => ("to", between(p, self.panel, self.to)),
        };
        let at = at
            .filter(|at| joins(p, at, self.panel, self.to))
            .ok_or_else(|| CommandError::invalid(field, Invalid::NotBeside))?;
        let at = match (at, self.at_mm) {
            (PrintMatch::Seam { id, .. }, at_mm) => {
                if let Some(mm) = at_mm {
                    finite("at_mm", &[mm])?;
                    let side = p.seams().get(&id).and_then(|s| p.side_length(&s.a));
                    let length = side.unwrap_or_default();
                    if !(0.0..=length).contains(&mm) {
                        return Err(CommandError::invalid("at_mm", Invalid::Range(0.0, length)));
                    }
                }
                PrintMatch::Seam { id, at_mm }
            }
            (at, None) => at,
            // A button is a place already.
            (_, Some(_)) => return Err(CommandError::invalid("at_mm", Invalid::Format)),
        };
        if p.print_descends(self.to, self.panel) {
            return Err(CommandError::invalid("to", Invalid::PrintLoop));
        }
        follow(tx, self.panel, Some(at));
        Ok(CommandOutput::default())
    }

    fn merge_key(&self) -> Option<String> {
        Some(format!("panel.match_print:{}", self.panel))
    }
}

/// Let a piece's print go its own way.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PanelUnmatchPrint {
    pub panel: PanelId,
}

impl Described for PanelUnmatchPrint {
    const SUMMARY: &'static str = "Stop matching a piece's print to another piece's: it lies again as panel.set_print_placement put it. The pieces that follow this one still do.";
}

impl CommandSpec for PanelUnmatchPrint {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        get_panel(tx.project(), self.panel)?;
        follow(tx, self.panel, None);
        Ok(CommandOutput::default())
    }
}

/// Match the print of a whole garment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GarmentMatchPrints {
    /// Defaults to the project's garment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub garment: Option<GarmentId>,
}

impl Described for GarmentMatchPrints {
    const SUMMARY: &'static str = "Match a garment's print (checks, stripes) from piece to piece, where it shows most first: from the front with the buttonholes (else the frontmost piece) to the other front, the patch pockets, the side seams and the back, then the sleeves at the armhole, the yoke and the collar at the centre back. Each piece follows one other, as panel.match_print does; pieces matched already stay as they are, so run it again after adding a piece. Each printed cloth of the garment is matched apart; one whose repeat is under 5 mm is left alone. Around a body one seam cannot be matched: `report` gives `matched` (each `panel`, the one it follows `to`, and the `seam` or `button`) and `left_over`, the places where the print does not run on, with how far it is off as print.check says it (null for an image with no height given: print.check reads it). Refused with `invalid.no_print` when the garment has no print.";
}

impl CommandSpec for GarmentMatchPrints {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let (id, g) = garment(tx, self.garment)?;
        if g.cloths().all(|(_, c)| c.motif().is_none()) {
            return Err(CommandError::invalid("garment", Invalid::NoPrint));
        }
        let made = usual(tx.project(), id);
        for (panel, at) in &made {
            follow(tx, *panel, Some(*at));
        }
        Ok(CommandOutput {
            report: Some(report(tx.project(), id, &made)),
            ..CommandOutput::default()
        })
    }
}

/// A seam became `parts`: the prints matched on it are matched on the one
/// that holds their point.
pub(super) fn follow_parts(tx: &mut Transaction<'_>, whole: SeamId, parts: &[SeamId]) {
    let p = tx.project();
    let lengths: Vec<(SeamId, f64)> = parts
        .iter()
        .filter_map(|id| {
            let line = p.side_polyline(&p.seams().get(id)?.a)?;
            Some((*id, polyline_length(&line)))
        })
        .collect();
    let total: f64 = lengths.iter().map(|(_, l)| l).sum();
    let on_it: Vec<(PanelId, Option<f64>)> = p
        .panels()
        .iter()
        .filter_map(|(id, panel)| match panel.print.follows? {
            PrintMatch::Seam { id: seam, at_mm } if seam == whole => Some((*id, at_mm)),
            _ => None,
        })
        .collect();
    for (panel, at_mm) in on_it {
        let mut from = at_mm.unwrap_or(total / 2.0).min(total);
        for (n, (id, length)) in lengths.iter().enumerate() {
            if from > *length && n + 1 < lengths.len() {
                from -= length;
                continue;
            }
            let at = PrintMatch::Seam {
                id: *id,
                at_mm: at_mm.map(|_| from),
            };
            follow(tx, panel, Some(at));
            break;
        }
    }
}

/// After a step: a match goes with the seam or the button it was made on,
/// when its pieces are no longer cut in one cloth, or when pieces joined
/// together would now follow themselves.
pub(crate) fn settle_prints(tx: &mut Transaction<'_>) {
    let following: Vec<PanelId> = tx
        .project()
        .panels()
        .iter()
        .filter(|(_, panel)| panel.print.follows.is_some())
        .map(|(id, _)| *id)
        .collect();
    for id in following {
        let p = tx.project();
        if p.print_followed(id).is_none() || p.print_descends(id, id) {
            follow(tx, id, None);
        }
    }
}
