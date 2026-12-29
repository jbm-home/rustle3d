//! Straps between a front and a back edge: cut to a tape over the body,
//! sewn and placed in one step, and set again in place
//! (docs/specs/69-flounces-straps-bindings.md).

use r3d_core::seam::{Track, point_along};
use r3d_core::{
    AnyId, Around, ClothId, EdgeCurve, EdgeId, Panel, PanelId, Point, Project, Seam, SeamId,
    SeamSide, Transaction,
};
use r3d_geom::DVec2;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::flounce::{BOARD_GAP_MM, BOARD_STEPS, bounds, crosses, free_name, in_range, seam_of};
use super::mirror::mirror_twin;
use super::panel::{Outline, create_panel};
use super::{SeamAdd, SeamSideSpec};
use crate::drape::strap::{Strap, tape};
use crate::drape::{DEFAULT_SPACING_MM, Form, Locator, build};
use crate::error::{CommandError, Invalid};
use crate::spec::{CommandOutput, CommandSpec, Described, QuerySpec};

/// How wide a strap may be (mm).
pub const STRAP_WIDTH_MM: (f64, f64) = (3.0, 100.0);
/// Its width when none is given (mm).
pub const DEFAULT_STRAP_WIDTH_MM: f64 = 10.0;
/// How long a strap may be (mm).
pub const STRAP_LENGTH_MM: (f64, f64) = (20.0, 2000.0);
/// How far a point's mirror image may be from the outline's and the two
/// halves still be one another's (mm).
const MIRROR_TOLERANCE_MM: f64 = 0.5;
/// The name of a new strap (English default; i18n: docs/architecture.md
/// §7.7).
const NAME: &str = "Strap";

/// Where one end of a strap goes: centred on a point of an edge, or on an
/// exact stretch.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StrapEnd {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edge: Option<EdgeId>,
    /// The strap's middle there (mm from the edge's start).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_mm: Option<f64>,
    /// Instead of a point, the stretch it is sewn to, as seam.add takes a
    /// side: the strap is as wide there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<SeamSideSpec>,
}

/// Add a strap, or a pair, from a front edge to a back edge.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StrapAdd {
    pub front: StrapEnd,
    pub back: StrapEnd,
    /// How wide it is at the front (mm, 3 to 100; default 10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_mm: Option<f64>,
    /// How wide it is at the back (mm). Default: as at the front.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back_width_mm: Option<f64>,
    /// Its length (mm, 20 to 2000). Omitted: a tape laid taut over the
    /// body between the two points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length_mm: Option<f64>,
    /// Also make the second strap, at the mirrored points. Omitted: when
    /// both pieces have such points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mirrored: Option<bool>,
    /// One of the garment's contrast cloths. Omitted: the front piece's
    /// cloth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloth: Option<ClothId>,
}

impl Described for StrapAdd {
    const SUMMARY: &'static str = "Add a strap over the shoulder, sewn at both ends: a new piece, an ordinary one afterwards (strap.set reshapes it). `front` and `back` are points on edges of two pieces of one garment (`edge`, `at_mm` from its start), the strap centred on each, `width_mm` wide (3 to 100, default 10) and `back_width_mm` at the back (default the same); near an edge's end it slides back along it, and on an edge shorter than the strap it goes on over the corner. Or give a `side`, the exact stretch as seam.add takes it, the strap as wide. `length_mm` is measured when omitted: a taut tape over the body between the two points where the garment starts on it. `mirrored` (default: true when both pieces are symmetric or have a mirror copy) makes the pair, the second strap at the mirrored points. Cut in the front piece's cloth unless `cloth` names one of its garment's contrast cloths. One undo step. Returns the pieces, then the seams; strap.get gives the length used.";
}

