//! The avatar's faces (spec 62): mixes of MakeHuman's CC0 face targets,
//! on the head alone, written to the body pack as `face-NN` targets.
//!
//! Face 01 is the body's own face (no target). Each other face is a
//! weighted sum of MakeHuman targets (head shape, nose, mouth, eyes,
//! chin, cheeks), our own recipes chosen by the maintainer from contact
//! sheets. Faces 02 to 04 and parts of 10 to 12 take the head of one of
//! MakeHuman's three young adult populations minus their average (the
//! mean of the female and male bodies), so they stay faces of the same
//! body. The sum is then cut to the head: the head's overall move and
//! scale are taken out by a least-squares similarity fit on the rigid
//! head (otherwise the neck changes and the stature fit moves the whole
//! body), and each offset is weighted by a smoothstep of the head bone's
//! skin weight from 0.5 to 1 (our own method).

use std::collections::BTreeMap;

use glam::Vec3;

/// Offsets of OBJ vertices (m).
type Offsets = BTreeMap<u32, Vec3>;

/// A term of a recipe: a target under `targets/` (without `.target`);
/// `LR:dir/name` for both `dir/l-name` and `dir/r-name`; `ethnic:x` for
/// the young adult head of population `x` minus the three's average.
type Recipe = &'static [(&'static str, f32)];

/// The faces after the body's own (face 01), from 02 on.
const FACES: [(&str, Recipe); 12] = [
    ("02", &[("ethnic:african", 1.0)]),
    ("03", &[("ethnic:asian", 1.0)]),
    ("04", &[("ethnic:caucasian", 1.0)]),
    (
        "05",
        &[
            ("head/head-oval", 0.4),
            ("nose/nose-scale-horiz-decr", 0.3),
            ("nose/nose-point-down", 0.15),
            ("mouth/mouth-upperlip-volume-incr", 0.2),
            ("mouth/mouth-lowerlip-volume-incr", 0.3),
            ("chin/chin-width-decr", 0.3),
            ("LR:cheek/cheek-bones-incr", 0.3),
            ("chin/chin-height-incr", 0.15),
        ],
    ),
    (
        "06",
        &[
            ("head/head-square", 0.7),
            ("chin/chin-width-incr", 0.5),
            ("chin/chin-prominent-incr", 0.4),
            ("nose/nose-hump-incr", 0.4),
            ("nose/nose-scale-vert-incr", 0.3),
            ("mouth/mouth-scale-horiz-incr", 0.2),
            ("eyebrows/eyebrows-trans-down", 0.4),
        ],
    ),
    (
        "07",
        &[
            ("head/head-round", 0.35),
            ("LR:cheek/cheek-volume-incr", 0.2),
            ("nose/nose-point-width-incr", 0.3),
            ("LR:eyes/eye-scale-incr", 0.2),
        ],
    ),
    (
        "08",
        &[
            ("head/head-rectangular", 0.2),
            ("head/head-scale-horiz-decr", 0.15),
            ("nose/nose-scale-vert-incr", 0.3),
            ("nose/nose-greek-incr", 0.3),
            ("LR:eyes/eye-scale-decr", 0.1),
        ],
    ),
    (
        "09",
        &[
            ("head/head-invertedtriangular", 0.4),
            ("LR:cheek/cheek-bones-incr", 0.25),
            ("chin/chin-triangle", 0.4),
            ("mouth/mouth-cupidsbow-incr", 0.5),
            ("mouth/mouth-upperlip-volume-incr", 0.5),
            ("LR:eyes/eye-scale-incr", 0.2),
            ("LR:eyes/eye-corner1-up", 0.3),
        ],
    ),
    (
        "10",
        &[
            ("ethnic:african", 0.7),
            ("head/head-round", 0.2),
            ("mouth/mouth-lowerlip-volume-incr", 0.4),
            ("nose/nose-flaring-incr", 0.3),
            ("LR:cheek/cheek-bones-incr", 0.3),
        ],
    ),
    (
        "11",
        &[
            ("ethnic:asian", 0.7),
            ("head/head-oval", 0.4),
            ("LR:eyes/eye-scale-decr", 0.2),
            ("nose/nose-scale-horiz-decr", 0.3),
            ("chin/chin-width-decr", 0.3),
            ("mouth/mouth-scale-horiz-decr", 0.2),
        ],
    ),
    (
        "12",
        &[
            ("ethnic:caucasian", 0.7),
            ("head/head-diamond", 0.5),
            ("nose/nose-hump-incr", 0.5),
            ("nose/nose-point-down", 0.3),
            ("chin/chin-prominent-incr", 0.4),
            ("mouth/mouth-upperlip-volume-decr", 0.3),
            ("LR:eyes/eye-bag-incr", 0.3),
        ],
    ),
    (
        "13",
        &[
            ("head/head-square", 0.35),
            ("chin/chin-prominent-incr", 0.35),
            ("nose/nose-hump-incr", 0.3),
            ("nose/nose-scale-vert-incr", 0.2),
            ("mouth/mouth-scale-horiz-incr", 0.15),
        ],
    ),
];

