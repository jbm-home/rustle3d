//! The parametric body: base mesh plus weighted morph targets.

use glam::Vec3;

use r3d_core::Measure;

use crate::measure::Landmarks;
use crate::pack::{BodyPack, Bone, Influences, PackError, Target};

/// The built-in body pack (MakeHuman CC0 assets, see `assets/avatars/`).
static BUILTIN_PACK: &[u8] = include_bytes!("../../../assets/avatars/makehuman-body.r3dbody");

/// Circumferences the model can adjust directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Girth {
    Bust,
    Waist,
    Hips,
}

impl Girth {
    pub const ALL: [Girth; 3] = [Girth::Bust, Girth::Waist, Girth::Hips];

    fn target_stem(self) -> &'static str {
        match self {
            Girth::Bust => "bust-circ",
            Girth::Waist => "waist-circ",
            Girth::Hips => "hips-circ",
        }
    }
}

/// The targets of the breasts' size (cup), `-decr` and `-incr`: they act
/// on the adult feminine body only (weighted by its femininity).
pub const CUP: &str = "breast-cup";
/// How far the cup target is pushed: past 1.5 the breasts of a body
/// fitted to its bust reach into the arms (in the A pose).
pub const CUP_MAX: f32 = 1.5;
/// The cup target's weight on every adult feminine body (not a child's,
/// even nearly grown: its chart has no cup): size charts are drawn for a
/// cup B (the bust about 15 cm over the underbust), which it
/// gives the women's S to XL (the XS 14 cm); without it the body model's
/// breasts make a cup AA (11 cm).
pub const CUP_BASE: f32 = 0.45;

/// The measurements besides the four that the body model can follow
/// (spec 29), each with the stems of the targets that change it, `-decr`
/// and `-incr` (both moved together: an arm is lengthened above and below
/// the elbow). The underbust is followed by the cup: the breasts grow
/// while the bust is fitted again, which narrows the chest under them.
pub const FOLLOWED: [(Measure, &[&str]); 9] = [
    (Measure::Neck, &["measure-neck-circ"]),
    (Measure::ShoulderWidth, &["measure-shoulder-dist"]),
    (
        Measure::ArmLength,
        &["measure-upperarm-length", "measure-lowerarm-length"],
    ),
    (Measure::UpperArm, &["measure-upperarm-circ"]),
    (Measure::Underbust, &[CUP]),
    (Measure::BackWaistLength, &["measure-napetowaist-dist"]),
    (Measure::HipHeight, &["measure-waisttohip-dist"]),
    (
        Measure::InsideLeg,
        &["measure-upperleg-height", "measure-lowerleg-height"],
    ),
    (Measure::Thigh, &["measure-thigh-circ"]),
];

/// Whether [`FOLLOWED`]'s target `i` is the cup's.
fn is_cup(i: usize) -> bool {
    FOLLOWED
        .get(i)
        .is_some_and(|(_, stems)| stems.contains(&CUP))
}

/// The range of the weight of [`FOLLOWED`]'s target `i`, its value in
/// [`BodyShape::followed`] (the cup's is added to [`CUP_BASE`]).
pub fn follow_range(i: usize) -> (f32, f32) {
    if is_cup(i) {
        (-1.0 - CUP_BASE, CUP_MAX - CUP_BASE)
    } else {
        (-1.0, MAX_EXTRAPOLATION)
    }
}

/// Shape parameters. All are dimensionless; `0` is the neutral base body.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BodyShape {
    /// 0 = feminine, 1 = masculine.
    pub masculinity: f32,
    /// -1 = slim, 1 = heavy (up to [`MAX_EXTRAPOLATION`]).
    pub weight: f32,
    /// -1 = short proportions, 1 = tall proportions (before exact scaling).
    pub stature: f32,
    /// Local girth adjustments, -1..1 (up to [`MAX_EXTRAPOLATION`]), in
    /// [`Girth::ALL`] order.
    pub girths: [f32; 3],
    /// Adjustments of the measurements of [`FOLLOWED`], in its order,
    /// within [`follow_range`].
    pub followed: [f32; FOLLOWED.len()],
    /// A child's age in years ([`AGES`]); `None` is an adult.
    pub age_years: Option<f32>,
}

