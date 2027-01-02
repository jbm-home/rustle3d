//! A garment's print and how each piece places it (spec 25); its
//! fabric's relief (spec 40).

use glam::DVec2;
use r3d_core::print::{MAX_REPEAT_MM, MIN_REPEAT_MM, PrintPlacement, image_path_ok};
use r3d_core::relief::{self, Relief, ReliefSource};
use r3d_core::{Cloth, ClothId, Fabric, GarmentId, PanelId, Print, PrintSource, Transaction};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::Vec2;
use super::cloth::{change_cloth, cloth_key};
use crate::error::{CommandError, Invalid, finite};
use crate::spec::{CommandOutput, CommandSpec, Described};

/// An angle in (−180, 180].
pub(crate) fn normalized_deg(a: f64) -> f64 {
    let a = a.rem_euclid(360.0);
    if a > 180.0 { a - 360.0 } else { a }
}

/// Put a print on the garment's fabric.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GarmentSetPrint {
    /// Defaults to the project's garment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub garment: Option<GarmentId>,
    /// One of its contrast cloths (garment.add_cloth); omitted: its main
    /// cloth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloth: Option<ClothId>,
    /// `{"builtin": "stripes" | "gingham" | "dots" | "twill"}`, or
    /// `{"image": "textures/name.png"}`: a PNG or JPEG file in the project
    /// folder (relative, forward slashes).
    pub print: PrintSource,
    /// Width of one repeat across the grain (mm, 1–5000); omitted: the
    /// built-in's usual repeat (20 mm stripes, 12 mm gingham, 16 mm dots,
    /// 4 mm twill), 100 mm for an image.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_mm: Option<f64>,
    /// Height of one repeat along the grain (mm, 1–5000); omitted: the
    /// image's proportions (square for built-ins).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_mm: Option<f64>,
    /// The print turned from the grainline (degrees, counter-clockwise);
    /// 0: the image's top along the grain.
    #[serde(default)]
    pub angle_deg: f64,
}

/// Repeat of an image when none is given (mm).
pub(super) const IMAGE_REPEAT_MM: f64 = 100.0;

impl Described for GarmentSetPrint {
    const SUMMARY: &'static str = "Put a print on the garment's fabric: a built-in one (stripes, gingham, dots, twill, drawn in the garment's colour) or a PNG/JPEG image in the project folder (`r3d texture` copies one in). The print lies along each piece's grainline at its real size (`width_mm` × `height_mm` per repeat), turned by `angle_deg`; it shows in the 3D view, photos, the board and the glTF/OBJ exports. Replaces the previous print. Refused on a lace (`invalid.is_lace`), which shows its motif instead: garment.set_lace.";
}

impl CommandSpec for GarmentSetPrint {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let repeat = |field: &'static str, v: f64| {
            finite(field, &[v])?;
            if !(MIN_REPEAT_MM..=MAX_REPEAT_MM).contains(&v) {
                return Err(CommandError::invalid(
                    field,
                    Invalid::Range(MIN_REPEAT_MM, MAX_REPEAT_MM),
                ));
            }
            Ok(v)
        };
        let width_mm = match (self.width_mm, &self.print) {
            (Some(w), _) => repeat("width_mm", w)?,
            (None, PrintSource::Builtin(b)) => b.default_repeat_mm(),
            (None, PrintSource::Image(_)) => IMAGE_REPEAT_MM,
        };
        let height_mm = self.height_mm.map(|h| repeat("height_mm", h)).transpose()?;
        finite("angle_deg", &[self.angle_deg])?;
        if let PrintSource::Image(path) = &self.print
            && !image_path_ok(path)
        {
            return Err(CommandError::invalid("print", Invalid::Format));
        }
        change_cloth(tx, self.garment, self.cloth, |c| {
            if c.fabric == Fabric::Lace {
                return Err(CommandError::invalid("cloth", Invalid::IsLace));
            }
            Ok(Cloth {
                print: Some(Print {
                    source: self.print.clone(),
                    width_mm,
                    height_mm,
                    angle_deg: normalized_deg(self.angle_deg),
                }),
                ..c
            })
        })
    }

    fn merge_key(&self) -> Option<String> {
        Some(cloth_key("garment.set_print", self.garment, self.cloth))
    }
}

