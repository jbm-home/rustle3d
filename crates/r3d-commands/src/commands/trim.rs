//! Buttons and zippers (`docs/specs/26-trims.md`).

use std::collections::BTreeSet;

use r3d_core::seam::Span;
use r3d_core::trim::SEAMS_MEET_MM;
use r3d_core::{
    AnyId, Button, ButtonId, Buttonhole, PanelId, Project, SeamSide, Transaction, Zipper, ZipperId,
};
use r3d_geom::{DVec2, polygon};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

use super::seam::{SeamSideSpec, default_reversed, free_to_join, overlap};
use super::{Vec2, get_panel, v};
use crate::error::{CommandError, Invalid, finite};
use crate::spec::{CommandOutput, CommandSpec, Described};

/// A button's diameter when none is given (mm): a common shirt button.
pub const DEFAULT_BUTTON_MM: f64 = 11.0;
/// The largest button accepted (mm).
pub const MAX_BUTTON_MM: f64 = 80.0;

/// `at` must be inside `panel`'s outline (and outside its holes).
fn inside(p: &Project, field: &'static str, panel: PanelId, at: DVec2) -> Result<(), CommandError> {
    on_piece(p, field, panel, at, 0.0)
}

/// `at` must be inside `panel`'s outline, or within `margin` (mm) of it,
/// and outside its holes.
pub(super) fn on_piece(
    p: &Project,
    field: &'static str,
    panel: PanelId,
    at: DVec2,
    margin: f64,
) -> Result<(), CommandError> {
    let piece = get_panel(p, panel)?;
    let outline = p
        .panel_outline(panel)
        .ok_or_else(|| CommandError::not_found(panel))?;
    let in_hole = piece.holes.iter().any(|hole| {
        let pts: Vec<DVec2> = hole
            .iter()
            .filter_map(|e| p.edge(*e).and_then(|e| p.point(e.start)).map(|pt| pt.pos))
            .collect();
        polygon::contains(&pts, at)
    });
    let on_outline = || {
        outline
            .iter()
            .zip(outline.iter().cycle().skip(1))
            .any(|(a, b)| r3d_geom::fit::distance_to_segment(at, *a, *b) < margin)
    };
    if !in_hole && (polygon::contains(&outline, at) || on_outline()) {
        Ok(())
    } else {
        Err(CommandError::invalid(field, Invalid::OutsidePiece))
    }
}

fn diameter(mm: f64) -> Result<f64, CommandError> {
    finite("diameter_mm", &[mm])?;
    if mm > 0.0 && mm <= MAX_BUTTON_MM {
        Ok(mm)
    } else {
        Err(CommandError::invalid(
            "diameter_mm",
            Invalid::Range(0.0, MAX_BUTTON_MM),
        ))
    }
}

/// The slit runs across the piece towards its middle: from the edge the
/// button sits near, inward.
fn default_angle(p: &Project, panel: PanelId, at: DVec2) -> f64 {
    let centre = p
        .panel_bounding_box(panel)
        .map_or(at, |b| (b.min + b.max) / 2.0);
    if centre.x >= at.x { 0.0 } else { 180.0 }
}

fn get_button(p: &Project, id: ButtonId) -> Result<Button, CommandError> {
    p.buttons()
        .get(&id)
        .cloned()
        .ok_or_else(|| CommandError::not_found(id))
}

fn get_zipper(p: &Project, id: ZipperId) -> Result<Zipper, CommandError> {
    p.zippers()
        .get(&id)
        .cloned()
        .ok_or_else(|| CommandError::not_found(id))
}

/// Check a button's points and size.
fn checked(p: &Project, b: &Button) -> Result<(), CommandError> {
    finite("at", &[b.at.x, b.at.y])?;
    finite("hole_at", &[b.hole.at.x, b.hole.at.y])?;
    finite("hole_angle_deg", &[b.hole.angle_deg])?;
    diameter(b.diameter_mm)?;
    inside(p, "at", b.panel, b.at)?;
    inside(p, "hole_at", b.hole.panel, b.hole.at)?;
    if b.panel == b.hole.panel && b.at.distance(b.hole.at) < 1e-6 {
        return Err(CommandError::invalid("hole_at", Invalid::SamePoint));
    }
    Ok(())
}

