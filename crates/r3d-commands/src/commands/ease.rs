//! Add ease at one level of a garment (`docs/specs/77-add-ease.md`).

use std::collections::{BTreeMap, BTreeSet};

use r3d_core::{
    AnyId, Avatar, ConstraintId, Edge, EdgeId, GarmentId, PanelId, Point, Project, SeamId,
    Transaction,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::derived::{Split, split_followed};
use super::{check_outlines, outline_states};
use crate::ease::{EaseLevel, HemEase, NoPlan, Plan, Request, levels, upright_seams};
use crate::error::{CommandError, Invalid, finite};
use crate::spec::{CommandOutput, CommandSpec, Described, QuerySpec};

/// The least and the most ease added at once (mm).
const RANGE_MM: (f64, f64) = (-200.0, 300.0);
/// More than this at a thigh by the side seam alone may throw the leg off
/// its crease (mm; a guess).
const ONE_SIDED_MM: f64 = 30.0;

/// Add ease at one level.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GarmentAddEase {
    pub garment: GarmentId,
    pub at: EaseLevel,
    /// The change of the garment's girth there (mm, −200 to 300; under
    /// zero takes ease away): around the body, or around each arm or leg
    /// for `upper_arm` and `thigh`.
    pub mm: f64,
    /// The levels that do not change. Default: the nearest ones (the
    /// waist for the hips; the waist and the shoulders for the chest; the
    /// chest and the hips for the waist; the hips and the knee for the
    /// thigh; the wrist for the upper arm).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep: Option<Vec<EaseLevel>>,
    /// The hem when nothing is kept above it, as under the hips of a
    /// skirt: `straight` (default) widens it as much; `keep` leaves it as
    /// it is. Trousers taper to the knee.
    #[serde(default)]
    pub hem: HemEase,
    /// The upright seams that take it. Default: all of them, but openings,
    /// the crotch and the inside of the legs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seams: Option<Vec<SeamId>>,
    /// Only the seams on these pieces.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panels: Option<Vec<PanelId>>,
}

impl Described for GarmentAddEase {
    const SUMMARY: &'static str = "Make a garment wider (or, with mm < 0, narrower) at one level of the body, the others kept: `mm` is shared equally between the upright seams around the body there, each side of a seam moving half, and runs to nothing at the levels kept; under the hips a skirt or a dress grows down to its hem. The seams get a point where they bend, and the sides are matched again; sleeves, waistbands, facings and linings sewn to what grew follow. Openings (buttons, zippers), the crotch and the inside of the legs are left alone unless named in `seams`. The grade rules stay, so every size gets the same. Returns the points added, and `report`: the seams used, how far each side moved, the seams whose sides now differ (mm), `template` when drafting the garment again would lose the change, and `inside_leg`, the seams to add when a thigh takes too much on one side. Read `garment.ease` first.";
}

fn avatar(p: &Project) -> Result<Avatar, CommandError> {
    p.avatar()
        .cloned()
        .ok_or_else(|| CommandError::invalid("garment", Invalid::NoBody))
}

fn known(p: &Project, garment: GarmentId) -> Result<(), CommandError> {
    if p.garments().contains_key(&garment) {
        Ok(())
    } else {
        Err(CommandError::not_found(garment))
    }
}

impl GarmentAddEase {
    fn request(&self, p: &Project, avatar: &Avatar) -> Result<Request, CommandError> {
        known(p, self.garment)?;
        if self.keep.as_ref().is_some_and(|k| k.contains(&self.at)) {
            return Err(CommandError::invalid("keep", Invalid::KeptLevel));
        }
        if let Some(seams) = &self.seams {
            let upright = upright_seams(p, avatar, self.garment);
            for id in seams {
                if !p.seams().contains_key(id) {
                    return Err(CommandError::not_found(*id));
                }
                if !upright.contains(id) {
                    return Err(CommandError::invalid("seams", Invalid::NotUpright));
                }
            }
        }
        for id in self.panels.iter().flatten() {
            if super::get_panel(p, *id)?.garment != self.garment {
                return Err(CommandError::invalid("panels", Invalid::OtherGarment));
            }
        }
        Ok(Request {
            garment: self.garment,
            at: self.at,
            mm: self.mm,
            keep: self.keep.as_ref().map(|k| k.iter().copied().collect()),
            hem: self.hem,
            seams: self.seams.as_ref().map(|s| s.iter().copied().collect()),
            panels: self.panels.as_ref().map(|s| s.iter().copied().collect()),
        })
    }
}

