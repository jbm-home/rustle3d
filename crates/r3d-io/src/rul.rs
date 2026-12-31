//! The grade rule table that goes with a DXF-AAMA pattern (`.rul`,
//! docs/specs/86): a text file with the sizes and, for each numbered rule,
//! how far a point moves in every size from where it is in the sample
//! size. Written after the description of ASTM D6673 in DH Patterns and
//! Fit, "Technical services – ePattern ASTM standard" (2012), section
//! "Grading Rule Table":
//!
//! ```text
//! ASTM/D13 PROPOSAL 1 VERSION: …     header, one `NAME: value` a line
//! UNITS: METRIC                      mm, or ENGLISH: inches
//! GRADE RULE TABLE: name
//! NUMBER OF SIZES: 3
//! SIZE LIST: 36 38 40                small to large, the sample's included
//! SAMPLE SIZE: 38
//! RULE: DELTA 1                      then x and y for each size in order
//!   -5.00, 0.00 0.00, 0.00 5.00, 0.00
//! END
//! ```
//!
//! Commas, spaces, tabs and line ends all separate values.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use r3d_core::{Localizable, Message};
use r3d_geom::DVec2;

const MM_PER_INCH: f64 = 25.4;
/// A shift larger than this is not one (mm).
const MAX_SHIFT_MM: f64 = 100_000.0;

/// What a table holds.
#[derive(Clone, Debug, PartialEq)]
pub struct RuleTable {
    pub name: Option<String>,
    /// From the smallest to the largest.
    pub sizes: Vec<String>,
    /// The size the pattern is drawn in (index into `sizes`).
    pub sample: usize,
    /// By number: the shift in each size from the sample size (mm).
    pub rules: BTreeMap<i64, Vec<DVec2>>,
}

/// Why a pattern's sizes cannot be read from its table; the pattern itself
/// still can, in one size.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RuleError {
    #[error("the grade rule table cannot be read: {detail}")]
    Malformed { detail: String },
    #[error("the grade rule table has one size only")]
    OneSize,
    #[error("the pattern asks for the table `{wanted}`, this one is `{found}`")]
    OtherTable { wanted: String, found: String },
    #[error("the pattern uses rule {rule}, which is not in the table")]
    MissingRule { rule: i64 },
    #[error("no point of the pattern refers to a rule of the table")]
    Unused,
}

impl Localizable for RuleError {
    fn message(&self) -> Message {
        let text = self.to_string();
        match self {
            Self::Malformed { detail } => {
                Message::new("rules.malformed", text).arg("detail", detail)
            }
            Self::OneSize => Message::new("rules.one_size", text),
            Self::OtherTable { wanted, found } => Message::new("rules.other_table", text)
                .arg("wanted", wanted)
                .arg("found", found),
            Self::MissingRule { rule } => {
                Message::new("rules.missing_rule", text).arg("rule", rule)
            }
            Self::Unused => Message::new("rules.unused", text),
        }
    }
}

fn malformed(detail: impl Into<String>) -> RuleError {
    RuleError::Malformed {
        detail: detail.into(),
    }
}

fn values(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| c == ',' || c.is_whitespace())
        .filter(|v| !v.is_empty())
}

/// `line` after `label`, case aside.
fn after<'a>(line: &'a str, label: &str) -> Option<&'a str> {
    let head = line.get(..label.len())?;
    head.eq_ignore_ascii_case(label)
        .then(|| line.get(label.len()..).unwrap_or_default().trim())
}