/// The ages the model has bodies for (years): a baby's, a child's and an
/// adult's (MakeHuman's "baby", "child" and "young"), each with the
/// suffix of its targets' names. A body between two of them mixes their
/// targets linearly in age, as MakeHuman's age modifier does.
pub const AGES: [(f32, &str); 3] = [(1.0, "-baby"), (11.0, "-child"), (25.0, "")];

/// The targets' suffixes for `age` (`None`: adult), each with its weight.
fn age_mix(age: Option<f32>) -> Vec<(&'static str, f32)> {
    let Some(a) = age else {
        return vec![("", 1.0)];
    };
    let a = a.clamp(AGES[0].0, AGES[2].0);
    for pair in AGES.windows(2) {
        if let [(lo, young), (hi, old)] = *pair
            && a <= hi
        {
            let t = (a - lo) / (hi - lo);
            return vec![(young, 1.0 - t), (old, t)];
        }
    }
    vec![("", 1.0)]
}

/// Targets are linear, so they can be pushed past their authored range to
/// reach larger sizes. 1.8 stopped the women's chart at 50; past a weight
/// of about 2.4 the arms meet the torso (in the A pose) and the girths
/// cannot be measured, which the fit's backtracking stops short of: the
/// women's 56 is the one chart size it cannot reach (≈ 5 cm short).
pub const MAX_EXTRAPOLATION: f32 = 3.0;

/// Pairs of targets selected by a signed parameter.
struct Signed<'a> {
    negative: &'a Target,
    positive: &'a Target,
}

/// The body model, with its targets resolved by name once.
#[derive(Debug, Clone)]
pub struct BodyModel {
    pack: BodyPack,
    landmarks: Landmarks,
    /// Vertices smoothed like a dress form's (around the bust apexes):
    /// each with its smoothing weight (0..1) and its neighbours.
    smoothed: Vec<(u32, f32, Vec<u32>)>,
}

/// Radius of the smoothed area around each bust apex (m). The nipples are
/// narrower than the cloth's vertex spacing, so they would poke through
/// any garment; dress forms are smooth there too.
const SMOOTH_RADIUS_M: f32 = 0.05;
const SMOOTH_PASSES: usize = 30;

impl BodyModel {
    /// The built-in MakeHuman-based body.
    pub fn builtin() -> Result<Self, PackError> {
        Self::from_pack(BodyPack::from_bytes(BUILTIN_PACK)?)
    }

