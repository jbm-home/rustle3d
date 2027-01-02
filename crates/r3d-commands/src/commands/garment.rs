use r3d_core::{
    AnyId, Cloth, ClothId, Fabric, FabricDetails, FabricMeasurements, Garment, GarmentId,
    MeasuredFabric, PanelId, Transaction,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::PanelDelete;
use super::cloth::{change_cloth, cloth_key};
use crate::error::{CommandError, Invalid, positive};
use crate::spec::{CommandOutput, CommandSpec, Described};

pub(super) fn garment(
    tx: &Transaction<'_>,
    id: Option<GarmentId>,
) -> Result<(GarmentId, Garment), CommandError> {
    let id = match id {
        Some(id) => id,
        None => tx
            .project()
            .default_garment()
            .ok_or_else(|| CommandError::Internal {
                detail: "project has no garment".into(),
            })?,
    };
    let g = tx
        .project()
        .garments()
        .get(&id)
        .cloned()
        .ok_or_else(|| CommandError::not_found(id))?;
    Ok((id, g))
}

/// Choose the garment's fabric.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GarmentSetFabric {
    /// Defaults to the project's garment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub garment: Option<GarmentId>,
    /// One of its contrast cloths (garment.add_cloth); omitted: its main
    /// cloth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloth: Option<ClothId>,
    /// `cotton`, `denim`, `jersey`, `silk`, `wool`, `tulle`,
    /// `stiff_net` (a petticoat's), `organza` (all three seen through), `satin`, `taffeta`,
    /// `brocade`, `linen`, `viscose`, `gabardine`, `sweatshirting`,
    /// `stretch_knit`, `chiffon` (seen through), `crepe`, `corduroy`,
    /// `velvet`, `lace` (open by its motif, garment.set_lace),
    /// `lambskin`, `cowhide`, `suede`, `imitation_leather` or `patent`.
    pub fabric: Fabric,
}

impl Described for GarmentSetFabric {
    const SUMMARY: &'static str = "Choose what the garment is made of: cotton, denim, jersey, silk, wool, the sheer tulle, stiff_net (a petticoat's net, it stands by itself) and organza, satin (shiny, fluid), taffeta (crisp, stands in folds), brocade (thick, stiff), linen (dry, crisp), viscose (flowing), gabardine (dense twill: chinos, jackets), sweatshirting (thick knit: hoodies, joggers), stretch_knit (elastane: leggings, sportswear), chiffon (sheer, flowing), crepe (matte, flowing, heavier than viscose), corduroy, velvet, lace (flowers over a net, seen through; garment.set_lace chooses its motif, shown in place of a print), or a leather: lambskin (thin, supple), cowhide (thick, stiff: heavy jackets, bags), suede (supple, matte), imitation_leather (a film on a knit) or patent (glossy, stiff). Sets how it drapes and how it looks.";
}

impl CommandSpec for GarmentSetFabric {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        change_cloth(tx, self.garment, self.cloth, |c| {
            Ok(Cloth {
                fabric: self.fabric,
                ..c
            })
        })
    }
}

/// Set the garment's fabric as bought: weight, width, price.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GarmentSetFabricDetails {
    /// Defaults to the project's garment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub garment: Option<GarmentId>,
    /// One of its contrast cloths (garment.add_cloth); omitted: its main
    /// cloth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloth: Option<ClothId>,
    /// Weight (g/m², 10–2000); omitted: the fabric's usual weight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight_gsm: Option<f64>,
    /// Width the fabric is sold in (mm, 100–5000); omitted: none (a
    /// marker then takes 1500 mm).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_mm: Option<f64>,
    /// Price of one metre of length (any currency, ≥ 0); omitted: none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price_per_m: Option<f64>,
}

impl Described for GarmentSetFabricDetails {
    const SUMMARY: &'static str = "Set the garment's fabric as bought: its weight (g/m², also the cloth's mass in the drape), the width it is sold in (mm) and its price per metre. Sets all three: an omitted one goes back to its default (the fabric's usual weight, no width, no price). Used by production.indicators and marker.compute.";
}