/// Take the print off the garment's fabric.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GarmentRemovePrint {
    /// Defaults to the project's garment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub garment: Option<GarmentId>,
    /// One of its contrast cloths (garment.add_cloth); omitted: its main
    /// cloth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloth: Option<ClothId>,
}

impl Described for GarmentRemovePrint {
    const SUMMARY: &'static str = "Take the print off the garment: back to its plain colour. The image file, if any, stays in the project folder.";
}

impl CommandSpec for GarmentRemovePrint {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        change_cloth(tx, self.garment, self.cloth, |c| {
            Ok(Cloth { print: None, ..c })
        })
    }
}

/// Give the garment's fabric a relief of its own (spec 40).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GarmentSetRelief {
    /// Defaults to the project's garment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub garment: Option<GarmentId>,
    /// One of its contrast cloths (garment.add_cloth); omitted: its main
    /// cloth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloth: Option<ClothId>,
    /// `{"weave": "plain" | "twill" | "satin" | "knit" | "corduroy" |
    /// "fine_grain" | "pebbled"}` (the last two a leather's), or
    /// `{"images": {"normal": "textures/n.png", "roughness": "textures/r.png"}}` (at
    /// least one): PNG or JPEG files in the project folder, the normal
    /// map in glTF's convention (green toward the image's top), the
    /// roughness in the green channel.
    pub relief: ReliefSource,
    /// Width of one repeat across the grain (mm, 0.1–5000); omitted: the
    /// weave's usual one (plain 0.7, twill 1.8, satin 0.75, knit 0.7,
    /// corduroy 2.5, fine_grain 12, pebbled 24).
    /// Required for images.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_mm: Option<f64>,
    /// Height of one repeat along the grain (mm, 0.1–5000); omitted: the
    /// image's proportions, or the weave's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_mm: Option<f64>,
    /// 0 (smooth) to 2; default 1, as drawn.
    #[serde(default = "one")]
    pub strength: f64,
}

fn one() -> f64 {
    1.0
}

impl Described for GarmentSetRelief {
    const SUMMARY: &'static str = "Give the garment's fabric a relief of its own: a built-in weave (plain, twill, satin, knit, corduroy, or the grain of a leather: fine_grain, pebbled; drawn at real size) or the user's normal and/or roughness maps (PNG/JPEG in the project folder; `r3d texture` copies one in). The relief lies along each piece's grainline (`width_mm` × `height_mm` per repeat) and bends the light in the 3D view, photos and the glTF export; `strength` 0 makes the fabric smooth. Without one, a garment shows its fabric's own weave (garment.remove_relief goes back to it).";
}