fn refused(why: NoPlan) -> CommandError {
    CommandError::invalid(
        "at",
        match why {
            NoPlan::NotThere => Invalid::NotAround,
            NoPlan::NoSeam => Invalid::NoUprightSeam,
        },
    )
}

/// Refuse when a constraint that held in `base` no longer does.
pub(super) fn still_held(base: &Project, moved: &Project) -> Result<(), CommandError> {
    let holds = r3d_core::constraints::holds;
    let broken: Vec<ConstraintId> = base
        .constraints()
        .keys()
        .copied()
        .filter(|id| holds(base, *id) && !holds(moved, *id))
        .collect();
    held(broken)
}

fn held(constraints: Vec<ConstraintId>) -> Result<(), CommandError> {
    if constraints.is_empty() {
        return Ok(());
    }
    Err(CommandError::HeldByConstraints {
        constraints: constraints.into_iter().map(AnyId::from).collect(),
    })
}

/// Points added on drawn edges (see [`split_followed`]), but on edges a
/// constraint holds.
fn add_points(
    tx: &mut Transaction<'_>,
    at: &BTreeMap<EdgeId, Vec<f64>>,
) -> Result<Split, CommandError> {
    let on: Vec<ConstraintId> = tx
        .project()
        .constraints()
        .iter()
        .filter(|(_, c)| c.edges().iter().any(|e| at.contains_key(e)))
        .map(|(id, _)| *id)
        .collect();
    held(on)?;
    split_followed(tx, at)
}

/// Put the pieces of `panels`, and what lies on them or along them, where
/// they are in `moved`; the grade rules stay.
pub(super) fn take(tx: &mut Transaction<'_>, moved: &Project, panels: &BTreeSet<PanelId>) {
    for (id, q) in moved
        .points()
        .iter()
        .filter(|(_, q)| panels.contains(&q.panel))
    {
        if let Some(point) = tx.project().point(*id).cloned() {
            put_if_changed!(
                tx,
                point,
                put_point,
                *id,
                Point {
                    pos: q.pos,
                    ..point
                }
            );
        }
    }
    for (id, e) in moved
        .edges()
        .iter()
        .filter(|(_, e)| panels.contains(&e.panel))
    {
        if let Some(edge) = tx.project().edge(*id).cloned() {
            let curve = e.curve.clone();
            put_if_changed!(tx, edge, put_edge, *id, Edge { curve, ..edge });
        }
    }
    for (id, l) in moved.internal_lines() {
        if panels.contains(&l.panel) {
            put_if_changed!(tx, internal_line, put_internal_line, *id, l.clone());
        }
    }
    let p = tx.project();
    let pins: Vec<_> = moved
        .pins()
        .iter()
        .filter(|(id, pin)| panels.contains(&pin.panel) && p.pins().get(id) != Some(pin))
        .map(|(id, pin)| (*id, *pin))
        .collect();
    let buttons: Vec<_> = moved
        .buttons()
        .iter()
        .filter(|(id, b)| {
            (panels.contains(&b.panel) || panels.contains(&b.hole.panel))
                && p.buttons().get(id) != Some(b)
        })
        .map(|(id, b)| (*id, b.clone()))
        .collect();
    let seams: Vec<_> = moved
        .seams()
        .iter()
        .filter(|(id, s)| p.seams().get(id) != Some(s))
        .map(|(id, s)| (*id, s.clone()))
        .collect();
    let zippers: Vec<_> = moved
        .zippers()
        .iter()
        .filter(|(id, z)| p.zippers().get(id) != Some(z))
        .map(|(id, z)| (*id, z.clone()))
        .collect();
    let details: Vec<_> = moved
        .details()
        .iter()
        .filter(|(id, d)| p.details().get(id) != Some(d))
        .map(|(id, d)| (*id, d.clone()))
        .collect();
    for (id, pin) in pins {
        tx.put_pin(id, pin);
    }
    for (id, b) in buttons {
        tx.put_button(id, b);
    }
    for (id, s) in seams {
        tx.put_seam(id, s);
    }
    for (id, z) in zippers {
        tx.put_zipper(id, z);
    }
    for (id, d) in details {
        tx.put_detail(id, d);
    }
}

