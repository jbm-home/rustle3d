//! Start a garment from a template.

use r3d_core::{AnyId, Bodice, ClothId, Fabric, GarmentId, Hoops, Neckline, Transaction};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::{
    FLOUNCE_RATIO, FlounceAdd, FlounceKind, GarmentAddCloth, GarmentSetLayer, hems, in_range,
    waist_height_cm,
};
use crate::error::{CommandError, Invalid};
use crate::progress::Progress;
use crate::spec::{CommandOutput, CommandSpec, Described};
use crate::templates::{Recipe, Sizes, Template, avatar_of, draft, skirt_over, tiered};

/// Draft a starter garment from body measurements.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TemplateApply {
    /// `t_shirt`, `shirt`, `trousers`, `hoodie`, `joggers`, `jeans`,
    /// `leggings`, `shorts`, `dress`, `straight_skirt`, `a_line_skirt`,
    /// `circle_skirt`, `hoop_skirt`, `petticoat`, `tote_bag`,
    /// `sweatshirt`, `bodysuit`, `pyjama`, `pyjama_top`, `pyjama_bottoms`
    /// or `jogging_suit`.
    pub template: Template,
    /// Sizes in cm; any left out come from the avatar (see template.list),
    /// and the length of a `hoop_skirt` or a `petticoat` from the skirt it
    /// goes under: 5 cm shorter.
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
    /// gathered flounces under it, each the next tier. A `petticoat`'s
    /// tiers of net under its yoke (2 to 4; default 3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tiers: Option<u32>,
    /// Each tier's length over the one above (1 to 3; default 1.5, a
    /// `petticoat`'s 2.2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier_ratio: Option<f64>,
}

impl Described for TemplateApply {
    const SUMMARY: &'static str = "Draft a starter garment (t_shirt, shirt, trousers, hoodie, joggers, leggings, jeans, shorts, dress, straight_skirt, a_line_skirt, circle_skirt, hoop_skirt, petticoat, tote_bag, sweatshirt, and for babies and children bodysuit, pyjama_top, pyjama_bottoms, and the sets pyjama and jogging_suit (joggers and a sweatshirt), which add their bottoms and then their top worn over them as two garments, the given length and ease being the top's; library.list gives their kinds) from sizes in cm, the avatar's measurements filling in any left out; a T-shirt's or a dress's `neckline` may be round, v, square or sweetheart, at the depth given; a bustier's `bodice` chooses its `shaping`, princess seams or a front in one piece with bust darts, and `off_shoulder`, a band around the top of each arm; a hoop_skirt is a cone that `hoops` hold open, and a petticoat a yoke and `tiers` of gathered stiff net: both are worn under the innermost skirt wide enough for them; a straight or A-line skirt may be cut in `tiers`, gathered flounces under a shorter top (see flounce.add), each `tier_ratio` times as long as the one above: its pieces are drawn, sewn, placed around the body and given a fabric, ready to simulate and edit. In a project without panels its garment takes the template's name (the project keeps its own); in a project with pieces the template becomes a garment of its own, worn over the others (see garment.set_layer). Returns the garment if one was added, then the panels, seams and notches.";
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
        let over = skirt_over(tx.project(), self.template, self.sizes)?;
        let usual = self.sizes.resolve(
            self.template,
            &avatar_of(tx.project()),
            waist_height_cm(tx.project())?,
        );
        let worn = Self {
            sizes: self.sizes.under(over, usual.length_cm),
            ..self.clone()
        };
        let created = worn.draft(tx, progress)?;
        if let Some(over) = over
            && let Some(garment) = garment_of(tx, &created)
        {
            GarmentSetLayer {
                garment,
                layer: over.layer,
            }
            .apply(tx)?;
        }
        Ok(CommandOutput::created(created))
    }
}

/// The garment of the pieces just drafted.
fn garment_of(tx: &Transaction<'_>, made: &[AnyId]) -> Option<GarmentId> {
    made.iter().find_map(|id| match id {
        AnyId::Panel(panel) => tx.project().panel(*panel).map(|panel| panel.garment),
        _ => None,
    })
}

impl TemplateApply {
    fn draft(
        &self,
        tx: &mut Transaction<'_>,
        progress: &Progress,
    ) -> Result<Vec<AnyId>, CommandError> {
        match self.template.tiers() {
            None if self.tiers.is_some() || self.tier_ratio.is_some() => {
                return Err(CommandError::invalid("tiers", Invalid::NoTiers));
            }
            None => {}
            Some(can) => {
                let tiers = self.tiers.unwrap_or(can.usual);
                if !(can.least..=can.most).contains(&tiers) {
                    return Err(CommandError::invalid(
                        "tiers",
                        Invalid::Range(f64::from(can.least), f64::from(can.most)),
                    ));
                }
                let ratio = in_range(
                    "tier_ratio",
                    self.tier_ratio,
                    can.usual_ratio,
                    FLOUNCE_RATIO,
                )?;
                // A petticoat's yoke comes on top of its tiers.
                let yoke = u32::from(self.template == Template::Petticoat);
                if tiers + yoke > 1 {
                    return self.draft_tiered(tx, progress, tiers + yoke, ratio);
                }
            }
        }
        // A set's parts, each a garment: its top's length and ease are
        // the set's, its bottoms take their own.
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
            created.extend(draft(tx, recipe, progress)?);
        }
        Ok(created)
    }

    /// A skirt cut in `parts`: its top, at its share of the length, then
    /// each tier a gathered flounce on the hems of the one above. The
    /// garment remembers the top's length: drafted again or graded, the
    /// top keeps it, as the flounces keep theirs.
    fn draft_tiered(
        &self,
        tx: &mut Transaction<'_>,
        progress: &Progress,
        parts: u32,
        ratio: f64,
    ) -> Result<Vec<AnyId>, CommandError> {
        let (top_cm, depth_mm) = tiered(tx.project(), self.template, self.sizes, parts)?;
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
        let cloth = if self.template == Template::Petticoat {
            Some(net(tx, &mut created)?)
        } else {
            None
        };
        for _ in 1..parts {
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
                cloth,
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
        Ok(created)
    }
}

/// The stiff net of the petticoat just drafted as `created`, one of its
/// garment's cloths.
fn net(tx: &mut Transaction<'_>, created: &mut Vec<AnyId>) -> Result<ClothId, CommandError> {
    let added = GarmentAddCloth {
        garment: garment_of(tx, created),
        name: Some("Net".to_owned()),
        fabric: Some(Fabric::StiffNet),
        color: None,
        panels: Vec::new(),
    }
    .apply(tx)?
    .created;
    let Some(AnyId::Cloth(cloth)) = added.first().copied() else {
        return Err(CommandError::internal("a cloth added without its id"));
    };
    created.extend(added);
    Ok(cloth)
}