/// Above this head skin weight a vertex moves with the head alone.
const RIGID_HEAD: f32 = 0.99;
/// The head skin weights the cut fades over.
const FADE: (f32, f32) = (0.5, 1.0);

/// Each face's offsets (OBJ vertex → metres), named `face-NN`.
///
/// `get` reads a target file under `targets/` (and records it), `head`
/// gives an OBJ vertex's head skin weight, `all` every OBJ vertex.
pub fn faces(
    get: &mut impl FnMut(&str) -> Result<BTreeMap<u32, Vec3>, String>,
    head: impl Fn(u32) -> f32,
    all: &[Vec3],
) -> Result<Vec<(String, Offsets)>, String> {
    let mut read: BTreeMap<String, BTreeMap<u32, Vec3>> = BTreeMap::new();
    let mut out = Vec::new();
    for (name, recipe) in FACES {
        let mut sum: BTreeMap<u32, Vec3> = BTreeMap::new();
        for (term, weight) in recipe {
            for key in keys(term) {
                if !read.contains_key(&key) {
                    let map = match key.strip_prefix("ethnic:") {
                        Some(population) => population_head(get, population)?,
                        None => get(&format!("{key}.target"))?,
                    };
                    read.insert(key.clone(), map);
                }
                for (v, o) in read.get(&key).into_iter().flatten() {
                    *sum.entry(*v).or_default() += *o * *weight;
                }
            }
        }
        remove_similarity(&mut sum, &head, all);
        let cut = sum
            .into_iter()
            .filter_map(|(v, d)| {
                let t = ((head(v) - FADE.0) / (FADE.1 - FADE.0)).clamp(0.0, 1.0);
                let w = t * t * (3.0 - 2.0 * t);
                (w > 0.0).then_some((v, d * w))
            })
            .collect();
        out.push((format!("face-{name}"), cut));
    }
    Ok(out)
}

/// The target keys a recipe term reads.
fn keys(term: &str) -> Vec<String> {
    match term.strip_prefix("LR:") {
        Some(rest) => {
            let (dir, file) = rest.split_once('/').unwrap_or(("", rest));
            vec![format!("{dir}/l-{file}"), format!("{dir}/r-{file}")]
        }
        None => vec![term.to_owned()],
    }
}

/// A young adult population's body minus the three populations' average,
/// the mean of the female and male bodies.
fn population_head(
    get: &mut impl FnMut(&str) -> Result<BTreeMap<u32, Vec3>, String>,
    population: &str,
) -> Result<BTreeMap<u32, Vec3>, String> {
    let mut sum: BTreeMap<u32, Vec3> = BTreeMap::new();
    for sex in ["female", "male"] {
        let mut read = |p: &str| get(&format!("macrodetails/{p}-{sex}-young.target"));
        let all = [read("african")?, read("asian")?, read("caucasian")?];
        for (v, o) in read(population)? {
            *sum.entry(v).or_default() += o * 0.5;
        }
        for map in &all {
            for (v, o) in map {
                *sum.entry(*v).or_default() -= *o * (0.5 / 3.0);
            }
        }
    }
    Ok(sum)
}

/// Take out of `offsets` the translation and uniform scale that best
/// match it on the rigid head (least squares), so the head keeps its
/// place and size.
fn remove_similarity(offsets: &mut BTreeMap<u32, Vec3>, head: &impl Fn(u32) -> f32, all: &[Vec3]) {
    let rigid: Vec<(Vec3, Vec3)> = offsets
        .iter()
        .filter(|(v, _)| head(**v) > RIGID_HEAD)
        .filter_map(|(v, d)| Some((*all.get(*v as usize)?, *d)))
        .collect();
    if rigid.is_empty() {
        return;
    }
    let n = rigid.len() as f32;
    let centre = rigid.iter().map(|r| r.0).sum::<Vec3>() / n;
    let shift = rigid.iter().map(|r| r.1).sum::<Vec3>() / n;
    let num: f32 = rigid
        .iter()
        .map(|(p, d)| (*p - centre).dot(*d - shift))
        .sum();
    let den: f32 = rigid
        .iter()
        .map(|(p, _)| (*p - centre).length_squared())
        .sum();
    let scale = if den > 0.0 { num / den } else { 0.0 };
    for (v, d) in offsets.iter_mut() {
        if let Some(p) = all.get(*v as usize) {
            *d -= shift + (*p - centre) * scale;
        }
    }
}