/// What [`GarmentAddEase::add`] did.
pub(super) struct Added {
    pub output: CommandOutput,
    /// The seams whose sides differ more than before, by how much (mm).
    pub differences: Vec<(SeamId, f64)>,
}

impl GarmentAddEase {
    /// Add it, whatever the amount.
    pub(super) fn add(&self, tx: &mut Transaction<'_>) -> Result<Added, CommandError> {
        let avatar = avatar(tx.project())?;
        let mut request = self.request(tx.project(), &avatar)?;
        let bends = Plan::new(tx.project(), &avatar, &request)
            .map_err(refused)?
            .bends();
        let Split { points, part_of } = add_points(tx, &bends)?;
        if let (Some(seams), Some(named)) = (&mut request.seams, &self.seams) {
            // A seam now in parts is followed whole by its line.
            seams.extend(named.iter().copied());
        }
        let base = tx.project().clone();
        let plan = Plan::new(&base, &avatar, &request).map_err(refused)?;
        let moved = plan.moved()?;
        still_held(&base, &moved.project)?;
        let outlines = outline_states(&base, &moved.panels);
        take(tx, &moved.project, &moved.panels);
        check_outlines(tx, &outlines, "mm")?;

        let round = |mm: f64| (mm * 100.0).round() / 100.0;
        // As they were before being cut in parts: they can be named in
        // `seams` again.
        let seams: BTreeSet<SeamId> = moved
            .seams
            .iter()
            .map(|id| *part_of.get(id).unwrap_or(id))
            .collect();
        let mut report = json!({
            "seams": seams,
            "each_side_mm": round(moved.each_side_mm),
            "differences": moved
                .differences
                .iter()
                .map(|(seam, mm)| json!({"seam": seam, "mm": round(*mm)}))
                .collect::<Vec<_>>(),
        });
        let drafted = |id: &GarmentId| {
            base.garments()
                .get(id)
                .is_some_and(|g| g.template.is_some() || g.source.is_some())
        };
        if drafted(&self.garment) {
            report["template"] = json!(true);
        }
        if self.at == EaseLevel::Thigh && self.mm.abs() > ONE_SIDED_MM {
            let more = plan.inside_leg();
            if !more.is_empty() {
                report["inside_leg"] = json!(more);
            }
        }
        Ok(Added {
            output: CommandOutput {
                created: points.into_iter().map(AnyId::from).collect(),
                report: Some(report),
                ..CommandOutput::default()
            },
            differences: moved.differences,
        })
    }
}

impl CommandSpec for GarmentAddEase {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        known(tx.project(), self.garment)?;
        finite("mm", &[self.mm])?;
        if !(RANGE_MM.0..=RANGE_MM.1).contains(&self.mm) || self.mm == 0.0 {
            return Err(CommandError::invalid(
                "mm",
                Invalid::Range(RANGE_MM.0, RANGE_MM.1),
            ));
        }
        Ok(self.add(tx)?.output)
    }
}

/// The ease of a garment on its flat pattern.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GarmentEase {
    pub garment: GarmentId,
}

impl Described for GarmentEase {
    const SUMMARY: &'static str = "The ease of a garment on its flat pattern, in the base size, without a drape: at each level it goes around (`chest`, `waist`, `hips`, `upper_arm`, `thigh`; one arm, one leg), the body's girth, the garment's (its outer pieces side by side, less darts, pleats, gathers and what overlaps at the buttons) and the ease between them (mm; under zero, it must stretch). Pieces not placed around the body are left out. `garment.add_ease` changes it at one level; `fit.report` reads it on a drape.";
}

impl QuerySpec for GarmentEase {
    fn run(&self, p: &Project) -> Result<Value, CommandError> {
        known(p, self.garment)?;
        let avatar = avatar(p)?;
        let round = |mm: f64| (mm * 10.0).round() / 10.0;
        let levels: Vec<Value> = levels(p, &avatar, self.garment)
            .into_iter()
            .map(|l| {
                json!({
                    "at": l.at,
                    "body_mm": round(l.body_mm),
                    "garment_mm": round(l.garment_mm),
                    "ease_mm": round(l.ease_mm),
                })
            })
            .collect();
        Ok(json!({ "levels": levels }))
    }
}