impl CommandSpec for StrapAdd {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let p = tx.project();
        let width = in_range(
            "width_mm",
            self.width_mm,
            DEFAULT_STRAP_WIDTH_MM,
            STRAP_WIDTH_MM,
        )?;
        let back_width = in_range("back_width_mm", self.back_width_mm, width, STRAP_WIDTH_MM)?;
        if let Some(l) = self.length_mm {
            in_range("length_mm", Some(l), l, STRAP_LENGTH_MM)?;
        }
        let ends = [
            End::of(p, "front", &self.front, width)?,
            End::of(p, "back", &self.back, back_width)?,
        ];
        let pieces = ends.each_ref().map(|e| p.side_panel(&e.side));
        let ([Some(front), Some(back)], true) = (pieces, pieces[0] != pieces[1]) else {
            return Err(CommandError::invalid("back", Invalid::OnePiece));
        };
        let of = |id: PanelId| p.panel(id).ok_or_else(|| CommandError::not_found(id));
        let (front, back) = (of(front)?, of(back)?);
        if front.garment != back.garment {
            return Err(CommandError::invalid("back", Invalid::OnePiece));
        }
        if let Some(cloth) = self.cloth
            && !p
                .garments()
                .get(&front.garment)
                .is_some_and(|g| g.contrasts.contains_key(&cloth))
        {
            return Err(CommandError::invalid("cloth", Invalid::OtherGarment));
        }
        let cloth = self.cloth.or(front.cloth);
        let twin = match self.mirrored {
            Some(false) => None,
            asked => {
                let twin = ends[0].mirrored(p).zip(ends[1].mirrored(p));
                if asked == Some(true) && twin.is_none() {
                    return Err(CommandError::invalid("mirrored", Invalid::NoPair));
                }
                twin.map(|(a, b)| [a, b])
            }
        };
        let length = match self.length_mm {
            Some(l) => l,
            None => measured(
                p,
                &ends,
                front.placement.map(|p| p.around).unwrap_or_default(),
            )?,
        };
        let mut pieces: Vec<AnyId> = Vec::new();
        let mut seams: Vec<AnyId> = Vec::new();
        for ends in std::iter::once(ends).chain(twin) {
            let (piece, sewn) = make(tx, &ends, length, cloth)?;
            pieces.push(piece.into());
            seams.extend(sewn.map(AnyId::from));
        }
        pieces.extend(seams);
        Ok(CommandOutput::created(pieces))
    }
}

/// Reshape straps in place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StrapSet {
    /// The straps to set (a pair).
    pub panels: Vec<PanelId>,
    /// How wide they are at the front (mm, 3 to 100). Omitted: as they
    /// are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_mm: Option<f64>,
    /// How wide they are at the back (mm, 3 to 100). Omitted: as they
    /// are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back_width_mm: Option<f64>,
    /// Their length (mm, 20 to 2000). Omitted: as it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length_mm: Option<f64>,
    /// Instead of `length_mm`: measure each again over the body between
    /// its two ends, as strap.add does.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub on_body: bool,
}

impl Described for StrapSet {
    const SUMMARY: &'static str = "Reshape straps in place: the same pieces, edges and seams, the stretches they are sewn to widened or narrowed about their middles. Give the straps (a pair) and the values to change: `width_mm` at the front, `back_width_mm`, `length_mm`; or `on_body` instead of a length, which measures each again over the body between its two ends as strap.add does (a strap drawn by hand, a neckline moved). A piece is a strap while it is a four-sided piece sewn at its two short ends to two other pieces, and nowhere else; otherwise it is refused (`invalid.not_a_strap`).";
}

impl CommandSpec for StrapSet {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        if self.panels.is_empty() {
            return Err(CommandError::invalid("panels", Invalid::Empty));
        }
        if self.on_body && self.length_mm.is_some() {
            return Err(CommandError::invalid("on_body", Invalid::Format));
        }
        for id in &self.panels {
            let p = tx.project();
            let strap = found(p, *id)?;
            let widths = [
                in_range("width_mm", self.width_mm, strap.widths[0], STRAP_WIDTH_MM)?,
                in_range(
                    "back_width_mm",
                    self.back_width_mm,
                    strap.widths[1],
                    STRAP_WIDTH_MM,
                )?,
            ];
            let length = if self.on_body {
                let ends = strap.ends.each_ref().map(|(_, side)| End::on(p, side));
                let [Some(a), Some(b)] = ends else {
                    return Err(CommandError::invalid("panels", Invalid::NotAStrap));
                };
                measured(p, &[a, b], strap.around)?
            } else {
                let long = strap.middles[0].distance(strap.middles[1]);
                in_range("length_mm", self.length_mm, long, STRAP_LENGTH_MM)?
            };
            reshape(tx, *id, &strap, widths, length)?;
        }
        Ok(CommandOutput::default())
    }
}

