//! The avatar's underwear (spec 58): a top and a bottom, each chosen or
//! left to the body, in one colour, shown or hidden. Painted on the
//! built-in body in a skin tone; nothing to do with the drape.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::model::Body;

/// The top worn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum UnderwearTop {
    /// As the body goes: a bra for a woman or a girl of 11 or more.
    #[default]
    Auto,
    None,
    Bra,
}

/// The bottom worn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum UnderwearBottom {
    /// As the body goes: boxers for a man, briefs otherwise.
    #[default]
    Auto,
    None,
    Briefs,
    Boxers,
}

/// The underwear's colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum UnderwearColour {
    #[default]
    Charcoal,
    Black,
    White,
    Beige,
    Navy,
    Rose,
}

impl UnderwearColour {
    pub const ALL: [UnderwearColour; 6] = [
        UnderwearColour::Charcoal,
        UnderwearColour::Black,
        UnderwearColour::White,
        UnderwearColour::Beige,
        UnderwearColour::Navy,
        UnderwearColour::Rose,
    ];

    /// Its colour, sRGB `0xRRGGBB` (our own picks).
    pub fn rgb(self) -> u32 {
        match self {
            UnderwearColour::Charcoal => 0x3A3D42,
            UnderwearColour::Black => 0x1C1C1E,
            UnderwearColour::White => 0xEDEBE6,
            UnderwearColour::Beige => 0xCDB49A,
            UnderwearColour::Navy => 0x22304A,
            UnderwearColour::Rose => 0xC98C93,
        }
    }
}

/// A piece the body wears, `auto` resolved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Piece {
    Bra,
    Briefs,
    Boxers,
}

/// The age from which a girl's `auto` top is a bra (years).
pub const BRA_FROM_YEARS: f64 = 11.0;

/// The avatar's underwear.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct Underwear {
    #[serde(default)]
    pub top: UnderwearTop,
    #[serde(default)]
    pub bottom: UnderwearBottom,
    #[serde(default)]
    pub colour: UnderwearColour,
    /// False hides it, the choice kept.
    #[serde(default = "shown")]
    pub shown: bool,
}

fn shown() -> bool {
    true
}

impl Default for Underwear {
    fn default() -> Self {
        Self {
            top: UnderwearTop::Auto,
            bottom: UnderwearBottom::Auto,
            colour: UnderwearColour::Charcoal,
            shown: true,
        }
    }
}

impl Underwear {
    pub fn is_default(&self) -> bool {
        *self == Underwear::default()
    }

    /// The top and bottom `body` wears (`auto` resolved), shown or not.
    pub fn worn(&self, body: &Body) -> (Option<Piece>, Option<Piece>) {
        let feminine = body.masculinity < 0.5;
        let top = match self.top {
            UnderwearTop::None => None,
            UnderwearTop::Bra => Some(Piece::Bra),
            UnderwearTop::Auto => {
                let grown = body.age_years.is_none_or(|a| a >= BRA_FROM_YEARS);
                (feminine && grown).then_some(Piece::Bra)
            }
        };
        let bottom = match self.bottom {
            UnderwearBottom::None => None,
            UnderwearBottom::Briefs => Some(Piece::Briefs),
            UnderwearBottom::Boxers => Some(Piece::Boxers),
            UnderwearBottom::Auto if body.age_years.is_none() && !feminine => Some(Piece::Boxers),
            UnderwearBottom::Auto => Some(Piece::Briefs),
        };
        (top, bottom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(masculinity: f64, age_years: Option<f64>) -> Body {
        Body {
            masculinity,
            height_cm: 160.0,
            bust_cm: 88.0,
            waist_cm: 70.0,
            hips_cm: 95.0,
            age_years,
        }
    }

    #[test]
    fn auto_follows_the_body() {
        let u = Underwear::default();
        let (bra, briefs, boxers) = (Some(Piece::Bra), Some(Piece::Briefs), Some(Piece::Boxers));
        assert_eq!(u.worn(&body(0.0, None)), (bra, briefs));
        assert_eq!(u.worn(&body(1.0, None)), (None, boxers));
        assert_eq!(u.worn(&body(0.0, Some(11.0))), (bra, briefs));
        assert_eq!(u.worn(&body(0.0, Some(10.0))), (None, briefs));
        assert_eq!(u.worn(&body(1.0, Some(14.0))), (None, briefs));
        let chosen = Underwear {
            top: UnderwearTop::None,
            bottom: UnderwearBottom::Boxers,
            ..u
        };
        assert_eq!(chosen.worn(&body(0.0, None)), (None, boxers));
    }

    #[test]
    fn defaults_are_left_out_of_files() {
        let u: Underwear = serde_json::from_str(r#"{"colour": "navy"}"#).unwrap();
        assert!(u.shown);
        assert_eq!(u.top, UnderwearTop::Auto);
        assert!(!u.is_default());
        assert!(
            serde_json::from_str::<Underwear>("{}")
                .unwrap()
                .is_default()
        );
    }
}
