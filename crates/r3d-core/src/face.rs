//! The avatar's face (spec 62): the built-in body's own, or one of the
//! others made from MakeHuman's face targets, all with the same slight
//! smile. Numbered, the body pack holding each one's shape as its
//! `face-NN` target.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A face, 1 (the body's own) to [`Face::COUNT`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct Face(u8);

impl Face {
    /// How many faces there are.
    pub const COUNT: u8 = 13;
    /// Offered for men only.
    const MEN_ONLY: u8 = 6;
    /// Offered for women only (a softer face 6).
    const WOMEN_ONLY: u8 = 13;

    /// Face `number`, if there is one.
    pub fn new(number: u8) -> Option<Self> {
        (1..=Self::COUNT).contains(&number).then_some(Self(number))
    }

    pub fn number(self) -> u8 {
        self.0
    }

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Its target in the body pack, none for the body's own face.
    pub fn target(self) -> Option<String> {
        (self.0 > 1).then(|| format!("face-{:02}", self.0))
    }

    /// The faces offered for a body of `masculinity` (0 feminine, 1
    /// masculine), in order: twelve each, face 6 for men, 13 for women.
    pub fn offered(masculinity: f64) -> Vec<Self> {
        let left_out = if masculinity < 0.5 {
            Self::MEN_ONLY
        } else {
            Self::WOMEN_ONLY
        };
        (1..=Self::COUNT)
            .filter(|n| *n != left_out)
            .map(Self)
            .collect()
    }
}

impl Default for Face {
    fn default() -> Self {
        Self(1)
    }
}

impl TryFrom<u8> for Face {
    type Error = String;

    fn try_from(number: u8) -> Result<Self, Self::Error> {
        Self::new(number).ok_or_else(|| format!("no face {number} (1 to {})", Self::COUNT))
    }
}

impl From<Face> for u8 {
    fn from(face: Face) -> Self {
        face.0
    }
}

impl JsonSchema for Face {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Face".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "integer",
            "minimum": 1,
            "maximum": Self::COUNT,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbered_in_files_and_named_in_the_pack() {
        let face: Face = serde_json::from_str("3").unwrap();
        assert_eq!(face.target().as_deref(), Some("face-03"));
        assert_eq!(serde_json::to_string(&face).unwrap(), "3");
        assert!(serde_json::from_str::<Face>("0").is_err());
        assert!(serde_json::from_str::<Face>("14").is_err());
        assert_eq!(Face::default().target(), None);
    }

    #[test]
    fn twelve_faces_offered_to_each() {
        let women = Face::offered(0.0);
        let men = Face::offered(1.0);
        assert_eq!((women.len(), men.len()), (12, 12));
        assert!(!women.contains(&Face(6)) && women.contains(&Face(13)));
        assert!(men.contains(&Face(6)) && !men.contains(&Face(13)));
    }
}
