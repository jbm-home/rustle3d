//! What a garment is cut in (spec 65): its main cloth, and contrast cloths
//! that several of its pieces may share (a collar and its cuffs).

use glam::DVec2;
use serde::{Deserialize, Serialize};

use crate::id::{ClothId, GarmentId, PanelId};
use crate::lace::{Lace, LaceSource};
use crate::measured::MeasuredFabric;
use crate::model::{Fabric, FabricDetails, Project};
use crate::print::{
    BuiltinPrint, MAX_REPEAT_MM, MIN_REPEAT_MM, Print, PrintSource, image_path_ok, proportions,
};
use crate::relief::{Relief, ReliefSource};

/// A fabric with its colour, as bought, measured, printed and woven.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cloth {
    pub fabric: Fabric,
    /// Display colour as `#RRGGBB`; `None` uses the fabric's usual colour.
    pub color: Option<String>,
    /// The fabric as bought: weight, width, price (production, M30).
    #[serde(default, skip_serializing_if = "FabricDetails::is_empty")]
    pub fabric_details: FabricDetails,
    /// The print on the fabric (M21); none: the plain colour. A lace shows
    /// its motif instead ([`Cloth::motif`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub print: Option<Print>,
    /// A lace's motif (spec 84, schema v55); none: the built-in one. Kept,
    /// not shown, while the fabric is another.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lace: Option<Lace>,
    /// The fabric's relief (M43); none: the fabric's own weave.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relief: Option<Relief>,
    /// The fabric as measured on a sample (spec 49); none: its preset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measured: Option<MeasuredFabric>,
}

/// What is repeated over a cloth, along its grain.
#[derive(Clone, Debug, PartialEq)]
pub enum Motif<'a> {
    /// Colours.
    Print(&'a Print),
    /// Openings, in the cloth's colour.
    Lace(Lace),
}

impl Motif<'_> {
    /// One repeat's width and height (mm); `aspect` is its image's height
    /// over its width, used when no height is given.
    pub fn repeat_mm(&self, aspect: f64) -> DVec2 {
        match self {
            Motif::Print(p) => p.repeat_mm(aspect),
            Motif::Lace(l) => proportions(l.width_mm, l.height_mm, aspect),
        }
    }

    /// How it is turned from the grainline (degrees, counter-clockwise).
    pub fn angle_deg(&self) -> f64 {
        match self {
            Motif::Print(p) => p.angle_deg,
            Motif::Lace(_) => 0.0,
        }
    }

    /// The height of one repeat (mm), when it was given.
    pub fn height_mm(&self) -> Option<f64> {
        match self {
            Motif::Print(p) => p.height_mm,
            Motif::Lace(l) => l.height_mm,
        }
    }

    /// The image file it is read from, relative to the project folder.
    pub fn image(&self) -> Option<&str> {
        match self {
            Motif::Print(Print {
                source: PrintSource::Image(file),
                ..
            })
            | Motif::Lace(Lace {
                source: LaceSource::Image(file),
                ..
            }) => Some(file),
            _ => None,
        }
    }

    /// Whether it is the same all along the grain (stripes).
    pub fn is_striped(&self) -> bool {
        matches!(self, Motif::Print(p) if p.source == PrintSource::Builtin(BuiltinPrint::Stripes))
    }
}

/// A garment's cloth other than its main one, that pieces may be cut in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contrast {
    pub name: String,
    pub cloth: Cloth,
}

/// Which cloth of the project: a garment's main one (no `cloth`), or one of
/// its contrast cloths.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClothRef {
    pub garment: GarmentId,
    pub cloth: Option<ClothId>,
}

impl Project {
    /// Which cloth a panel is cut in.
    pub fn cloth_ref(&self, panel: PanelId) -> Option<ClothRef> {
        self.panel(panel).map(|p| ClothRef {
            garment: p.garment,
            cloth: p.cloth,
        })
    }

    pub fn cloth(&self, at: ClothRef) -> Option<&Cloth> {
        self.garments().get(&at.garment)?.cloth(at.cloth)
    }

