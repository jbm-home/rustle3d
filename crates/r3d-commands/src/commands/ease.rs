//! Add ease at one level of a garment (`docs/specs/77-add-ease.md`).

use std::collections::{BTreeMap, BTreeSet};

use r3d_core::measure::{EdgeGeometry, LENGTH_TOLERANCE_MM};
use r3d_core::{
    AnyId, Avatar, ConstraintId, Detail, Edge, EdgeId, GarmentId, PanelId, Point, PointId, Project,
    Seam, SeamId, SeamSide, Transaction,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::cut::{geometry, split_at};
use super::{check_outlines, outline_states};
use crate::ease::{EaseLevel, HemEase, NoPlan, Plan, Request, levels, upright_seams};
use crate::error::{CommandError, Invalid, finite};
use crate::spec::{CommandOutput, CommandSpec, Described, QuerySpec};

/// The least and the most ease added at once (mm).
const RANGE_MM: (f64, f64) = (-200.0, 300.0);
/// More than this at a thigh by the side seam alone may throw the leg off
/// its crease (mm; a guess).
const ONE_SIDED_MM: f64 = 30.0;
/// A seam cut in two at points matched this well becomes two seams (mm).
const SAME_PLACE_MM: f64 = 1.0;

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
        finite("mm", &[self.mm])?;
        if !(RANGE_MM.0..=RANGE_MM.1).contains(&self.mm) || self.mm == 0.0 {
            return Err(CommandError::invalid(
                "mm",
                Invalid::Range(RANGE_MM.0, RANGE_MM.1),
            ));
        }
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
fn still_held(base: &Project, moved: &Project) -> Result<(), CommandError> {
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

/// What [`add_points`] did.
struct Added {
    points: Vec<PointId>,
    /// The seam each new one is a part of.
    part_of: BTreeMap<SeamId, SeamId>,
}

/// Points added on drawn edges (`at`: mm along each, from its end back to
/// its start), on the pieces that follow them too, and every seam and
/// detail along them kept.
fn add_points(
    tx: &mut Transaction<'_>,
    at: &BTreeMap<EdgeId, Vec<f64>>,
) -> Result<Added, CommandError> {
    let on: Vec<ConstraintId> = tx
        .project()
        .constraints()
        .iter()
        .filter(|(_, c)| c.edges().iter().any(|e| at.contains_key(e)))
        .map(|(id, _)| *id)
        .collect();
    held(on)?;
    // Where each edge starts and ends, to find what it became.
    let before: BTreeMap<EdgeId, (PanelId, PointId, PointId)> = tx
        .project()
        .edges()
        .iter()
        .map(|(id, e)| (*id, (e.panel, e.start, e.end)))
        .collect();
    let mut points = Vec::new();
    for (edge, places) in at {
        for mm in places {
            let t = match geometry(tx, *edge)? {
                g @ EdgeGeometry::Line(..) => mm / g.length(),
                EdgeGeometry::Cubic(c) => c.param_at_length(*mm, LENGTH_TOLERANCE_MM),
            };
            points.push(split_at(tx, *edge, t)?.0);
        }
    }
    super::sync_symmetry(tx)?;
    super::sync_mirrors(tx)?;
    let p = tx.project();
    let mut became: BTreeMap<EdgeId, Vec<EdgeId>> = BTreeMap::new();
    for (id, (panel, start, end)) in &before {
        let Some(contour) = p.panel(*panel).map(|pn| &pn.contour) else {
            continue;
        };
        if p.edge(*id)
            .is_none_or(|e| e.start == *start && e.end == *end)
        {
            continue;
        }
        let first = contour
            .iter()
            .position(|e| p.edge(*e).is_some_and(|e| e.start == *start));
        let Some(first) = first else { continue };
        let mut path = Vec::new();
        for e in contour.iter().cycle().skip(first).take(contour.len()) {
            path.push(*e);
            if p.edge(*e).is_some_and(|e| e.end == *end) {
                break;
            }
        }
        became.insert(*id, path);
    }
    let part_of = follow_edges(tx, &became);
    Ok(Added { points, part_of })
}

/// Every seam, zipper and detail along the edges cut goes on along what
/// they became. Returns the seam each new one is a part of.
fn follow_edges(
    tx: &mut Transaction<'_>,
    became: &BTreeMap<EdgeId, Vec<EdgeId>>,
) -> BTreeMap<SeamId, SeamId> {
    let along = |side: &SeamSide| SeamSide {
        edges: side
            .edges
            .iter()
            .flat_map(|e| became.get(e).cloned().unwrap_or_else(|| vec![*e]))
            .collect(),
        ..side.clone()
    };
    let p = tx.project();
    let mut seams: Vec<(SeamId, Vec<Seam>)> = Vec::new();
    for (id, s) in p.seams() {
        if s.a
            .edges
            .iter()
            .chain(&s.b.edges)
            .any(|e| became.contains_key(e))
        {
            let whole = Seam {
                a: along(&s.a),
                b: along(&s.b),
                ..s.clone()
            };
            let cut = s.a.whole_edge().is_some() && s.b.whole_edge().is_some();
            let parts = cut.then(|| in_parts(p, &whole)).flatten();
            seams.push((*id, parts.unwrap_or_else(|| vec![whole])));
        }
    }
    let zippers: Vec<_> = p
        .zippers()
        .iter()
        .map(|(id, z)| {
            let run = |run: &[SeamSide]| run.iter().map(along).collect();
            (
                *id,
                r3d_core::Zipper {
                    a: run(&z.a),
                    b: run(&z.b),
                    ..z.clone()
                },
            )
        })
        .filter(|(id, z)| p.zippers().get(id) != Some(z))
        .collect();
    let details: Vec<_> = p
        .details()
        .iter()
        .map(|(id, d)| {
            let mut d = d.clone();
            match &mut d {
                Detail::Elastic(e) => e.side = along(&e.side),
                Detail::Topstitch(t) => t.side = along(&t.side),
                Detail::Binding(b) => b.sides = b.sides.iter().map(along).collect(),
                _ => {}
            }
            (*id, d)
        })
        .filter(|(id, d)| p.details().get(id) != Some(d))
        .collect();
    let mut part_of = BTreeMap::new();
    for (whole, parts) in seams {
        let mut parts = parts.into_iter();
        if let Some(first) = parts.next() {
            tx.put_seam(whole, first);
        }
        for more in parts {
            let id = tx.new_seam_id();
            tx.put_seam(id, more);
            part_of.insert(id, whole);
        }
    }
    for (id, z) in zippers {
        tx.put_zipper(id, z);
    }
    for (id, d) in details {
        tx.put_detail(id, d);
    }
    part_of
}

/// A seam between two runs of edges as one seam for each pair, when their
/// points face each other: each side is a whole edge, which the tools that
/// reshape seams work on.
fn in_parts(p: &Project, seam: &Seam) -> Option<Vec<Seam>> {
    let walk = |side: &SeamSide| {
        let mut edges = side.edges.clone();
        if side.reversed {
            edges.reverse();
        }
        edges
    };
    let (a, b) = (walk(&seam.a), walk(&seam.b));
    if a.len() != b.len() || a.len() < 2 {
        return None;
    }
    let (la, lb) = (p.side_length(&seam.a)?, p.side_length(&seam.b)?);
    let (mut at_a, mut at_b) = (0.0, 0.0);
    for (x, y) in a.iter().zip(&b) {
        at_a += p.edge_length(*x)?;
        at_b += p.edge_length(*y)?;
        if (at_a / la - at_b / lb).abs() * la.min(lb) > SAME_PLACE_MM {
            return None;
        }
    }
    let n = a.len() as f64;
    let part = |(x, y): (EdgeId, EdgeId)| Seam {
        a: SeamSide::edge(x, seam.a.reversed),
        b: SeamSide::edge(y, seam.b.reversed),
        gathered: seam.gathered,
        ease_mm: seam.ease_mm / n,
    };
    Some(a.into_iter().zip(b).map(part).collect())
}

/// Put the pieces of `panels`, and what lies on them or along them, where
/// they are in `moved`; the grade rules stay.
fn take(tx: &mut Transaction<'_>, moved: &Project, panels: &BTreeSet<PanelId>) {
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

impl CommandSpec for GarmentAddEase {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let avatar = avatar(tx.project())?;
        let mut request = self.request(tx.project(), &avatar)?;
        let bends = Plan::new(tx.project(), &avatar, &request)
            .map_err(refused)?
            .bends();
        let Added { points, part_of } = add_points(tx, &bends)?;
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
        Ok(CommandOutput {
            created: points.into_iter().map(AnyId::from).collect(),
            report: Some(report),
        })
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
