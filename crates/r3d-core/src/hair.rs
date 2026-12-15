//! The avatar's hair (spec 52): a hairstyle, or none, and its colour.
//! Drawn on the built-in body in a skin tone, whose eyebrows take the
//! colour too.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A hairstyle: MakeHuman's, from its system assets (CC0, numbered where
/// it has several of a kind) or its community's hair packs (spec 61: CC0
/// or CC-BY, their authors in assets/avatars/README.md); the names are
/// our own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Hairstyle {
    /// No hair.
    #[default]
    None,
    Short1,
    Short2,
    Short3,
    Short4,
    Afro,
    Messy,
    Crew,
    Layered,
    SidePart,
    Bob1,
    Bob2,
    BobCut,
    BluntBob,
    BluntBobFringe,
    CurledBob,
    CurledBobFringe,
    InvertedBob,
    InvertedBobFringe,
    AsymmetricBob,
    ShortBob,
    ShoulderBob,
    Long,
    LongStraight,
    LongLoose,
    LongSidePart,
    LongFringe,
    Shaggy,
    Tousled,
    LongFlower,
    Feathered,
    Ponytail,
    Braid,
    DoubleBraid,
    FrenchBraid,
    BraidedBun,
    LooseBraid,
    Bun,
    Headband,
    Updo,
    HalfUp,
    HalfUpLoose,
    BunBraids,
}

/// The kinds the hairstyles are shown in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HairGroup {
    Short,
    Bob,
    Long,
    Tied,
}

impl Hairstyle {
    /// No hair, then the hairstyles group by group.
    pub const ALL: [Hairstyle; 43] = [
        Hairstyle::None,
        Hairstyle::Short1,
        Hairstyle::Short2,
        Hairstyle::Short3,
        Hairstyle::Short4,
        Hairstyle::Afro,
        Hairstyle::Messy,
        Hairstyle::Crew,
        Hairstyle::Layered,
        Hairstyle::SidePart,
        Hairstyle::Bob1,
        Hairstyle::Bob2,
        Hairstyle::BobCut,
        Hairstyle::BluntBob,
        Hairstyle::BluntBobFringe,
        Hairstyle::CurledBob,
        Hairstyle::CurledBobFringe,
        Hairstyle::InvertedBob,
        Hairstyle::InvertedBobFringe,
        Hairstyle::AsymmetricBob,
        Hairstyle::ShortBob,
        Hairstyle::ShoulderBob,
        Hairstyle::Long,
        Hairstyle::LongStraight,
        Hairstyle::LongLoose,
        Hairstyle::LongSidePart,
        Hairstyle::LongFringe,
        Hairstyle::Shaggy,
        Hairstyle::Tousled,
        Hairstyle::LongFlower,
        Hairstyle::Feathered,
        Hairstyle::Ponytail,
        Hairstyle::Braid,
        Hairstyle::DoubleBraid,
        Hairstyle::FrenchBraid,
        Hairstyle::BraidedBun,
        Hairstyle::LooseBraid,
        Hairstyle::Bun,
        Hairstyle::Headband,
        Hairstyle::Updo,
        Hairstyle::HalfUp,
        Hairstyle::HalfUpLoose,
        Hairstyle::BunBraids,
    ];

