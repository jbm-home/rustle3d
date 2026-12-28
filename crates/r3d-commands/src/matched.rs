//! Where the print of a garment's pieces meets (spec 79): the places where
//! two pieces of one printed cloth join, from the one seen most to the one
//! seen least, how far the print is off there, and which piece should
//! follow which.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use r3d_core::seam::polyline_length;
use r3d_core::{
    Around, BuiltinPrint, ButtonId, ClothRef, GarmentId, PanelId, Print, PrintMatch, PrintSource,
    Project, Seam,
};
use r3d_geom::DVec2;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::actions::ActionSpec;
use crate::error::CommandError;
use crate::prints::image_aspect;
use crate::spec::Described;
use crate::workspace::{Workspace, WorkspaceError};

/// The print runs on where it is off by less than this (mm).
const RUNS_ON_MM: f64 = 0.5;
/// No one sees whether a print whose repeat is smaller than this is matched
/// (mm).
const SEEN_MM: f64 = 5.0;

/// How much a place where two pieces meet is seen, the most first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Seen {
    /// Two fronts buttoned over each other.
    Buttoned,
    /// A piece sewn on another (a patch pocket).
    OnAPiece,
    /// A seam up the body: a side, a centre back, an inside leg.
    Upright,
    /// A sleeve on the front, which shows more than on the back.
    FrontArmhole,
    /// A seam across, both pieces behind the body (a yoke, a collar at the
    /// centre back).
    AcrossTheBack,
    BackArmhole,
    Across,
    /// A piece under the main cloth is in it (a facing).
    Hidden,
}

/// A place where two pieces of one printed cloth meet.
pub(crate) struct Joint {
    /// The point of it where the print is matched, else its middle (of
    /// several buttons, the middle one).
    pub at: PrintMatch,
    pub panels: [PanelId; 2],
    seen: Seen,
    /// How long the seam is (mm); 0 for buttons.
    length: f64,
    gathered: bool,
}

impl Joint {
    /// The piece on the other side of `id`.
    fn across(&self, id: PanelId) -> Option<PanelId> {
        match self.panels {
            [a, b] if a == id => Some(b),
            [a, b] if b == id => Some(a),
            _ => None,
        }
    }

    /// What says which to match first: the one seen most, then the longest.
    fn rank(&self) -> (Seen, Reverse<u64>) {
        (self.seen, Reverse((self.length * 1000.0) as u64))
    }

    /// Whether a piece's print is matched there.
    fn matched(&self, p: &Project) -> bool {
        self.panels.iter().any(|id| {
            p.print_followed(*id).is_some()
                && p.panel(*id)
                    .and_then(|panel| panel.print.follows)
                    .is_some_and(|f| same_place(&f, &self.at))
        })
    }

    /// What `print.check` says of it. `aspect`: the print image's height
    /// over its width, none when it is not known.
    pub(crate) fn to_json(&self, p: &Project, aspect: Option<f64>) -> Value {
        let mut out = json!({
            "panels": self.panels,
            "names": self.panels.map(|id| p.panel(id).map(|panel| &panel.name)),
            "cloth": p.cloth_ref(self.panels[0]).and_then(|c| c.cloth),
            "matched": self.matched(p),
        });
        match self.at {
            PrintMatch::Seam { id, at_mm } => {
                out["seam"] = json!(id);
                if let Some(mm) = at_mm {
                    out["at_mm"] = json!(r3(mm));
                }
            }
            PrintMatch::Button { id } => out["button"] = json!(id),
        }
        if self.gathered {
            out["gathered"] = json!(true);
        }
        let off = self.off(p, aspect);
        out["across_mm"] = json!(off.map(|d| r3(d.x)));
        out["along_mm"] = json!(off.map(|d| r3(d.y)));
        out
    }

    /// How far the print is off there, across the grain then along it (mm).
    fn off(&self, p: &Project, aspect: Option<f64>) -> Option<DVec2> {
        p.print_gap(&p.meeting(&self.at)?, aspect?)
    }
}

