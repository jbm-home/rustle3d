//! Hoops (`docs/specs/88-volume-under-a-skirt.md`).

use r3d_core::{Detail, DetailId, Hoop, HoopMaterial, Transaction};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::bone::overlap;
use super::seam::SeamSideSpec;
use crate::error::{CommandError, Invalid};
use crate::spec::{CommandOutput, CommandSpec, Described};

/// Put a hoop around a garment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HoopAdd {
    /// Where its channel runs, on each piece it crosses: an outline edge or
    /// an internal line from one side seam to the other, as a seam's side.
    pub sides: Vec<SeamSideSpec>,
    /// `steel` (default) or `tape`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<HoopMaterial>,
}

impl Described for HoopAdd {
    const SUMMARY: &'static str = "Put a hoop around a garment, in a stitched channel: in `steel` (the default) it keeps its length and springs back to a circle, which holds a skirt open; a `tape`, limp, only keeps its length: around the waist, it carries a heavy skirt that would stretch its waistband and slide down. `sides` are, on each piece it crosses, a hem's edge or an internal line from one side seam to the other, in any order; each must end at outline points sewn to those the next one starts at (split the side seams' edges at the hoop's height, edge.split), and the last come back to the first (`invalid.not_a_ring`). The hoop_skirt template makes a whole skirt of them. Returns the hoop (a detail).";
}

impl CommandSpec for HoopAdd {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let p = tx.project();
        let sides = self
            .sides
            .iter()
            .map(|s| s.side("sides", p))
            .collect::<Result<Vec<_>, _>>()?;
        let sides = p
            .ring_of(&sides)
            .ok_or_else(|| CommandError::invalid("sides", Invalid::NotARing))?;
        let mut taken = p
            .bones()
            .map(|(_, b)| &b.side)
            .chain(p.hoops().flat_map(|(_, h)| &h.sides));
        let twice = taken.any(|t| sides.iter().any(|s| overlap(p, t, s)));
        drop(taken);
        let again = (1..sides.len()).any(|k| {
            let (before, rest) = sides.split_at(k);
            rest.first()
                .is_some_and(|s| before.iter().any(|b| overlap(p, b, s)))
        });
        if twice || again {
            return Err(CommandError::invalid("sides", Invalid::HasHoop));
        }
        let id = tx.new_detail_id();
        let material = self.material.unwrap_or_default();
        tx.put_detail(id, Detail::Hoop(Hoop { sides, material }));
        Ok(CommandOutput::created(vec![id.into()]))
    }
}

/// Remove a hoop.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HoopRemove {
    pub hoop: DetailId,
}

impl Described for HoopRemove {
    const SUMMARY: &'static str = "Remove a hoop; its channel's lines stay.";
}

impl CommandSpec for HoopRemove {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        match tx.project().details().get(&self.hoop) {
            Some(Detail::Hoop(_)) => tx.remove_detail(self.hoop),
            Some(_) => return Err(CommandError::invalid("hoop", Invalid::OtherKind)),
            None => return Err(CommandError::not_found(self.hoop)),
        };
        Ok(CommandOutput::default())
    }
}