impl CommandSpec for GarmentSetFabricDetails {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let within = |field: &'static str, v: Option<f64>, min: f64, max: f64| {
            if let Some(v) = v {
                positive(field, v)?;
                if !(min..=max).contains(&v) {
                    return Err(CommandError::invalid(field, Invalid::Range(min, max)));
                }
            }
            Ok(())
        };
        within("weight_gsm", self.weight_gsm, 10.0, 2000.0)?;
        within("width_mm", self.width_mm, 100.0, 5000.0)?;
        if let Some(price) = self.price_per_m {
            crate::error::non_negative("price_per_m", price)?;
        }
        change_cloth(tx, self.garment, self.cloth, |c| {
            Ok(Cloth {
                fabric_details: FabricDetails {
                    weight_gsm: self.weight_gsm,
                    width_mm: self.width_mm,
                    price_per_m: self.price_per_m,
                },
                ..c
            })
        })
    }

    fn merge_key(&self) -> Option<String> {
        Some(cloth_key(
            "garment.set_fabric_details",
            self.garment,
            self.cloth,
        ))
    }
}

/// Give the garment's fabric what was measured on a sample (spec 49).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GarmentMeasureFabric {
    /// Defaults to the project's garment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub garment: Option<GarmentId>,
    /// One of its contrast cloths (garment.add_cloth); omitted: its main
    /// cloth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloth: Option<ClothId>,
    /// The readings (mm, g, °); each test is optional. None at all: the
    /// fabric goes back to its preset.
    #[serde(default)]
    pub measurements: FabricMeasurements,
}

impl Described for GarmentMeasureFabric {
    const SUMMARY: &'static str = "Make the garment's fabric drape like a sample measured at home (spec 49). Readings, each optional, in mm and g: `weighed` (a rectangle's length_mm, width_mm, mass_g: the weight, set as the garment's), `stretch_warp`/`stretch_weft`/`stretch_bias` (a strip hung with loads: width_mm, length_mm between two marks unloaded, `loads` [{mass_g, length_mm}]: stretch, and shear from the bias), `bend_warp`/`bend_weft` (a strip pushed over a table's edge: overhang_mm, drop_mm of its tip below the table: bending, fitted by running the test in the solver). What is not measured stays the fabric preset's. No readings: back to the preset. Queries show the fitted values under the garment's `measured`.";
}

impl CommandSpec for GarmentMeasureFabric {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let m = &self.measurements;
        change_cloth(tx, self.garment, self.cloth, |c| {
            if m.is_empty() {
                return Ok(Cloth {
                    measured: None,
                    ..c
                });
            }
            let weight_gsm = match &m.weighed {
                Some(w) => Some(crate::fabric_fit::weight_gsm(w)?),
                None => c.fabric_details.weight_gsm,
            };
            let weighed = Cloth {
                fabric_details: FabricDetails {
                    weight_gsm,
                    ..c.fabric_details
                },
                measured: None,
                ..c
            };
            let preset = crate::drape::cloth_fabric(&weighed);
            let fit = crate::fabric_fit::fit(m, preset)?;
            Ok(Cloth {
                measured: Some(MeasuredFabric {
                    measurements: m.clone(),
                    fit,
                }),
                ..weighed
            })
        })
    }
}

/// Longest notes a garment keeps (characters).
pub const NOTES_MAX_CHARS: usize = 20_000;

/// Write the garment's sewing and production notes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GarmentSetNotes {
    /// Defaults to the project's garment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub garment: Option<GarmentId>,
    /// Free text (up to 20 000 characters; empty clears them). Lines
    /// are kept as typed.
    pub notes: String,
}

impl Described for GarmentSetNotes {
    const SUMMARY: &'static str = "Write the garment's notes: free text for whoever sews or produces it (finishing, pressing, stitch lengths, labels), printed in the tech pack's sewing notes. Replaces the previous notes; an empty text clears them.";
}

impl CommandSpec for GarmentSetNotes {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let count = self.notes.chars().count();
        if count > NOTES_MAX_CHARS {
            return Err(CommandError::invalid(
                "notes",
                Invalid::Range(0.0, NOTES_MAX_CHARS as f64),
            ));
        }
        let (id, g) = garment(tx, self.garment)?;
        // Trailing blank lines and spaces carry nothing.
        let notes = self.notes.trim_end().to_owned();
        tx.put_garment(id, Garment { notes, ..g });
        Ok(CommandOutput::default())
    }

    fn merge_key(&self) -> Option<String> {
        Some(format!(
            "garment.set_notes:{}",
            self.garment.map(|g| g.to_string()).unwrap_or_default()
        ))
    }
}

