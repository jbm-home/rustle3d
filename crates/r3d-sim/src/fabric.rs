//! Fabric parameters and presets (docs/physics.md §3).

use serde::{Deserialize, Serialize};

/// Physical parameters of a fabric, in SI units.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FabricParams {
    /// Areal density (kg/m²).
    pub density: f32,
    /// Collision thickness (m).
    pub thickness: f32,
    /// In-plane stiffness along the warp (N/m).
    pub stretch_warp: f32,
    /// In-plane stiffness along the weft (N/m).
    pub stretch_weft: f32,
    /// In-plane shear stiffness (N/m).
    pub shear: f32,
    /// Bending rigidity (N·m).
    pub bending: f32,
    /// Coulomb friction against the body (0–1).
    pub friction: f32,
    /// Velocity damping per second (0–1).
    pub damping: f32,
}

/// Topstitched cloth bends this much harder: the thread and the seam
/// allowance under it (docs/physics.md, "Composite cloth").
pub const TOPSTITCH_BENDING: f32 = 1.5;

impl FabricParams {
    /// The cloth under topstitching.
    pub fn topstitched(self) -> Self {
        Self {
            bending: self.bending * TOPSTITCH_BENDING,
            ..self
        }
    }
}

/// How an interfacing is made (docs/physics.md, "Composite cloth").
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InterfacingMake {
    Woven,
    NonWoven,
    Knit,
}

/// How heavy an interfacing is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InterfacingWeight {
    Light,
    Medium,
    Heavy,
}

/// Fused layers bend about a shared neutral axis: their rigidity is this
/// many times the sum of theirs (a plate's t³ law gives 4 for two equal
/// layers; our estimate, to calibrate).
pub const FUSED_BENDING: f32 = 3.0;

/// An interfacing on its own: weight, thickness, stretch (warp, weft),
/// shear and bending, in SI units. Estimates from general textile
/// knowledge (docs/physics.md, "Composite cloth").
pub fn interfacing(make: InterfacingMake, weight: InterfacingWeight) -> FabricParams {
    // (g/m², mm, stretch N/m, woven shear N/m, non-woven shear N/m, µN·m)
    let (gsm, mm, stretch, woven_shear, felt_shear, bend) = match weight {
        InterfacingWeight::Light => (25.0, 0.15, 3000.0, 20.0, 100.0, 10.0),
        InterfacingWeight::Medium => (45.0, 0.25, 5000.0, 40.0, 200.0, 40.0),
        InterfacingWeight::Heavy => (80.0, 0.40, 8000.0, 80.0, 400.0, 150.0),
    };
    let (weft, shear) = match make {
        InterfacingMake::Woven => (stretch, woven_shear),
        InterfacingMake::NonWoven => (stretch, felt_shear),
        InterfacingMake::Knit => (stretch / 20.0, woven_shear / 4.0),
    };
    FabricParams {
        density: gsm / 1000.0,
        thickness: mm / 1000.0,
        stretch_warp: stretch,
        stretch_weft: weft,
        shear,
        bending: bend * 1e-6,
        friction: 0.0,
        damping: 0.0,
    }
}

impl FabricParams {
    /// The cloth with `layer` fused to it: weights, thicknesses and
    /// in-plane stiffnesses add; bending is [`FUSED_BENDING`] times the
    /// sum. Friction and damping stay the cloth's.
    pub fn fused(self, layer: FabricParams) -> Self {
        Self {
            density: self.density + layer.density,
            thickness: self.thickness + layer.thickness,
            stretch_warp: self.stretch_warp + layer.stretch_warp,
            stretch_weft: self.stretch_weft + layer.stretch_weft,
            shear: self.shear + layer.shear,
            bending: FUSED_BENDING * (self.bending + layer.bending),
            ..self
        }
    }
}

/// A quilting's padding bends this much per square millimetre of its
/// loft (N·m): with 8 mm on cotton, a bending length of about 7 cm (our
/// estimate, docs/physics.md "Composite cloth").
pub const PADDING_BENDING_PER_MM2: f32 = 15e-6;

/// The share of its loft a padding keeps where something touches it (our
/// estimate): wadding gives way under a body or another garment, and the
/// views draw the loft on top of the cloth. Hard at its full loft, an 8 mm
/// quilted knee held a snug gaiter 2 cm off the leg: the two shook until
/// the gaiter collapsed and pulled the knee into a ball (1 147 332
/// crossings; docs/physics.md, "Composite cloth").
pub const PADDING_PRESSED: f32 = 0.25;

