//! Graded sizes: the pattern in each size of its range
//! (`docs/specs/18-grading.md`).
//!
//! The document holds the pattern in its base size. Each point's grade
//! says where it is in every other size (an offset per size, as in a
//! grade rule table); the rest of a piece follows its points: a curve's
//! control points keep their direction from their end point and scale
//! with the edge's chord, so corners keep their angles, unless the edge
//! grades them too (templates do, so their curves are exact in every
//! size); internal lines, pins and buttons move with the outline around them, and
//! what runs along part of an edge follows its length (`stretch.rs`).

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use glam::DVec2;
use r3d_geom::CubicBez;

use crate::hoop::ON_POINT_MM;
use crate::id::{EdgeId, GarmentId, PanelId};
use crate::measure::EdgeGeometry;
use crate::model::{Avatar, Body, Edge, EdgeCurve, Grading, PathSegment, Point, Project};

/// Below this chord (mm), a curve's handles are not scaled.
const MIN_CHORD_MM: f64 = 1e-6;
/// Smallest body measurement a size can have (cm).
const MIN_BODY_CM: f64 = 1.0;
/// What lies inside a piece follows its outline read this often (mm).
const OUTLINE_STEP_MM: f64 = 10.0;

impl Grading {
    /// The index of the size called `name`.
    pub fn index_of(&self, name: &str) -> Option<usize> {
        self.sizes.iter().position(|s| s.name == name)
    }
}

impl Point {
    /// Offset of the point in size `i` from its base position (mm).
    pub fn offset(&self, i: usize) -> DVec2 {
        self.grade.get(i).copied().unwrap_or(DVec2::ZERO)
    }
}

/// How far the outline of a piece (its holes too) moves in a size, at
/// places every [`OUTLINE_STEP_MM`] or less.
struct Field(Vec<Moved>);

struct Moved {
    base: DVec2,
    sized: DVec2,
    /// The length of outline it stands for (mm).
    length: f64,
}

impl Field {
    /// How far what lies at `p`, in the base size, moves: as the outline
    /// around it, by inverse squared distance; on a point of the outline,
    /// as that point (a hoop's channel starts there).
    fn at(&self, p: DVec2) -> DVec2 {
        self.weighed(p, |m| m.base)
    }

    /// How far what lies at `p`, in the size, has moved.
    fn back(&self, p: DVec2) -> DVec2 {
        self.weighed(p, |m| m.sized)
    }

    fn weighed(&self, p: DVec2, place: impl Fn(&Moved) -> DVec2) -> DVec2 {
        let on = self.0.iter().find(|m| place(m).distance(p) < ON_POINT_MM);
        if let Some(m) = on {
            return m.sized - m.base;
        }
        let mut sum = DVec2::ZERO;
        let mut weights = 0.0;
        for m in &self.0 {
            let w = m.length / (place(m).distance_squared(p) + 1.0);
            sum += (m.sized - m.base) * w;
            weights += w;
        }
        if weights > 0.0 { sum / weights } else { sum }
    }
}

impl Project {
    /// The body of size `i`: the avatar's, changed by the size's
    /// differences. `None` without an avatar or a size `i`.
    pub fn size_body(&self, i: usize) -> Option<Body> {
        let body = self.avatar.as_ref()?.body;
        let size = self.grading.as_ref()?.sizes.get(i)?;
        let at_least = |v: f64| v.max(MIN_BODY_CM);
        Some(Body {
            masculinity: body.masculinity,
            height_cm: at_least(body.height_cm + size.height_cm),
            bust_cm: at_least(body.bust_cm + size.bust_cm),
            waist_cm: at_least(body.waist_cm + size.waist_cm),
            hips_cm: at_least(body.hips_cm + size.hips_cm),
            age_years: body.aged(size.age_years),
        })
    }

    /// The garments with pieces that are the same in every size of the
    /// range: nothing of theirs is graded. Empty without a range.
    pub fn ungraded_garments(&self) -> Vec<GarmentId> {
        if self.grading.is_none() {
            return Vec::new();
        }
        let points = self.points.values().filter(|p| !p.grade.is_empty());
        let edges = self.edges.values().filter(|e| !e.grade.is_empty());
        let graded: BTreeSet<GarmentId> = points
            .map(|p| p.panel)
            .chain(edges.map(|e| e.panel))
            .filter_map(|id| Some(self.panels.get(&id)?.garment))
            .collect();
        let worn: BTreeSet<GarmentId> = self.panels.values().map(|p| p.garment).collect();
        worn.difference(&graded).copied().collect()
    }