/// Add a button and its buttonhole.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ButtonAdd {
    /// The piece the button is sewn on.
    pub panel: PanelId,
    /// Where it is sewn, `[x, y]` in mm (inside the piece).
    pub at: Vec2,
    /// Its diameter (mm). Omitted: 11 mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diameter_mm: Option<f64>,
    /// The piece the buttonhole is cut in (usually the overlapping one).
    pub hole_panel: PanelId,
    /// Where the button sits in the buttonhole once buttoned: the slit's
    /// end nearest the edge, `[x, y]` in mm (inside the piece).
    pub hole_at: Vec2,
    /// Direction of the slit from `hole_at` (degrees from +X). Omitted:
    /// across the piece towards its middle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hole_angle_deg: Option<f64>,
    /// Buttoned when draped. Omitted: buttoned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed: Option<bool>,
}

impl Described for ButtonAdd {
    const SUMMARY: &'static str = "Add a button sewn on a piece at `at` and its buttonhole on `hole_panel` (often the overlapping piece; the same piece for a cuff). `hole_at` is where the button sits once buttoned (the slit's end nearest the edge); the slit runs from there along `hole_angle_deg` for the button's diameter + 3 mm. Buttoned, the drape holds the button point and `hole_at` together. Both points must be inside their pieces. Returns the button.";
}

impl CommandSpec for ButtonAdd {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let p = tx.project();
        finite("hole_at", &self.hole_at)?;
        let hole_at = v(self.hole_at);
        get_panel(p, self.hole_panel)?;
        let button = Button {
            panel: self.panel,
            at: v(self.at),
            diameter_mm: self.diameter_mm.unwrap_or(DEFAULT_BUTTON_MM),
            hole: Buttonhole {
                panel: self.hole_panel,
                at: hole_at,
                angle_deg: self
                    .hole_angle_deg
                    .unwrap_or_else(|| default_angle(p, self.hole_panel, hole_at)),
            },
            closed: self.closed.unwrap_or(true),
        };
        checked(p, &button)?;
        let id = tx.new_button_id();
        tx.put_button(id, button);
        Ok(CommandOutput {
            created: vec![id.into()],
        })
    }
}

/// Move or resize a button or its buttonhole.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ButtonSet {
    pub button: ButtonId,
    /// Where the button is sewn, `[x, y]` in mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Vec2>,
    /// Its diameter (mm).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diameter_mm: Option<f64>,
    /// Where it sits in the buttonhole, `[x, y]` in mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hole_at: Option<Vec2>,
    /// The slit's direction (degrees from +X).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hole_angle_deg: Option<f64>,
}

impl Described for ButtonSet {
    const SUMMARY: &'static str = "Move a button (`at`), its buttonhole (`hole_at`, `hole_angle_deg`) or change its diameter; what is omitted stays.";
}

impl CommandSpec for ButtonSet {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let mut b = get_button(tx.project(), self.button)?;
        if let Some(at) = self.at {
            finite("at", &at)?;
            b.at = v(at);
        }
        if let Some(at) = self.hole_at {
            finite("hole_at", &at)?;
            b.hole.at = v(at);
        }
        if let Some(d) = self.diameter_mm {
            b.diameter_mm = d;
        }
        if let Some(a) = self.hole_angle_deg {
            b.hole.angle_deg = a;
        }
        checked(tx.project(), &b)?;
        tx.put_button(self.button, b);
        Ok(CommandOutput::default())
    }

    fn merge_key(&self) -> Option<String> {
        Some(format!("button.set:{}", self.button))
    }
}

/// Button or unbutton.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ButtonSetClosed {
    /// One or more buttons.
    pub buttons: Vec<ButtonId>,
    pub closed: bool,
}