fn r3(x: f64) -> f64 {
    let x = (x * 1000.0).round() / 1000.0;
    if x == 0.0 { 0.0 } else { x }
}

/// Whether two matches are on one seam, or on one button.
fn same_place(a: &PrintMatch, b: &PrintMatch) -> bool {
    match (a, b) {
        (PrintMatch::Seam { id: a, .. }, PrintMatch::Seam { id: b, .. }) => a == b,
        (PrintMatch::Button { id: a }, PrintMatch::Button { id: b }) => a == b,
        _ => false,
    }
}

/// The places where the prints of two pieces meet, the one seen most first.
/// Buttons between two pieces make one.
pub(crate) fn joints(p: &Project, garment: Option<GarmentId>) -> Vec<Joint> {
    let follows: Vec<PrintMatch> = p
        .panels()
        .values()
        .filter_map(|panel| panel.print.follows)
        .collect();
    let printed = |[a, b]: [PanelId; 2]| {
        let of = p.cloth_ref(a).filter(|c| p.cloth_ref(b) == Some(*c));
        a != b
            && of.is_some_and(|c| {
                garment.is_none_or(|g| g == c.garment)
                    && p.cloth(c).is_some_and(|c| c.print.is_some())
            })
    };
    let mut out: Vec<Joint> = Vec::new();
    for (id, seam) in p.seams() {
        let (Some(a), Some(b)) = (p.side_panel(&seam.a), p.side_panel(&seam.b)) else {
            continue;
        };
        let panels = [a, b];
        if !printed(panels) {
            continue;
        }
        let middle = PrintMatch::middle(*id);
        let length = |s| p.side_length(s).unwrap_or_default();
        out.push(Joint {
            at: follows
                .iter()
                .find(|f| same_place(f, &middle))
                .copied()
                .unwrap_or(middle),
            panels,
            seen: seam_seen(p, seam, panels),
            length: length(&seam.a).min(length(&seam.b)),
            gathered: seam.gathered,
        });
    }
    let mut buttoned: BTreeMap<[PanelId; 2], Vec<ButtonId>> = BTreeMap::new();
    for (id, b) in p.buttons() {
        let mut panels = [b.panel, b.hole.panel];
        panels.sort_unstable();
        if printed(panels) {
            buttoned.entry(panels).or_default().push(*id);
        }
    }
    for (panels, buttons) in buttoned {
        let matched = buttons
            .iter()
            .find(|id| follows.contains(&PrintMatch::Button { id: **id }));
        let Some(id) = matched.or_else(|| buttons.get(buttons.len() / 2)) else {
            continue;
        };
        out.push(Joint {
            at: PrintMatch::Button { id: *id },
            panels,
            seen: if hidden(p, panels) {
                Seen::Hidden
            } else {
                Seen::Buttoned
            },
            length: 0.0,
            gathered: false,
        });
    }
    out.sort_by_key(Joint::rank);
    out
}

fn hidden(p: &Project, panels: [PanelId; 2]) -> bool {
    let tier = |id: PanelId| p.panel(id).map_or(0, |panel| panel.tier);
    panels.into_iter().any(|id| tier(id) < 0)
}

/// How far in front of the body a piece starts: 1 at its front, −1 behind.
fn front(p: &Project, id: PanelId) -> f64 {
    p.panel(id)
        .and_then(|panel| panel.placement)
        .map_or(0.0, |place| place.angle_deg.to_radians().cos())
}

fn seam_seen(p: &Project, seam: &Seam, panels: [PanelId; 2]) -> Seen {
    if hidden(p, panels) {
        return Seen::Hidden;
    }
    if seam.a.line.is_some() != seam.b.line.is_some() {
        return Seen::OnAPiece;
    }
    let on_arm = |id: &PanelId| {
        p.panel(*id)
            .and_then(|panel| panel.placement)
            .is_some_and(|place| matches!(place.around, Around::LeftArm | Around::RightArm))
    };
    match panels.each_ref().map(on_arm) {
        [true, false] | [false, true] => {
            let [a, b] = panels;
            let trunk = if on_arm(&a) { b } else { a };
            if front(p, trunk) > 0.0 {
                Seen::FrontArmhole
            } else {
                Seen::BackArmhole
            }
        }
        _ if upright(p, seam) => Seen::Upright,
        _ if panels.iter().all(|id| front(p, *id) < 0.0) => Seen::AcrossTheBack,
        _ => Seen::Across,
    }
}