/// Choose the garment's colour.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GarmentSetColor {
    /// Defaults to the project's garment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub garment: Option<GarmentId>,
    /// One of its contrast cloths (garment.add_cloth); omitted: its main
    /// cloth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloth: Option<ClothId>,
    /// `#RRGGBB`, or omitted to use the fabric's usual colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

impl Described for GarmentSetColor {
    const SUMMARY: &'static str =
        "Set the garment's colour as #RRGGBB, or clear it to use the fabric's usual colour.";
}

impl CommandSpec for GarmentSetColor {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        check_color(self.color.as_deref())?;
        change_cloth(tx, self.garment, self.cloth, |c| {
            Ok(Cloth {
                color: self.color.clone(),
                ..c
            })
        })
    }

    fn merge_key(&self) -> Option<String> {
        Some(cloth_key("garment.set_color", self.garment, self.cloth))
    }
}

/// Add a garment, worn over the others.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GarmentAdd {
    pub name: String,
    /// Defaults to cotton.
    #[serde(default)]
    pub fabric: Fabric,
    /// `#RRGGBB`, or omitted to use the fabric's usual colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

impl Described for GarmentAdd {
    const SUMMARY: &'static str = "Add a garment to the project, in its own fabric and colour, worn over the others (see garment.set_layer). Move pieces into it with panel.set_garment; template.apply on a project with pieces makes one by itself. Returns the garment's id.";
}

impl CommandSpec for GarmentAdd {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err(CommandError::invalid("name", Invalid::Empty));
        }
        check_color(self.color.as_deref())?;
        let layer = tx
            .project()
            .garments()
            .values()
            .map(|g| g.layer + 1)
            .max()
            .unwrap_or(0);
        let id = tx.new_garment_id();
        tx.put_garment(
            id,
            Garment::new(
                name,
                Cloth {
                    fabric: self.fabric,
                    color: self.color.clone(),
                    ..Cloth::default()
                },
                layer,
            ),
        );
        Ok(CommandOutput::created(vec![AnyId::Garment(id)]))
    }
}

/// Rename a garment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GarmentRename {
    pub garment: GarmentId,
    pub name: String,
}

impl Described for GarmentRename {
    const SUMMARY: &'static str = "Rename a garment.";
}

impl CommandSpec for GarmentRename {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err(CommandError::invalid("name", Invalid::Empty));
        }
        let (id, g) = garment(tx, Some(self.garment))?;
        tx.put_garment(
            id,
            Garment {
                name: name.to_owned(),
                ..g
            },
        );
        Ok(CommandOutput::default())
    }
}

/// Delete a garment with its pieces.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GarmentRemove {
    pub garment: GarmentId,
    /// Must be `true`: deleting is destructive (still undoable).
    #[serde(default)]
    pub confirm: bool,
}

impl Described for GarmentRemove {
    const SUMMARY: &'static str = "Delete a garment and all its pieces (as panel.delete does each). The project keeps at least one garment. Destructive: requires \"confirm\": true.";
}

impl CommandSpec for GarmentRemove {
    const DESTRUCTIVE: bool = true;

    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let (id, _) = garment(tx, Some(self.garment))?;
        if tx.project().garments().len() < 2 {
            return Err(CommandError::invalid("garment", Invalid::LastGarment));
        }
        let pieces: Vec<PanelId> = tx
            .project()
            .panels()
            .iter()
            .filter(|(_, p)| p.garment == id)
            .map(|(pid, _)| *pid)
            .collect();
        for panel in pieces {
            PanelDelete {
                panel,
                confirm: true,
            }
            .apply(tx)?;
        }
        tx.remove_garment(id);
        normalize_layers(tx);
        Ok(CommandOutput::default())
    }

    fn confirmed(&self) -> bool {
        self.confirm
    }
}

