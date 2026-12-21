//! Images placed on a piece (`docs/specs/66-image-on-a-piece.md`).

use r3d_core::placed::{IMAGE_SIDE_MM, PlacedImage};
use r3d_core::print::image_path_ok;
use r3d_core::{Detail, DetailId, PanelId, Project, Transaction};
use r3d_geom::{DVec2, polygon};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::print::normalized_deg;
use super::{Vec2, get_panel, v};
use crate::error::{CommandError, Invalid, finite};
use crate::spec::{CommandOutput, CommandSpec, Described};

/// An image's width when none is given (mm).
pub const DEFAULT_IMAGE_WIDTH_MM: f64 = 100.0;

pub(crate) fn get_image(p: &Project, id: DetailId) -> Result<PlacedImage, CommandError> {
    match p.details().get(&id) {
        Some(Detail::Image(i)) => Ok(i.clone()),
        Some(_) => Err(CommandError::invalid("image", Invalid::OtherKind)),
        None => Err(CommandError::not_found(id)),
    }
}

/// `i` checked: its file's path, its size, its place on its piece.
fn checked(p: &Project, i: PlacedImage) -> Result<PlacedImage, CommandError> {
    if !image_path_ok(&i.file) {
        return Err(CommandError::invalid("file", Invalid::Format));
    }
    let (lo, hi) = IMAGE_SIDE_MM;
    let sides = [("width_mm", Some(i.width_mm)), ("height_mm", i.height_mm)];
    for (field, side) in sides {
        let Some(side) = side else { continue };
        finite(field, &[side])?;
        if !(lo..=hi).contains(&side) {
            return Err(CommandError::invalid(field, Invalid::Range(lo, hi)));
        }
    }
    let outline = p
        .panel_outline(i.panel)
        .ok_or_else(|| CommandError::not_found(i.panel))?;
    if !i.touches(&outline) {
        return Err(CommandError::invalid("at", Invalid::Apart));
    }
    Ok(PlacedImage {
        angle_deg: normalized_deg(i.angle_deg),
        ..i
    })
}

/// Place an image on a piece.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImageAdd {
    pub panel: PanelId,
    /// A PNG or JPEG file in the project folder (relative, forward
    /// slashes), e.g. `textures/logo.png`.
    pub file: String,
    /// Where its middle goes (mm, on the board). Omitted: the middle of
    /// the piece.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Vec2>,
    /// Its width (1–5000 mm). Omitted: 100.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_mm: Option<f64>,
    /// Its height (1–5000 mm). Omitted: the image's proportions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_mm: Option<f64>,
    /// Its turn (degrees, counter-clockwise); 0: upright on the board.
    #[serde(default)]
    pub angle_deg: f64,
}

impl Described for ImageAdd {
    const SUMMARY: &'static str = "Place an image (a logo, a motif) on one piece, over its cloth's colour and print: a PNG or JPEG `file` in the project folder (`r3d texture` copies one in), its middle `at` a point of the board (default: the piece's middle), `width_mm` wide (default 100), as high as its proportions say unless `height_mm` is given, turned by `angle_deg`. A PNG's transparent parts show the cloth; what goes past the piece's edge is cut off. It shows on the outside in the 3D view and photos, on the board and in the 3D exports, and does not change how the cloth drapes. The last one added is on top. Returns the image (a detail).";
}

impl CommandSpec for ImageAdd {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        get_panel(tx.project(), self.panel)?;
        finite("angle_deg", &[self.angle_deg])?;
        let at = match self.at {
            Some(at) => {
                finite("at", &at)?;
                v(at)
            }
            None => tx
                .project()
                .panel_outline(self.panel)
                .as_deref()
                .and_then(polygon::bounding_box)
                .map_or(DVec2::ZERO, |b| (b.min + b.max) / 2.0),
        };
        let image = checked(
            tx.project(),
            PlacedImage {
                panel: self.panel,
                file: self.file.clone(),
                at,
                width_mm: self.width_mm.unwrap_or(DEFAULT_IMAGE_WIDTH_MM),
                height_mm: self.height_mm,
                angle_deg: self.angle_deg,
            },
        )?;
        let id = tx.new_detail_id();
        tx.put_detail(id, Detail::Image(image));
        Ok(CommandOutput {
            created: vec![id.into()],
        })
    }
}

/// Move, resize or turn a placed image, or change its file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImageSet {
    pub image: DetailId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// Where its middle goes (mm, on the board).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Vec2>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_mm: Option<f64>,
    /// 0: the image's proportions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle_deg: Option<f64>,
}

impl Described for ImageSet {
    const SUMMARY: &'static str = "Change an image placed on a piece: its `file`, where its middle is (`at`), its `width_mm`, its `height_mm` (0: the image's proportions), its turn `angle_deg`; what is omitted stays. Refused when the image would no longer touch its piece.";
}

impl CommandSpec for ImageSet {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let i = get_image(tx.project(), self.image)?;
        if let Some(at) = self.at {
            finite("at", &at)?;
        }
        if let Some(angle) = self.angle_deg {
            finite("angle_deg", &[angle])?;
        }
        let image = checked(
            tx.project(),
            PlacedImage {
                file: self.file.clone().unwrap_or(i.file),
                at: self.at.map_or(i.at, v),
                width_mm: self.width_mm.unwrap_or(i.width_mm),
                height_mm: match self.height_mm {
                    Some(0.0) => None,
                    Some(h) => Some(h),
                    None => i.height_mm,
                },
                angle_deg: self.angle_deg.unwrap_or(i.angle_deg),
                panel: i.panel,
            },
        )?;
        tx.put_detail(self.image, Detail::Image(image));
        Ok(CommandOutput::default())
    }

    fn merge_key(&self) -> Option<String> {
        Some(format!("image.set:{}", self.image))
    }
}

/// Take an image off its piece.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImageRemove {
    pub image: DetailId,
}

impl Described for ImageRemove {
    const SUMMARY: &'static str =
        "Take an image off its piece. Its file stays in the project folder.";
}

impl CommandSpec for ImageRemove {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        get_image(tx.project(), self.image)?;
        tx.remove_detail(self.image);
        Ok(CommandOutput::default())
    }
}

/// The images of `panel`, from the bottom one to the top one.
pub(crate) fn images_of(p: &Project, panel: PanelId) -> Vec<(DetailId, PlacedImage)> {
    p.placed_images()
        .filter(|(_, i)| i.panel == panel)
        .map(|(id, i)| (id, i.clone()))
        .collect()
}

/// A piece was cut in two, `kept` still `from`'s outline and `gone` the
/// new piece `to`'s: each has the images that touch it, a copy when both
/// do.
pub(crate) fn share_images(
    tx: &mut Transaction<'_>,
    (from, kept): (PanelId, &[DVec2]),
    (to, gone): (PanelId, &[DVec2]),
) {
    for (id, image) in images_of(tx.project(), from) {
        if !image.touches(gone) {
            continue;
        }
        let id = if image.touches(kept) {
            tx.new_detail_id()
        } else {
            id
        };
        tx.put_detail(id, Detail::Image(PlacedImage { panel: to, ..image }));
    }
}