    /// The grade of a new point at `pos` inside or on `panel`: moved like
    /// the piece's outline around it. Empty when none of them is graded.
    pub fn grade_at(&self, panel: PanelId, pos: DVec2) -> Vec<DVec2> {
        let Some(n) = self.grading.as_ref().map(|g| g.sizes.len()) else {
            return Vec::new();
        };
        let mut points = self.points.values().filter(|p| p.panel == panel);
        if points.all(|p| p.grade.is_empty()) {
            return Vec::new();
        }
        (0..n)
            .map(|i| self.outline_field(panel, i).at(pos))
            .collect()
    }

    /// The grade of a new point `fraction` (0–1) of the way along `edge`:
    /// between its end points' grades.
    pub fn grade_along(&self, edge: EdgeId, fraction: f64) -> Vec<DVec2> {
        let Some(n) = self.grading.as_ref().map(|g| g.sizes.len()) else {
            return Vec::new();
        };
        let ends = self
            .edges
            .get(&edge)
            .and_then(|e| Some((self.points.get(&e.start)?, self.points.get(&e.end)?)));
        let Some((a, b)) = ends else {
            return Vec::new();
        };
        if a.grade.is_empty() && b.grade.is_empty() {
            return Vec::new();
        }
        (0..n)
            .map(|i| a.offset(i).lerp(b.offset(i), fraction))
            .collect()
    }

    /// A point of `panel` in the shown size (a click on the draped
    /// garment) brought back to the base size, the pattern being edited:
    /// moved back like the piece's outline around it.
    pub fn from_shown(&self, panel: PanelId, pos: DVec2) -> DVec2 {
        let Some(g) = self.grading.as_ref().filter(|g| g.shown != g.base) else {
            return pos;
        };
        pos - self.outline_field(panel, g.shown).back(pos)
    }

    /// The avatar the garment is draped on: the project's in the shown size: its body and its other measurements
    /// (those typed graded like their estimates).
    pub fn shown_avatar(&self) -> Option<Avatar> {
        let avatar = self.avatar.as_ref()?;
        match &self.grading {
            Some(g) if g.shown != g.base => {
                let body = self.size_body(g.shown)?;
                Some(Avatar {
                    measures: crate::body::regraded(&avatar.measures, &avatar.body, &body),
                    body,
                    ..avatar.clone()
                })
            }
            _ => Some(avatar.clone()),
        }
    }

