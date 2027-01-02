//! The document model.
//!
//! Fields are private: read through accessors, modify through
//! [`crate::edit::Transaction`]. Entity maps are `BTreeMap`s keyed by typed
//! IDs, which gives a stable iteration order and therefore stable JSON.

use std::collections::BTreeMap;

use glam::{DVec2, DVec3};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::body::{Measure, Measures};
use crate::cloth::{Cloth, Contrast};
use crate::detail::Detail;
use crate::id::DetailId;
use crate::id::{
    ButtonId, ClothId, ConstraintId, EdgeId, GarmentId, GuideId, InternalLineId, NotchId, PanelId,
    PinId, PointId, SeamId, ZipperId,
};
use crate::print::{PrintPlacement, UvFrame};
use crate::trim::{Button, Zipper};

/// Ordered entity map.
pub type IdMap<K, V> = BTreeMap<K, V>;

/// Unit used to *display* lengths. Storage is always millimetres.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum DisplayUnit {
    #[default]
    Mm,
    Cm,
    In,
}

/// A Rustle3D project document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub(crate) name: String,
    pub(crate) display_unit: DisplayUnit,
    /// Next raw ID to allocate (shared by all entity kinds).
    pub(crate) next_id: u64,
    pub(crate) garments: IdMap<GarmentId, Garment>,
    pub(crate) panels: IdMap<PanelId, Panel>,
    pub(crate) points: IdMap<PointId, Point>,
    pub(crate) edges: IdMap<EdgeId, Edge>,
    pub(crate) notches: IdMap<NotchId, Notch>,
    pub(crate) internal_lines: IdMap<InternalLineId, InternalLine>,
    /// The body the garment is made for, if any.
    pub(crate) avatar: Option<Avatar>,
    pub(crate) seams: IdMap<SeamId, Seam>,
    pub(crate) pins: IdMap<PinId, Pin>,
    /// The size range the pattern is graded to, if any.
    pub(crate) grading: Option<Grading>,
    /// Constraints and dimensions the drawing keeps.
    pub(crate) constraints: IdMap<ConstraintId, Constraint>,
    /// Construction lines on the board.
    pub(crate) guides: IdMap<GuideId, Guide>,
    /// Named variables for formulas: name → formula (`docs/specs/20-parametric.md`).
    pub(crate) variables: BTreeMap<String, String>,
    /// Buttons and their buttonholes (M20).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) buttons: IdMap<ButtonId, Button>,
    /// Zippers (M20).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) zippers: IdMap<ZipperId, Zipper>,
    /// Construction details: elastics (M34).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) details: IdMap<DetailId, Detail>,
    /// How the project's photos are taken (spec 35, v28).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) photo: Option<crate::photo::PhotoSetup>,
    /// Set when the project makes an object rather than a garment worn:
    /// no avatar then (spec 36, v30).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) object: Option<crate::object::ObjectSetup>,
}

/// A relation the drawing keeps between points, edges, notches and
/// construction lines: after every change, the constraint solver moves the
/// geometry so that all of them hold again (`docs/specs/19-constraints.md`,
/// `docs/specs/30-action-bar.md`). Dimensions (`distance`, `length`,
/// `angle`, `notch_distance`, `guide_distance`) carry a value, and may have
/// a name formulas use and a label placed by hand; the others are
/// geometric.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Constraint {
    /// The point never moves when the solver adjusts the drawing (it moves
    /// only when it is moved itself).
    Fixed { point: PointId },
    /// Two points at the same place (on two pieces, usually).
    Coincident { a: PointId, b: PointId },
    /// The edge's ends at the same height.
    Horizontal { edge: EdgeId },
    /// The edge's ends one above the other.
    Vertical { edge: EdgeId },
    /// The two edges' chords parallel.
    Parallel { a: EdgeId, b: EdgeId },
    /// The two edges' chords at right angles.
    Perpendicular { a: EdgeId, b: EdgeId },
    /// A smooth joint: the two contour edges meeting at the point leave it
    /// in opposite directions (no corner).
    Tangent { point: PointId },
    /// The two edges have the same length (along their curves).
    EqualLength { a: EdgeId, b: EdgeId },
    /// The point lies on the edge (on its line, extended, for a straight
    /// edge).
    OnEdge { point: PointId, edge: EdgeId },
    /// The point lies on the construction line (extended).
    OnGuide { point: PointId, guide: GuideId },
    /// A dimension: the distance between two points.
    Distance {
        a: PointId,
        b: PointId,
        /// mm, > 0.
        mm: f64,
        #[serde(default)]
        along: Along,
        /// Computes `mm` from the body and the variables (a length).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        formula: Option<String>,
        /// The name formulas know it by.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        /// Where its label sits, mm from where it is drawn by default.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<[f64; 2]>,
    },
    /// A dimension: the edge's length along its curve.
    Length {
        edge: EdgeId,
        /// mm, > 0.
        mm: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        formula: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<[f64; 2]>,
    },
    /// A dimension: the angle between two edges (at their common point
    /// when they share one, between their chords otherwise).
    Angle {
        a: EdgeId,
        b: EdgeId,
        /// Degrees, 0–180.
        deg: f64,
        /// Computes `deg` (a plain number).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        formula: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<[f64; 2]>,
    },
    /// A dimension: a notch's distance along its edge from the edge's start
    /// or end. The notch is put there after every change (at the edge's
    /// end when the edge is shorter).
    NotchDistance {
        notch: NotchId,
        #[serde(default)]
        from: EdgeEnd,
        /// mm, > 0.
        mm: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        formula: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<[f64; 2]>,
    },
    /// A dimension: a point's distance from a construction line, on the
    /// side it is on.
    GuideDistance {
        point: PointId,
        guide: GuideId,
        /// mm, > 0.
        mm: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        formula: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<[f64; 2]>,
    },
}

/// How a distance is measured.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Along {
    /// In a straight line.
    #[default]
    Direct,
    /// Across: the difference of the two points' x.
    Horizontal,
    /// Up or down: the difference of their y.
    Vertical,
}

/// Which end of an edge a distance along it is measured from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EdgeEnd {
    #[default]
    Start,
    End,
}

/// A dimension's value, formula, name and label, read or changed alike on
/// every kind.
struct DimensionFields<'a> {
    value: &'a mut f64,
    formula: &'a mut Option<String>,
    name: &'a mut Option<String>,
    label: &'a mut Option<[f64; 2]>,
}