/// Whether a piece is a strap, and its values.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StrapGet {
    pub panel: PanelId,
}

impl Described for StrapGet {
    const SUMMARY: &'static str = "Whether a piece is a strap (recognised as strap.set recognises one) and its values: `panels`, itself and its pair (the strap sewn at the mirrored points), `width_mm` at the front, `back_width_mm` and `length_mm`. Null when it is not one.";
}

impl QuerySpec for StrapGet {
    fn run(&self, p: &Project) -> Result<Value, CommandError> {
        let Some(strap) = Strap::of(p, self.panel) else {
            return Ok(Value::Null);
        };
        let mut panels = vec![self.panel];
        panels.extend(pair_of(p, self.panel, &strap));
        let round = |v: f64| (v * 1000.0).round() / 1000.0;
        Ok(json!({
            "panels": panels,
            "width_mm": round(strap.widths[0]),
            "back_width_mm": round(strap.widths[1]),
            "length_mm": round(strap.middles[0].distance(strap.middles[1])),
        }))
    }
}

fn found(p: &Project, id: PanelId) -> Result<Strap, CommandError> {
    p.panel(id).ok_or_else(|| CommandError::not_found(id))?;
    Strap::of(p, id).ok_or_else(|| CommandError::invalid("panels", Invalid::NotAStrap))
}

/// The strap sewn at the mirrored points of `strap`'s.
fn pair_of(p: &Project, id: PanelId, strap: &Strap) -> Option<PanelId> {
    let twins = strap
        .ends
        .each_ref()
        .map(|(_, side)| End::on(p, side).and_then(|e| e.mirrored(p)));
    let [Some(a), Some(b)] = twins else {
        return None;
    };
    p.panels().keys().copied().find(|other| {
        *other != id
            && Strap::of(p, *other).is_some_and(|s| {
                [&a, &b].iter().zip(&s.ends).all(|(end, (_, side))| {
                    End::on(p, side).is_some_and(|e| {
                        e.middle(p)
                            .zip(end.middle(p))
                            .is_some_and(|(x, y)| x.distance(y) <= MIRROR_TOLERANCE_MM)
                    })
                })
            })
    })
}

/// One end of a strap: a stretch of a piece's outline or of a line.
struct End {
    side: SeamSide,
    width: f64,
}

impl End {
    fn of(
        p: &Project,
        field: &'static str,
        end: &StrapEnd,
        width: f64,
    ) -> Result<Self, CommandError> {
        match (end.edge, end.at_mm, &end.side) {
            (Some(edge), Some(at), None) => Self::at(p, field, edge, at, width),
            (None, None, Some(spec)) => {
                let side = spec.side(field, p)?;
                let width = p.side_length(&side).unwrap_or_default();
                in_range(field, Some(width), width, STRAP_WIDTH_MM)?;
                Ok(Self { side, width })
            }
            _ => Err(CommandError::invalid(field, Invalid::Format)),
        }
    }

    fn on(p: &Project, side: &SeamSide) -> Option<Self> {
        Some(Self {
            side: SeamSide {
                reversed: false,
                ..side.clone()
            },
            width: p.side_length(side)?,
        })
    }

