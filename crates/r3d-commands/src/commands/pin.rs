use r3d_core::{PIN_RADIUS_MM, PanelId, Pin, PinId, Transaction};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::trim::on_piece;
use super::{Vec2, v};
use crate::drape::follows_body;
use crate::error::{CommandError, Invalid, finite};
use crate::spec::{CommandOutput, CommandSpec, Described};

/// A pin on the outline itself counts as on the piece, whichever side
/// rounding puts it (mm).
const EDGE_MM: f64 = 1.0;

/// The least and the most cloth a pin holds around it (mm).
const RADIUS_MM: (f64, f64) = (5.0, 100.0);

/// A pin's radius, checked.
fn radius(mm: f64) -> Result<f64, CommandError> {
    finite("radius_mm", &[mm])?;
    if !(RADIUS_MM.0..=RADIUS_MM.1).contains(&mm) {
        return Err(CommandError::invalid(
            "radius_mm",
            Invalid::Range(RADIUS_MM.0, RADIUS_MM.1),
        ));
    }
    Ok(mm)
}

/// Pin the cloth in 3D.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PinAdd {
    pub panel: PanelId,
    /// The pinned point on the pattern, `[x, y]` in mm (on the piece).
    pub at: Vec2,
    /// Where it is held in 3D, `[x, y, z]` in metres (Y up, the avatar's
    /// feet at y = 0), the body standing as a drape starts, in the base
    /// size: in another, a pin that follows is at the same place on the skin.
    pub position: [f64; 3],
    /// Whether it goes along with the body when the body moves. Omitted:
    /// yes within 5 cm of the skin, else no.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follows: Option<bool>,
    /// The cloth this close to `at` on the pattern is held (mm, 5 to 100).
    /// Omitted: 30.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius_mm: Option<f64>,
}

impl Described for PinAdd {
    const SUMMARY: &'static str = "Pin the cloth: the panel's cloth within `radius_mm` (30) of `at` (pattern mm) is held at `position` (3D metres) during the simulation. When the body moves, a pin that `follows` goes along with the skin nearest to it; else it stays there. Omitted, a pin within 5 cm of the skin follows (pin.list says). `at` must be on the piece. Returns the pin.";
}

impl CommandSpec for PinAdd {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        finite("at", &self.at)?;
        finite("position", &self.position)?;
        on_piece(tx.project(), "at", self.panel, v(self.at), EDGE_MM)?;
        let radius_mm = radius(self.radius_mm.unwrap_or(PIN_RADIUS_MM))?;
        let follows = follows_body(tx.project(), self.position.into(), self.follows)?;
        let id = tx.new_pin_id();
        tx.put_pin(
            id,
            Pin {
                panel: self.panel,
                at: v(self.at),
                position: self.position.into(),
                follows,
                radius_mm,
            },
        );
        Ok(CommandOutput {
            created: vec![id.into()],
        })
    }
}

/// Change a pin.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PinSet {
    pub pin: PinId,
    /// Whether it goes along with the body. Omitted: as it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follows: Option<bool>,
    /// The cloth held around it (mm on the pattern, 5 to 100). Omitted: as
    /// it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius_mm: Option<f64>,
    /// Where it is held in 3D (metres), as for pin.add. Omitted: where it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<[f64; 3]>,
}

impl Described for PinSet {
    const SUMMARY: &'static str = "Change a pin: whether it `follows` the body when it moves, how much cloth it holds (`radius_mm`), where it is held (`position`, 3D metres). What is omitted stays.";
}

impl CommandSpec for PinSet {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let mut pin = *tx
            .project()
            .pins()
            .get(&self.pin)
            .ok_or_else(|| CommandError::not_found(self.pin))?;
        if let Some(at) = self.position {
            finite("position", &at)?;
            pin.position = at.into();
        }
        if let Some(mm) = self.radius_mm {
            pin.radius_mm = radius(mm)?;
        }
        if let Some(follows) = self.follows {
            pin.follows = follows_body(tx.project(), pin.position, Some(follows))?;
        }
        tx.put_pin(self.pin, pin);
        Ok(CommandOutput::default())
    }

    fn merge_key(&self) -> Option<String> {
        // Its radius, as it is dragged.
        (self.radius_mm.is_some() && self.follows.is_none() && self.position.is_none())
            .then(|| format!("pin.set:{}", self.pin))
    }
}

/// Remove a pin.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PinRemove {
    pub pin: PinId,
}

impl Described for PinRemove {
    const SUMMARY: &'static str = "Remove a pin: the cloth there is free again.";
}

impl CommandSpec for PinRemove {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        tx.remove_pin(self.pin)
            .ok_or_else(|| CommandError::not_found(self.pin))?;
        Ok(CommandOutput::default())
    }
}