impl Constraint {
    fn dimension(&mut self) -> Option<DimensionFields<'_>> {
        match self {
            Constraint::Distance {
                mm,
                formula,
                name,
                label,
                ..
            }
            | Constraint::Length {
                mm,
                formula,
                name,
                label,
                ..
            }
            | Constraint::NotchDistance {
                mm,
                formula,
                name,
                label,
                ..
            }
            | Constraint::GuideDistance {
                mm,
                formula,
                name,
                label,
                ..
            }
            | Constraint::Angle {
                deg: mm,
                formula,
                name,
                label,
                ..
            } => Some(DimensionFields {
                value: mm,
                formula,
                name,
                label,
            }),
            _ => None,
        }
    }

    /// A copy with one of the dimension's fields changed; `None` for the
    /// other constraints.
    fn with_dimension(&self, change: impl FnOnce(DimensionFields<'_>)) -> Option<Constraint> {
        let mut c = self.clone();
        change(c.dimension()?);
        Some(c)
    }

    /// The points it names.
    pub fn points(&self) -> Vec<PointId> {
        match self {
            Constraint::Fixed { point }
            | Constraint::Tangent { point }
            | Constraint::OnEdge { point, .. }
            | Constraint::OnGuide { point, .. }
            | Constraint::GuideDistance { point, .. } => vec![*point],
            Constraint::Coincident { a, b } | Constraint::Distance { a, b, .. } => vec![*a, *b],
            _ => Vec::new(),
        }
    }

    /// The edges it names.
    pub fn edges(&self) -> Vec<EdgeId> {
        match self {
            Constraint::Horizontal { edge }
            | Constraint::Vertical { edge }
            | Constraint::Length { edge, .. }
            | Constraint::OnEdge { edge, .. } => vec![*edge],
            Constraint::Parallel { a, b }
            | Constraint::Perpendicular { a, b }
            | Constraint::EqualLength { a, b }
            | Constraint::Angle { a, b, .. } => vec![*a, *b],
            _ => Vec::new(),
        }
    }

    /// The notch it names, if any.
    pub fn notch(&self) -> Option<NotchId> {
        match self {
            Constraint::NotchDistance { notch, .. } => Some(*notch),
            _ => None,
        }
    }

    /// The construction line it names, if any.
    pub fn guide(&self) -> Option<GuideId> {
        match self {
            Constraint::OnGuide { guide, .. } | Constraint::GuideDistance { guide, .. } => {
                Some(*guide)
            }
            _ => None,
        }
    }

    /// A dimension's value (mm or degrees); `None` for the others.
    pub fn value(&self) -> Option<f64> {
        match self {
            Constraint::Distance { mm, .. }
            | Constraint::Length { mm, .. }
            | Constraint::NotchDistance { mm, .. }
            | Constraint::GuideDistance { mm, .. } => Some(*mm),
            Constraint::Angle { deg, .. } => Some(*deg),
            _ => None,
        }
    }

    /// A dimension's formula, if it has one.
    pub fn formula(&self) -> Option<&str> {
        match self {
            Constraint::Distance { formula, .. }
            | Constraint::Length { formula, .. }
            | Constraint::Angle { formula, .. }
            | Constraint::NotchDistance { formula, .. }
            | Constraint::GuideDistance { formula, .. } => formula.as_deref(),
            _ => None,
        }
    }

    /// A dimension's name, if it has one: formulas use it.
    pub fn name(&self) -> Option<&str> {
        match self {
            Constraint::Distance { name, .. }
            | Constraint::Length { name, .. }
            | Constraint::Angle { name, .. }
            | Constraint::NotchDistance { name, .. }
            | Constraint::GuideDistance { name, .. } => name.as_deref(),
            _ => None,
        }
    }

    /// Where a dimension's label sits, mm from where it is drawn by
    /// default; `None` there.
    pub fn label(&self) -> Option<[f64; 2]> {
        match self {
            Constraint::Distance { label, .. }
            | Constraint::Length { label, .. }
            | Constraint::Angle { label, .. }
            | Constraint::NotchDistance { label, .. }
            | Constraint::GuideDistance { label, .. } => *label,
            _ => None,
        }
    }

    /// The same dimension with another formula (or none); `None` for the
    /// others.
    pub fn with_formula(&self, f: Option<String>) -> Option<Constraint> {
        self.with_dimension(|d| *d.formula = f)
    }

    /// The same dimension with another name (or none); `None` for the
    /// others.
    pub fn with_name(&self, n: Option<String>) -> Option<Constraint> {
        self.with_dimension(|d| *d.name = n)
    }

    /// The same dimension with its label elsewhere (`None`: where it is
    /// drawn by default); `None` for the others.
    pub fn with_label(&self, at: Option<[f64; 2]>) -> Option<Constraint> {
        self.with_dimension(|d| *d.label = at)
    }

    /// The same dimension with another value; `None` for the others.
    pub fn with_value(&self, value: f64) -> Option<Constraint> {
        self.with_dimension(|d| *d.value = value)
    }

    /// The length dimension a dimension's value has: 0 for an angle
    /// (degrees), 1 (mm) for the others.
    pub fn value_power(&self) -> Option<i32> {
        match self {
            Constraint::Angle { .. } => Some(0),
            c => c.value().map(|_| 1),
        }
    }
}

// A construction line between two board points (mm).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Guide {
    pub a: DVec2,
    pub b: DVec2,
}

/// A size range: the pattern is drawn in the base size, and each point's
/// grade moves it to the others (`docs/specs/18-grading.md`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Grading {
    /// From the smallest to the largest; at least two.
    pub sizes: Vec<Size>,
    /// The size the pattern is drawn in (index into `sizes`).
    pub base: usize,
    /// The size draped and shown in 3D (index into `sizes`).
    pub shown: usize,
}

/// One size of a range: its name and how its body differs from the base
/// size's, the project's avatar (cm).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Size {
    /// As on the label: "38", "M".
    pub name: String,
    pub height_cm: f64,
    pub bust_cm: f64,
    pub waist_cm: f64,
    pub hips_cm: f64,
    /// How many years older the size's body is (children's ranges; 0 in
    /// adults' ones).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub age_years: f64,
}

/// Body measurements (cm), the input of the avatar fitting.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Body {
    /// 0 = feminine body, 1 = masculine body.
    pub masculinity: f64,
    pub height_cm: f64,
    pub bust_cm: f64,
    pub waist_cm: f64,
    pub hips_cm: f64,
    /// A child's age in years ([`Body::AGE_RANGE`]); absent for an
    /// adult.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age_years: Option<f64>,
}

impl Body {
    /// The ages a child's body can have (years).
    pub const AGE_RANGE: (f64, f64) = (0.0, 18.0);

    /// The age of a body `years` older (a size of a range), within
    /// [`Body::AGE_RANGE`]; an adult stays one.
    pub fn aged(&self, years: f64) -> Option<f64> {
        let (min, max) = Self::AGE_RANGE;
        self.age_years.map(|a| (a + years).clamp(min, max))
    }
}