    /// The stretch `width` wide centred `at` along `edge`, slid back from
    /// the edge's ends; on a shorter edge, on over the corners.
    fn at(
        p: &Project,
        field: &'static str,
        edge: EdgeId,
        at: f64,
        width: f64,
    ) -> Result<Self, CommandError> {
        let e = p.edge(edge).ok_or_else(|| CommandError::not_found(edge))?;
        let len = p.edge_length(edge).unwrap_or_default();
        in_range(field, Some(at), at, (0.0, len))?;
        let contour = p
            .panel(e.panel)
            .and_then(|panel| {
                std::iter::once(&panel.contour)
                    .chain(&panel.holes)
                    .find(|l| l.contains(&edge))
            })
            .ok_or_else(|| CommandError::not_found(e.panel))?;
        let n = contour.len();
        let k = contour.iter().position(|e| *e == edge).unwrap_or_default();
        // The path the stretch is on, longer by the edge past the nearer
        // corner until it is long enough.
        let (mut edges, mut total, mut middle) = (vec![edge], len, at);
        let (mut before, mut after) = (0, 0);
        while total < width {
            if edges.len() + 1 >= n {
                return Err(CommandError::invalid(
                    field,
                    Invalid::Range(STRAP_WIDTH_MM.0, total),
                ));
            }
            if middle < total - middle {
                before += 1;
                if let Some(e) = contour.get((k + n - before) % n) {
                    let more = p.edge_length(*e).unwrap_or_default();
                    edges.insert(0, *e);
                    total += more;
                    middle += more;
                }
            } else {
                after += 1;
                if let Some(e) = contour.get((k + after) % n) {
                    edges.push(*e);
                    total += p.edge_length(*e).unwrap_or_default();
                }
            }
        }
        let from = (middle - width / 2.0).clamp(0.0, total - width);
        let to = from + width;
        Ok(Self {
            side: SeamSide {
                edges,
                line: None,
                from_mm: (from > 1e-6).then_some(from),
                to_mm: (to < total - 1e-6).then_some(to),
                reversed: false,
            },
            width,
        })
    }

    /// The point of the pattern at the stretch's middle (mm).
    fn middle(&self, p: &Project) -> Option<DVec2> {
        let line = p.side_polyline(&self.side)?;
        Some(point_along(&line, self.width / 2.0).0)
    }

    /// The edge its middle is on, and how far along it.
    fn place(&self, p: &Project) -> Option<(EdgeId, f64)> {
        let mut left = self.width / 2.0;
        for span in p.side_spans(&self.side)? {
            if left <= span.length()
                && let Track::Edge(edge) = span.track
            {
                return Some((edge, span.from + left));
            }
            left -= span.length();
        }
        None
    }

    /// The same end at the mirrored point: on the piece's linked copy (or
    /// its source), on its other half, or on the other side of a piece
    /// drawn whole and symmetric. None for a point on the axis.
    fn mirrored(&self, p: &Project) -> Option<Self> {
        let (edge, at) = self.place(p)?;
        let twin = mirror_twin(p, edge)
            .map(|(twin, _)| twin)
            .or_else(|| other_half(p, edge))?;
        let len = p.edge_length(twin)?;
        let there = Self::at(p, "mirrored", twin, (len - at).clamp(0.0, len), self.width).ok()?;
        // Clear of each other: a point near the axis has no pair.
        let same = twin == edge && (len - 2.0 * at).abs() < self.width;
        (!same).then_some(there)
    }

    /// The same end `width` wide, about the same middle.
    fn widened(&self, p: &Project, field: &'static str, width: f64) -> Result<Self, CommandError> {
        let (edge, at) = self
            .place(p)
            .ok_or_else(|| CommandError::invalid(field, Invalid::NotAStrap))?;
        Self::at(p, field, edge, at, width)
    }
}