impl FabricParams {
    /// The cloth quilted over a padding `loft_mm` thick weighing
    /// `padding_gsm`, with a lining like itself: one layer standing for
    /// the three.
    pub fn quilted(self, loft_mm: f32, padding_gsm: f32) -> Self {
        Self {
            density: 2.0 * self.density + padding_gsm / 1000.0,
            thickness: self.thickness + PADDING_PRESSED * loft_mm / 1000.0,
            stretch_warp: 2.0 * self.stretch_warp,
            stretch_weft: 2.0 * self.stretch_weft,
            shear: 2.0 * self.shear,
            bending: 2.0 * self.bending + PADDING_BENDING_PER_MM2 * loft_mm * loft_mm,
            ..self
        }
    }

    /// Bending along a quilting's stitched lines: the shell and the
    /// lining only.
    pub fn quilted_crease(self) -> f32 {
        2.0 * self.bending
    }
}

/// The built-in fabrics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FabricPreset {
    Cotton,
    Denim,
    Jersey,
    Silk,
    Wool,
    Tulle,
    #[serde(rename = "stiff_net")]
    StiffNet,
    Organza,
    Satin,
    Taffeta,
    Brocade,
    Linen,
    Viscose,
    Gabardine,
    Sweatshirting,
    #[serde(rename = "stretch_knit")]
    StretchKnit,
    Chiffon,
    Crepe,
    Corduroy,
    Velvet,
    Lace,
    Lambskin,
    Cowhide,
    Suede,
    #[serde(rename = "imitation_leather")]
    ImitationLeather,
    Patent,
}

impl FabricPreset {
    pub const ALL: [FabricPreset; 26] = [
        FabricPreset::Cotton,
        FabricPreset::Denim,
        FabricPreset::Jersey,
        FabricPreset::Silk,
        FabricPreset::Wool,
        FabricPreset::Tulle,
        FabricPreset::StiffNet,
        FabricPreset::Organza,
        FabricPreset::Satin,
        FabricPreset::Taffeta,
        FabricPreset::Brocade,
        FabricPreset::Linen,
        FabricPreset::Viscose,
        FabricPreset::Gabardine,
        FabricPreset::Sweatshirting,
        FabricPreset::StretchKnit,
        FabricPreset::Chiffon,
        FabricPreset::Crepe,
        FabricPreset::Corduroy,
        FabricPreset::Velvet,
        FabricPreset::Lace,
        FabricPreset::Lambskin,
        FabricPreset::Cowhide,
        FabricPreset::Suede,
        FabricPreset::ImitationLeather,
        FabricPreset::Patent,
    ];