    /// The cloth a panel is cut in.
    pub fn cloth_of(&self, panel: PanelId) -> Option<&Cloth> {
        self.cloth(self.cloth_ref(panel)?)
    }

    /// Every cloth, garment by garment from the one next to the body out,
    /// each garment's main one first.
    pub fn cloths(&self) -> Vec<ClothRef> {
        self.garments_by_layer()
            .into_iter()
            .filter_map(|id| Some((id, self.garments().get(&id)?)))
            .flat_map(|(garment, g)| {
                g.cloths()
                    .map(move |(cloth, _)| ClothRef { garment, cloth })
            })
            .collect()
    }

    /// What a cloth is called: its garment's name, followed by its own for
    /// a contrast cloth.
    pub fn cloth_name(&self, at: ClothRef) -> String {
        let Some(g) = self.garments().get(&at.garment) else {
            return String::new();
        };
        match at.cloth.and_then(|id| g.contrasts.get(&id)) {
            Some(c) => format!("{} - {}", g.name, c.name),
            None => g.name.clone(),
        }
    }
}

impl Cloth {
    /// The cloth's weight (g/m²): its own, or the fabric's usual one.
    pub fn weight_gsm(&self) -> f64 {
        self.fabric_details
            .weight_gsm
            .unwrap_or(self.fabric.weight_gsm())
    }

    /// What is repeated over the cloth: a lace's motif, else its print.
    pub fn motif(&self) -> Option<Motif<'_>> {
        if self.fabric == Fabric::Lace {
            Some(Motif::Lace(self.lace.clone().unwrap_or_default()))
        } else {
            self.print.as_ref().map(Motif::Print)
        }
    }

    /// The image files the cloth uses (its print's, its lace's, its relief's),
    /// relative to the project folder.
    pub fn image_files(&self) -> Vec<&String> {
        let print = match self.print.as_ref().map(|p| &p.source) {
            Some(PrintSource::Image(file)) => Some(file),
            _ => None,
        };
        let lace = match self.lace.as_ref().map(|l| &l.source) {
            Some(LaceSource::Image(file)) => Some(file),
            _ => None,
        };
        let relief = self.relief.iter().flat_map(|r| match &r.source {
            ReliefSource::Images(images) => images.paths().collect(),
            ReliefSource::Weave(_) => Vec::new(),
        });
        print.into_iter().chain(lace).chain(relief).collect()
    }

    /// The relief the cloth shows: its own, or its fabric's.
    pub fn shown_relief(&self) -> Relief {
        self.relief.clone().unwrap_or_else(|| self.fabric.relief())
    }

    /// The cloth's colour (sRGB, `0xRRGGBB`): its own if it has a valid
    /// one, otherwise its fabric's.
    pub fn rgb(&self) -> u32 {
        self.color
            .as_deref()
            .and_then(|c| c.strip_prefix('#'))
            .filter(|d| d.len() == 6)
            .and_then(|d| u32::from_str_radix(d, 16).ok())
            .unwrap_or(self.fabric.look().rgb)
    }

    /// Whether every value is one a command could have set.
    pub(crate) fn is_valid(&self) -> bool {
        let hex_ok = self.color.as_ref().is_none_or(|c| {
            c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|h| h.is_ascii_hexdigit())
        });
        let print_ok = self.print.as_ref().is_none_or(|p| {
            let repeat = |v: f64| (MIN_REPEAT_MM..=MAX_REPEAT_MM).contains(&v);
            repeat(p.width_mm)
                && p.height_mm.is_none_or(repeat)
                && p.angle_deg.is_finite()
                && match &p.source {
                    PrintSource::Builtin(_) => true,
                    PrintSource::Image(path) => image_path_ok(path),
                }
        });
        hex_ok
            && print_ok
            && self.lace.as_ref().is_none_or(Lace::is_valid)
            && self.relief.as_ref().is_none_or(Relief::is_valid)
            && self.measured.as_ref().is_none_or(MeasuredFabric::is_valid)
    }
}