/// The avatar of a project: measurements, the preset they came from, and
/// the body imported from a file, if any.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Avatar {
    pub body: Body,
    /// Name of the preset the measurements were taken from, if any.
    pub preset: Option<String>,
    /// A body imported from a file (spec 27), draped instead of the one
    /// fitted to `body`; `body` then holds measurements taken on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mesh: Option<crate::imported::AvatarMesh>,
    /// The other measurements the user typed (cm, spec 29): neck, arm
    /// length… Those left out are estimated from `body`.
    #[serde(default, skip_serializing_if = "Measures::is_empty")]
    pub measures: Measures,
    /// How the body looks: the dress form, or a skin tone (spec 51).
    #[serde(default, skip_serializing_if = "crate::Skin::is_mannequin")]
    pub skin: crate::Skin,
    /// The hair, and the eyebrows' colour, on the built-in body in a
    /// skin tone (spec 52).
    #[serde(default, skip_serializing_if = "crate::Hair::is_default")]
    pub hair: crate::Hair,
    /// The underwear painted on the built-in body in a skin tone (spec
    /// 58).
    #[serde(default, skip_serializing_if = "crate::Underwear::is_default")]
    pub underwear: crate::Underwear,
    /// The face of the built-in body (spec 62): its own, or another one
    /// on an adult.
    #[serde(default, skip_serializing_if = "crate::Face::is_default")]
    pub face: crate::Face,
    /// The shoes of the built-in body in a skin tone (spec 81).
    #[serde(default, skip_serializing_if = "crate::Shoes::is_default")]
    pub shoes: crate::Shoes,
}

impl Avatar {
    /// The shoes it stands in: none on the dress form nor on an imported
    /// body, whatever is chosen.
    pub fn shod(&self) -> crate::ShoeStyle {
        if self.skin.is_mannequin() || self.mesh.is_some() {
            crate::ShoeStyle::None
        } else {
            self.shoes.style
        }
    }

    /// Every measurement besides the four of `body`: typed or estimated.
    pub fn measure(&self, m: Measure) -> crate::body::MeasureValue {
        crate::body::value(&self.body, &self.measures, m)
    }
}

/// A group of panels worn together. A project holds one or more, worn in
/// layers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Garment {
    pub name: String,
    /// What its pieces are cut in, but those that name a contrast cloth.
    pub cloth: Cloth,
    /// The other cloths its pieces may be cut in (spec 65).
    #[serde(default, skip_serializing_if = "IdMap::is_empty")]
    pub contrasts: IdMap<ClothId, Contrast>,
    /// Where it is worn among the garments: 0 next to the body, higher
    /// over it (a shirt tucked into trousers is below them). Garments
    /// with the same layer are ordered by id.
    pub layer: u32,
    /// The template it was drafted from, so it can be drafted again for
    /// other sizes; `None` for a garment drawn by hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<TemplateRef>,
    /// Sewing and production notes, free text, printed in the tech pack
    /// (M30).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    /// The Seamly2D/Valentina pattern it was imported from, so it can be
    /// drafted again for other bodies and sizes (spec 28); `None` for a
    /// garment drawn here or from another format.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<PatternSource>,
    /// Whether it is draped. A garment taken out of the drape keeps its
    /// pieces, seams and placements, but is not simulated nor shown on
    /// the avatar (spec 17).
    #[serde(default = "draped", skip_serializing_if = "is_draped")]
    pub draped: bool,
}

/// A garment is draped unless taken out (serde default).
fn draped() -> bool {
    true
}

fn is_draped(draped: &bool) -> bool {
    *draped
}

/// A parametric pattern a garment was imported from (spec 28): the files'
/// text, kept in the project so that it can be run again for any body.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatternSource {
    /// The pattern file as imported (`imports/skirt.val`), for display.
    pub file: String,
    /// The pattern file's text.
    pub pattern: String,
    /// The measurement file's text, if the pattern has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measurements: Option<String>,
    /// The body the pieces were drafted for; `None`: the measurement
    /// file's own values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<Body>,
    /// Each piece of the garment drafted from the file: its panel and its
    /// id in the file.
    pub pieces: Vec<SourcePiece>,
}

/// A panel and the piece of a pattern file it was drafted from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourcePiece {
    pub panel: PanelId,
    pub piece: u32,
}

/// The fabric of a garment as bought: what it weighs, how wide it is sold
/// and its price. Each is optional; see [`Garment::weight_gsm`] and
/// `docs/specs/23-production.md` for the defaults.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FabricDetails {
    /// Weight (g/m²); none: the fabric's usual weight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight_gsm: Option<f64>,
    /// Width it is sold in (mm, selvedge to selvedge, usable).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_mm: Option<f64>,
    /// Price of one metre of length at that width (any currency).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price_per_m: Option<f64>,
}

impl FabricDetails {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// A template and the measurements it was given (cm, by name; the others
/// came from the body).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemplateRef {
    pub name: String,
    pub sizes: BTreeMap<String, f64>,
    /// The neckline it was asked for; none: the template's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub neckline: Option<Neckline>,
    /// How a bustier was asked for; none: the template's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bodice: Option<Bodice>,
    /// How a hoop skirt was asked for; none: the template's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hoops: Option<Hoops>,
}

/// A hoop skirt's hoops (docs/specs/88).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Hoops {
    /// How many, the hem's included (3 to 6).
    #[serde(default = "default_hoops")]
    pub count: u32,
}

/// The hoops of a hoop skirt when not said.
fn default_hoops() -> u32 {
    Hoops::default().count
}

impl Default for Hoops {
    fn default() -> Self {
        Self { count: 4 }
    }
}

/// How a bustier is cut (docs/specs/82).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Bodice {
    #[serde(default)]
    pub shaping: Shaping,
    /// Whether a band goes around the top of each arm.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off_shoulder: bool,
}

/// What shapes a bodice's front over the bust.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Shaping {
    /// Seams from the hem over the bust to the top: a middle piece and
    /// two sides.
    #[default]
    Princess,
    /// One piece, with a dart from the hem up to the point of each breast.
    Darts,
}

/// A front neckline: its shape, and how deep it goes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Neckline {
    pub shape: NeckShape,
    /// From the neck point, where the shoulder seam meets the neck,
    /// straight down to the front's lowest point (a sweetheart's middle
    /// one). Omitted: the shape's usual depth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth_cm: Option<f64>,
}

/// The shapes of a front neckline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NeckShape {
    #[default]
    Round,
    V,
    Square,
    /// Two arches that meet in a point in the middle.
    Sweetheart,
    /// Straight across, on a strapless top.
    Straight,
}

