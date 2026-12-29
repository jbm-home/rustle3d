//! The avatar's shoes (spec 81): a kind, or none, and their colour. Worn by the built-in body in a skin tone,
//! as the hair; the cloth meets them and the body stands on their soles.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A kind of shoes: MakeHuman's, from its system assets and its
/// community's shoe pack (CC0); the names
/// are our own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ShoeStyle {
    /// Barefoot.
    #[default]
    None,
    /// Lace-up leather shoes with a square toe.
    Town,
    /// Plain derby shoes with a stitched welt.
    Plain,
    Trainers,
    BalletFlats,
    /// Ballet flats with a bow.
    BowFlats,
    /// Ankle boots with a round toe and a low heel.
    AnkleBoots,
    /// Ankle boots with a long toe.
    LongToeBoots,
}

impl ShoeStyle {
    /// Barefoot, then every kind.
    pub const ALL: [ShoeStyle; 8] = [
        ShoeStyle::None,
        ShoeStyle::Town,
        ShoeStyle::Plain,
        ShoeStyle::Trainers,
        ShoeStyle::BalletFlats,
        ShoeStyle::BowFlats,
        ShoeStyle::AnkleBoots,
        ShoeStyle::LongToeBoots,
    ];

    /// Its name in the body pack, none barefoot.
    pub fn asset(self) -> Option<&'static str> {
        match self {
            ShoeStyle::None => None,
            ShoeStyle::Town => Some("shoes-town"),
            ShoeStyle::Plain => Some("shoes-plain"),
            ShoeStyle::Trainers => Some("shoes-trainers"),
            ShoeStyle::BalletFlats => Some("shoes-flats"),
            ShoeStyle::BowFlats => Some("shoes-bow-flats"),
            ShoeStyle::AnkleBoots => Some("shoes-ankle-boots"),
            ShoeStyle::LongToeBoots => Some("shoes-long-toe-boots"),
        }
    }
}

/// The shoes' colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ShoeColour {
    #[default]
    Black,
    Brown,
    Tan,
    White,
    Navy,
    Red,
}

impl ShoeColour {
    pub const ALL: [ShoeColour; 6] = [
        ShoeColour::Black,
        ShoeColour::Brown,
        ShoeColour::Tan,
        ShoeColour::White,
        ShoeColour::Navy,
        ShoeColour::Red,
    ];

    /// Its colour, sRGB `0xRRGGBB` (our own picks): what the shoe image's
    /// median becomes.
    pub fn rgb(self) -> u32 {
        match self {
            ShoeColour::Black => 0x2A2A2C,
            ShoeColour::Brown => 0x5E3A24,
            ShoeColour::Tan => 0xA9764A,
            ShoeColour::White => 0xDEDCD6,
            ShoeColour::Navy => 0x2B3B5C,
            ShoeColour::Red => 0x8E2B2B,
        }
    }
}

/// The avatar's shoes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct Shoes {
    #[serde(default)]
    pub style: ShoeStyle,
    #[serde(default)]
    pub colour: ShoeColour,
}

impl Shoes {
    pub fn is_default(&self) -> bool {
        *self == Shoes::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_in_files_and_in_the_pack() {
        let shoes: Shoes = serde_json::from_str(r#"{"style": "town"}"#).unwrap();
        assert_eq!(shoes.style, ShoeStyle::Town);
        assert_eq!(shoes.colour, ShoeColour::Black);
        assert!(ShoeStyle::ALL[1..].iter().all(|s| s.asset().is_some()));
    }
}