/// Whether a seam runs along the grain of its pieces rather than across it.
fn upright(p: &Project, seam: &Seam) -> bool {
    [&seam.a, &seam.b].into_iter().all(|side| {
        let grain = p
            .side_panel(side)
            .and_then(|id| p.panel(id))
            .map_or(90.0, |panel| panel.grain_angle_deg);
        let line = p.side_polyline(side).unwrap_or_default();
        let (Some(first), Some(last)) = (line.first(), line.last()) else {
            return false;
        };
        let along = (*last - *first).dot(DVec2::from_angle(grain.to_radians()));
        along.abs() > std::f64::consts::FRAC_1_SQRT_2 * polyline_length(&line)
    })
}

/// Whether one would see a print that does not run on.
fn seen(print: &Print) -> bool {
    let height = match print.source {
        PrintSource::Builtin(BuiltinPrint::Stripes) => None,
        _ => print.height_mm,
    };
    print.width_mm.max(height.unwrap_or(0.0)) >= SEEN_MM
}

/// A piece, and where its print should go on from another's.
pub(crate) type Follow = (PanelId, PrintMatch);

/// Which piece should follow which so that the print of `garment` runs on
/// where it is seen most: from the front with the buttonholes, or the
/// frontmost piece, each next piece at the best place that joins it to those
/// already matched (Prim's minimum spanning tree). What follows another
/// already stays as it is.
pub(crate) fn usual(p: &Project, garment: GarmentId) -> Vec<Follow> {
    let joints: Vec<Joint> = joints(p, Some(garment))
        .into_iter()
        .filter(|j| {
            let [a, _] = j.panels;
            p.cloth_of(a)
                .and_then(|c| c.print.as_ref())
                .is_some_and(seen)
        })
        .collect();
    let mut left: BTreeSet<PanelId> = joints.iter().flat_map(|j| j.panels).collect();
    let mut leader: BTreeMap<PanelId, PanelId> = left
        .iter()
        .filter_map(|id| Some((*id, p.print_followed(*id)?.to)))
        .collect();
    let holes = |id: PanelId| {
        p.buttons()
            .values()
            .filter(|b| b.hole.panel == id && b.panel != id)
            .count()
    };
    let mut first: Vec<PanelId> = left.iter().copied().collect();
    first.sort_by_cached_key(|id| {
        (
            p.panel(*id).is_some_and(|panel| panel.tier < 0),
            Reverse(holes(*id)),
            Reverse((front(p, *id) * 1000.0) as i64),
            Reverse(p.panel_area(*id).unwrap_or_default() as i64),
        )
    });
    let mut out = Vec::new();
    for start in first {
        // The piece it follows in the end, with all that follows that one.
        let mut root = start;
        while let Some(to) = leader.get(&root) {
            root = *to;
        }
        if !left.contains(&root) {
            continue;
        }
        let mut reached = BTreeSet::new();
        reach(root, &leader, &mut left, &mut reached);
        loop {
            let next = joints.iter().find_map(|j| {
                let [a, b] = j.panels;
                [(a, b), (b, a)].into_iter().find_map(|(from, to)| {
                    let free = !reached.contains(&from) && !leader.contains_key(&from);
                    (free && reached.contains(&to)).then_some((from, to, j.at))
                })
            });
            let Some((from, to, at)) = next else { break };
            leader.insert(from, to);
            out.push((from, at));
            reach(from, &leader, &mut left, &mut reached);
        }
    }
    out
}