/// The built-in fabrics (physical and visual presets).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Fabric {
    #[default]
    Cotton,
    Denim,
    Jersey,
    Silk,
    Wool,
    /// A light, stiff net seen through.
    Tulle,
    /// A coarse net that stands by itself (petticoats).
    #[serde(rename = "stiff_net")]
    StiffNet,
    /// A thin, crisp, sheer plain weave.
    Organza,
    /// A smooth, shiny weave with body, heavier than silk.
    Satin,
    /// A crisp, papery plain weave that stands in folds.
    Taffeta,
    /// A thick, heavy, stiff figured weave (its figure: a print).
    Brocade,
    /// A dry, crisp plain weave for summer.
    Linen,
    /// A limp, flowing plain weave.
    Viscose,
    /// A dense cotton twill (chinos, trench coats).
    Gabardine,
    /// A thick knit brushed inside (sweatshirts, joggers).
    Sweatshirting,
    /// A knit with elastane, close to the body (leggings, sportswear).
    #[serde(rename = "stretch_knit")]
    StretchKnit,
    /// A thin, limp, sheer plain weave.
    Chiffon,
    /// A matte, heavy, flowing weave with a pebbled face.
    Crepe,
    /// A cotton with ribs of pile along the grain.
    Corduroy,
    /// A short, dense pile: dark face on, light at the edges of folds.
    Velvet,
    /// Flowers over a net: open by its motif ([`crate::Lace`]).
    Lace,
    /// A thin, supple leather with a fine grain.
    Lambskin,
    /// A thick, stiff leather with a pebbled grain.
    Cowhide,
    /// Leather with its flesh side out: matte, a short nap.
    Suede,
    /// A film on a knit backing, with an even grain.
    #[serde(rename = "imitation_leather")]
    ImitationLeather,
    /// A glossy, stiff film.
    Patent,
}

/// The kinds the fabrics are shown in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FabricFamily {
    /// Woven, for every day: cotton, denim, wool…
    Everyday,
    /// Knitted: they stretch.
    Knit,
    /// Limp weaves that fall in many folds.
    Flowing,
    /// For an occasion: shine, body or pile.
    Dressy,
    /// Seen through.
    Sheer,
    /// Hides, and films that look like them.
    Leather,
}

/// How a fabric looks: shared by the 3D view, the photorealistic renderer
/// and the 3D exports, so they agree.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FabricLook {
    /// Usual colour (sRGB, `0xRRGGBB`).
    pub rgb: u32,
    /// Strength of the sheen, the fibres' colour at grazing angles (0 =
    /// matte, 1.6 = silk): strong for silk, a soft halo for wool, faint
    /// for denim.
    pub sheen: f32,
    /// How spread the sheen is (0–1): low for smooth filaments (silk),
    /// high for fuzzy fibres (wool).
    pub sheen_roughness: f32,
    /// How far the sheen's tint goes from the cloth's colour to white
    /// (0–1): a pile shines in its own colour.
    pub sheen_lift: f32,
    /// Roughness of the surface's specular reflection (0–1).
    pub roughness: f32,
    /// Strength of that specular reflection (0–1): fibres are a poor
    /// mirror, except smooth silk.
    pub specular: f32,
    /// Share of the light a single layer lets through (0–1): thin silk
    /// and cotton glow against the light, denim does not.
    pub translucency: f32,
    /// Share of the light that goes straight through, between the
    /// threads, seen face on (0: opaque): a sheer cloth shows what is
    /// behind it, less so at a slant and through its folds. A lace's is
    /// its motif's, point by point; this is the average.
    pub openness: f32,
    /// Short fibres standing on the cloth (velvet): dark seen face on,
    /// light at a slant.
    pub pile: bool,
    /// A finished skin or film rather than threads: its smooth surface
    /// reflects the room, not the lamps alone.
    pub coat: bool,
}

impl Fabric {
    /// Every fabric, family by family, in the order front-ends list them.
    pub const ALL: [Fabric; 26] = [
        Fabric::Cotton,
        Fabric::Linen,
        Fabric::Denim,
        Fabric::Gabardine,
        Fabric::Corduroy,
        Fabric::Wool,
        Fabric::Jersey,
        Fabric::Sweatshirting,
        Fabric::StretchKnit,
        Fabric::Viscose,
        Fabric::Crepe,
        Fabric::Silk,
        Fabric::Satin,
        Fabric::Taffeta,
        Fabric::Brocade,
        Fabric::Velvet,
        Fabric::Tulle,
        Fabric::StiffNet,
        Fabric::Organza,
        Fabric::Chiffon,
        Fabric::Lace,
        Fabric::Lambskin,
        Fabric::Cowhide,
        Fabric::Suede,
        Fabric::ImitationLeather,
        Fabric::Patent,
    ];

    /// The family front-ends show the fabric in.
    pub fn family(self) -> FabricFamily {
        match self {
            Fabric::Cotton
            | Fabric::Linen
            | Fabric::Denim
            | Fabric::Gabardine
            | Fabric::Corduroy
            | Fabric::Wool => FabricFamily::Everyday,
            Fabric::Jersey | Fabric::Sweatshirting | Fabric::StretchKnit => FabricFamily::Knit,
            Fabric::Viscose | Fabric::Crepe | Fabric::Silk => FabricFamily::Flowing,
            Fabric::Satin | Fabric::Taffeta | Fabric::Brocade | Fabric::Velvet => {
                FabricFamily::Dressy
            }
            Fabric::Tulle | Fabric::StiffNet | Fabric::Organza | Fabric::Chiffon | Fabric::Lace => {
                FabricFamily::Sheer
            }
            Fabric::Lambskin
            | Fabric::Cowhide
            | Fabric::Suede
            | Fabric::ImitationLeather
            | Fabric::Patent => FabricFamily::Leather,
        }
    }

    /// The fabric's usual weight (g/m²), general textile knowledge; the
    /// drape's areal density unless a garment sets its own.
    pub const fn weight_gsm(self) -> f64 {
        match self {
            Fabric::Cotton => 120.0,
            Fabric::Denim => 400.0,
            Fabric::Jersey => 180.0,
            Fabric::Silk => 80.0,
            Fabric::Wool => 260.0,
            Fabric::Tulle => 25.0,
            Fabric::StiffNet => 30.0,
            Fabric::Organza => 40.0,
            Fabric::Satin => 130.0,
            Fabric::Taffeta => 90.0,
            Fabric::Brocade => 280.0,
            Fabric::Linen => 170.0,
            Fabric::Viscose => 120.0,
            Fabric::Gabardine => 240.0,
            Fabric::Sweatshirting => 300.0,
            Fabric::StretchKnit => 230.0,
            Fabric::Chiffon => 40.0,
            Fabric::Crepe => 160.0,
            Fabric::Corduroy => 300.0,
            Fabric::Velvet => 260.0,
            Fabric::Lace => 90.0,
            Fabric::Lambskin => 330.0,
            Fabric::Cowhide => 800.0,
            Fabric::Suede => 300.0,
            Fabric::ImitationLeather => 380.0,
            Fabric::Patent => 450.0,
        }
    }

    /// The stitch length its seams are topstitched with (mm): longer on a
    /// leather, whose needle holes, set close, would tear like a stamp's.
    pub fn stitch_mm(self) -> f64 {
        match self.family() {
            FabricFamily::Leather => 3.5,
            _ => 3.0,
        }
    }