/// Number the garments' layers 0, 1, 2… in their current order.
fn normalize_layers(tx: &mut Transaction<'_>) {
    for (layer, id) in tx.project().garments_by_layer().into_iter().enumerate() {
        let Some(g) = tx.project().garments().get(&id).cloned() else {
            continue;
        };
        let layer = u32::try_from(layer).unwrap_or(u32::MAX);
        if g.layer != layer {
            tx.put_garment(id, Garment { layer, ..g });
        }
    }
}

/// Choose where a garment is worn among the others.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GarmentSetLayer {
    pub garment: GarmentId,
    /// 0 next to the body; the garments from there on move up or down to
    /// make room. A shirt tucked into trousers is under them (a lower
    /// layer), a shirt worn out over them.
    pub layer: u32,
}

impl Described for GarmentSetLayer {
    const SUMMARY: &'static str = "Choose where a garment is worn among the others: layer 0 is next to the body, the others move to make room. The garment worn over another drapes over it: a shirt under trousers is tucked in, over them it is worn out.";
}

impl CommandSpec for GarmentSetLayer {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let (id, _) = garment(tx, Some(self.garment))?;
        let mut order = tx.project().garments_by_layer();
        let last = order.len().saturating_sub(1);
        let to = usize::try_from(self.layer).unwrap_or(usize::MAX);
        if to > last {
            return Err(CommandError::invalid(
                "layer",
                Invalid::Range(0.0, last as f64),
            ));
        }
        order.retain(|g| *g != id);
        order.insert(to, id);
        for (layer, gid) in order.into_iter().enumerate() {
            let Some(g) = tx.project().garments().get(&gid).cloned() else {
                continue;
            };
            let layer = u32::try_from(layer).unwrap_or(u32::MAX);
            if g.layer != layer {
                tx.put_garment(gid, Garment { layer, ..g });
            }
        }
        Ok(CommandOutput::default())
    }
}

/// Take a garment out of the drape, or put it back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GarmentSetDraped {
    pub garment: GarmentId,
    /// False takes it out of the drape: its pieces, seams and placements
    /// stay, but it is not simulated nor shown on the avatar.
    pub draped: bool,
}

impl Described for GarmentSetDraped {
    const SUMMARY: &'static str = "Take a garment out of the drape (`draped: false`) or put it back (`true`). Out of the drape it keeps its pieces, seams and placements, and is still edited and exported as a pattern, but it is not simulated nor shown on the avatar; the other garments drape without it.";
}

impl CommandSpec for GarmentSetDraped {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let (id, g) = garment(tx, Some(self.garment))?;
        if g.draped != self.draped {
            tx.put_garment(
                id,
                Garment {
                    draped: self.draped,
                    ..g
                },
            );
        }
        Ok(CommandOutput::default())
    }
}

/// Move a piece to another garment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PanelSetGarment {
    pub panel: PanelId,
    pub garment: GarmentId,
}

impl Described for PanelSetGarment {
    const SUMMARY: &'static str = "Move a piece to another garment; its linked mirror copies (and the piece it mirrors) move with it, and their linked facings. The piece is then cut in that garment's main cloth, and worn in its layer, neither under nor over its other pieces.";
}

impl CommandSpec for PanelSetGarment {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let (garment_id, _) = garment(tx, Some(self.garment))?;
        let p = tx.project();
        if p.panel(self.panel).is_none() {
            return Err(CommandError::not_found(self.panel));
        }
        let mut family = super::mirror_family(p, self.panel);
        // Its facings go along, still under it.
        let facings: Vec<_> = family.iter().flat_map(|id| p.facings_of(*id)).collect();
        family.extend(&facings);
        for id in family {
            let Some(pn) = tx.project().panel(id).cloned() else {
                continue;
            };
            if pn.garment != garment_id {
                tx.put_panel(
                    id,
                    r3d_core::Panel {
                        garment: garment_id,
                        // The contrast cloths stay with their garment.
                        cloth: None,
                        tier: if facings.contains(&id) { pn.tier } else { 0 },
                        ..pn
                    },
                );
            }
        }
        Ok(CommandOutput::default())
    }
}

pub(super) fn check_color(color: Option<&str>) -> Result<(), CommandError> {
    if let Some(c) = color {
        let ok =
            c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|h| h.is_ascii_hexdigit());
        if !ok {
            return Err(CommandError::invalid("color", Invalid::Format));
        }
    }
    Ok(())
}