impl Described for ButtonSetClosed {
    const SUMMARY: &'static str = "Button (`closed: true`) or unbutton buttons: buttoned, the drape holds each button and its buttonhole together; unbuttoned, they hang free. A running drape follows without starting again.";
}

impl CommandSpec for ButtonSetClosed {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        if self.buttons.is_empty() {
            return Err(CommandError::invalid("buttons", Invalid::Empty));
        }
        for id in &self.buttons {
            let b = get_button(tx.project(), *id)?;
            if b.closed != self.closed {
                tx.put_button(
                    *id,
                    Button {
                        closed: self.closed,
                        ..b
                    },
                );
            }
        }
        Ok(CommandOutput::default())
    }
}

/// Remove a button and its buttonhole.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ButtonRemove {
    pub button: ButtonId,
}

impl Described for ButtonRemove {
    const SUMMARY: &'static str = "Remove a button and its buttonhole.";
}

impl CommandSpec for ButtonRemove {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        tx.remove_button(self.button)
            .ok_or_else(|| CommandError::not_found(self.button))?;
        Ok(CommandOutput::default())
    }
}

/// A side of a new zipper: one stretch, given as a seam's side, or a list
/// of them that follow each other from piece to piece.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum RunSpec {
    One(SeamSideSpec),
    Several(Vec<SeamSideSpec>),
}

/// By hand: an untagged enum's own errors do not say what is wrong.
impl<'de> Deserialize<'de> for RunSpec {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(d)?;
        if value.is_array() {
            serde_json::from_value(value).map(Self::Several)
        } else {
            serde_json::from_value(value).map(Self::One)
        }
        .map_err(serde::de::Error::custom)
    }
}

/// A stretch walked forward, and the direction asked for it.
type Asked = (SeamSide, Option<bool>);

impl RunSpec {
    fn stretches(&self, field: &'static str, p: &Project) -> Result<Vec<Asked>, CommandError> {
        let specs = match self {
            Self::One(spec) => std::slice::from_ref(spec),
            Self::Several(specs) => specs,
        };
        if specs.is_empty() {
            return Err(CommandError::invalid(field, Invalid::Empty));
        }
        specs
            .iter()
            .map(|s| Ok((s.side(field, p)?, s.reversed)))
            .collect()
    }
}

/// `asked` as one run, each stretch starting where the one before ends,
/// whatever the order they are given in: from the first given that can
/// start it. A direction not asked for is the one that follows.
fn in_a_row(
    p: &Project,
    field: &'static str,
    asked: &[Asked],
) -> Result<Vec<SeamSide>, CommandError> {
    let ways = |(side, reversed): &Asked| -> Vec<SeamSide> {
        match reversed {
            Some(reversed) => vec![SeamSide {
                reversed: *reversed,
                ..side.clone()
            }],
            None => vec![side.clone(), side.flipped()],
        }
    };
    // How far it goes at best, and the first stretch left out there.
    let mut best: Option<(Vec<SeamSide>, SeamSide)> = None;
    for (k, first) in asked.iter().enumerate() {
        for start in ways(first) {
            let mut left = asked.to_vec();
            left.remove(k);
            let mut run = vec![start];
            while let Some((n, next)) = run.last().and_then(|tip| {
                left.iter().enumerate().find_map(|(n, side)| {
                    let next = ways(side).into_iter().find(|s| p.side_follows(tip, s))?;
                    Some((n, next))
                })
            }) {
                left.remove(n);
                run.push(next);
            }
            let Some((out, _)) = left.first() else {
                if run.len() > 1 && p.contour_closes(&run) {
                    return Err(CommandError::invalid(field, Invalid::Closes));
                }
                return Ok(run);
            };
            if best.as_ref().is_none_or(|(b, _)| run.len() > b.len()) {
                best = Some((run, out.clone()));
            }
        }
    }
    let name = |side: &SeamSide| -> Option<AnyId> {
        let edge = side.edges.first().map(|e| AnyId::from(*e));
        edge.or(side.line.map(AnyId::from))
    };
    let apart = best.and_then(|(run, out)| Some((name(run.last()?)?, name(&out)?)));
    let (from, to) = apart.ok_or_else(|| CommandError::invalid(field, Invalid::Empty))?;
    Err(CommandError::NotFollowing { from, to })
}