    /// The fabric's look.
    pub const fn look(self) -> FabricLook {
        let (rgb, sheen, sheen_roughness, roughness, specular, translucency) = match self {
            Fabric::Cotton => (0xE4DCCD, 0.6, 0.6, 0.85, 0.25, 0.2),
            Fabric::Denim => (0x3E5677, 0.3, 0.7, 0.9, 0.2, 0.03),
            Fabric::Jersey => (0x9A5A6A, 0.5, 0.5, 0.8, 0.25, 0.12),
            Fabric::Silk => (0xC9A46C, 1.6, 0.3, 0.3, 0.9, 0.25),
            Fabric::Wool => (0x5F5B58, 0.9, 0.9, 0.95, 0.1, 0.05),
            Fabric::Tulle => (0xF1E4E0, 0.4, 0.5, 0.7, 0.2, 0.3),
            Fabric::StiffNet => (0xF2EEE6, 0.3, 0.5, 0.75, 0.2, 0.25),
            Fabric::Organza => (0xE8D3CF, 1.2, 0.3, 0.35, 0.7, 0.3),
            Fabric::Satin => (0x9C2F45, 1.3, 0.3, 0.42, 0.75, 0.08),
            Fabric::Taffeta => (0x2F5D62, 1.1, 0.35, 0.42, 0.7, 0.08),
            Fabric::Brocade => (0x7A5A2E, 0.9, 0.45, 0.5, 0.55, 0.02),
            Fabric::Linen => (0xCDBFA3, 0.4, 0.7, 0.9, 0.15, 0.2),
            Fabric::Viscose => (0x5B6E8C, 0.5, 0.5, 0.7, 0.3, 0.15),
            Fabric::Gabardine => (0xA88F66, 0.4, 0.6, 0.8, 0.25, 0.05),
            Fabric::Sweatshirting => (0x8A8F98, 0.7, 0.8, 0.95, 0.1, 0.04),
            Fabric::StretchKnit => (0x2B3140, 0.6, 0.4, 0.6, 0.35, 0.04),
            Fabric::Chiffon => (0xD9B8C4, 0.5, 0.45, 0.6, 0.3, 0.3),
            Fabric::Crepe => (0x40324A, 0.4, 0.6, 0.9, 0.1, 0.1),
            Fabric::Corduroy => (0x6B4A2F, 1.0, 0.6, 0.95, 0.1, 0.02),
            Fabric::Velvet => (0x4A1F3D, 1.6, 0.6, 0.95, 0.05, 0.02),
            Fabric::Lace => (0xF0E6D8, 0.4, 0.5, 0.75, 0.2, 0.2),
            Fabric::Lambskin => (0x4A2C22, 0.0, 0.5, 0.5, 0.7, 0.0),
            Fabric::Cowhide => (0x7A4526, 0.0, 0.5, 0.45, 0.8, 0.0),
            Fabric::Suede => (0xA27C5A, 0.9, 0.75, 1.0, 0.05, 0.0),
            Fabric::ImitationLeather => (0x222225, 0.0, 0.5, 0.35, 0.9, 0.0),
            Fabric::Patent => (0x7D0F1C, 0.0, 0.5, 0.12, 1.0, 0.0),
        };
        let openness = match self {
            Fabric::Tulle => 0.7,
            Fabric::StiffNet => 0.6,
            Fabric::Organza => 0.45,
            Fabric::Chiffon => 0.4,
            // Its built-in motif's average.
            Fabric::Lace => 0.52,
            _ => 0.0,
        };
        let pile = matches!(self, Fabric::Corduroy | Fabric::Velvet | Fabric::Suede);
        let coat = matches!(
            self,
            Fabric::Lambskin | Fabric::Cowhide | Fabric::ImitationLeather | Fabric::Patent
        );
        FabricLook {
            rgb,
            sheen,
            sheen_roughness,
            sheen_lift: if pile { 0.2 } else { 0.6 },
            roughness,
            specular,
            translucency,
            openness,
            pile,
            coat,
        }
    }
}

impl Garment {
    /// A garment without pieces, worn at `layer`.
    pub fn new(name: impl Into<String>, cloth: Cloth, layer: u32) -> Self {
        Garment {
            name: name.into(),
            cloth,
            contrasts: IdMap::new(),
            layer,
            template: None,
            notes: String::new(),
            source: None,
            draped: true,
        }
    }

    /// The cloth `id` names (none: the main one), if the garment has it.
    pub fn cloth(&self, id: Option<ClothId>) -> Option<&Cloth> {
        match id {
            None => Some(&self.cloth),
            Some(id) => self.contrasts.get(&id).map(|c| &c.cloth),
        }
    }

    /// Every cloth, the main one first.
    pub fn cloths(&self) -> impl Iterator<Item = (Option<ClothId>, &Cloth)> {
        std::iter::once((None, &self.cloth))
            .chain(self.contrasts.iter().map(|(id, c)| (Some(*id), &c.cloth)))
    }

    /// The image files its cloths use, relative to the project folder.
    pub fn image_files(&self) -> Vec<&String> {
        self.cloths().flat_map(|(_, c)| c.image_files()).collect()
    }
}

/// What a panel is wrapped around when the simulation starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Around {
    /// The torso and legs: a vertical cylinder around the body's axis.
    #[default]
    Body,
    /// The left arm (the body's left, +x): wrapped around the upper arm,
    /// then the forearm past the elbow.
    LeftArm,
    /// The right arm (−x).
    RightArm,
    /// The left leg (+x), like a trouser leg: wrapped around the leg's
    /// axis, and above the crotch around the body's left half.
    LeftLeg,
    /// The right leg (−x).
    RightLeg,
    /// The neck, about its own axis, which leans forward: a choker, a
    /// necklace's pendant.
    Neck,
    /// The head, about an axis leaning back as a hat is worn: higher on
    /// the forehead than behind.
    Head,
    /// Not wrapped: a flat sheet facing outward at the placement angle,
    /// `offset_mm` from the body's vertical axis (a bag hanging in front
    /// of the body).
    Flat,
}

/// Where a panel sits around the body for the simulation: wrapped on a
/// cylinder around the body's axis or around an arm.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Placement {
    pub around: Around,
    /// Angle around the body (degrees): 0 = front, 90 = the body's left
    /// side, 180 = back, 270 = right side. Around an arm: 0 = the outside
    /// of the arm, 180 = the side facing the body. Around a leg, as around
    /// the body, with the leg's axis as the centre. Around the neck or the
    /// head, along the ring its pieces make: 0 = front, 180 = back. The
    /// panel's centre goes there.
    pub angle_deg: f64,
    /// Height of the panel's top above the floor (cm). Around an arm, the
    /// top goes to the arm's axis at that height and the panel runs down
    /// the arm.
    pub top_cm: f64,
    /// Distance between the body and the panel when it starts (mm).
    pub offset_mm: f64,
    /// The pattern abscissa (mm) that goes to `angle_deg`; `None`: the
    /// panel's horizontal centre. The pieces of a cut panel keep the
    /// whole's, so each starts where it was.
    pub centre_x_mm: Option<f64>,
}

/// One side of a seam: a stretch of outline (one or more consecutive
/// contour edges of a piece, in contour order) or an internal line, all of
/// it or part of it, walked from its start unless `reversed`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SeamSide {
    /// Consecutive contour edges of one piece, in contour order; empty
    /// when the side is on an internal line.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edges: Vec<EdgeId>,
    /// The internal line the side runs along, instead of edges.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<InternalLineId>,
    /// Where the side starts along that path (mm from its start); omitted:
    /// at its start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_mm: Option<f64>,
    /// Where it ends (mm from the path's start); omitted: at its end.
    /// Past the path's end, it ends there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_mm: Option<f64>,
    pub reversed: bool,
}