    /// The built-in body, loaded once and shared (it embeds a few MB of
    /// geometry).
    pub fn shared() -> Result<&'static Self, PackError> {
        static MODEL: std::sync::OnceLock<Result<BodyModel, PackError>> =
            std::sync::OnceLock::new();
        MODEL
            .get_or_init(Self::builtin)
            .as_ref()
            .map_err(Clone::clone)
    }

    pub fn from_pack(pack: BodyPack) -> Result<Self, PackError> {
        let mut required = Vec::new();
        for sex in ["female", "male"] {
            for (_, age) in AGES {
                required.push(format!("gender-{sex}{age}"));
                for end in ["min", "max"] {
                    required.push(format!("weight-{sex}{age}-{end}"));
                    required.push(format!("height-{sex}{age}-{end}"));
                }
            }
        }
        for g in Girth::ALL {
            for dir in ["decr", "incr"] {
                required.push(format!("measure-{}-{dir}", g.target_stem()));
            }
        }
        for stem in FOLLOWED.iter().flat_map(|(_, stems)| stems.iter()) {
            for dir in ["decr", "incr"] {
                required.push(format!("{stem}-{dir}"));
            }
        }
        if let Some(missing) = required.iter().find(|n| pack.target(n).is_none()) {
            return Err(PackError::Invalid(format!("missing target {missing}")));
        }
        let mut model = Self {
            pack,
            landmarks: Landmarks { bust: [0, 0] },
            smoothed: Vec::new(),
        };
        let base = model.positions(&BodyShape::default());
        model.landmarks = Landmarks::find(&base);
        // The nipples stand out on the feminine body: find them there (the
        // topology is shared, so the same vertices are smoothed on every
        // body).
        let feminine = model.positions(&BodyShape {
            masculinity: 0.0,
            ..BodyShape::default()
        });
        let apexes: Vec<Vec3> = Landmarks::find(&feminine)
            .bust
            .iter()
            .filter_map(|i| feminine.get(*i as usize).copied())
            .collect();
        let mut neighbours = vec![Vec::new(); base.len()];
        for t in &model.pack.triangles {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                for (from, to) in [(a, b), (b, a)] {
                    if let Some(list) = neighbours.get_mut(from as usize)
                        && !list.contains(&to)
                    {
                        list.push(to);
                    }
                }
            }
        }
        model.smoothed = feminine
            .iter()
            .zip(neighbours)
            .enumerate()
            .filter_map(|(i, (p, near))| {
                let d = apexes
                    .iter()
                    .map(|a| a.distance(*p))
                    .fold(f32::MAX, f32::min);
                let w = 1.0 - d / SMOOTH_RADIUS_M;
                (w > 0.0).then_some((i as u32, w, near))
            })
            .collect();
        Ok(model)
    }

    pub fn landmarks(&self) -> &Landmarks {
        &self.landmarks
    }

    pub fn provenance(&self) -> &str {
        &self.pack.provenance
    }

    pub fn triangles(&self) -> &[[u32; 3]] {
        &self.pack.triangles
    }

    /// How the body is drawn in a skin tone: texture coordinates, eyes.
    pub fn look(&self) -> &crate::pack::Look {
        &self.pack.look
    }

    /// The skeleton's bones, parents first; their joints are in
    /// [`Shaped::joints`].
    pub fn bones(&self) -> &[Bone] {
        &self.pack.bones
    }

    /// The vertices of the pack's own body, which its shoes are on.
    pub(crate) fn base(&self) -> &[Vec3] {
        &self.pack.positions
    }

    /// Each vertex's skin weights.
    pub fn weights(&self) -> &[Influences] {
        &self.pack.weights
    }

    /// The offsets of `face`'s head (spec 62), none for the body's own.
    pub fn face(&self, face: r3d_core::Face) -> Option<&Target> {
        self.get(&face.target()?)
    }

    fn get(&self, name: &str) -> Option<&Target> {
        self.pack.target(name)
    }

    fn signed(&self, negative: &str, positive: &str) -> Option<Signed<'_>> {
        Some(Signed {
            negative: self.get(negative)?,
            positive: self.get(positive)?,
        })
    }

    /// The targets a shape applies, with their weights.
    fn weighted_targets(&self, shape: &BodyShape) -> Vec<(&Target, f32)> {
        let m = shape.masculinity.clamp(0.0, 1.0);
        let mut list = Vec::new();
        for (sex, s) in [("female", 1.0 - m), ("male", m)] {
            for (age, a) in age_mix(shape.age_years) {
                let w = s * a;
                list.extend(self.get(&format!("gender-{sex}{age}")).map(|t| (t, w)));
                let weight = self.signed(
                    &format!("weight-{sex}{age}-min"),
                    &format!("weight-{sex}{age}-max"),
                );
                list.extend(pick(weight, shape.weight, w));
                let stature = self.signed(
                    &format!("height-{sex}{age}-min"),
                    &format!("height-{sex}{age}-max"),
                );
                list.extend(pick(stature, shape.stature, w));
            }
        }
        for (g, value) in Girth::ALL.iter().zip(shape.girths) {
            let stem = g.target_stem();
            let pair = self.signed(
                &format!("measure-{stem}-decr"),
                &format!("measure-{stem}-incr"),
            );
            list.extend(pick(pair, value, 1.0));
        }
        // The adult feminine part of the body.
        let feminine_adult = (1.0 - m)
            * age_mix(shape.age_years)
                .iter()
                .filter(|(age, _)| age.is_empty())
                .map(|(_, w)| w)
                .sum::<f32>();
        for (i, ((_, stems), value)) in FOLLOWED.iter().zip(shape.followed).enumerate() {
            let (min, max) = follow_range(i);
            let base = if is_cup(i) && shape.age_years.is_none() {
                CUP_BASE
            } else {
                0.0
            };
            let value = value.clamp(min, max) + base;
            for stem in *stems {
                let pair = self.signed(&format!("{stem}-decr"), &format!("{stem}-incr"));
                let scale = if *stem == CUP { feminine_adult } else { 1.0 };
                list.extend(pick(pair, value, scale));
            }
        }
        list.retain(|(_, w)| *w != 0.0);
        list
    }

    /// Vertex positions for a shape, with the feet on the ground (y = 0).
    pub fn positions(&self, shape: &BodyShape) -> Vec<Vec3> {
        self.shaped(shape).positions
    }

    /// Vertex and joint positions for a shape, with the feet on the
    /// ground (y = 0).
    pub fn shaped(&self, shape: &BodyShape) -> Shaped {
        let mut out = self.pack.positions.clone();
        let mut joints = self.pack.joints.clone();
        for (t, w) in self.weighted_targets(shape) {
            for (v, o) in t.vertices.iter().zip(&t.offsets) {
                if let Some(p) = out.get_mut(*v as usize) {
                    *p += *o * w;
                }
            }
            for (j, o) in t.joints.iter().zip(&t.joint_offsets) {
                if let Some(p) = joints.get_mut(*j as usize) {
                    *p += *o * w;
                }
            }
        }
        for _ in 0..SMOOTH_PASSES {
            let moves: Vec<(usize, Vec3)> = self
                .smoothed
                .iter()
                .filter_map(|(i, w, near)| {
                    let p = *out.get(*i as usize)?;
                    let sum: Vec3 = near.iter().filter_map(|n| out.get(*n as usize)).sum();
                    let mean = sum / near.len().max(1) as f32;
                    Some((*i as usize, p + (mean - p) * 0.5 * w))
                })
                .collect();
            for (i, p) in moves {
                if let Some(slot) = out.get_mut(i) {
                    *slot = p;
                }
            }
        }
        let floor = out.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        if floor.is_finite() {
            for p in out.iter_mut().chain(&mut joints) {
                p.y -= floor;
            }
        }
        Shaped {
            positions: out,
            joints,
        }
    }
}

