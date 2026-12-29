//! Slash a piece and spread it (docs/specs/83-freeze-slash-spread.md).

use std::collections::{BTreeMap, BTreeSet};

use r3d_core::{Edge, EdgeCurve, EdgeId, Notch, PanelId, PathSegment, Point, Transaction};
use r3d_geom::DVec2;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::ease::{still_held, take};
use super::{check_outlines, editable_panel, outline_states};
use crate::ease::{Sheet, differences};
use crate::error::{CommandError, Invalid, finite};
use crate::spec::{CommandOutput, CommandSpec, Described};
use crate::spread::{NoSpread, Request, Spread, spread};

/// The least and the most each slash opens (mm).
const OPENING_MM: (f64, f64) = (1.0, 1000.0);
/// The most slashes at once.
const SLASHES: u32 = 30;
/// A slash starts at least this far from the ends of its edge (mm).
const END_MM: f64 = 1.0;

/// An edge, and a place along it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SlashEnd {
    pub edge: EdgeId,
    /// Where a single slash is, in mm from the edge's start. Omitted: its
    /// middle. Not given with a `count` over 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_mm: Option<f64>,
}

/// How a slash opens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SpreadMode {
    /// Turned about its end on the edge that stays: a flare.
    #[default]
    Hinged,
    /// As wide all along: fullness for gathers or pleats.
    Parallel,
}

/// Slash a piece and spread it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PanelSpread {
    pub panel: PanelId,
    /// The edge that opens (a skirt's hem).
    pub open: SlashEnd,
    /// The edge the slashes go to (its waist). A single slash may end at one
    /// of its corners when hinged.
    pub stay: SlashEnd,
    #[serde(default)]
    pub mode: SpreadMode,
    /// How far each slash opens (mm, 1 to 1000).
    pub mm: f64,
    /// How many slashes, shared evenly along both edges. Default 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u32>,
}

impl Described for PanelSpread {
    const SUMMARY: &'static str = "Slash and spread a piece: cut along `count` lines from the edge `open` to the edge `stay`, each opened by `mm`, the piece staying in one. `hinged` (default) turns the parts about the lines' ends on `stay`: a flare, that edge bending but keeping its length, so its seams still match. `parallel` opens as much all along: fullness for gathers or pleats, both edges longer. Both edges are drawn again as one smooth curve each and keep their IDs, seams, notches and details; what lies on the piece goes with its part. The grain stays that of the part that does not move: the axis of a symmetric piece, the larger part for a single line, the middle for several. Each size is opened by as much; linked mirror copies and facings follow. No point is added. Returns `report`: `added_mm` (how much longer each edge is), `slashes` (the lines as they were, [x1, y1, x2, y2]), `differences` (the seams whose sides now differ, mm), `template` when drafting the garment again would lose the change.";
}

/// The edge drawn that a reflected one follows, and the place along it.
fn drawn(tx: &Transaction<'_>, panel: PanelId, end: SlashEnd) -> SlashEnd {
    let p = tx.project();
    let twin = p.panel(panel).and_then(|pn| {
        let pairs = &pn.symmetry.as_ref()?.edges;
        pairs.iter().find(|[_, r]| *r == end.edge).map(|[d, _]| *d)
    });
    let Some(edge) = twin else { return end };
    let length = p.edge_length(edge).unwrap_or_default();
    SlashEnd {
        edge,
        at_mm: end.at_mm.map(|mm| (length - mm).max(0.0)),
    }
}

