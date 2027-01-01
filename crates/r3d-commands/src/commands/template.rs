//! Start a garment from a template.

use r3d_core::{AnyId, Around, Bodice, GarmentId, Hoops, Neckline, Transaction};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::{
    DEFAULT_FLOUNCE_RATIO, FLOUNCE_RATIO, FlounceAdd, FlounceKind, GarmentSetLayer, hems, in_range,
    waist_height_cm,
};
use crate::error::{CommandError, Invalid};
use crate::progress::Progress;
use crate::spec::{CommandOutput, CommandSpec, Described};
use crate::templates::{MAX_TIERS, Recipe, Sizes, Template, draft, tiered};

/// Draft a starter garment from body measurements.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TemplateApply {
    /// `t_shirt`, `shirt`, `trousers`, `hoodie`, `joggers`, `jeans`,
    /// `leggings`, `shorts`, `dress`, `straight_skirt`, `a_line_skirt`,
    /// `circle_skirt`, `hoop_skirt`, `tote_bag`,
    /// `sweatshirt`, `bodysuit`, `pyjama`, `pyjama_top`, `pyjama_bottoms`
    /// or `jogging_suit`.
    pub template: Template,
    /// Sizes in cm; any left out come from the avatar (see template.list).
    #[serde(default)]
    pub sizes: Sizes,
    /// The front neckline of a `t_shirt` or a `dress` (see template.list
    /// for the usual depths). Omitted: round, as the template draws it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub neckline: Option<Neckline>,
    /// How a `bustier` is cut. Omitted: with princess seams.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bodice: Option<Bodice>,
    /// A `hoop_skirt`'s hoops. Omitted: four.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hoops: Option<Hoops>,
    /// A `straight_skirt` or an `a_line_skirt` cut in tiers (1 to 4;
    /// default 1, none): the skirt's length is shared between its top and
    /// gathered flounces under it, each the next tier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tiers: Option<u32>,
    /// Each tier's length over the one above (1 to 3; default 1.5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier_ratio: Option<f64>,
}

impl Described for TemplateApply {
    const SUMMARY: &'static str = "Draft a starter garment (t_shirt, shirt, trousers, hoodie, joggers, leggings, jeans, shorts, dress, straight_skirt, a_line_skirt, circle_skirt, hoop_skirt, tote_bag, sweatshirt, and for babies and children bodysuit, pyjama_top, pyjama_bottoms, and the sets pyjama and jogging_suit (joggers and a sweatshirt), which add their bottoms and then their top worn over them as two garments, the given length and ease being the top's; library.list gives their kinds) from sizes in cm, the avatar's measurements filling in any left out; a T-shirt's or a dress's `neckline` may be round, v, square or sweetheart, at the depth given; a bustier's `bodice` chooses its `shaping`, princess seams or a front in one piece with bust darts, and `off_shoulder`, a band around the top of each arm; a hoop_skirt is a cone that `hoops` hold open, worn under the innermost skirt wide enough for it; a straight or A-line skirt may be cut in `tiers`, gathered flounces under a shorter top (see flounce.add), each `tier_ratio` times as long as the one above: its pieces are drawn, sewn, placed around the body and given a fabric, ready to simulate and edit. In a project without panels its garment takes the template's name (the project keeps its own); in a project with pieces the template becomes a garment of its own, worn over the others (see garment.set_layer). Returns the garment if one was added, then the panels, seams and notches.";
}

impl CommandSpec for TemplateApply {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        self.apply_with(tx, &Progress::default())
    }

    /// Graded, the template is drafted in every size (seconds): reported
    /// size by size.
    fn apply_with(
        &self,
        tx: &mut Transaction<'_>,
        progress: &Progress,
    ) -> Result<CommandOutput, CommandError> {
        // A set's parts, each a garment: its top's length and ease are
        // the set's, its bottoms take their own.
        let tiers = self.tiers.unwrap_or(1);
        if !(1..=MAX_TIERS).contains(&tiers) {
            return Err(CommandError::invalid(
                "tiers",
                Invalid::Range(1.0, f64::from(MAX_TIERS)),
            ));
        }
        if (self.tiers.is_some() || self.tier_ratio.is_some()) && !self.template.has_tiers() {
            return Err(CommandError::invalid("tiers", Invalid::NoTiers));
        }
        let ratio = in_range(
            "tier_ratio",
            self.tier_ratio,
            DEFAULT_FLOUNCE_RATIO,
            FLOUNCE_RATIO,
        )?;
        if tiers > 1 {
            return self.apply_tiered(tx, progress, tiers, ratio);
        }
        let mut created = Vec::new();
        let parts = self.template.parts();
        let top = parts.len() - 1;
        for (k, part) in parts.into_iter().enumerate() {
            let sizes = if k == top {
                self.sizes
            } else {
                Sizes {
                    length_cm: None,
                    ease_cm: None,
                    ..self.sizes
                }
            };
            let recipe = Recipe {
                template: part,
                sizes,
                neckline: self.neckline,
                bodice: self.bodice,
                hoops: self.hoops,
            };
            let made = draft(tx, recipe, progress)?;
            if part == Template::HoopSkirt {
                wear_under_a_skirt(tx, &made)?;
            }
            created.extend(made);
        }
        Ok(CommandOutput::created(created))
    }
}

