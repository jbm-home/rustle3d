//! What a garment's pieces are cut in (spec 65): its main cloth, and the
//! contrast cloths several of them may share.

use r3d_core::{
    AnyId, Cloth, ClothId, Contrast, Fabric, Garment, GarmentId, Panel, PanelId, Transaction,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::garment::{check_color, garment};
use crate::error::{CommandError, Invalid};
use crate::spec::{CommandOutput, CommandSpec, Described};

/// The garment that has the contrast cloth `id`.
fn owner(tx: &Transaction<'_>, id: ClothId) -> Result<(GarmentId, Garment), CommandError> {
    tx.project()
        .garments()
        .iter()
        .find(|(_, g)| g.contrasts.contains_key(&id))
        .map(|(gid, g)| (*gid, g.clone()))
        .ok_or_else(|| CommandError::not_found(id))
}

/// Change one cloth: the contrast cloth `cloth`, or the main one of
/// `garment` (none: the project's garment).
pub(super) fn change_cloth(
    tx: &mut Transaction<'_>,
    garment_id: Option<GarmentId>,
    cloth: Option<ClothId>,
    change: impl FnOnce(Cloth) -> Result<Cloth, CommandError>,
) -> Result<CommandOutput, CommandError> {
    let (id, mut g) = match cloth {
        Some(c) => owner(tx, c)?,
        None => garment(tx, garment_id)?,
    };
    if let Some(c) = cloth
        && garment_id.is_some_and(|asked| asked != id)
    {
        return Err(CommandError::not_found(c));
    }
    let of = match cloth {
        Some(c) => match g.contrasts.get_mut(&c) {
            Some(contrast) => &mut contrast.cloth,
            None => return Err(CommandError::not_found(c)),
        },
        None => &mut g.cloth,
    };
    let after = change(of.clone())?;
    if *of != after {
        *of = after;
        tx.put_garment(id, g);
    }
    Ok(CommandOutput::default())
}

/// The undo key of a command on one cloth: a drag on one of them is not
/// merged with a drag on another.
pub(super) fn cloth_key(
    command: &str,
    garment: Option<GarmentId>,
    cloth: Option<ClothId>,
) -> String {
    let of = |id: Option<AnyId>| id.map(|id| id.to_string()).unwrap_or_default();
    format!(
        "{command}:{}:{}",
        of(garment.map(AnyId::from)),
        of(cloth.map(AnyId::from))
    )
}

fn checked_name(name: &str) -> Result<String, CommandError> {
    match name.trim() {
        "" => Err(CommandError::invalid("name", Invalid::Empty)),
        name => Ok(name.to_owned()),
    }
}

/// Cut `panels` in a cloth of `garment`, with the pieces they mirror and
/// their linked copies.
fn cut_in(
    tx: &mut Transaction<'_>,
    garment: GarmentId,
    cloth: Option<ClothId>,
    panels: &[PanelId],
) -> Result<(), CommandError> {
    for id in panels {
        let panel = tx
            .project()
            .panel(*id)
            .ok_or_else(|| CommandError::not_found(*id))?;
        if panel.garment != garment {
            return Err(CommandError::invalid("panels", Invalid::OtherGarment));
        }
        for id in super::mirror_family(tx.project(), *id) {
            let Some(panel) = tx.project().panel(id).cloned() else {
                continue;
            };
            if panel.cloth != cloth {
                tx.put_panel(id, Panel { cloth, ..panel });
            }
        }
    }
    Ok(())
}

/// A contrast cloth to make.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NewCloth {
    /// Defaults to `Contrast 1`, `Contrast 2`…
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Another fabric (see garment.set_fabric), plain; omitted: a copy of
    /// the garment's main cloth, its print and measures included.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fabric: Option<Fabric>,
    /// `#RRGGBB`; omitted: the fabric's usual colour, or the main cloth's
    /// when it is copied.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

impl NewCloth {
    /// Add it to a garment's contrast cloths.
    pub(super) fn add_to(
        &self,
        tx: &mut Transaction<'_>,
        id: GarmentId,
    ) -> Result<ClothId, CommandError> {
        check_color(self.color.as_deref())?;
        let (_, mut g) = garment(tx, Some(id))?;
        let mut cloth = match self.fabric {
            Some(fabric) => Cloth {
                fabric,
                ..Cloth::default()
            },
            None => g.cloth.clone(),
        };
        if self.color.is_some() {
            cloth.color.clone_from(&self.color);
        }
        let name = match &self.name {
            Some(name) => checked_name(name)?,
            None => (1..)
                .map(|n| format!("Contrast {n}"))
                .find(|name| g.contrasts.values().all(|c| c.name != *name))
                .unwrap_or_default(),
        };
        let cloth_id = tx.new_cloth_id();
        g.contrasts.insert(cloth_id, Contrast { name, cloth });
        tx.put_garment(id, g);
        Ok(cloth_id)
    }
}

/// Add a contrast cloth to a garment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GarmentAddCloth {
    /// Defaults to the garment of `panels`, else the project's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub garment: Option<GarmentId>,
    /// Defaults to `Contrast 1`, `Contrast 2`…
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Another fabric (see garment.set_fabric), plain; omitted: a copy of
    /// the garment's main cloth, its print and measures included.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fabric: Option<Fabric>,
    /// `#RRGGBB`; omitted: the fabric's usual colour, or the main cloth's
    /// when it is copied.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// The garment's pieces to cut in it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub panels: Vec<PanelId>,
}

