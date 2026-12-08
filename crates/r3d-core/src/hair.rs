//! The avatar's hair (spec 52): a hairstyle, or none, and its colour.
//! Drawn on the built-in body in a skin tone, whose eyebrows take the
//! colour too.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A hairstyle: MakeHuman's (CC0), numbered where it has several of a
/// kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Hairstyle {
    /// No hair.
    #[default]
    None,
    Afro,
    Bob1,
    Bob2,
    Braid,
    Long,
    Ponytail,
    Short1,
    Short2,
    Short3,
    Short4,
}

impl Hairstyle {
    pub const ALL: [Hairstyle; 11] = [
        Hairstyle::None,
        Hairstyle::Afro,
        Hairstyle::Bob1,
        Hairstyle::Bob2,
        Hairstyle::Braid,
        Hairstyle::Long,
        Hairstyle::Ponytail,
        Hairstyle::Short1,
        Hairstyle::Short2,
        Hairstyle::Short3,
        Hairstyle::Short4,
    ];

    /// Its name in the body pack (`hair-<asset>`), none for no hair.
    pub fn asset(self) -> Option<&'static str> {
        Some(match self {
            Hairstyle::None => return None,
            Hairstyle::Afro => "afro01",
            Hairstyle::Bob1 => "bob01",
            Hairstyle::Bob2 => "bob02",
            Hairstyle::Braid => "braid01",
            Hairstyle::Long => "long01",
            Hairstyle::Ponytail => "ponytail01",
            Hairstyle::Short1 => "short01",
            Hairstyle::Short2 => "short02",
            Hairstyle::Short3 => "short03",
            Hairstyle::Short4 => "short04",
        })
    }
}

/// A hair colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HairColour {
    Black,
    #[default]
    DarkBrown,
    Brown,
    Auburn,
    Blonde,
    Grey,
}

impl HairColour {
    pub const ALL: [HairColour; 6] = [
        HairColour::Black,
        HairColour::DarkBrown,
        HairColour::Brown,
        HairColour::Auburn,
        HairColour::Blonde,
        HairColour::Grey,
    ];

    /// Its colour, sRGB `0xRRGGBB` (our own picks): what the hair image's
    /// median becomes.
    pub fn rgb(self) -> u32 {
        match self {
            HairColour::Black => 0x231C18,
            HairColour::DarkBrown => 0x3E2A1E,
            HairColour::Brown => 0x6B4A33,
            HairColour::Auburn => 0x8A4527,
            HairColour::Blonde => 0xC8A46E,
            HairColour::Grey => 0xA8A39C,
        }
    }
}

/// The avatar's hair.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct Hair {
    #[serde(default)]
    pub style: Hairstyle,
    #[serde(default)]
    pub colour: HairColour,
}

impl Hair {
    pub fn is_default(&self) -> bool {
        *self == Hair::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_in_files_and_in_the_pack() {
        let hair: Hair = serde_json::from_str(r#"{"style": "bob1"}"#).unwrap();
        assert_eq!(hair.style, Hairstyle::Bob1);
        assert_eq!(hair.colour, HairColour::DarkBrown);
        assert_eq!(
            serde_json::to_string(&HairColour::DarkBrown).unwrap(),
            "\"dark_brown\""
        );
        let assets: std::collections::BTreeSet<_> =
            Hairstyle::ALL.iter().filter_map(|h| h.asset()).collect();
        assert_eq!(assets.len(), 10);
    }
}
