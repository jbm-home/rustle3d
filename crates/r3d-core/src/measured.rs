//! A fabric measured by the user on a sample (spec 49): the readings of
//! simple workshop tests, and the drape parameters fitted from them.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A rectangle of the fabric, weighed.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Weighed {
    pub length_mm: f64,
    pub width_mm: f64,
    pub mass_g: f64,
}

/// One load hung on a strip, and the length between its marks under it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Load {
    pub mass_g: f64,
    pub length_mm: f64,
}

/// A strip hung from its top with loads at its bottom: its width, the
/// length between its two marks with no load, then under each load.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StripTest {
    pub width_mm: f64,
    pub length_mm: f64,
    pub loads: Vec<Load>,
}

/// A strip pushed over a table's edge: how far it overhangs, and how far
/// its tip hangs below the table top.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Cantilever {
    pub overhang_mm: f64,
    pub drop_mm: f64,
}

/// The readings; each test is optional.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FabricMeasurements {
    /// A weighed rectangle: the fabric's weight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weighed: Option<Weighed>,
    /// Thickness of one layer (mm).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thickness_mm: Option<f64>,
    /// A strip cut along the grainline.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stretch_warp: Option<StripTest>,
    /// A strip cut across the grainline.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stretch_weft: Option<StripTest>,
    /// A strip cut at 45° to the grainline.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stretch_bias: Option<StripTest>,
    /// A strip cut along the grainline, over a table's edge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bend_warp: Option<Cantilever>,
    /// A strip cut across the grainline, over a table's edge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bend_weft: Option<Cantilever>,
    /// The angle of a board where the fabric starts to slide (°).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slide_angle_deg: Option<f64>,
}

impl FabricMeasurements {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Every number finite and positive (a drop or a load's stretch may
    /// be zero).
    pub fn is_valid(&self) -> bool {
        let pos = |v: f64| v.is_finite() && v > 0.0;
        let strip = |s: &StripTest| {
            pos(s.width_mm)
                && pos(s.length_mm)
                && s.loads.iter().all(|l| pos(l.mass_g) && pos(l.length_mm))
        };
        self.weighed
            .is_none_or(|w| pos(w.length_mm) && pos(w.width_mm) && pos(w.mass_g))
            && self.thickness_mm.is_none_or(pos)
            && [&self.stretch_warp, &self.stretch_weft, &self.stretch_bias]
                .into_iter()
                .all(|s| s.as_ref().is_none_or(strip))
            && [self.bend_warp, self.bend_weft]
                .into_iter()
                .all(|c| c.is_none_or(|c| pos(c.overhang_mm) && c.drop_mm.is_finite()))
            && self.slide_angle_deg.is_none_or(pos)
    }
}

/// The drape parameters fitted from the readings; a value not measured
/// is none and stays the fabric preset's. The weight is not here: it
/// becomes the garment's own (`FabricDetails::weight_gsm`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FabricFit {
    /// Collision thickness (mm).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thickness_mm: Option<f64>,
    /// In-plane stiffness along the warp (N/m).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stretch_warp_n_m: Option<f64>,
    /// In-plane stiffness along the weft (N/m).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stretch_weft_n_m: Option<f64>,
    /// In-plane shear stiffness (N/m).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shear_n_m: Option<f64>,
    /// Bending rigidity (µN·m).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bending_un_m: Option<f64>,
    /// Coulomb friction against the body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub friction: Option<f64>,
}

impl FabricFit {
    pub fn is_valid(&self) -> bool {
        [
            self.thickness_mm,
            self.stretch_warp_n_m,
            self.stretch_weft_n_m,
            self.shear_n_m,
            self.bending_un_m,
        ]
        .into_iter()
        .all(|v| v.is_none_or(|v| v.is_finite() && v > 0.0))
            && self.friction.is_none_or(|f| f.is_finite() && f >= 0.0)
    }
}

/// A garment's measured fabric: what was read, and what was fitted.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeasuredFabric {
    pub measurements: FabricMeasurements,
    pub fit: FabricFit,
}

impl MeasuredFabric {
    pub fn is_valid(&self) -> bool {
        self.measurements.is_valid() && self.fit.is_valid()
    }
}