/// Read a table.
pub fn read(bytes: &[u8]) -> Result<RuleTable, RuleError> {
    let text = match std::str::from_utf8(bytes) {
        Ok(t) => t.trim_start_matches('\u{feff}').to_owned(),
        // An old code page: Latin-1 keeps the digits.
        Err(_) => bytes.iter().map(|&b| char::from(b)).collect(),
    };
    let mut name = None;
    let mut mm = 1.0;
    let mut sizes: Vec<String> = Vec::new();
    let mut count: Option<usize> = None;
    let mut sample: Option<String> = None;
    // Each rule's text, from `RULE:` to the next.
    let mut bodies: Vec<String> = Vec::new();
    let mut ended = false;
    for line in text.lines().map(str::trim) {
        if line.eq_ignore_ascii_case("END") {
            ended = true;
            break;
        }
        if let Some(rest) = after(line, "RULE:") {
            bodies.push(rest.to_owned());
        } else if let Some(body) = bodies.last_mut() {
            body.push(' ');
            body.push_str(line);
        } else if let Some(v) = after(line, "GRADE RULE TABLE:") {
            name = Some(v.to_owned()).filter(|v| !v.is_empty());
        } else if let Some(v) = after(line, "UNITS:") {
            mm = match v.to_ascii_uppercase().as_str() {
                "METRIC" => 1.0,
                "ENGLISH" => MM_PER_INCH,
                _ => return Err(malformed(format!("unknown units `{v}`"))),
            };
        } else if let Some(v) = after(line, "NUMBER OF SIZES:") {
            count = Some(
                v.parse()
                    .map_err(|_| malformed(format!("`{v}` is not a number of sizes")))?,
            );
        } else if let Some(v) = after(line, "SIZE LIST:") {
            sizes = values(v).map(str::to_owned).collect();
        } else if let Some(v) = after(line, "SAMPLE SIZE:") {
            sample = Some(v.to_owned());
        }
    }
    if sizes.is_empty() {
        return Err(malformed("no size list"));
    }
    if count.is_some_and(|n| n != sizes.len()) {
        return Err(malformed("the size list does not hold the number of sizes"));
    }
    let mut seen = BTreeSet::new();
    if let Some(twice) = sizes.iter().find(|s| !seen.insert(s.as_str())) {
        return Err(malformed(format!("size `{twice}` is listed twice")));
    }
    let sample = sample.ok_or_else(|| malformed("no sample size"))?;
    let sample = sizes
        .iter()
        .position(|s| *s == sample)
        .or_else(|| sizes.iter().position(|s| s.eq_ignore_ascii_case(&sample)))
        .ok_or_else(|| malformed(format!("sample size `{sample}` is not in the size list")))?;
    if !ended && bodies.is_empty() {
        return Err(malformed("no rule"));
    }
    let mut rules = BTreeMap::new();
    for body in &bodies {
        let (number, shifts) = rule(body, sizes.len(), mm)?;
        if shifts
            .get(sample)
            .is_some_and(|s| s.length() > MM_PER_INCH / 1000.0)
        {
            return Err(malformed(format!(
                "rule {number} moves the point in the sample size"
            )));
        }
        rules.insert(number, shifts);
    }
    if sizes.len() < 2 {
        return Err(RuleError::OneSize);
    }
    Ok(RuleTable {
        name,
        sizes,
        sample,
        rules,
    })
}

/// A rule's number and its shift in each of `sizes` sizes, in mm.
fn rule(body: &str, sizes: usize, mm: f64) -> Result<(i64, Vec<DVec2>), RuleError> {
    let mut words = values(body);
    let kind = words.next().unwrap_or_default();
    if !kind.eq_ignore_ascii_case("DELTA") {
        return Err(malformed(format!("unknown kind of rule `{kind}`")));
    }
    let number: i64 = words
        .next()
        .and_then(|w| w.parse().ok())
        .ok_or_else(|| malformed("a rule without a number"))?;
    let numbers = words
        .map(|w| {
            w.parse::<f64>()
                .ok()
                .map(|v| v * mm)
                .filter(|v| v.abs() <= MAX_SHIFT_MM)
                .ok_or_else(|| malformed(format!("`{w}` in rule {number} is not a shift")))
        })
        .collect::<Result<Vec<f64>, _>>()?;
    if numbers.len() != 2 * sizes {
        return Err(malformed(format!(
            "rule {number} has {} values for {sizes} sizes",
            numbers.len()
        )));
    }
    let (pairs, _) = numbers.as_chunks::<2>();
    Ok((number, pairs.iter().map(|p| DVec2::from(*p)).collect()))
}

/// When a table was made, as it says it.
#[derive(Clone, Debug)]
pub struct Created {
    /// `dd-mm-yyyy`.
    pub date: String,
    /// `hh:mm`.
    pub time: String,
}

/// The names of `sizes` as a table can hold them: no separator in a name,
/// none twice, case aside.
pub fn size_names<'a>(sizes: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    sizes
        .into_iter()
        .map(|name| {
            let plain = values(name).collect::<Vec<_>>().join("_");
            let mut free = plain.clone();
            let mut k = 2;
            while !seen.insert(free.to_lowercase()) {
                free = format!("{plain}_{k}");
                k += 1;
            }
            free
        })
        .collect()
}

/// Shifts to a hundredth of a millimetre, as a table gives them.
pub(crate) type Shifts = Vec<[i64; 2]>;