    /// Its name in the body pack (`hair-<asset>`, MakeHuman's folder),
    /// none for no hair.
    pub fn asset(self) -> Option<&'static str> {
        Some(match self {
            Hairstyle::None => return None,
            Hairstyle::Short1 => "short01",
            Hairstyle::Short2 => "short02",
            Hairstyle::Short3 => "short03",
            Hairstyle::Short4 => "short04",
            Hairstyle::Afro => "afro01",
            Hairstyle::Messy => "cortu_short_messy_hair",
            Hairstyle::Crew => "culturalibre_hair_02",
            Hairstyle::Layered => "culturalibre_hair_05",
            Hairstyle::Feathered => "elvs_ashley_may_hair",
            Hairstyle::SidePart => "elvs_maxwell_hair",
            Hairstyle::Bob1 => "bob01",
            Hairstyle::Bob2 => "bob02",
            Hairstyle::BobCut => "littleright_bobcut_hair",
            Hairstyle::BluntBob => "toigo_blunt_bob",
            Hairstyle::BluntBobFringe => "toigo_blunt_bob_with_bangs",
            Hairstyle::CurledBob => "toigo_curled_under_bob",
            Hairstyle::CurledBobFringe => "toigo_curled_under_bob_with_bangs",
            Hairstyle::InvertedBob => "toigo_inverted_bob",
            Hairstyle::InvertedBobFringe => "toigo_inverted_bob_with_bangs",
            Hairstyle::AsymmetricBob => "elvs_katherine_hair",
            Hairstyle::ShortBob => "elvs_witchy_lil_bob",
            Hairstyle::ShoulderBob => "elvs_short_daisy_hair",
            Hairstyle::Long => "long01",
            Hairstyle::LongStraight => "culturalibre_hair_01",
            Hairstyle::LongLoose => "elvs_hazel_hair",
            Hairstyle::LongSidePart => "elvs_adrienne_hair",
            Hairstyle::LongFringe => "culturalibre_hair_18",
            Hairstyle::Shaggy => "faydaen_hair_1",
            Hairstyle::Tousled => "elvs_that_80s_babe_hair",
            Hairstyle::LongFlower => "elvs_island_princess_hair",
            Hairstyle::Ponytail => "ponytail01",
            Hairstyle::Braid => "braid01",
            Hairstyle::DoubleBraid => "elvs_double_mh_braid",
            Hairstyle::FrenchBraid => "elvs_french_braid_variation",
            Hairstyle::BraidedBun => "elvs_reverse_french_braid_bun",
            Hairstyle::LooseBraid => "elvs_unkempt_french_braid",
            Hairstyle::Bun => "rehmanpolanski_hair_bun_brown",
            Hairstyle::Headband => "sonntag78_blond_with_headband",
            Hairstyle::Updo => "elvs_50s_updo",
            Hairstyle::HalfUp => "elvs_keylth_hair",
            Hairstyle::HalfUpLoose => "elvs_lady_hippy_hair",
            Hairstyle::BunBraids => "grinsegold_wig_bun_blonde_braids",
        })
    }

    /// The kind it is shown with, none for no hair.
    pub fn group(self) -> Option<HairGroup> {
        Some(match self {
            Hairstyle::None => return None,
            Hairstyle::Short1
            | Hairstyle::Short2
            | Hairstyle::Short3
            | Hairstyle::Short4
            | Hairstyle::Afro
            | Hairstyle::Messy
            | Hairstyle::Crew
            | Hairstyle::Layered
            | Hairstyle::SidePart => HairGroup::Short,
            Hairstyle::Bob1
            | Hairstyle::Bob2
            | Hairstyle::BobCut
            | Hairstyle::BluntBob
            | Hairstyle::BluntBobFringe
            | Hairstyle::CurledBob
            | Hairstyle::CurledBobFringe
            | Hairstyle::InvertedBob
            | Hairstyle::InvertedBobFringe
            | Hairstyle::AsymmetricBob
            | Hairstyle::ShortBob
            | Hairstyle::ShoulderBob => HairGroup::Bob,
            Hairstyle::Long
            | Hairstyle::LongStraight
            | Hairstyle::LongLoose
            | Hairstyle::LongSidePart
            | Hairstyle::LongFringe
            | Hairstyle::Shaggy
            | Hairstyle::Tousled
            | Hairstyle::LongFlower
            | Hairstyle::Feathered => HairGroup::Long,
            Hairstyle::Ponytail
            | Hairstyle::Braid
            | Hairstyle::DoubleBraid
            | Hairstyle::FrenchBraid
            | Hairstyle::BraidedBun
            | Hairstyle::LooseBraid
            | Hairstyle::Bun
            | Hairstyle::Headband
            | Hairstyle::Updo
            | Hairstyle::HalfUp
            | Hairstyle::HalfUpLoose
            | Hairstyle::BunBraids => HairGroup::Tied,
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
        assert_eq!(assets.len(), Hairstyle::ALL.len() - 1);
        assert!(Hairstyle::ALL[1..].iter().all(|h| h.group().is_some()));
    }
}