/// The edge mirroring `edge` on its own piece: across the axis of a piece
/// drawn by halves, or across the upright middle of an outline that is its
/// own mirror image (the templates' fronts and backs).
fn other_half(p: &Project, edge: EdgeId) -> Option<EdgeId> {
    let panel = p.panel(p.edge(edge)?.panel)?;
    if let Some(s) = &panel.symmetry {
        return s.edges.iter().find_map(|[a, b]| {
            (*a == edge)
                .then_some(*b)
                .or_else(|| (*b == edge).then_some(*a))
        });
    }
    let ends = |e: EdgeId| {
        let e = p.edge(e)?;
        Some([p.point(e.start)?.pos, p.point(e.end)?.pos])
    };
    let xs: Vec<f64> = p
        .panel_outline(p.edge(edge)?.panel)?
        .iter()
        .map(|q| q.x)
        .collect();
    let lo = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mirror = |q: DVec2| DVec2::new(lo + hi - q.x, q.y);
    // Mirroring turns the outline round: starts go to ends.
    let twin_of = |e: EdgeId| {
        let [a, b] = ends(e)?;
        panel.contour.iter().copied().find(|t| {
            ends(*t).is_some_and(|[c, d]| {
                mirror(a).distance(d) <= MIRROR_TOLERANCE_MM
                    && mirror(b).distance(c) <= MIRROR_TOLERANCE_MM
            }) && (p.edge_length(*t).unwrap_or_default() - p.edge_length(e).unwrap_or_default())
                .abs()
                <= MIRROR_TOLERANCE_MM
        })
    };
    panel
        .contour
        .iter()
        .all(|e| twin_of(*e).is_some())
        .then(|| twin_of(edge))?
}

/// How long a tape laid taut over the body is between the two ends, at
/// the height the garment starts at (mm).
fn measured(p: &Project, ends: &[End; 2], around: Around) -> Result<f64, CommandError> {
    let none = || CommandError::invalid("length_mm", Invalid::NoTape);
    let form = Form::of_project(p)?.ok_or_else(none)?;
    let drape = build(p, Some(&form), DEFAULT_SPACING_MM)?;
    let start: Vec<_> = drape.scene.particles.iter().map(|q| q.position).collect();
    let locator = Locator::new(&drape);
    let at = ends.each_ref().map(|e| {
        let on = (e.middle(p)? / 1000.0).as_vec2();
        locator.position(p.side_panel(&e.side)?, on, &start)
    });
    let [Some(a), Some(b)] = at else {
        return Err(none());
    };
    let over = tape(Some(&form), [a, b], around);
    if over.blocked {
        return Err(none());
    }
    let length = (f64::from(over.on_body) * 1000.0).round();
    in_range("length_mm", Some(length), length, STRAP_LENGTH_MM)
}

/// A strap's outline on the board, its front end's middle at `at`, going
/// up `v`; its edges: the front end, a side, the back end, a side.
fn outline(at: DVec2, v: DVec2, [front, back]: [f64; 2], length: f64) -> [DVec2; 4] {
    let right = -v.perp();
    let top = at + v * length;
    [
        at - right * front / 2.0,
        at + right * front / 2.0,
        top + right * back / 2.0,
        top - right * back / 2.0,
    ]
}