    /// The project as draped and shown in 3D: in its shown size.
    pub fn as_shown(&self) -> Cow<'_, Project> {
        match &self.grading {
            Some(g) if g.shown != g.base => Cow::Owned(self.at_size(g.shown)),
            _ => Cow::Borrowed(self),
        }
    }

    /// The curve of `edge` in size `i`.
    fn curve_in(&self, edge: &Edge, i: usize) -> Option<EdgeCurve> {
        let EdgeCurve::Cubic { c1, c2 } = edge.curve else {
            return Some(edge.curve.clone());
        };
        if let Some([g1, g2]) = edge.grade.get(i) {
            return Some(EdgeCurve::Cubic {
                c1: c1 + *g1,
                c2: c2 + *g2,
            });
        }
        let (a, b) = (self.points.get(&edge.start)?, self.points.get(&edge.end)?);
        let (to_a, to_b) = (a.pos + a.offset(i), b.pos + b.offset(i));
        let chord = a.pos.distance(b.pos);
        let scale = if chord > MIN_CHORD_MM {
            to_b.distance(to_a) / chord
        } else {
            1.0
        };
        Some(EdgeCurve::Cubic {
            c1: to_a + (c1 - a.pos) * scale,
            c2: to_b + (c2 - b.pos) * scale,
        })
    }

    /// The geometry of `edge` in size `i`, on the board as `at_size` puts
    /// it.
    pub fn edge_geometry_in(&self, edge: EdgeId, i: usize) -> Option<EdgeGeometry> {
        let edge = self.edges.get(&edge)?;
        let end = |id| self.points.get(id).map(|p| p.pos + p.offset(i));
        let (a, b) = (end(&edge.start)?, end(&edge.end)?);
        Some(match self.curve_in(edge, i)? {
            EdgeCurve::Line => EdgeGeometry::Line(a, b),
            EdgeCurve::Cubic { c1, c2 } => EdgeGeometry::Cubic(CubicBez::new(a, c1, c2, b)),
        })
    }

    /// How the outline of `panel` moves in size `i`.
    fn outline_field(&self, panel: PanelId, i: usize) -> Field {
        let mut field = Vec::new();
        for edge in self.edges.values().filter(|e| e.panel == panel) {
            let (Some(a), Some(b), Some(curve)) = (
                self.points.get(&edge.start),
                self.points.get(&edge.end),
                self.curve_in(edge, i),
            ) else {
                continue;
            };
            let bez = |a, b, curve: &EdgeCurve| match curve {
                EdgeCurve::Line => CubicBez::line(a, b),
                EdgeCurve::Cubic { c1, c2 } => CubicBez::new(a, *c1, *c2, b),
            };
            let base = bez(a.pos, b.pos, &edge.curve);
            let sized = bez(a.pos + a.offset(i), b.pos + b.offset(i), &curve);
            let length = base.arc_length(OUTLINE_STEP_MM / 10.0);
            let steps = (length / OUTLINE_STEP_MM).ceil().max(1.0);
            field.extend((0..=steps as usize).map(|k| {
                let t = k as f64 / steps;
                let end = if t <= 0.0 || t >= 1.0 { 0.5 } else { 1.0 };
                Moved {
                    base: base.eval(t),
                    sized: sized.eval(t),
                    length: length / steps * end,
                }
            }));
        }
        Field(field)
    }

    /// The project in size `i` of its range, as if it had been drawn in
    /// it: every point at its graded position, curves, internal lines and
    /// pins following them, the avatar in that size's body, and the range
    /// based on `i`. Without a range or a size `i`: a copy.
    pub fn at_size(&self, i: usize) -> Project {
        let mut out = self.clone();
        let Some(grading) = self.grading.as_ref().filter(|g| i < g.sizes.len()) else {
            return out;
        };
        if i == grading.base {
            return out;
        }
        for point in out.points.values_mut() {
            let shift = point.offset(i);
            point.pos += shift;
            for g in &mut point.grade {
                *g -= shift;
            }
        }
        for (id, edge) in &mut out.edges {
            let Some(base) = self.edges.get(id) else {
                continue;
            };
            if let Some([g1, g2]) = base.grade.get(i).copied() {
                for g in &mut edge.grade {
                    g[0] -= g1;
                    g[1] -= g2;
                }
            }
            if let Some(curve) = self.curve_in(base, i) {
                edge.curve = curve;
            }
        }
        let mut fields: BTreeMap<PanelId, Field> = BTreeMap::new();
        let mut moved = |panel: PanelId, p: DVec2| {
            let field = fields
                .entry(panel)
                .or_insert_with(|| self.outline_field(panel, i));
            p + field.at(p)
        };
        for line in out.internal_lines.values_mut() {
            line.start = moved(line.panel, line.start);
            for seg in &mut line.segments {
                match seg {
                    PathSegment::Line { to } => *to = moved(line.panel, *to),
                    PathSegment::Cubic { c1, c2, to } => {
                        for p in [c1, c2, to] {
                            *p = moved(line.panel, *p);
                        }
                    }
                }
            }
        }
        for pin in out.pins.values_mut() {
            pin.at = moved(pin.panel, pin.at);
        }
        for b in out.buttons.values_mut() {
            b.at = moved(b.panel, b.at);
            b.hole.at = moved(b.hole.panel, b.hole.at);
        }
        for d in out.details.values_mut() {
            if let crate::Detail::Image(image) = d {
                image.at = moved(image.panel, image.at);
            }
        }
        out.follow_stretches(self);
        if let Some(avatar) = &mut out.avatar
            && let Some(body) = self.size_body(i)
        {
            avatar.measures = crate::body::regraded(&avatar.measures, &avatar.body, &body);
            avatar.body = body;
            avatar.preset = None;
        }
        if let Some(g) = &mut out.grading {
            let base = g.sizes.get(i).cloned();
            if let Some(base) = base {
                for s in &mut g.sizes {
                    s.height_cm -= base.height_cm;
                    s.bust_cm -= base.bust_cm;
                    s.waist_cm -= base.waist_cm;
                    s.hips_cm -= base.hips_cm;
                }
            }
            g.base = i;
        }
        out
    }
}