impl CommandSpec for GarmentSetRelief {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let repeat = |field: &'static str, v: f64| {
            finite(field, &[v])?;
            if !(relief::MIN_REPEAT_MM..=relief::MAX_REPEAT_MM).contains(&v) {
                return Err(CommandError::invalid(
                    field,
                    Invalid::Range(relief::MIN_REPEAT_MM, relief::MAX_REPEAT_MM),
                ));
            }
            Ok(v)
        };
        let width_mm = match (self.width_mm, &self.relief) {
            (Some(w), _) => repeat("width_mm", w)?,
            (None, ReliefSource::Weave(w)) => w.default_repeat_mm().x,
            (None, ReliefSource::Images(_)) => {
                return Err(CommandError::invalid("width_mm", Invalid::Empty));
            }
        };
        let height_mm = self.height_mm.map(|h| repeat("height_mm", h)).transpose()?;
        finite("strength", &[self.strength])?;
        if !(0.0..=relief::MAX_STRENGTH).contains(&self.strength) {
            return Err(CommandError::invalid(
                "strength",
                Invalid::Range(0.0, relief::MAX_STRENGTH),
            ));
        }
        if let ReliefSource::Images(images) = &self.relief {
            if images.paths().next().is_none() {
                return Err(CommandError::invalid("relief", Invalid::Empty));
            }
            if !images.paths().all(|p| image_path_ok(p)) {
                return Err(CommandError::invalid("relief", Invalid::Format));
            }
        }
        change_cloth(tx, self.garment, self.cloth, |c| {
            Ok(Cloth {
                relief: Some(Relief {
                    source: self.relief.clone(),
                    width_mm,
                    height_mm,
                    strength: self.strength,
                }),
                ..c
            })
        })
    }

    fn merge_key(&self) -> Option<String> {
        Some(cloth_key("garment.set_relief", self.garment, self.cloth))
    }
}

/// Back to the fabric's own relief.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GarmentRemoveRelief {
    /// Defaults to the project's garment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub garment: Option<GarmentId>,
    /// One of its contrast cloths (garment.add_cloth); omitted: its main
    /// cloth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloth: Option<ClothId>,
}

impl Described for GarmentRemoveRelief {
    const SUMMARY: &'static str = "Take the garment's own relief off: it shows its fabric's usual weave again (cotton, linen, viscose, tulle, stiff_net, organza, taffeta, chiffon, crepe and lace plain; denim, wool and gabardine twill; silk, satin and brocade satin; jersey, sweatshirting and stretch_knit knit; corduroy its ribs; velvet almost smooth; lambskin, suede and imitation_leather fine_grain; cowhide pebbled; patent smooth). Image files stay in the project folder.";
}

impl CommandSpec for GarmentRemoveRelief {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        change_cloth(tx, self.garment, self.cloth, |c| {
            Ok(Cloth { relief: None, ..c })
        })
    }
}

/// Shift and turn the garment's print on one piece.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PanelSetPrintPlacement {
    pub panel: PanelId,
    /// The print moved on the piece (mm, board axes); default none.
    #[serde(default)]
    pub offset_mm: Vec2,
    /// The print turned on the piece (degrees, counter-clockwise),
    /// added to the garment's angle; default 0.
    #[serde(default)]
    pub angle_deg: f64,
}

impl Described for PanelSetPrintPlacement {
    const SUMMARY: &'static str = "Shift (mm) and turn (degrees) the garment's print on one piece, e.g. to centre a motif on a front or match stripes across a seam. Zero for both lays the print as on every other piece. panel.match_print finds the shift by itself, and this one waits while a piece is matched.";
}

impl CommandSpec for PanelSetPrintPlacement {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        finite("offset_mm", &self.offset_mm)?;
        finite("angle_deg", &[self.angle_deg])?;
        let mut panel = tx
            .project()
            .panel(self.panel)
            .cloned()
            .ok_or_else(|| CommandError::not_found(self.panel))?;
        let print = PrintPlacement {
            offset_mm: DVec2::from_array(self.offset_mm),
            angle_deg: normalized_deg(self.angle_deg),
            ..panel.print
        };
        if panel.print != print {
            panel.print = print;
            tx.put_panel(self.panel, panel);
        }
        Ok(CommandOutput::default())
    }

    fn merge_key(&self) -> Option<String> {
        Some(format!("panel.set_print_placement:{}", self.panel))
    }
}

#[cfg(test)]
mod tests {
    use super::normalized_deg;

    #[test]
    fn angles_are_kept_in_a_half_turn_each_way() {
        assert_eq!(normalized_deg(190.0), -170.0);
        assert_eq!(normalized_deg(-180.0), 180.0);
        assert_eq!(normalized_deg(45.0), 45.0);
    }
}
