//! Bias bindings (`docs/specs/69-flounces-straps-bindings.md`): a strip
//! folded over free edges, along a contour that may cross the seams.

use std::collections::BTreeSet;

use r3d_core::binding::{BINDING_LENGTH_PCT, BINDING_WIDTH_MM};
use r3d_core::seam::{Span, Track};
use r3d_core::{
    Binding, BindingFold, ClothId, ClothRef, Detail, DetailId, EdgeId, GarmentId, PanelId, Project,
    SeamSide, Transaction,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::cloth::NewCloth;
use super::flounce::in_range;
use super::seam::{SeamSideSpec, joined, overlap};
use crate::error::{CommandError, Invalid};
use crate::spec::{CommandOutput, CommandSpec, Described, QuerySpec};

/// A binding's finished width when none is given (mm): a 12 mm double
/// fold.
pub const DEFAULT_BINDING_WIDTH_MM: f64 = 12.0;
/// A stretch ending this close to its edge's end reaches it (mm).
const REACH_MM: f64 = 1e-6;

/// The word for a garment's main cloth.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MainCloth {
    Main,
}

/// One of a garment's cloths.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum ClothChoice {
    /// `"main"`: the garment's main cloth.
    Main(MainCloth),
    /// One of its contrast cloths.
    Contrast(ClothId),
    /// A new contrast cloth, made with the binding.
    New(NewCloth),
}

impl ClothChoice {
    /// The cloth in `garment`, checked, or made there.
    fn of(
        &self,
        tx: &mut Transaction<'_>,
        garment: GarmentId,
    ) -> Result<Option<ClothId>, CommandError> {
        let cloth = match self {
            ClothChoice::Main(_) => None,
            ClothChoice::Contrast(id) => Some(*id),
            ClothChoice::New(new) => return Ok(Some(new.add_to(tx, garment)?)),
        };
        if tx.project().cloth(ClothRef { garment, cloth }).is_none() {
            return Err(CommandError::invalid("cloth", Invalid::OtherGarment));
        }
        Ok(cloth)
    }
}

fn get_binding(p: &Project, id: DetailId) -> Result<Binding, CommandError> {
    match p.details().get(&id) {
        Some(Detail::Binding(b)) => Ok(b.clone()),
        Some(_) => Err(CommandError::invalid("binding", Invalid::OtherKind)),
        None => Err(CommandError::not_found(id)),
    }
}

/// A side as stretches of one edge each.
fn by_edge(p: &Project, side: &SeamSide) -> Vec<SeamSide> {
    p.side_spans(side)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|s| {
            let Track::Edge(edge) = s.track else {
                return None;
            };
            let length = p.edge_length(edge)?;
            Some(SeamSide {
                from_mm: (s.from > REACH_MM).then_some(s.from),
                to_mm: (s.to < length - REACH_MM).then_some(s.to),
                ..SeamSide::edge(edge, false)
            })
        })
        .collect()
}

/// `sides` in the order they follow each other, whatever the order given;
/// `None` when they make no single contour.
fn in_order(p: &Project, sides: &[SeamSide]) -> Option<Vec<SeamSide>> {
    let first = sides
        .iter()
        .position(|b| !sides.iter().any(|a| a != b && p.side_follows(a, b)))
        .unwrap_or(0);
    let mut left = sides.to_vec();
    let mut out = vec![(first < left.len()).then(|| left.remove(first))?];
    while !left.is_empty() {
        let next = left
            .iter()
            .position(|b| out.last().is_some_and(|a| p.side_follows(a, b)))?;
        out.push(left.remove(next));
    }
    Some(out)
}

/// The edges a contour can go on along: nothing sewn, zipped, bound or
/// elasticated on them.
fn free_edges(p: &Project) -> Vec<(PanelId, EdgeId)> {
    let mut taken: BTreeSet<EdgeId> = BTreeSet::new();
    let details = p
        .elastics()
        .map(|(_, e)| &e.side)
        .chain(p.bindings().flat_map(|(_, b)| &b.sides))
        .filter_map(|s| p.side_spans(s))
        .flatten();
    for span in joined(p).into_iter().map(|(_, span)| span).chain(details) {
        if let Track::Edge(e) = span.track {
            taken.insert(e);
        }
    }
    p.panels()
        .iter()
        .flat_map(|(id, panel)| {
            let edges = panel.contour.iter().chain(panel.holes.iter().flatten());
            edges.map(|e| (*id, *e))
        })
        .filter(|(_, e)| !taken.contains(e))
        .collect()
}