/// The stretches of a run, none walked twice.
fn once(p: &Project, field: &'static str, run: &[SeamSide]) -> Result<Vec<Span>, CommandError> {
    let spans: Vec<Span> = run
        .iter()
        .filter_map(|s| p.side_spans(s))
        .flatten()
        .collect();
    let twice = spans
        .iter()
        .enumerate()
        .any(|(k, x)| spans.iter().skip(k + 1).any(|y| overlap(x, y)));
    if twice {
        return Err(CommandError::invalid(field, Invalid::Twice));
    }
    Ok(spans)
}

/// Add a zipper between two sides.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ZipperAdd {
    /// Its sides, each as a seam's or a list of them; each starts at the
    /// bottom stop.
    pub a: RunSpec,
    pub b: RunSpec,
    /// How much of it is open from the top (mm). Omitted: closed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_mm: Option<f64>,
}

impl Described for ZipperAdd {
    const SUMMARY: &'static str = "Add a zipper joining two sides (given as a seam's: a whole `edge`, consecutive `edges` or an internal `line`, maybe only `from_mm`/`to_mm` along it). Both sides start at the zipper's bottom stop: use `reversed` to walk a side from its end (b.reversed omitted: chosen as for a seam). A side may run over several pieces: give a list of stretches, each starting where another ends, at the same point or across a seam (a skirt's centre back, then the bodice's above the waist seam); the seams crossed stay sewn. A list is put in order, starting at the first stretch given that is at one end of the run (give the bottom one first), and directions left out are found. The drape joins the sides like a seam from the bottom stop up to the slider, `open_mm` below the top (omitted: 0, closed all along). Stretches sewn or zipped already cannot be used. Returns the zipper; trim.list says which seams it crosses and how far apart they are on its two sides.";
}

impl CommandSpec for ZipperAdd {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let p = tx.project();
        let a = self.a.stretches("a", p)?;
        let b = self.b.stretches("b", p)?;
        let (sa, sb) = (
            once(p, "a", &a.iter().map(|s| s.0.clone()).collect::<Vec<_>>())?,
            once(p, "b", &b.iter().map(|s| s.0.clone()).collect::<Vec<_>>())?,
        );
        free_to_join(p, &sa, &sb)?;
        let a = match a.as_slice() {
            [(side, reversed)] => vec![SeamSide {
                reversed: reversed.unwrap_or(false),
                ..side.clone()
            }],
            several => in_a_row(p, "a", several)?,
        };
        let b = match (b.as_slice(), a.first()) {
            ([(side, reversed)], Some(facing)) => vec![SeamSide {
                reversed: reversed.unwrap_or_else(|| default_reversed(p, facing, side)),
                ..side.clone()
            }],
            (several, _) => in_a_row(p, "b", several)?,
        };
        let open_mm = open(self.open_mm.unwrap_or(0.0))?;
        let id = tx.new_zipper_id();
        tx.put_zipper(id, Zipper { a, b, open_mm });
        Ok(CommandOutput {
            created: vec![id.into()],
        })
    }
}

/// `upper` with its sides as `lower`'s, if it goes on from the top of
/// `lower` on both.
fn going_on(p: &Project, lower: &Zipper, upper: &Zipper) -> Option<Zipper> {
    let on = |low: &[SeamSide], up: &[SeamSide]| {
        low.last()
            .zip(up.first())
            .is_some_and(|(end, start)| p.side_follows(end, start))
    };
    if on(&lower.a, &upper.a) && on(&lower.b, &upper.b) {
        Some(upper.clone())
    } else if on(&lower.a, &upper.b) && on(&lower.b, &upper.a) {
        Some(Zipper {
            a: upper.b.clone(),
            b: upper.a.clone(),
            open_mm: upper.open_mm,
        })
    } else {
        None
    }
}