impl SeamSide {
    /// A whole edge, walked from its start unless `reversed`.
    pub fn edge(edge: EdgeId, reversed: bool) -> Self {
        Self {
            edges: vec![edge],
            line: None,
            from_mm: None,
            to_mm: None,
            reversed,
        }
    }

    /// The edge, when the side is exactly one whole edge.
    pub fn whole_edge(&self) -> Option<EdgeId> {
        match (self.edges.as_slice(), self.line, self.from_mm, self.to_mm) {
            ([e], None, None, None) => Some(*e),
            _ => None,
        }
    }

    /// The same side walked the other way.
    pub fn flipped(&self) -> Self {
        Self {
            reversed: !self.reversed,
            ..self.clone()
        }
    }
}

/// A pin: the cloth around a point of a panel is held at a place in 3D.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pin {
    pub panel: PanelId,
    /// The pinned point on the pattern (mm).
    pub at: DVec2,
    /// Where it is held in 3D (m, Y up, the avatar's feet at y = 0), the
    /// body standing as a drape starts.
    pub position: DVec3,
    /// It goes along with the body's skin nearest to it (spec 75, schema
    /// v46); else it stays in place.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub follows: bool,
    /// The cloth this close to it on the pattern is held (mm).
    #[serde(default = "pin_radius", skip_serializing_if = "is_pin_radius")]
    pub radius_mm: f64,
}

/// How much cloth a pin holds around it unless told otherwise (mm).
pub const PIN_RADIUS_MM: f64 = 30.0;

fn pin_radius() -> f64 {
    PIN_RADIUS_MM
}

fn is_pin_radius(mm: &f64) -> bool {
    *mm == PIN_RADIUS_MM
}

/// Two sides sewn together, point for point along their lengths.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Seam {
    pub a: SeamSide,
    pub b: SeamSide,
    /// The longer side is gathered onto the shorter one on purpose (a
    /// gathered skirt into a waistband, a sleeve cap): their difference
    /// is not a mismatch.
    pub gathered: bool,
    /// Ease: how much longer side `a` is meant to be than side `b` (mm;
    /// negative, shorter), eased in along the seam (a sleeve cap, a back
    /// shoulder). Only the difference beyond it is a mismatch.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub ease_mm: f64,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

impl Seam {
    /// Whether the seam runs along `edge` (all of it or part).
    pub fn touches(&self, edge: EdgeId) -> bool {
        self.a.edges.contains(&edge) || self.b.edges.contains(&edge)
    }

    /// From whole edge `edge`: its side and the other side, each as an
    /// edge and whether it is walked reversed, when both sides are whole
    /// edges (what the tools reshaping seams work on).
    pub fn across(&self, edge: EdgeId) -> Option<((EdgeId, bool), (EdgeId, bool))> {
        let (a, b) = (self.a.whole_edge()?, self.b.whole_edge()?);
        let (sa, sb) = ((a, self.a.reversed), (b, self.b.reversed));
        if a == edge {
            Some((sa, sb))
        } else if b == edge {
            Some((sb, sa))
        } else {
            None
        }
    }

    /// A seam of two whole edges.
    pub fn whole(a: SeamSide, b: SeamSide) -> Self {
        Self {
            a,
            b,
            gathered: false,
            ease_mm: 0.0,
        }
    }
}

/// A flat pattern panel bounded by a closed loop of edges.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Panel {
    pub name: String,
    pub garment: GarmentId,
    /// The contrast cloth of its garment it is cut in; none: the main one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloth: Option<ClothId>,
    /// Its place among its garment's layers (spec 68, schema v44): 0 with
    /// the main cloth, below it nearer the body (a facing, a lining),
    /// above it over the others.
    #[serde(default, skip_serializing_if = "is_main_tier")]
    pub tier: i8,
    /// Closed loop: `edges[i].end == edges[i + 1].start`, last joins first.
    /// Counter-clockwise when created by commands.
    pub contour: Vec<EdgeId>,
    /// Grainline (warp direction) angle in degrees from the board's +X axis.
    pub grain_angle_deg: f64,
    /// Seam allowance added around the panel when exporting (mm, ≥ 0).
    pub seam_allowance_mm: f64,
    /// Set when this panel is a linked mirror copy: its geometry is derived
    /// from `source` and kept in sync by the command layer.
    pub mirror_of: Option<MirrorLink>,
    /// Where the panel starts around the body; unplaced panels are not
    /// simulated.
    pub placement: Option<Placement>,
    /// Set when the panel is symmetric about an axis: half of it is drawn,
    /// the other half follows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symmetry: Option<Symmetry>,
    /// Holes cut in the piece: closed loops of edges inside the contour,
    /// each walked clockwise.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<Vec<EdgeId>>,
    /// How the piece shifts and turns its cloth's print (M21).
    #[serde(default, skip_serializing_if = "PrintPlacement::is_default")]
    pub print: PrintPlacement,
    /// Which piece of its garment's template this one is: its rank in
    /// the template's drafting order (schema v32), so the garment is
    /// drafted again and graded with pieces deleted or added since. None
    /// for a piece drawn or added; absent from older files, whose
    /// template pieces are matched in order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template_piece: Option<u32>,
    /// Set when the panel is a facing linked to the piece it was made from
    /// (spec 78, schema v48): its outline is worked out again from that
    /// piece's after every change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facing: Option<FacingLink>,
    /// Its lapel: what lies past a straight line across it, folded over
    /// (spec 78, schema v49).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lapel: Option<Lapel>,
}

/// The roll line of a front's lapel, between two points of its contour: it
/// follows them, in every size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lapel {
    pub from: PointId,
    pub to: PointId,
    /// Worn folded outwards along the line; else flat, as a jacket buttoned
    /// up.
    pub folded: bool,
}

impl Panel {
    /// Whether its outline follows another piece's: a linked mirror copy,
    /// or a linked facing. It cannot be edited itself.
    pub fn follows_another(&self) -> bool {
        self.mirror_of.is_some() || self.facing.is_some()
    }
}

/// Link from a facing to the piece it was made from: the part of that
/// piece within `width_mm` of a run of its outline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FacingLink {
    /// Where the run starts and ends on the piece's outline, in contour
    /// order. The piece is the one these points are on.
    pub start: PointId,
    pub end: PointId,
    pub width_mm: f64,
    /// From the piece to the facing on the board (mm).
    pub offset: DVec2,
    /// What each edge of the facing's contour was made from, in contour
    /// order: what keeps its ID when the piece changes.
    pub edges: Vec<FacingEdge>,
}