/// `sides` and the free outline on from both their ends, across the
/// seams, as far as it stays free or closes.
fn followed(p: &Project, mut sides: Vec<SeamSide>) -> Vec<SeamSide> {
    let mut free = free_edges(p);
    free.retain(|(_, e)| !sides.iter().any(|s| s.edges.contains(e)));
    for forward in [true, false] {
        loop {
            let tip = if forward { sides.last() } else { sides.first() };
            let Some(tip) = tip.filter(|_| !p.contour_closes(&sides)) else {
                break;
            };
            let on = p.side_panel(tip);
            let tier = on.and_then(|id| p.panel(id)).map(|x| x.tier);
            // On the same piece first, then on one of its layer (the
            // skirt's hem, not its lining's).
            let next = free
                .iter()
                .enumerate()
                .filter(|(_, (_, e))| {
                    let side = SeamSide::edge(*e, false);
                    if forward {
                        p.side_follows(tip, &side)
                    } else {
                        p.side_follows(&side, tip)
                    }
                })
                .min_by_key(|(_, (panel, e))| {
                    let theirs = p.panel(*panel).map(|x| x.tier);
                    (Some(*panel) != on, theirs != tier, *e)
                })
                .map(|(k, _)| k);
            let Some(k) = next else { break };
            let side = SeamSide::edge(free.remove(k).1, false);
            if forward {
                sides.push(side);
            } else {
                sides.insert(0, side);
            }
        }
    }
    sides
}

/// No binding on any of `spans`.
pub(super) fn unbound(
    p: &Project,
    field: &'static str,
    spans: &[Span],
) -> Result<(), CommandError> {
    let bound = p
        .bindings()
        .flat_map(|(_, b)| &b.sides)
        .filter_map(|s| p.side_spans(s))
        .flatten()
        .any(|y| spans.iter().any(|x| overlap(x, &y)));
    if bound {
        Err(CommandError::invalid(field, Invalid::HasBinding))
    } else {
        Ok(())
    }
}

/// Each stretch free: not sewn or zipped, no elastic, no binding.
fn free(p: &Project, sides: &[SeamSide]) -> Result<(), CommandError> {
    let spans: Vec<Span> = sides
        .iter()
        .filter_map(|s| p.side_spans(s))
        .flatten()
        .collect();
    let sewn = joined(p).into_iter().find_map(|(by, y)| {
        let hit = spans.iter().find(|x| overlap(x, &y))?;
        match hit.track {
            Track::Edge(edge) => Some(CommandError::Sewn {
                edge: edge.into(),
                seam: by,
            }),
            Track::Line(_) => None,
        }
    });
    if let Some(sewn) = sewn {
        return Err(sewn);
    }
    let elastic = p
        .elastics()
        .filter_map(|(_, e)| p.side_spans(&e.side))
        .flatten()
        .any(|y| spans.iter().any(|x| overlap(x, &y)));
    if elastic {
        return Err(CommandError::invalid("sides", Invalid::HasElastic));
    }
    // Twice the same stretch, or one bound already.
    let twice = spans
        .iter()
        .enumerate()
        .any(|(k, x)| spans.iter().skip(k + 1).any(|y| overlap(x, y)));
    if twice {
        return Err(CommandError::invalid("sides", Invalid::NotAContour));
    }
    unbound(p, "sides", &spans)
}

/// The garment all of `sides` are on.
fn garment_of(p: &Project, sides: &[SeamSide]) -> Option<GarmentId> {
    let mut on = sides
        .iter()
        .map(|s| Some(p.panel(p.side_panel(s)?)?.garment));
    let first = on.next()??;
    on.all(|g| g == Some(first)).then_some(first)
}

/// Bind free edges.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BindingAdd {
    /// The stretches of outline it goes over, as `seam.add` takes a side
    /// (no internal line), in any order: each must end where another
    /// starts, on the same piece or across a seam.
    pub sides: Vec<SeamSideSpec>,
    /// Go on from both ends along the free outline, across the seams, as
    /// far as it stays free: one edge gives the whole neckline.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub follow: bool,
    /// `"main"`, one of the garment's contrast cloths, or a new one to
    /// make (`{"fabric": "satin", "color": "#FFFFFF"}`). Omitted: the
    /// cloth of the piece it starts on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloth: Option<ClothChoice>,
    /// Finished width (mm, 3 to 40; default 12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_mm: Option<f64>,
    /// `double` (default) or `single`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fold: Option<BindingFold>,
    /// The strip's length over the contour's (%, 90 to 100; default 100):
    /// below 100 it pulls the edge in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length_pct: Option<f64>,
}