/// A garment around the body that hangs lower than this much of the
/// waist's height is a skirt or a gown, not a top.
const SKIRT_REACHES: f64 = 0.65;
/// Pieces whose bottoms are this close to the lowest are its hem's (mm).
const HEM_MM: f64 = 100.0;

/// Wear the hoop skirt just drafted as `made` under the innermost skirt at
/// least as wide at its hem as the hoops; over a narrower one (a fitted
/// gown under its veils).
fn wear_under_a_skirt(tx: &mut Transaction<'_>, made: &[AnyId]) -> Result<(), CommandError> {
    let p = tx.project();
    let Some(hoops) = made.iter().find_map(|id| match id {
        AnyId::Panel(panel) => p.panel(*panel).map(|panel| panel.garment),
        _ => None,
    }) else {
        return Ok(());
    };
    let widest = p
        .hoops()
        .filter(|(_, h)| {
            let first = h.sides.first().and_then(|s| p.side_panel(s));
            first
                .and_then(|panel| p.panel(panel))
                .map(|panel| panel.garment)
                == Some(hoops)
        })
        .map(|(_, h)| p.hoop_length(h))
        .fold(0.0, f64::max);
    let reaches = waist_height_cm(p)? * SKIRT_REACHES * 10.0;
    let covers = |garment: GarmentId| {
        // Each piece around the body: how low it hangs and how wide it is.
        let pieces: Vec<(f64, f64)> = p
            .panels()
            .iter()
            .filter(|(_, panel)| panel.garment == garment)
            .filter_map(|(id, panel)| {
                let place = panel.placement.filter(|at| at.around == Around::Body)?;
                let b = p.panel_bounding_box(*id)?;
                let size = b.max - b.min;
                Some((place.top_cm * 10.0 - size.y, size.x))
            })
            .collect();
        let low = pieces.iter().map(|(y, _)| *y).fold(f64::MAX, f64::min);
        let hem = pieces.iter().filter(|(y, _)| *y <= low + HEM_MM);
        low < reaches && hem.map(|(_, width)| width).sum::<f64>() >= widest
    };
    let order = p.garments_by_layer();
    let under = order.iter().position(|g| *g != hoops && covers(*g));
    if let Some(layer) = under.and_then(|k| u32::try_from(k).ok()) {
        GarmentSetLayer {
            garment: hoops,
            layer,
        }
        .apply(tx)?;
    }
    Ok(())
}

impl TemplateApply {
    /// A skirt cut in `tiers`: its top, at its share of the length, then
    /// each tier a gathered flounce on the hems of the one above. The
    /// garment remembers the top's length: drafted again or graded, the
    /// top keeps it, as the flounces keep theirs.
    fn apply_tiered(
        &self,
        tx: &mut Transaction<'_>,
        progress: &Progress,
        tiers: u32,
        ratio: f64,
    ) -> Result<CommandOutput, CommandError> {
        let (top_cm, depth_mm) = tiered(tx.project(), self.template, self.sizes, tiers)?;
        let recipe = Recipe {
            template: self.template,
            sizes: Sizes {
                length_cm: Some(top_cm),
                ..self.sizes
            },
            neckline: None,
            bodice: None,
            hoops: None,
        };
        let mut created = draft(tx, recipe, progress)?;
        let mut above: Vec<_> = created
            .iter()
            .filter_map(|id| match id {
                AnyId::Panel(p) => Some(*p),
                _ => None,
            })
            .collect();
        for _ in 1..tiers {
            let sides = hems(tx.project(), &above)
                .into_iter()
                .map(|e| crate::commands::SeamSideSpec {
                    edge: Some(e),
                    ..Default::default()
                })
                .collect();
            let tier = FlounceAdd {
                sides,
                kind: FlounceKind::Straight,
                depth_mm: Some(depth_mm),
                ratio: Some(ratio),
                sweep_deg: None,
                goes: Default::default(),
                cloth: None,
            }
            .apply(tx)?
            .created;
            above = tier
                .iter()
                .filter_map(|id| match id {
                    AnyId::Panel(p) => Some(*p),
                    _ => None,
                })
                .collect();
            created.extend(tier);
        }
        Ok(CommandOutput::created(created))
    }
}