impl Described for GarmentAddCloth {
    const SUMMARY: &'static str = "Add a contrast cloth to a garment, and cut `panels` in it (a white collar and cuffs on a blue shirt). The pieces cut in it share it: changing its fabric or colour, with the garment.* commands and `cloth`, changes them all. Returns the cloth's id.";
}

impl CommandSpec for GarmentAddCloth {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let of_panels = self
            .panels
            .first()
            .and_then(|id| tx.project().panel(*id))
            .map(|p| p.garment);
        let (id, _) = garment(tx, self.garment.or(of_panels))?;
        let new = NewCloth {
            name: self.name.clone(),
            fabric: self.fabric,
            color: self.color.clone(),
        };
        let cloth_id = new.add_to(tx, id)?;
        cut_in(tx, id, Some(cloth_id), &self.panels)?;
        Ok(CommandOutput {
            created: vec![cloth_id.into()],
        })
    }
}

/// Rename a contrast cloth.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GarmentRenameCloth {
    pub cloth: ClothId,
    pub name: String,
}

impl Described for GarmentRenameCloth {
    const SUMMARY: &'static str = "Rename a contrast cloth of a garment.";
}

impl CommandSpec for GarmentRenameCloth {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let name = checked_name(&self.name)?;
        let (id, mut g) = owner(tx, self.cloth)?;
        if let Some(c) = g.contrasts.get_mut(&self.cloth) {
            c.name = name;
        }
        tx.put_garment(id, g);
        Ok(CommandOutput::default())
    }
}

/// Remove a contrast cloth.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GarmentRemoveCloth {
    pub cloth: ClothId,
}

impl Described for GarmentRemoveCloth {
    const SUMMARY: &'static str = "Remove a contrast cloth from its garment: the pieces and bias bindings cut in it go back to the garment's main cloth.";
}

impl CommandSpec for GarmentRemoveCloth {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let (id, mut g) = owner(tx, self.cloth)?;
        let pieces: Vec<PanelId> = tx
            .project()
            .panels()
            .iter()
            .filter(|(_, p)| p.cloth == Some(self.cloth))
            .map(|(id, _)| *id)
            .collect();
        cut_in(tx, id, None, &pieces)?;
        g.contrasts.remove(&self.cloth);
        tx.put_garment(id, g);
        Ok(CommandOutput::default())
    }
}

/// Choose which of its garment's cloths pieces are cut in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PanelSetCloth {
    /// Pieces of one garment.
    pub panels: Vec<PanelId>,
    /// One of the garment's contrast cloths; omitted: its main cloth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloth: Option<ClothId>,
}

impl Described for PanelSetCloth {
    const SUMMARY: &'static str = "Cut pieces in one of their garment's contrast cloths (made by garment.add_cloth), or back in its main cloth. Their linked mirror copies (and the pieces they mirror) follow.";
}

impl CommandSpec for PanelSetCloth {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let first = self
            .panels
            .first()
            .ok_or_else(|| CommandError::invalid("panels", Invalid::Empty))?;
        let id = match self.cloth {
            Some(cloth) => owner(tx, cloth)?.0,
            None => {
                tx.project()
                    .panel(*first)
                    .ok_or_else(|| CommandError::not_found(*first))?
                    .garment
            }
        };
        cut_in(tx, id, self.cloth, &self.panels)?;
        Ok(CommandOutput::default())
    }
}