impl Described for BindingAdd {
    const SUMMARY: &'static str = "Bind free edges with a bias strip folded over them, a finish and not a piece: `sides` are stretches of outline that follow each other around the garment, on one piece or across its seams (a neckline's front and back, an armhole, a hem), in any order; with `follow`, one edge is enough: the binding goes on along the outline as far as it stays free. `width_mm` is the finished width (3 to 40, default 12); `fold` `double` (default) shows it on both faces, `single` turns it inside with a row of stitches outside; `length_pct` below 100 (down to 90) cuts the strip shorter than the edge, which it pulls in (a neckline that lies flat). Cut in the cloth of the piece it starts on unless `cloth` says `main`, names a contrast cloth or describes a new one (`{\"fabric\": …, \"color\": …}`, as garment.add_cloth takes them). The edge bends a little harder, carries the strip's weight and loses its seam allowance. Refused on a sewn edge, one with an elastic or a binding, or on sides that make no single contour. Returns the binding (a detail); binding.list gives its strip.";
}

impl CommandSpec for BindingAdd {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let p = tx.project();
        let mut sides = Vec::new();
        for spec in &self.sides {
            let side = spec.side("sides", p)?;
            if side.line.is_some() {
                return Err(CommandError::invalid("sides", Invalid::NotAContour));
            }
            sides.extend(by_edge(p, &side));
        }
        if sides.is_empty() {
            return Err(CommandError::invalid("sides", Invalid::Empty));
        }
        free(p, &sides)?;
        let mut sides = in_order(p, &sides)
            .ok_or_else(|| CommandError::invalid("sides", Invalid::NotAContour))?;
        if self.follow {
            sides = followed(p, sides);
        }
        let garment = garment_of(p, &sides)
            .ok_or_else(|| CommandError::invalid("sides", Invalid::OtherGarment))?;
        let cloth = match &self.cloth {
            Some(choice) => choice.of(tx, garment)?,
            None => sides
                .first()
                .and_then(|s| p.panel(p.side_panel(s)?))
                .and_then(|panel| panel.cloth),
        };
        let binding = Binding {
            sides,
            cloth,
            width_mm: in_range(
                "width_mm",
                self.width_mm,
                DEFAULT_BINDING_WIDTH_MM,
                BINDING_WIDTH_MM,
            )?,
            fold: self.fold.unwrap_or_default(),
            length_pct: in_range("length_pct", self.length_pct, 100.0, BINDING_LENGTH_PCT)?,
        };
        let id = tx.new_detail_id();
        tx.put_detail(id, Detail::Binding(binding));
        Ok(CommandOutput {
            created: vec![id.into()],
        })
    }
}

/// Change a binding.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BindingSet {
    pub binding: DetailId,
    /// `"main"`, one of the garment's contrast cloths, or a new one to
    /// make (`{"fabric": "satin", "color": "#FFFFFF"}`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloth: Option<ClothChoice>,
    /// Finished width (mm, 3 to 40).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_mm: Option<f64>,
    /// `double` or `single`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fold: Option<BindingFold>,
    /// The strip's length over the contour's (%, 90 to 100).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length_pct: Option<f64>,
}

impl Described for BindingSet {
    const SUMMARY: &'static str = "Change a bias binding: its `cloth` (`main`, a contrast cloth, or a new one as binding.add takes it), finished `width_mm` (3 to 40), `fold` (`double` or `single`) and `length_pct` (90 to 100, its strip's length over the edge's); what is omitted stays. To move it, remove it and add another.";
}

impl CommandSpec for BindingSet {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let p = tx.project();
        let b = get_binding(p, self.binding)?;
        let garment = garment_of(p, &b.sides)
            .ok_or_else(|| CommandError::invalid("binding", Invalid::OtherGarment))?;
        let binding = Binding {
            cloth: match &self.cloth {
                Some(choice) => choice.of(tx, garment)?,
                None => b.cloth,
            },
            width_mm: in_range("width_mm", self.width_mm, b.width_mm, BINDING_WIDTH_MM)?,
            fold: self.fold.unwrap_or(b.fold),
            length_pct: in_range(
                "length_pct",
                self.length_pct,
                b.length_pct,
                BINDING_LENGTH_PCT,
            )?,
            sides: b.sides,
        };
        tx.put_detail(self.binding, Detail::Binding(binding));
        Ok(CommandOutput::default())
    }

    fn merge_key(&self) -> Option<String> {
        Some(format!("binding.set:{}", self.binding))
    }
}

/// Remove a binding.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BindingRemove {
    pub binding: DetailId,
}

impl Described for BindingRemove {
    const SUMMARY: &'static str =
        "Remove a bias binding: its edges are bare again, with their seam allowance.";
}

impl CommandSpec for BindingRemove {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        get_binding(tx.project(), self.binding)?;
        tx.remove_detail(self.binding);
        Ok(CommandOutput::default())
    }
}

/// Every bias binding.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BindingList {}

