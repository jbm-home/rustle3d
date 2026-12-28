//! Grading a garment drawn by hand in every size
//! (`docs/specs/72-grade-drawn-garments.md`).

use std::collections::BTreeSet;

use r3d_core::{GarmentId, PanelId, Project, Transaction};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::error::{CommandError, Invalid};
use crate::grade_drawn::{Request, grades, kept_pieces, wrapped, write};
use crate::spec::{CommandOutput, CommandSpec, Described};

/// Grade a garment drawn by hand.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GarmentGrade {
    pub garment: GarmentId,
    /// Only these pieces of it; the others stay as they are. Default: all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panels: Option<Vec<PanelId>>,
    /// The pieces that keep their width in every size. Default: the
    /// strips less than 4 cm wide held by their ends (straps, laces).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep: Option<Vec<PanelId>>,
    /// Must be `true` when a piece is graded already: its grades are
    /// replaced.
    #[serde(default)]
    pub replace: bool,
}

impl Described for GarmentGrade {
    const SUMMARY: &'static str = "Grade a garment drawn by hand in every size of the range: each piece placed around the body or a limb widens by its share of the body's growth at the height of each of its points (the ease in cm stays), lengths follow the body's height, then the points move as little as possible until the seams grow alike on both sides. Straps and laces keep their width and follow the places they are sewn to. The grades are ordinary ones (point.set_grade changes them). Refused on pieces of a template or a parametric pattern, graded better already. Pieces not placed are left out. Read what came of it with grading.check: the seams that still differ, the pieces that keep their width (`kept`) and those left out (`left_out`).";
}

fn id_set(
    p: &Project,
    garment: GarmentId,
    field: &'static str,
    ids: &[PanelId],
) -> Result<BTreeSet<PanelId>, CommandError> {
    for id in ids {
        if super::get_panel(p, *id)?.garment != garment {
            return Err(CommandError::invalid(field, Invalid::OtherGarment));
        }
    }
    Ok(ids.iter().copied().collect())
}

/// Whether a piece's grade comes from what its garment was made from.
pub(crate) fn graded_by_template(p: &Project, panel: PanelId) -> bool {
    let Some(piece) = p.panel(panel) else {
        return false;
    };
    let made = p
        .garments()
        .get(&piece.garment)
        .is_some_and(|g| g.source.is_some() || g.template.is_some());
    // A piece added to a template's garment has no rank in it; without
    // any rank, the file is from before pieces had one.
    let ranked = piece.template_piece.is_some()
        || !p
            .panels()
            .values()
            .any(|q| q.garment == piece.garment && q.template_piece.is_some());
    made && ranked && !p.ungraded_garments().contains(&piece.garment)
}

/// Whether a piece keeps its width in every size; `None` when
/// `garment.grade` has no say on it: no size range, a garment not graded
/// yet or graded by what it was made from, a mirror copy, a linked facing, a piece not
/// placed around the body.
pub(crate) fn keeps_width(p: &Project, panel: PanelId) -> Option<bool> {
    let piece = p.panel(panel)?;
    let graded = p.grading().is_some()
        && p.avatar().is_some()
        && !piece.follows_another()
        && wrapped(piece)
        && !p.ungraded_garments().contains(&piece.garment)
        && !graded_by_template(p, panel);
    graded.then(|| kept_pieces(p).contains(&panel))
}

impl CommandSpec for GarmentGrade {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let p = tx.project();
        super::grading(p)?;
        if p.avatar().is_none() {
            return Err(CommandError::invalid("garment", Invalid::NoBody));
        }
        if !p.garments().contains_key(&self.garment) {
            return Err(CommandError::not_found(self.garment));
        }
        let panels = match &self.panels {
            Some(ids) => id_set(p, self.garment, "panels", ids)?,
            None => p
                .panels()
                .iter()
                .filter(|(_, pn)| pn.garment == self.garment)
                .map(|(id, _)| *id)
                .collect(),
        };
        let keep = self
            .keep
            .as_ref()
            .map(|ids| id_set(p, self.garment, "keep", ids))
            .transpose()?;
        if panels.iter().any(|id| graded_by_template(p, *id)) {
            return Err(CommandError::invalid("garment", Invalid::GradedByTemplate));
        }
        let graded = |id: &PanelId| {
            p.points()
                .values()
                .any(|q| q.panel == *id && !q.grade.is_empty())
        };
        if !self.replace && panels.iter().any(graded) {
            return Err(CommandError::invalid("garment", Invalid::AlreadyGraded));
        }
        if !panels.iter().filter_map(|id| p.panel(*id)).any(wrapped) {
            return Err(CommandError::invalid("garment", Invalid::NothingPlaced));
        }
        let request = Request {
            garment: self.garment,
            panels,
            keep,
        };
        let grades = grades(p, &request)?;
        write(tx, &grades, &request.panels)?;
        Ok(CommandOutput::default())
    }
}