/// What an edge of a linked facing was made from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FacingEdge {
    pub part: FacingPart,
    /// The edge of the piece it is a copy, a stretch or a parallel of.
    pub of: EdgeId,
    /// The point of the piece its start stands for; none where the inner
    /// line meets the piece's outline, or bends between two curves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<PointId>,
}

/// The parts of a facing's outline, in contour order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FacingPart {
    /// Along the run the facing was made from, sewn to it.
    Sewn,
    /// The piece's own outline past the run's end, as far as the inner line.
    End,
    /// The line inside the piece, parallel to the run.
    Inner,
    /// The piece's own outline before the run's start.
    Start,
}

/// How far under or over the main cloth a piece may be ([`Panel::tier`]).
pub const MAX_TIER: i8 = 8;

fn is_main_tier(tier: &i8) -> bool {
    *tier == 0
}

/// A piece drawn as a half against an axis (a centre front on the fold).
/// The contour runs along the drawn half from `start` to `end`, two points
/// on the axis, then back along the half reflected across the axis. The
/// reflected points and edges are derived: the command layer recomputes
/// them after every change (keeping their IDs, so seams and notches on
/// them stay), and keeps `start` and `end` on the axis.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Symmetry {
    /// A point on the axis (mm).
    pub origin: DVec2,
    /// Direction of the axis (non-zero).
    pub dir: DVec2,
    /// Where the drawn half starts and ends, on the axis.
    pub start: PointId,
    pub end: PointId,
    /// Each point of the drawn half (but its ends) and its reflection.
    pub points: Vec<[PointId; 2]>,
    /// Each edge of the drawn half and its reflection.
    pub edges: Vec<[EdgeId; 2]>,
}

/// Link from a mirror copy to its source panel: the copy is the source
/// reflected across the axis (`origin`, `dir`), then moved by `offset`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MirrorLink {
    pub source: PanelId,
    /// A point on the mirror axis (mm).
    pub origin: DVec2,
    /// Direction of the mirror axis (non-zero).
    pub dir: DVec2,
    /// Translation applied after the reflection (mm), so the copy can be
    /// placed anywhere on the board.
    pub offset: DVec2,
}

/// An alignment mark on an edge, `offset_mm` from the edge's start point
/// along the edge. If the edge becomes shorter, the notch sits at its end.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Notch {
    pub edge: EdgeId,
    pub offset_mm: f64,
}

/// An open path drawn inside a panel.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InternalLine {
    pub panel: PanelId,
    pub start: DVec2,
    /// At least one segment.
    pub segments: Vec<PathSegment>,
}

/// One segment of an open path, starting where the previous one ended.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum PathSegment {
    Line { to: DVec2 },
    Cubic { c1: DVec2, c2: DVec2, to: DVec2 },
}

impl PathSegment {
    pub fn end(&self) -> DVec2 {
        match self {
            PathSegment::Line { to } | PathSegment::Cubic { to, .. } => *to,
        }
    }
}

/// A point of a panel contour, in board coordinates (mm).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Point {
    pub panel: PanelId,
    pub pos: DVec2,
    /// Grade rule: where the point is in each size of the project's range,
    /// as an offset from `pos` (mm; zero in the base size). Empty: the
    /// point is the same in every size.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub grade: Vec<DVec2>,
}

impl Point {
    /// An ungraded point.
    pub fn new(panel: PanelId, pos: DVec2) -> Self {
        Self {
            panel,
            pos,
            grade: Vec::new(),
        }
    }
}

/// An edge between two points of the same panel.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edge {
    pub panel: PanelId,
    pub start: PointId,
    pub end: PointId,
    pub curve: EdgeCurve,
    /// Grade of a curve's control points: their offsets in each size of
    /// the project's range (mm; zero in the base size). Empty: they follow
    /// the end points (see `grading`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub grade: Vec<[DVec2; 2]>,
}

impl Edge {
    /// An edge whose curve follows its end points from size to size.
    pub fn new(panel: PanelId, start: PointId, end: PointId, curve: EdgeCurve) -> Self {
        Self {
            panel,
            start,
            end,
            curve,
            grade: Vec::new(),
        }
    }
}

/// Shape of an edge.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum EdgeCurve {
    /// Straight segment.
    Line,
    /// Cubic Bézier with absolute control points (mm).
    Cubic { c1: DVec2, c2: DVec2 },
}

/// Name given to the default garment of a new project (English default; see
/// the i18n notes in `docs/architecture.md` §7.7).
pub const DEFAULT_GARMENT_NAME: &str = "Garment 1";

