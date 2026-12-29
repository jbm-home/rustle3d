//! A lace's motif (`docs/specs/84-lace.md`).

use r3d_core::print::{MAX_REPEAT_MM, MIN_REPEAT_MM, image_path_ok};
use r3d_core::{Cloth, ClothId, Fabric, GarmentId, Lace, LaceSource, Transaction};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::cloth::{change_cloth, cloth_key};
use crate::error::{CommandError, Invalid, finite};
use crate::spec::{CommandOutput, CommandSpec, Described};

/// Choose the motif of a cloth made of lace.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GarmentSetLace {
    /// Defaults to the project's garment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub garment: Option<GarmentId>,
    /// One of its contrast cloths (garment.add_cloth); omitted: its main
    /// cloth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloth: Option<ClothId>,
    /// `{"builtin": "floral"}`, or `{"image": "textures/name.png"}`: a PNG
    /// or JPEG file in the project folder (relative, forward slashes), open
    /// where it is transparent; without any transparency, the threads are
    /// its white and the openings its black.
    pub motif: LaceSource,
    /// Width of one repeat across the grain (mm, 1–5000); omitted: 48 mm
    /// for the built-in one, 100 mm for an image.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_mm: Option<f64>,
    /// Height of one repeat along the grain (mm, 1–5000); omitted: the
    /// image's proportions (square for the built-in one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_mm: Option<f64>,
}

impl Described for GarmentSetLace {
    const SUMMARY: &'static str = "Choose the motif of a cloth made of lace (garment.set_fabric `lace` first; else `invalid.not_lace`): the built-in flowers over a net, which it shows until told otherwise, or a PNG/JPEG image in the project folder (`r3d texture` copies one in). The motif says where the lace is open: the skin or the lining shows there, in the 3D view, photos and exports. It takes the cloth's colour (garment.set_color), lies along each piece's grainline at its real size, and runs on across seams as a print does (panel.match_print, garment.match_prints, panel.set_print_placement).";
}

impl CommandSpec for GarmentSetLace {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let width_mm = match (self.width_mm, &self.motif) {
            (Some(w), _) => w,
            (None, LaceSource::Builtin(m)) => m.default_repeat_mm(),
            (None, LaceSource::Image(_)) => super::print::IMAGE_REPEAT_MM,
        };
        for (field, value) in [("width_mm", Some(width_mm)), ("height_mm", self.height_mm)] {
            let Some(v) = value else { continue };
            finite(field, &[v])?;
            if !(MIN_REPEAT_MM..=MAX_REPEAT_MM).contains(&v) {
                return Err(CommandError::invalid(
                    field,
                    Invalid::Range(MIN_REPEAT_MM, MAX_REPEAT_MM),
                ));
            }
        }
        if let LaceSource::Image(path) = &self.motif
            && !image_path_ok(path)
        {
            return Err(CommandError::invalid("motif", Invalid::Format));
        }
        change_cloth(tx, self.garment, self.cloth, |c| {
            if c.fabric != Fabric::Lace {
                return Err(CommandError::invalid("cloth", Invalid::NotLace));
            }
            Ok(Cloth {
                lace: Some(Lace {
                    source: self.motif.clone(),
                    width_mm,
                    height_mm: self.height_mm,
                }),
                ..c
            })
        })
    }

    fn merge_key(&self) -> Option<String> {
        Some(cloth_key("garment.set_lace", self.garment, self.cloth))
    }
}