/// Cut one strap, beside its front point and clear of the other pieces,
/// and sew its ends.
fn make(
    tx: &mut Transaction<'_>,
    ends: &[End; 2],
    length: f64,
    cloth: Option<ClothId>,
) -> Result<(PanelId, [SeamId; 2]), CommandError> {
    let p = tx.project();
    let [front, back] = ends;
    let missing = || CommandError::invalid("front", Invalid::Empty);
    let at = front.middle(p).ok_or_else(missing)?;
    let line = p.side_polyline(&front.side).ok_or_else(missing)?;
    let (Some(a), Some(b)) = (line.first(), line.last()) else {
        return Err(missing());
    };
    // Out of the piece: on the right of the way its outline runs. Up from
    // an edge facing up, so the grain is the garment's.
    let out = -(*b - *a).normalize_or(-DVec2::X).perp();
    let v = if out.y > 0.0 { DVec2::Y } else { out };
    let others: Vec<_> = p
        .panels()
        .keys()
        .filter_map(|id| p.panel_bounding_box(*id))
        .collect();
    let host = p
        .side_panel(&front.side)
        .and_then(|id| p.panel(id))
        .ok_or_else(missing)?;
    let (garment, placement) = (host.garment, host.placement);
    let drawn = |from: DVec2| -> Outline {
        outline(from, v, [front.width, back.width], length)
            .into_iter()
            .map(|q| (q, EdgeCurve::Line))
            .collect()
    };
    let mut from = at + v * BOARD_GAP_MM;
    for _ in 0..BOARD_STEPS {
        let here = bounds(&drawn(from));
        if !others.iter().any(|o| crosses(o, &here)) {
            break;
        }
        from += v * BOARD_GAP_MM;
    }
    let name = free_name(p, NAME);
    let grain = v.y.atan2(v.x).to_degrees().rem_euclid(180.0);
    let id = create_panel(tx, Some(garment), Some(&name), drawn(from), grain)?
        .created
        .iter()
        .find_map(|a| match a {
            AnyId::Panel(p) => Some(*p),
            _ => None,
        })
        .ok_or_else(|| CommandError::internal("no strap created"))?;
    let panel = tx
        .project()
        .panel(id)
        .cloned()
        .ok_or_else(|| CommandError::not_found(id))?;
    let [bottom, _, top, _] = panel.contour.as_slice() else {
        return Err(CommandError::internal("a strap without four edges"));
    };
    let sewn = [(front, *bottom), (back, *top)];
    tx.put_panel(
        id,
        Panel {
            cloth,
            placement,
            ..panel
        },
    );
    // Both outlines run counter-clockwise, so two edges sewn right side
    // out run opposite ways: neither end is twisted.
    let mut seams = Vec::new();
    for (end, edge) in sewn {
        let made = SeamAdd {
            a: SeamSideSpec {
                edge: None,
                edges: end.side.edges.clone(),
                line: end.side.line,
                from_mm: end.side.from_mm,
                to_mm: end.side.to_mm,
                reversed: Some(false),
            },
            b: SeamSideSpec {
                edge: Some(edge),
                reversed: Some(true),
                ..SeamSideSpec::default()
            },
            ease_mm: None,
            b_goes: None,
        }
        .apply(tx)?;
        seams.push(seam_of(&made)?);
    }
    match seams.as_slice() {
        [a, b] => Ok((id, [*a, *b])),
        _ => Err(CommandError::internal("a strap without its two seams")),
    }
}

/// Give strap `id` these widths and this length: its front end's middle
/// and its direction kept, its seams' stretches about their middles.
fn reshape(
    tx: &mut Transaction<'_>,
    id: PanelId,
    strap: &Strap,
    widths: [f64; 2],
    length: f64,
) -> Result<(), CommandError> {
    let p = tx.project();
    let contour = p.panel(id).map(|x| x.contour.clone()).unwrap_or_default();
    let v = (strap.middles[1] - strap.middles[0]).normalize_or(DVec2::Y);
    let corners = outline(strap.middles[0], v, widths, length);
    let mut points = Vec::new();
    for (k, pos) in corners.into_iter().enumerate() {
        let start = contour
            .get((strap.first + k) % contour.len().max(1))
            .and_then(|e| p.edge(*e))
            .map(|e| e.start)
            .ok_or_else(|| CommandError::internal("a strap edge is missing"))?;
        let point = p
            .point(start)
            .cloned()
            .ok_or_else(|| CommandError::not_found(start))?;
        points.push((start, Point { pos, ..point }));
    }
    let mut seams: Vec<(SeamId, Seam)> = Vec::new();
    let fields = ["width_mm", "back_width_mm"];
    for (((seam, side), width), field) in strap.ends.iter().zip(widths).zip(fields) {
        let end =
            End::on(p, side).ok_or_else(|| CommandError::invalid("panels", Invalid::NotAStrap))?;
        if (end.width - width).abs() < 1e-6 {
            continue;
        }
        let moved = SeamSide {
            reversed: side.reversed,
            ..end.widened(p, field, width)?.side
        };
        let old = p
            .seams()
            .get(seam)
            .cloned()
            .ok_or_else(|| CommandError::not_found(*seam))?;
        let new = if old.a == *side {
            Seam { a: moved, ..old }
        } else {
            Seam { b: moved, ..old }
        };
        seams.push((*seam, new));
    }
    for (id, point) in points {
        tx.put_point(id, point);
    }
    for (id, seam) in seams {
        super::seam::replace(tx, id, seam)?;
    }
    Ok(())
}