/// A shaped body: its vertices and its skeleton's joints (m).
#[derive(Debug, Clone, PartialEq)]
pub struct Shaped {
    pub positions: Vec<Vec3>,
    pub joints: Vec<Vec3>,
}

/// The target a signed parameter selects, weighted by its magnitude.
fn pick<'a>(pair: Option<Signed<'a>>, value: f32, scale: f32) -> Option<(&'a Target, f32)> {
    let pair = pair?;
    let v = value.clamp(-1.0, MAX_EXTRAPOLATION);
    let t = if v < 0.0 {
        pair.negative
    } else {
        pair.positive
    };
    Some((t, v.abs() * scale))
}

/// Area-weighted vertex normals.
pub fn vertex_normals(positions: &[Vec3], triangles: &[[u32; 3]]) -> Vec<Vec3> {
    let mut normals = vec![Vec3::ZERO; positions.len()];
    for t in triangles {
        let [a, b, c] = t.map(|i| i as usize);
        let (Some(pa), Some(pb), Some(pc)) = (positions.get(a), positions.get(b), positions.get(c))
        else {
            continue;
        };
        let n = (*pb - *pa).cross(*pc - *pa);
        for i in [a, b, c] {
            normals[i] += n;
        }
    }
    normals.iter().map(|n| n.normalize_or(Vec3::Y)).collect()
}
