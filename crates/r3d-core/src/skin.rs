//! The avatar's skin (spec 51): the dress form's own colour, or one of a
//! few skin tones, from light to dark.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// How the avatar's body looks: a dress form, or a skin tone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Skin {
    /// The dress form's neutral colour, as the views draw it.
    #[default]
    Mannequin,
    /// Also read as `very_light`, a lighter tone dropped before any
    /// release.
    #[serde(alias = "very_light")]
    Light,
    Medium,
    Tan,
    Brown,
    Dark,
}

impl Skin {
    pub const ALL: [Skin; 6] = [
        Skin::Mannequin,
        Skin::Light,
        Skin::Medium,
        Skin::Tan,
        Skin::Brown,
        Skin::Dark,
    ];

    /// Its colour, sRGB `0xRRGGBB`; none for the dress form, whose look
    /// each view has. Our own picks, evenly spread over human skin
    /// tones.
    pub fn rgb(self) -> Option<u32> {
        match self {
            Skin::Mannequin => None,
            Skin::Light => Some(0xE1B899),
            Skin::Medium => Some(0xC69472),
            Skin::Tan => Some(0xA87B5C),
            Skin::Brown => Some(0x7A4E35),
            Skin::Dark => Some(0x4A2E21),
        }
    }

    pub fn is_mannequin(&self) -> bool {
        *self == Skin::Mannequin
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dropped_lightest_tone_reads_as_light() {
        let read: Skin = serde_json::from_str("\"very_light\"").unwrap();
        assert_eq!(read, Skin::Light);
        assert_eq!(serde_json::to_string(&Skin::Light).unwrap(), "\"light\"");
    }
}