/// Move `id` and all that follows it from `left` to `reached`.
fn reach(
    id: PanelId,
    leader: &BTreeMap<PanelId, PanelId>,
    left: &mut BTreeSet<PanelId>,
    reached: &mut BTreeSet<PanelId>,
) {
    let mut next = vec![id];
    while let Some(id) = next.pop() {
        left.remove(&id);
        if reached.insert(id) {
            next.extend(leader.iter().filter(|(_, to)| **to == id).map(|(k, _)| *k));
        }
    }
}

/// The best place to match two pieces at: the seam seen most between them,
/// or their buttons.
pub(crate) fn between(p: &Project, a: PanelId, b: PanelId) -> Option<PrintMatch> {
    joints(p, None)
        .into_iter()
        .find(|j| j.across(a) == Some(b))
        .map(|j| j.at)
}

/// The proportions of a cloth's print, when its repeat does not depend on an
/// image to be read.
pub(crate) fn known_aspect(p: &Project, cloth: ClothRef) -> Option<f64> {
    let print = p.cloth(cloth)?.print.as_ref()?;
    (print.height_mm.is_some() || matches!(print.source, PrintSource::Builtin(_))).then_some(1.0)
}

/// What came of matching `garment`'s print: who follows whom, and the places
/// left over, where the print does not run on. How far off is null for an
/// image whose proportions are not known without reading it.
pub(crate) fn report(p: &Project, garment: GarmentId, made: &[Follow]) -> Value {
    let p = p.as_shown();
    let joints = joints(&p, Some(garment));
    let aspect = |j: &Joint| {
        let [a, _] = j.panels;
        known_aspect(&p, p.cloth_ref(a)?)
    };
    let of = |at: &PrintMatch| joints.iter().find(|j| same_place(&j.at, at));
    let matched: Vec<Value> = made
        .iter()
        .filter_map(|(id, at)| {
            let j = of(at)?;
            let mut out = j.to_json(&p, aspect(j));
            out["panel"] = json!(id);
            out["to"] = json!(j.across(*id));
            Some(out)
        })
        .collect();
    let left: Vec<Value> = joints
        .iter()
        .filter(|j| !j.matched(&p))
        .filter(|j| j.off(&p, aspect(j)).is_none_or(|d| d.length() > RUNS_ON_MM))
        .map(|j| j.to_json(&p, aspect(j)))
        .collect();
    json!({ "matched": matched, "left_over": left })
}

/// How far a garment's print is off at each seam.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PrintCheck {
    /// Omitted: every garment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub garment: Option<GarmentId>,
}

impl Described for PrintCheck {
    const SUMMARY: &'static str = "Whether the print runs on from piece to piece (stripes, checks), without looking at a picture: for each seam between two pieces cut in one printed cloth, and for two pieces buttoned over each other (at one of the buttons), how far the print is off, `across_mm` the grain and `along_mm` it (0: it runs on; at most half a repeat; `cloth`: the contrast cloth they are cut in, null for the main one; stripes are never off along themselves; null when the print's image cannot be read). Measured where the seam is matched (`matched`, `at_mm` along its side a), else at its middle, in the size shown. The places seen most come first. garment.match_prints and panel.match_print match them.";
}

impl ActionSpec for PrintCheck {
    const READS_ONLY: bool = true;

    fn run(&self, ws: &mut Workspace) -> Result<Value, WorkspaceError> {
        let project = ws.session().project();
        if let Some(id) = self.garment.filter(|g| !project.garments().contains_key(g)) {
            return Err(CommandError::not_found(id).into());
        }
        let p = project.as_shown();
        let mut aspects: HashMap<ClothRef, Option<f64>> = HashMap::new();
        let seams: Vec<Value> = joints(&p, self.garment)
            .iter()
            .map(|j| {
                let [a, _] = j.panels;
                let aspect = p.cloth_ref(a).and_then(|cloth| {
                    *aspects.entry(cloth).or_insert_with(|| {
                        known_aspect(&p, cloth).or_else(|| image_aspect(&p, ws.dir(), cloth))
                    })
                });
                j.to_json(&p, aspect)
            })
            .collect();
        Ok(json!({ "seams": seams }))
    }
}
