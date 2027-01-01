//! Alter a garment for another body (`docs/specs/54-pattern-refit.md`):
//! graded for it, then given back the ease the grade lost at each level.

use std::collections::{BTreeMap, BTreeSet};

use r3d_core::{Avatar, Body, Edge, Garment, GarmentId, Grading, PanelId, Point, SeamId, Size};
use r3d_core::{Project, Transaction};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::avatar::validate_body;
use super::ease::{still_held, take};
use super::{GarmentAddEase, GarmentGrade, check_outlines, outline_states};
use crate::ease::{EaseLevel, HemEase, differences, levels};
use crate::error::{CommandError, Invalid};
use crate::spec::{CommandOutput, CommandSpec, Described};

/// The levels where the ease is kept. Not the thigh: what is added there
/// runs to nothing at the hips and the knee, and does not settle with them.
const KEPT: [EaseLevel; 4] = [
    EaseLevel::Chest,
    EaseLevel::Waist,
    EaseLevel::Hips,
    EaseLevel::UpperArm,
];
/// An ease this near the first is the same (mm).
const SAME_MM: f64 = 1.0;
/// What is added at one level changes the next ones a little: as many
/// rounds at most.
const ROUNDS: usize = 4;

/// Alter a garment for another body.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GarmentFitTo {
    pub garment: GarmentId,
    /// The body it is altered for, which becomes the project's.
    pub avatar: Box<Avatar>,
}

impl Described for GarmentFitTo {
    const SUMMARY: &'static str = "Alter a garment's own shape for another body, which becomes the project's (run `garment.refit`, which makes the `avatar` from measurements or a file and calls this). The pieces widen and lengthen as `garment.grade` would grade them from the present body to that one, then each level of `garment.ease` but the thigh gets its ease back where the grade lost some. The size range and its grades stay.";
}

/// The ease of a garment on its flat pattern at the levels of [`KEPT`] it
/// has (mm).
fn eases(p: &Project, garment: GarmentId) -> BTreeMap<EaseLevel, f64> {
    let Some(avatar) = p.avatar() else {
        return BTreeMap::new();
    };
    levels(p, avatar, garment)
        .into_iter()
        .filter(|l| KEPT.contains(&l.at))
        .map(|l| (l.at, l.ease_mm))
        .collect()
}

/// Add ease at each level, one after the other. Returns what it created
/// and how much more the sides of its seams differ (mm).
fn add(
    tx: &mut Transaction<'_>,
    garment: GarmentId,
    asked: &BTreeMap<EaseLevel, f64>,
) -> Result<(CommandOutput, BTreeMap<SeamId, f64>), CommandError> {
    let mut out = CommandOutput::default();
    let mut apart: BTreeMap<SeamId, f64> = BTreeMap::new();
    for (at, mm) in asked {
        let added = GarmentAddEase {
            garment,
            at: *at,
            mm: *mm,
            keep: None,
            hem: HemEase::default(),
            seams: None,
            panels: None,
        }
        .add(tx)?;
        out.created.extend(added.output.created);
        for (seam, mm) in added.differences {
            *apart.entry(seam).or_default() += mm;
        }
    }
    Ok((out, apart))
}

/// What to add to `graded` for the ease to be `was` again, and the levels
/// where nothing can be added.
fn missing(
    graded: &Project,
    garment: GarmentId,
    was: &BTreeMap<EaseLevel, f64>,
) -> (BTreeMap<EaseLevel, f64>, BTreeSet<EaseLevel>) {
    let with = |asked: &BTreeMap<EaseLevel, f64>| {
        let mut scratch = graded.clone();
        let mut tx = Transaction::begin(&mut scratch);
        add(&mut tx, garment, asked).ok()?;
        tx.commit();
        Some(eases(&scratch, garment))
    };
    let mut asked = BTreeMap::new();
    let mut refused = BTreeSet::new();
    let mut now = eases(graded, garment);
    for _ in 0..ROUNDS {
        let mut next = asked.clone();
        for (at, was) in was.iter().filter(|(at, _)| !refused.contains(*at)) {
            let short = now.get(at).map_or(0.0, |now| was - now);
            if short.abs() > SAME_MM {
                *next.entry(*at).or_default() += short;
            }
        }
        if next == asked {
            break;
        }
        let eased = with(&next).or_else(|| {
            // One level in the way does not stop the others.
            let alone = |at: &EaseLevel, mm: &f64| with(&BTreeMap::from([(*at, *mm)]));
            next.retain(|at, mm| {
                let fine = alone(at, mm).is_some();
                if !fine {
                    refused.insert(*at);
                }
                fine
            });
            with(&next)
        });
        let Some(eased) = eased else { break };
        now = eased;
        asked = next;
    }
    (asked, refused)
}