/// The table text, in millimetres; `rules` are numbered from 1.
pub(crate) fn write(
    name: &str,
    created: &Created,
    sizes: &[String],
    sample: usize,
    rules: &[Shifts],
) -> String {
    let mut out = String::new();
    let sample = sizes.get(sample).map_or("", String::as_str);
    let _ = write!(
        out,
        "ASTM/D13 PROPOSAL 1 VERSION: D 6673-04\n\
         AUTHOR: RUSTLE3D\n\
         CREATION DATE: {}\n\
         CREATION TIME: {}\n\
         UNITS: METRIC\n\
         GRADE RULE TABLE: {name}\n\
         NUMBER OF SIZES: {}\n\
         SIZE LIST: {}\n\
         SAMPLE SIZE: {sample}\n",
        created.date,
        created.time,
        sizes.len(),
        sizes.join(" "),
    );
    for (k, shifts) in rules.iter().enumerate() {
        let _ = write!(out, "RULE: DELTA {}", k + 1);
        for (i, [x, y]) in shifts.iter().enumerate() {
            let gap = if i % 4 == 0 { "\n  " } else { " " };
            let (x, y) = (*x as f64 / 100.0, *y as f64 / 100.0);
            let _ = write!(out, "{gap}{x:.2}, {y:.2}");
        }
        out.push('\n');
    }
    out.push_str("END\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const TABLE: &str = "ASTM/D13 PROPOSAL 1 VERSION: D 6673-04\r\nUNITS: ENGLISH\r\n\
GRADE RULE TABLE: Skirt\r\nNUMBER OF SIZES: 3\r\nSIZE LIST: S M\tL\r\nSAMPLE SIZE: m\r\n\
RULE: DELTA 1\r\n -0.5, 0 0,0\r\n 1.0,0.25\r\nRULE: DELTA,-7,0 0 0 0 0 0\r\nEND\r\n";

    #[test]
    fn values_are_apart_by_any_separator() {
        let t = read(TABLE.as_bytes()).unwrap();
        assert_eq!(t.name.as_deref(), Some("Skirt"));
        assert_eq!(t.sizes, ["S", "M", "L"]);
        assert_eq!(t.sample, 1);
        let first = [
            DVec2::new(-12.7, 0.0),
            DVec2::ZERO,
            DVec2::new(25.4, 25.4 * 0.25),
        ];
        assert_eq!(t.rules[&1], first);
        assert_eq!(t.rules[&-7], [DVec2::ZERO; 3]);
    }

    #[test]
    fn what_is_wrong_is_said() {
        let with = |from: &str, to: &str| {
            assert!(TABLE.contains(from), "{from}");
            read(TABLE.replace(from, to).as_bytes()).unwrap_err()
        };
        let detail = |e: RuleError| match e {
            RuleError::Malformed { detail } => detail,
            e => panic!("{e:?}"),
        };
        assert!(detail(with("1.0,0.25", "1.0")).contains("5 values for 3 sizes"));
        assert!(detail(with("1.0,0.25", "1.0,NaN")).contains("not a shift"));
        assert!(detail(with("SIZE LIST", "SIZES")).contains("no size list"));
        assert!(detail(with("SIZES: 3", "SIZES: 4")).contains("number of sizes"));
        assert!(detail(with("SIZE: m", "SIZE: XL")).contains("XL"));
        assert!(detail(with("0,0\r", "2,0\r")).contains("sample size"));
        assert!(detail(with("S M\tL", "S M S")).contains("twice"));
        let one = "SIZE LIST: M\nSAMPLE SIZE: M\nRULE: DELTA 1 0 0\nEND\n";
        assert_eq!(read(one.as_bytes()), Err(RuleError::OneSize));
    }

    #[test]
    fn a_table_written_is_read_back() {
        let sizes = size_names(["XS", "12 mois", "été", "xs"]);
        assert_eq!(sizes, ["XS", "12_mois", "été", "xs_2"]);
        let created = Created {
            date: "31-12-2026".into(),
            time: "12:00".into(),
        };
        let rules = vec![vec![[-501, 7], [0, 0], [499, -7], [1000, 0]]];
        let t = read(write("Chemise", &created, &sizes, 1, &rules).as_bytes()).unwrap();
        assert_eq!((t.sizes, t.sample), (sizes, 1));
        assert_eq!(t.rules[&1][0], DVec2::new(-5.01, 0.07));
        assert_eq!(t.rules[&1][3], DVec2::new(10.0, 0.0));
    }

    proptest! {
        #[test]
        fn any_text_is_read_or_refused(text in "\\PC*") {
            let _ = read(text.as_bytes());
        }

        #[test]
        fn a_damaged_table_is_read_or_refused(
            at in 0..TABLE.len(),
            cut in 0..TABLE.len(),
            byte in any::<u8>(),
        ) {
            let mut bytes = TABLE.as_bytes().to_vec();
            bytes[at] = byte;
            let _ = read(&bytes);
            let _ = read(&bytes[..cut]);
        }
    }
}