impl Project {
    /// A new empty project with one default garment.
    pub fn new(name: impl Into<String>) -> Self {
        let garment = GarmentId::from_raw(1);
        let mut garments = IdMap::new();
        garments.insert(
            garment,
            Garment::new(DEFAULT_GARMENT_NAME, Cloth::default(), 0),
        );
        Self {
            name: name.into(),
            display_unit: DisplayUnit::default(),
            next_id: 2,
            garments,
            panels: IdMap::new(),
            points: IdMap::new(),
            edges: IdMap::new(),
            notches: IdMap::new(),
            internal_lines: IdMap::new(),
            avatar: None,
            seams: IdMap::new(),
            pins: IdMap::new(),
            grading: None,
            constraints: IdMap::new(),
            guides: IdMap::new(),
            variables: BTreeMap::new(),
            buttons: IdMap::new(),
            zippers: IdMap::new(),
            details: IdMap::new(),
            photo: None,
            object: None,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn display_unit(&self) -> DisplayUnit {
        self.display_unit
    }

    /// How the project's photos are taken, once set.
    pub fn photo(&self) -> Option<&crate::photo::PhotoSetup> {
        self.photo.as_ref()
    }

    /// How the object is shown, when the project makes an object rather
    /// than a garment worn (spec 36).
    pub fn object(&self) -> Option<&crate::object::ObjectSetup> {
        self.object.as_ref()
    }

    pub fn garments(&self) -> &IdMap<GarmentId, Garment> {
        &self.garments
    }

    pub fn panels(&self) -> &IdMap<PanelId, Panel> {
        &self.panels
    }

    pub fn points(&self) -> &IdMap<PointId, Point> {
        &self.points
    }

    pub fn edges(&self) -> &IdMap<EdgeId, Edge> {
        &self.edges
    }

    pub fn notches(&self) -> &IdMap<NotchId, Notch> {
        &self.notches
    }

    pub fn seams(&self) -> &IdMap<SeamId, Seam> {
        &self.seams
    }

    pub fn pins(&self) -> &IdMap<PinId, Pin> {
        &self.pins
    }

    pub fn buttons(&self) -> &IdMap<ButtonId, Button> {
        &self.buttons
    }

    pub fn zippers(&self) -> &IdMap<ZipperId, Zipper> {
        &self.zippers
    }

    pub fn details(&self) -> &IdMap<DetailId, Detail> {
        &self.details
    }

    /// The seams an edge belongs to: several where pieces under or over
    /// others share it.
    pub fn seams_of(&self, edge: EdgeId) -> impl Iterator<Item = SeamId> {
        self.seams
            .iter()
            .filter(move |(_, s)| s.touches(edge))
            .map(|(id, _)| *id)
    }

    /// The seam an edge belongs to, if any; among several, the one to a
    /// piece of its own layer (the skirt's waistband, not its lining).
    pub fn seam_of(&self, edge: EdgeId) -> Option<SeamId> {
        let tier = |side| self.panel(self.side_panel(side)?).map(|p| p.tier);
        self.seams_of(edge)
            .min_by_key(|id| self.seams.get(id).is_some_and(|s| tier(&s.a) != tier(&s.b)))
    }

    pub fn avatar(&self) -> Option<&Avatar> {
        self.avatar.as_ref()
    }

    pub fn grading(&self) -> Option<&Grading> {
        self.grading.as_ref()
    }

    pub fn constraints(&self) -> &IdMap<ConstraintId, Constraint> {
        &self.constraints
    }

    pub fn constraint(&self, id: ConstraintId) -> Option<&Constraint> {
        self.constraints.get(&id)
    }

    pub fn guide(&self, id: GuideId) -> Option<&Guide> {
        self.guides.get(&id)
    }

    pub fn guides(&self) -> &IdMap<GuideId, Guide> {
        &self.guides
    }

    pub fn variables(&self) -> &BTreeMap<String, String> {
        &self.variables
    }

    /// Where formulas are computed in the size drawn: the avatar's body
    /// and the variables.
    pub fn formula_scope(&self) -> crate::formula::Scope<'_> {
        crate::formula::Scope {
            body: self.avatar.as_ref(),
            variables: &self.variables,
            dimensions: &self.constraints,
        }
    }

    /// The panel a constraint is drawn on: that of its first point, or
    /// else of its first edge.
    pub fn constraint_panel(&self, c: &Constraint) -> Option<PanelId> {
        c.points()
            .first()
            .and_then(|p| self.point(*p).map(|p| p.panel))
            .or_else(|| {
                c.edges()
                    .first()
                    .and_then(|e| self.edge(*e).map(|e| e.panel))
            })
            .or_else(|| {
                let notch = self.notch(c.notch()?)?;
                self.edge(notch.edge).map(|e| e.panel)
            })
    }

    /// Whether an edge is derived (on a linked mirror copy or facing, or on
    /// the reflected half of a symmetric piece): it follows other geometry, so
    /// it cannot be edited or constrained itself.
    pub fn is_derived_edge(&self, id: EdgeId) -> bool {
        self.edge(id).is_some_and(|e| {
            self.panel(e.panel).is_some_and(|p| {
                p.follows_another()
                    || p.symmetry
                        .as_ref()
                        .is_some_and(|s| s.edges.iter().any(|[_, r]| *r == id))
            })
        })
    }

    /// Whether a point is derived: on a linked mirror copy or facing, or on
    /// the reflected half of a symmetric piece (see [`Project::is_derived_edge`]).
    pub fn is_derived_point(&self, id: PointId) -> bool {
        self.point(id)
            .and_then(|p| self.panel(p.panel))
            .is_some_and(|p| {
                p.follows_another()
                    || p.symmetry
                        .as_ref()
                        .is_some_and(|s| s.points.iter().any(|[_, r]| *r == id))
            })
    }

    /// The piece a linked facing was made from.
    pub fn facing_source(&self, id: PanelId) -> Option<PanelId> {
        let link = self.panel(id)?.facing.as_ref()?;
        let on = |p: PointId| self.point(p).map(|p| p.panel);
        on(link.start).filter(|source| on(link.end) == Some(*source))
    }

    /// The roll line of piece `id`'s lapel, if it has one (mm).
    pub fn lapel_line(&self, id: PanelId) -> Option<[DVec2; 2]> {
        let lapel = self.panel(id)?.lapel?;
        Some([self.point(lapel.from)?.pos, self.point(lapel.to)?.pos])
    }

    /// The facings linked to piece `id`.
    pub fn facings_of(&self, id: PanelId) -> impl Iterator<Item = PanelId> {
        self.panels
            .keys()
            .copied()
            .filter(move |f| self.facing_source(*f) == Some(id))
    }

    pub fn internal_lines(&self) -> &IdMap<InternalLineId, InternalLine> {
        &self.internal_lines
    }

    pub fn notch(&self, id: NotchId) -> Option<&Notch> {
        self.notches.get(&id)
    }

    pub fn internal_line(&self, id: InternalLineId) -> Option<&InternalLine> {
        self.internal_lines.get(&id)
    }

    pub fn panel(&self, id: PanelId) -> Option<&Panel> {
        self.panels.get(&id)
    }

    pub fn point(&self, id: PointId) -> Option<&Point> {
        self.points.get(&id)
    }

    pub fn edge(&self, id: EdgeId) -> Option<&Edge> {
        self.edges.get(&id)
    }

    /// The garment commands act on when none is given: the first one.
    pub fn default_garment(&self) -> Option<GarmentId> {
        self.garments.keys().next().copied()
    }

    /// The garment added last, which new pieces join.
    pub fn newest_garment(&self) -> Option<GarmentId> {
        self.garments.keys().next_back().copied()
    }

    /// The garment a panel belongs to.
    pub fn garment_of(&self, panel: PanelId) -> Option<&Garment> {
        self.panel(panel)
            .and_then(|p| self.garments.get(&p.garment))
    }

    /// [`Project::print_frame`] as the piece itself shifts and turns its
    /// print, whatever it follows.
    pub(crate) fn own_print_frame(&self, panel: PanelId, aspect: f64) -> Option<UvFrame> {
        let p = self.panel(panel)?;
        let motif = self.cloth_of(panel).and_then(Cloth::motif);
        let (repeat, angle) = match motif {
            Some(motif) => (motif.repeat_mm(aspect), motif.angle_deg()),
            None => (DVec2::splat(crate::print::PLAIN_REPEAT_MM), 0.0),
        };
        Some(UvFrame::new(
            p.grain_angle_deg + angle + p.print.angle_deg,
            p.print.offset_mm,
            repeat,
        ))
    }

    /// The map from `panel`'s pattern (mm) to its relief's texture
    /// coordinates: its cloth's relief along the piece's grainline, in
    /// repeats (spec 40). `aspect` is the normal map's height over its
    /// width (for images without a height).
    pub fn relief_frame(&self, panel: PanelId, aspect: f64) -> Option<UvFrame> {
        let p = self.panel(panel)?;
        let relief = self.cloth_of(panel)?.shown_relief();
        Some(UvFrame::new(
            p.grain_angle_deg,
            DVec2::ZERO,
            relief.repeat_mm(aspect),
        ))
    }

    /// The garments from the one worn next to the body to the outermost.
    pub fn garments_by_layer(&self) -> Vec<GarmentId> {
        let mut ids: Vec<GarmentId> = self.garments.keys().copied().collect();
        ids.sort_by_key(|id| (self.garments.get(id).map_or(0, |g| g.layer), *id));
        ids
    }
}