impl PanelSpread {
    fn request(&self, tx: &Transaction<'_>) -> Result<Request, CommandError> {
        let panel = editable_panel(tx, self.panel)?;
        finite("mm", &[self.mm])?;
        if !(OPENING_MM.0..=OPENING_MM.1).contains(&self.mm) {
            return Err(CommandError::invalid(
                "mm",
                Invalid::Range(OPENING_MM.0, OPENING_MM.1),
            ));
        }
        let count = self.count.unwrap_or(1);
        if !(1..=SLASHES).contains(&count) {
            return Err(CommandError::invalid(
                "count",
                Invalid::Range(1.0, f64::from(SLASHES)),
            ));
        }
        let (open, stay) = (
            drawn(tx, self.panel, self.open),
            drawn(tx, self.panel, self.stay),
        );
        for (field, end) in [("open", open), ("stay", stay)] {
            if tx.project().edge(end.edge).is_none() {
                return Err(CommandError::not_found(end.edge));
            }
            if !panel.contour.contains(&end.edge) {
                return Err(CommandError::invalid(field, Invalid::OtherPanel));
            }
        }
        if open.edge == stay.edge {
            return Err(CommandError::invalid("stay", Invalid::SameEdge));
        }
        let parallel = self.mode == SpreadMode::Parallel;
        let share = |field, end: SlashEnd, corners: bool| -> Result<f64, CommandError> {
            let length = tx.project().edge_length(end.edge).unwrap_or_default();
            let least = if corners { 0.0 } else { END_MM };
            let at = end.at_mm.unwrap_or(length / 2.0);
            finite(field, &[at])?;
            if length <= 2.0 * END_MM || !(least..=length - least).contains(&at) {
                return Err(CommandError::invalid(field, Invalid::OutsideEdge(length)));
            }
            Ok(at / length)
        };
        let shares = if count == 1 {
            vec![(
                share("open.at_mm", open, false)?,
                share("stay.at_mm", stay, !parallel)?,
            )]
        } else {
            for (field, end) in [("open.at_mm", open), ("stay.at_mm", stay)] {
                if end.at_mm.is_some() {
                    return Err(CommandError::invalid(field, Invalid::WithCount));
                }
            }
            (1..=count)
                .map(|k| {
                    let share = f64::from(k) / f64::from(count + 1);
                    // The outline walks one edge up and the other down.
                    (share, 1.0 - share)
                })
                .collect()
        };
        Ok(Request {
            panel: self.panel,
            open: open.edge,
            stay: stay.edge,
            shares,
            mm: self.mm,
            parallel,
        })
    }
}

fn refused(why: NoSpread) -> CommandError {
    match why {
        NoSpread::Leaves => CommandError::invalid("stay", Invalid::OutsidePiece),
        NoSpread::Hole => CommandError::invalid("panel", Invalid::HasHoles),
        NoSpread::TooWide(most) => {
            CommandError::invalid("mm", Invalid::Range(OPENING_MM.0, most.floor()))
        }
        NoSpread::Missing => CommandError::internal("an edge of the piece is missing"),
    }
}

/// The grades that put the piece where `sizes` have it, each size opened
/// as the base is.
fn grade(tx: &mut Transaction<'_>, base: &Spread, sizes: &[Spread]) {
    for (id, at) in &base.points {
        if let Some(point) = tx.project().point(*id).cloned() {
            let to = |s: &Spread| s.points.get(id).map_or(DVec2::ZERO, |q| *q - *at);
            let grade = sizes.iter().map(to).collect();
            tx.put_point(*id, Point { grade, ..point });
        }
    }
    for (id, c) in &base.curves {
        let Some(edge) = tx.project().edge(*id).cloned() else {
            continue;
        };
        if edge.curve == EdgeCurve::Line {
            continue;
        }
        let to = |s: &Spread| {
            s.curves
                .get(id)
                .map_or([DVec2::ZERO; 2], |d| [d.p1 - c.p1, d.p2 - c.p2])
        };
        let grade = sizes.iter().map(to).collect();
        tx.put_edge(*id, Edge { grade, ..edge });
    }
}

impl CommandSpec for PanelSpread {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let request = self.request(tx)?;
        let base = tx.project().clone();
        let opened = spread(&base, &request).map_err(refused)?;
        let graded = base
            .points()
            .values()
            .any(|q| q.panel == self.panel && !q.grade.is_empty())
            || base
                .edges()
                .values()
                .any(|e| e.panel == self.panel && !e.grade.is_empty());
        let sizes = match base.grading().filter(|_| graded) {
            Some(g) => (0..g.sizes.len())
                .map(|i| {
                    if i == g.base {
                        Ok(opened.clone())
                    } else {
                        spread(&base.at_size(i), &request).map_err(refused)
                    }
                })
                .collect::<Result<Vec<_>, _>>()?,
            None => Vec::new(),
        };