/// The zipper that goes on from the top of `id`, if any.
pub(crate) fn zipper_above(p: &Project, id: ZipperId) -> Option<ZipperId> {
    let lower = p.zippers().get(&id)?;
    p.zippers()
        .iter()
        .find(|(other, upper)| **other != id && going_on(p, lower, upper).is_some())
        .map(|(other, _)| *other)
}

/// Make zippers end to end one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ZipperJoin {
    /// Two zippers or more, in any order.
    pub zippers: Vec<ZipperId>,
}

impl Described for ZipperJoin {
    const SUMMARY: &'static str = "Make zippers that lie end to end one zipper: each one's bottom stop at another's top, on both sides, at the same points or across a seam (a skirt's and a bodice's centre back, sewn at the waist). The lowest keeps its ID, the others go. It is open from the top down to the lowest slider that was open.";
}

impl CommandSpec for ZipperJoin {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let refused = || CommandError::invalid("zippers", Invalid::NotEndToEnd);
        let p = tx.project();
        let mut left: Vec<(ZipperId, Zipper)> = self
            .zippers
            .iter()
            .map(|id| Ok((*id, get_zipper(p, *id)?)))
            .collect::<Result<_, CommandError>>()?;
        let ids: BTreeSet<ZipperId> = self.zippers.iter().copied().collect();
        if ids.len() != left.len() || left.len() < 2 {
            return Err(refused());
        }
        let lowest = left
            .iter()
            .position(|(id, upper)| {
                !left
                    .iter()
                    .any(|(other, lower)| other != id && going_on(p, lower, upper).is_some())
            })
            .ok_or_else(refused)?;
        let (id, mut whole) = left.remove(lowest);
        while !left.is_empty() {
            let (k, upper) = left
                .iter()
                .enumerate()
                .find_map(|(k, (_, z))| Some((k, going_on(p, &whole, z)?)))
                .ok_or_else(refused)?;
            left.remove(k);
            whole.open_mm = if whole.open_mm > 0.0 {
                let above = p.zipper_length(&upper).unwrap_or_default();
                whole.open_mm + above
            } else {
                upper.open_mm
            };
            whole.a.extend(upper.a);
            whole.b.extend(upper.b);
        }
        for (field, run) in [("a", &whole.a), ("b", &whole.b)] {
            once(p, field, run)?;
            if p.contour_closes(run) {
                return Err(CommandError::invalid("zippers", Invalid::Closes));
            }
        }
        for other in ids.into_iter().filter(|other| *other != id) {
            tx.remove_zipper(other);
        }
        tx.put_zipper(id, whole);
        Ok(CommandOutput::default())
    }
}

/// An open length, checked.
fn open(mm: f64) -> Result<f64, CommandError> {
    finite("open_mm", &[mm])?;
    if mm < 0.0 {
        return Err(CommandError::invalid("open_mm", Invalid::Negative));
    }
    Ok(mm)
}

/// Move a zipper's slider.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ZipperSetOpen {
    pub zipper: ZipperId,
    /// How much of it is open from the top (mm): 0 closed; its length (or
    /// more) open all the way.
    pub open_mm: f64,
}

impl Described for ZipperSetOpen {
    const SUMMARY: &'static str = "Move a zipper's slider: `open_mm` of it open from the top (0: closed; its length or more: open all the way). A running drape follows without starting again.";
}

impl CommandSpec for ZipperSetOpen {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let z = get_zipper(tx.project(), self.zipper)?;
        let open_mm = open(self.open_mm)?;
        tx.put_zipper(self.zipper, Zipper { open_mm, ..z });
        Ok(CommandOutput::default())
    }

    fn merge_key(&self) -> Option<String> {
        Some(format!("zipper.set_open:{}", self.zipper))
    }
}