    /// Initial estimates from general textile knowledge (fabric weights,
    /// typical bending and shear rigidities); to be calibrated
    /// (docs/physics.md §3). Shear is an order below tension, as in
    /// wovens: stiffer shear kept the triangles from bending smoothly and
    /// the cloth set in crumples.
    pub fn params(self) -> FabricParams {
        // (g/m², mm, warp N/m, weft N/m, shear N/m, bending µN·m, friction)
        let (gsm, mm, warp, weft, shear, bend, friction) = match self {
            FabricPreset::Cotton => (120.0, 0.30, 8000.0, 6000.0, 40.0, 30.0, 0.40),
            FabricPreset::Denim => (400.0, 0.80, 20000.0, 15000.0, 150.0, 60.0, 0.50),
            FabricPreset::Jersey => (180.0, 0.60, 300.0, 150.0, 10.0, 4.0, 0.50),
            FabricPreset::Silk => (80.0, 0.15, 5000.0, 4000.0, 15.0, 1.5, 0.25),
            FabricPreset::Wool => (260.0, 0.60, 10000.0, 8000.0, 60.0, 20.0, 0.45),
            // A net: light, it gives between its knots, and stands out
            // for its weight (a bending length of about 3.5 cm).
            FabricPreset::Tulle => (25.0, 0.25, 3000.0, 2500.0, 20.0, 10.0, 0.30),
            // A petticoat's net: coarse and sized, it stands by itself (a
            // bending length of about 7 cm, our estimate).
            FabricPreset::StiffNet => (30.0, 0.30, 3000.0, 2500.0, 20.0, 100.0, 0.30),
            // Crisp: the bending length of a light canvas (about 4 cm) at
            // a third of a cotton's weight.
            FabricPreset::Organza => (40.0, 0.15, 5000.0, 4000.0, 25.0, 25.0, 0.30),
            // A dress satin: fluid, with more body than silk (a bending
            // length of about 2.1 cm).
            FabricPreset::Satin => (130.0, 0.25, 7000.0, 5500.0, 20.0, 12.0, 0.25),
            // Papery: it stands in folds (about 3.2 cm) and shears little,
            // its threads packed tight.
            FabricPreset::Taffeta => (90.0, 0.15, 8000.0, 6500.0, 45.0, 30.0, 0.30),
            // Thick and stiff under its own weight (about 3.2 cm).
            FabricPreset::Brocade => (280.0, 0.60, 14000.0, 11000.0, 90.0, 90.0, 0.40),
            // A dry hand, it creases and stands off the body (about 3 cm).
            FabricPreset::Linen => (170.0, 0.35, 9000.0, 7500.0, 35.0, 45.0, 0.40),
            // Limp and flowing (about 1.5 cm).
            FabricPreset::Viscose => (120.0, 0.25, 5000.0, 3500.0, 12.0, 4.0, 0.30),
            // A dense cotton twill, between poplin and denim.
            FabricPreset::Gabardine => (240.0, 0.45, 14000.0, 10000.0, 80.0, 42.0, 0.45),
            // A thick knit brushed inside: half as stretchy as a jersey.
            FabricPreset::Sweatshirting => (300.0, 1.00, 600.0, 350.0, 25.0, 17.0, 0.50),
            // A knit with elastane: it gives the most, both ways.
            FabricPreset::StretchKnit => (230.0, 0.60, 180.0, 140.0, 10.0, 4.0, 0.50),
            // Sheer as organza, but limp (about 1.3 cm).
            FabricPreset::Chiffon => (40.0, 0.12, 3500.0, 3000.0, 8.0, 0.9, 0.25),
            // Heavier than viscose, as limp, its twisted yarns giving a little.
            FabricPreset::Crepe => (160.0, 0.40, 4500.0, 3500.0, 14.0, 5.0, 0.35),
            // A cotton as heavy as a light denim, its ribs along the warp.
            FabricPreset::Corduroy => (300.0, 0.90, 14000.0, 10000.0, 100.0, 46.0, 0.50),
            // A pile on a soft ground (about 1.7 cm).
            FabricPreset::Velvet => (260.0, 0.90, 8000.0, 6000.0, 35.0, 13.0, 0.45),
            // Motifs on a net: it gives as the net does, and falls softly
            // under their weight (about 2 cm).
            FabricPreset::Lace => (90.0, 0.45, 2500.0, 2000.0, 15.0, 8.0, 0.35),
            // Leathers stretch alike both ways: a hide has no threads.
            // Goat nappa, 0.6 mm thick, pulls at 9 N/mm and bends at
            // 110 µN·m; a sheep's is markedly softer (Phebe et al.),
            // yet hangs less freely than suede (docs/physics.md §3).
            FabricPreset::Lambskin => (330.0, 0.65, 7000.0, 7000.0, 120.0, 35.0, 0.45),
            // The goat's nappa twice as thick pulls twice as hard; it would
            // bend eight times as hard, a softened garment hide less.
            FabricPreset::Cowhide => (800.0, 1.20, 18000.0, 18000.0, 300.0, 500.0, 0.50),
            // Goat suede: weight, thickness and bending length (2.1 cm)
            // measured by Krishnaraj et al. (docs/physics.md §3).
            FabricPreset::Suede => (300.0, 0.61, 7000.0, 7000.0, 120.0, 27.0, 0.50),
            // A film on a knit, which gives a little.
            FabricPreset::ImitationLeather => (380.0, 0.80, 1800.0, 1100.0, 50.0, 45.0, 0.45),
            // A thick film on a weave.
            FabricPreset::Patent => (450.0, 1.00, 10000.0, 9000.0, 150.0, 160.0, 0.50),
        };
        FabricParams {
            density: gsm / 1000.0,
            thickness: mm / 1000.0,
            stretch_warp: warp,
            stretch_weft: weft,
            shear,
            bending: bend * 1e-6,
            friction,
            // The yarns' friction; the air's drag is apart (`air_drag`).
            damping: 0.1,
        }
    }
}