        // What runs along the edges follows their lengths.
        let mut sheet = Sheet::new(&base);
        sheet.reshape(&opened.points, &opened.curves)?;
        let mut moved = sheet.moved();
        {
            let mut to = Transaction::begin(&mut moved);
            self.carry(&base, &opened, &mut to);
            to.commit();
        }
        still_held(&base, &moved)?;
        let panels = BTreeSet::from([self.panel]);
        let outlines = outline_states(&base, &panels);
        take(tx, &moved, &panels);
        if !sizes.is_empty() {
            grade(tx, &opened, &sizes);
        }
        self.notches(tx, &base, &request);
        check_outlines(tx, &outlines, "mm")?;

        let round = |mm: f64| (mm * 100.0).round() / 100.0;
        let longer = |e: EdgeId| {
            let length = |p: &r3d_core::Project| p.edge_length(e).unwrap_or_default();
            round(length(tx.project()) - length(&base))
        };
        let mut report = json!({
            "added_mm": {"open": longer(request.open), "stay": longer(request.stay)},
            "slashes": opened
                .slashes
                .iter()
                .map(|s| [s.open.x, s.open.y, s.stay.x, s.stay.y].map(round))
                .collect::<Vec<_>>(),
            "differences": differences(&base, &moved)
                .iter()
                .map(|(seam, mm)| json!({"seam": seam, "mm": round(*mm)}))
                .collect::<Vec<_>>(),
        });
        let drafted = base
            .panel(self.panel)
            .and_then(|pn| base.garments().get(&pn.garment))
            .is_some_and(|g| g.template.is_some() || g.source.is_some());
        if drafted {
            report["template"] = json!(true);
        }
        Ok(CommandOutput {
            report: Some(report),
            ..CommandOutput::default()
        })
    }
}

impl PanelSpread {
    /// What lies on the piece goes with its part, unbent; straight edges
    /// stay lines.
    fn carry(&self, base: &r3d_core::Project, opened: &Spread, to: &mut Transaction<'_>) {
        for id in &opened.straight {
            if let Some(e) = to.project().edge(*id).cloned() {
                to.put_edge(
                    *id,
                    Edge {
                        curve: EdgeCurve::Line,
                        grade: Vec::new(),
                        ..e
                    },
                );
            }
        }
        let on = |panel: PanelId| panel == self.panel;
        for (id, line) in base.internal_lines().iter().filter(|(_, l)| on(l.panel)) {
            let mut line = line.clone();
            line.start = opened.moved(line.start);
            for s in &mut line.segments {
                match s {
                    PathSegment::Line { to } => *to = opened.moved(*to),
                    PathSegment::Cubic { c1, c2, to } => {
                        for q in [c1, c2, to] {
                            *q = opened.moved(*q);
                        }
                    }
                }
            }
            to.put_internal_line(*id, line);
        }
        for (id, pin) in base.pins().iter().filter(|(_, p)| on(p.panel)) {
            let at = opened.moved(pin.at);
            to.put_pin(*id, r3d_core::Pin { at, ..*pin });
        }
        for (id, b) in base
            .buttons()
            .iter()
            .filter(|(_, b)| on(b.panel) || on(b.hole.panel))
        {
            let mut b = b.clone();
            if on(b.panel) {
                b.at = opened.moved(b.at);
            }
            if on(b.hole.panel) {
                b.hole.at = opened.moved(b.hole.at);
            }
            to.put_button(*id, b);
        }
    }

    /// The notches along the edges that got longer keep their place next to
    /// the cloth around them.
    fn notches(&self, tx: &mut Transaction<'_>, base: &r3d_core::Project, request: &Request) {
        let shares: BTreeMap<EdgeId, Vec<f64>> = BTreeMap::from([
            (request.open, request.shares.iter().map(|s| s.0).collect()),
            (request.stay, request.shares.iter().map(|s| s.1).collect()),
        ]);
        let moved: Vec<_> = base
            .notches()
            .iter()
            .filter_map(|(id, n)| {
                let slashes = shares.get(&n.edge)?;
                let was = base.edge_length(n.edge)?;
                let now = tx.project().edge_length(n.edge)?;
                let opened = (now - was) / slashes.len().max(1) as f64;
                let before = slashes.iter().filter(|s| **s * was < n.offset_mm).count();
                let offset_mm = n.offset_mm + opened * before as f64;
                Some((*id, Notch { offset_mm, ..*n }))
            })
            .collect();
        for (id, notch) in moved {
            if tx.project().notch(id) != Some(&notch) {
                tx.put_notch(id, notch);
            }
        }
    }
}