/// Remove a zipper.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ZipperRemove {
    pub zipper: ZipperId,
}

impl Described for ZipperRemove {
    const SUMMARY: &'static str = "Remove a zipper: its sides are free again.";
}

impl CommandSpec for ZipperRemove {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        tx.remove_zipper(self.zipper)
            .ok_or_else(|| CommandError::not_found(self.zipper))?;
        Ok(CommandOutput::default())
    }
}

/// The part of a run from its bottom stop that is still there, each
/// stretch following the one before.
fn still_there(p: &Project, run: &[SeamSide]) -> Vec<SeamSide> {
    let mut out: Vec<SeamSide> = Vec::new();
    for side in run {
        let there = p.side_length(side).is_some_and(|len| len > 0.0);
        if !there || out.last().is_some_and(|tip| !p.side_follows(tip, side)) {
            break;
        }
        out.push(side.clone());
    }
    out
}

/// `run` no longer than `length` (mm): cut where one of its stretches ends
/// near there, else within one.
fn cut_to(p: &Project, run: &[SeamSide], length: f64) -> Vec<SeamSide> {
    let mut out = Vec::new();
    let mut along = 0.0;
    for side in run {
        if along >= length - SEAMS_MEET_MM && !out.is_empty() {
            break;
        }
        let own = p.side_length(side).unwrap_or_default();
        let mut side = side.clone();
        if along + own > length + SEAMS_MEET_MM {
            let kept = length - along;
            let spans = p.side_spans(&side).unwrap_or_default();
            let from = side.from_mm.unwrap_or(0.0);
            let to = from + spans.iter().map(Span::length).sum::<f64>();
            if side.reversed {
                side.from_mm = Some(to - kept);
            } else {
                side.to_mm = Some(from + kept);
            }
        }
        along += own;
        out.push(side);
    }
    out
}

/// What is left of a zipper after a step, from its bottom stop: a run goes
/// on as long as its stretches follow each other (a seam it crossed was
/// unpicked, a piece removed), and its other side as far. The slider stays
/// where it was. `None`: nothing is.
fn left_of(p: &Project, z: &Zipper) -> Option<Zipper> {
    let (a, b) = (still_there(p, &z.a), still_there(p, &z.b));
    if a.is_empty() || b.is_empty() {
        return None;
    }
    if a.len() == z.a.len() && b.len() == z.b.len() {
        return Some(z.clone());
    }
    let length = p.run_length(&a)?.min(p.run_length(&b)?);
    let mut left = Zipper {
        a: cut_to(p, &a, length),
        b: cut_to(p, &b, length),
        open_mm: 0.0,
    };
    // Its length before, by a side that is whole.
    let before = [&z.a, &z.b]
        .into_iter()
        .filter_map(|run| p.run_length(run))
        .min_by(f64::total_cmp);
    if let (Some(before), Some(now)) = (before, p.zipper_length(&left)) {
        left.open_mm = (z.open_mm - (before - now)).max(0.0);
    }
    Some(left)
}

/// After a step: drop the buttons whose pieces are gone, and keep of each
/// zipper what still joins. The changes join the step's undo step.
pub(crate) fn settle_trims(tx: &mut Transaction<'_>) {
    let p = tx.project();
    let buttons: Vec<ButtonId> = p
        .buttons()
        .iter()
        .filter(|(_, b)| p.panel(b.panel).is_none() || p.panel(b.hole.panel).is_none())
        .map(|(id, _)| *id)
        .collect();
    let zippers: Vec<(ZipperId, Option<Zipper>)> = p
        .zippers()
        .iter()
        .map(|(id, z)| (*id, z, left_of(p, z)))
        .filter(|(_, z, left)| left.as_ref() != Some(*z))
        .map(|(id, _, left)| (id, left))
        .collect();
    for id in buttons {
        tx.remove_button(id);
    }
    for (id, left) in zippers {
        match left {
            Some(z) => tx.put_zipper(id, z),
            None => {
                tx.remove_zipper(id);
            }
        }
    }
}