/// `p` with the garment in the size of `body`, as if drawn on it, by what
/// `garment.grade` does; where it came from does not matter.
fn graded_for(p: &Project, id: GarmentId, body: &Body) -> Result<Project, CommandError> {
    let now = p
        .avatar()
        .ok_or_else(|| CommandError::invalid("garment", Invalid::NoBody))?
        .body;
    let garment = p
        .garments()
        .get(&id)
        .ok_or_else(|| CommandError::not_found(id))?;
    let size = |name: &str, to: &Body| Size {
        name: name.to_owned(),
        height_cm: to.height_cm - now.height_cm,
        bust_cm: to.bust_cm - now.bust_cm,
        waist_cm: to.waist_cm - now.waist_cm,
        hips_cm: to.hips_cm - now.hips_cm,
        age_years: to.age_years.unwrap_or_default() - now.age_years.unwrap_or_default(),
    };
    let mut scratch = p.clone();
    let mut tx = Transaction::begin(&mut scratch);
    for (id, point) in p.points().iter().filter(|(_, q)| !q.grade.is_empty()) {
        let grade = Vec::new();
        tx.put_point(
            *id,
            Point {
                grade,
                ..point.clone()
            },
        );
    }
    for (id, edge) in p.edges().iter().filter(|(_, e)| !e.grade.is_empty()) {
        let grade = Vec::new();
        tx.put_edge(
            *id,
            Edge {
                grade,
                ..edge.clone()
            },
        );
    }
    tx.put_garment(
        id,
        Garment {
            template: None,
            source: None,
            ..garment.clone()
        },
    );
    tx.set_grading(Some(Grading {
        sizes: vec![size("from", &now), size("to", body)],
        base: 0,
        shown: 0,
    }));
    GarmentGrade {
        garment: id,
        panels: None,
        keep: None,
        replace: false,
    }
    .apply(&mut tx)?;
    tx.commit();
    Ok(scratch.at_size(1))
}

impl CommandSpec for GarmentFitTo {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        super::object::wearable(tx, "garment")?;
        validate_body(&self.avatar.body)?;
        let before = tx.project().clone();
        let graded = graded_for(&before, self.garment, &self.avatar.body)?;
        let panels: BTreeSet<PanelId> = before
            .panels()
            .iter()
            .filter(|(_, pn)| pn.garment == self.garment)
            .map(|(id, _)| *id)
            .collect();
        let outlines = outline_states(&before, &panels);
        take(tx, &graded, &panels);
        tx.set_avatar(Some((*self.avatar).clone()));
        check_outlines(tx, &outlines, "avatar")?;
        still_held(&before, tx.project())?;

        let graded = tx.project().clone();
        let was = eases(&before, self.garment);
        let (asked, refused) = missing(&graded, self.garment, &was);
        let (mut out, mut apart) = add(tx, self.garment, &asked)?;
        for (seam, mm) in differences(&before, &graded) {
            *apart.entry(seam).or_default() += mm;
        }
        let (then, now) = (
            eases(&graded, self.garment),
            eases(tx.project(), self.garment),
        );
        let round = |mm: f64| (mm * 10.0).round() / 10.0;
        let at = |eases: &BTreeMap<EaseLevel, f64>, l| eases.get(l).copied().map(round);
        let levels: Vec<Value> = was
            .iter()
            .map(|(level, mm)| {
                json!({
                    "at": level,
                    "before_mm": round(*mm),
                    "graded_mm": at(&then, level),
                    "after_mm": at(&now, level),
                    "refused": refused.contains(level),
                })
            })
            .collect();
        let differences: Vec<Value> = apart
            .into_iter()
            .map(|(seam, mm)| json!({ "seam": seam, "mm": round(mm) }))
            .collect();
        out.report = Some(json!({ "levels": levels, "differences": differences }));
        Ok(out)
    }
}