impl Described for BindingList {
    const SUMMARY: &'static str = "Every bias binding: its sides in order, the pieces it runs along, its garment, its cloth (null: the main one) and that cloth's name, `width_mm` (finished), `fold`, `length_pct`, `contour_mm` (the edge it covers), and its `strip`: `length_mm` (rounded up to the centimetre, 20 mm more to finish the ends unless it is `closed`), `width_mm` (unfolded) and `description`, the same in words.";
}

impl QuerySpec for BindingList {
    fn run(&self, p: &Project) -> Result<Value, CommandError> {
        let r1 = |v: f64| (v * 10.0).round() / 10.0;
        let bindings: Vec<Value> = p
            .bindings()
            .map(|(id, b)| {
                let strip = p.binding_strip(b);
                let at = p.binding_cloth(b);
                let cloth = at.map(|at| p.cloth_name(at)).unwrap_or_default();
                let mut panels: Vec<PanelId> = Vec::new();
                for panel in b.sides.iter().filter_map(|s| p.side_panel(s)) {
                    if !panels.contains(&panel) {
                        panels.push(panel);
                    }
                }
                json!({
                    "id": id,
                    "sides": b.sides,
                    "panels": panels,
                    "garment": at.map(|at| at.garment),
                    "cloth": b.cloth,
                    "cloth_name": cloth,
                    "width_mm": b.width_mm,
                    "fold": b.fold,
                    "length_pct": b.length_pct,
                    "contour_mm": r1(p.binding_contour_mm(b)),
                    "strip": {
                        "length_mm": strip.length_mm,
                        "width_mm": strip.width_mm,
                        "closed": strip.closed,
                        "description": format!(
                            "{:.0} cm of {cloth} cut {:.0} mm wide at 45° to the grain, {}",
                            strip.length_mm / 10.0,
                            strip.width_mm,
                            if strip.closed { "its ends joined at 45°" } else { "its ends finished" },
                        ),
                    },
                })
            })
            .collect();
        Ok(json!({ "bindings": bindings }))
    }
}

/// After a step: each binding keeps the part of its contour that is still
/// there and free, on one garment; where it no longer follows (a piece
/// gone, a seam unpicked) it becomes several. The changes join the step's
/// undo step.
pub(super) fn settle_bindings(tx: &mut Transaction<'_>) {
    let p = tx.project();
    let taken: Vec<Span> = joined(p).into_iter().map(|(_, span)| span).collect();
    let stays = |side: &SeamSide| {
        let spans = p.side_spans(side).unwrap_or_default();
        spans.iter().any(|s| s.length() > 0.0)
            && !spans.iter().any(|x| taken.iter().any(|y| overlap(x, y)))
    };
    let mut changed: Vec<(DetailId, Vec<Binding>)> = Vec::new();
    for (id, b) in p.bindings() {
        let mut runs: Vec<Vec<SeamSide>> = Vec::new();
        for side in b.sides.iter().filter(|s| stays(s)) {
            match runs.last_mut() {
                Some(run)
                    if run.last().is_some_and(|a| p.side_follows(a, side))
                        && garment_of(p, std::slice::from_ref(side)) == garment_of(p, run) =>
                {
                    run.push(side.clone());
                }
                _ => runs.push(vec![side.clone()]),
            }
        }
        // Opened elsewhere than where it started: its last run goes on
        // into its first.
        let wraps = runs.len() > 1
            && runs
                .last()
                .and_then(|r| r.last())
                .zip(runs.first().and_then(|r| r.first()))
                .is_some_and(|(a, b)| {
                    p.side_follows(a, b) && garment_of(p, &[a.clone(), b.clone()]).is_some()
                });
        if wraps
            && let Some(mut last) = runs.pop()
            && let Some(first) = runs.first_mut()
        {
            last.append(first);
            *first = last;
        }
        let pieces: Vec<Binding> = runs
            .into_iter()
            .map(|sides| {
                let ours = garment_of(p, &sides).is_some_and(|garment| {
                    p.cloth(ClothRef {
                        garment,
                        cloth: b.cloth,
                    })
                    .is_some()
                });
                Binding {
                    sides,
                    cloth: b.cloth.filter(|_| ours),
                    ..b.clone()
                }
            })
            .collect();
        if pieces.as_slice() != std::slice::from_ref(b) {
            changed.push((id, pieces));
        }
    }
    for (id, pieces) in changed {
        let mut pieces = pieces.into_iter();
        match pieces.next() {
            Some(first) => tx.put_detail(id, Detail::Binding(first)),
            None => {
                tx.remove_detail(id);
            }
        }
        for more in pieces {
            let id = tx.new_detail_id();
            tx.put_detail(id, Detail::Binding(more));
        }
    }
}
