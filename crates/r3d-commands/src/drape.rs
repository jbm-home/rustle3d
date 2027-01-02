//! The sim bridge: build a cloth simulation scene from the document.
//!
//! Every placed panel is meshed (`r3d_geom::mesh`) with its boundary
//! sampled edge by edge; the two edges of a seam get the same number of
//! samples, so their vertices pair up one to one. Panels start wrapped
//! around the body (see `start_radius`), and the cloth collides with the
//! fitted avatar and the ground.
//!
//! [`simulate`] runs a drape headless (CLI, agents); its result is cached in
//! the project folder, keyed by a fingerprint of the document, so renders
//! can show it without simulating again.
//!
//! The avatar can move ([`Animation`]): its skeleton's motion is sampled
//! for the solver ([`Form::body_motion`]) and its skin posed for the views
//! ([`Form::posed`]).

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ops::Range;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use glam::{Mat3, Vec2, Vec3};
use r3d_avatar::captured::CapturedMotion;
use r3d_avatar::fit::{add_face, fitted_body, fitted_body_with_face, fitted_positions};
use r3d_avatar::look::Appearance;
use r3d_avatar::motion::{EASE_IN_S, Motion, ease};
use r3d_avatar::pack::Influences;
use r3d_avatar::shoes::Shod;
use r3d_avatar::skeleton::{Pose, Skeleton, skin};
use r3d_core::binding::BINDING_STITCH_MM;
use r3d_core::seam::{Span, Track};
use r3d_core::{
    Around, ButtonId, DetailId, EdgeId, Fabric, Face, GarmentId, HoopMaterial, PanelId, PointId,
    Project, SeamId, SeamSide, Transaction,
};
use r3d_geom::DVec2;
use r3d_geom::Rigid;
use r3d_geom::mesh::{FineZone, MeshError, mesh_panel};
use r3d_geom::trims::{BUTTON_RGB, Trim, ZIPPER_RGB};
use r3d_io::scene3d::{Image3d, Material3d, Mesh3d, Relief3d, Scene3d, TextureAlpha};
use r3d_sim::collide::{Skin, StaticMesh, closest_feature};
use r3d_sim::motion::{BodyMotion, SkinPoint};
use r3d_sim::scene::{Closure, Follower, Particle, Stack, Triangle};
use r3d_sim::{
    BoneLine, CpuSolver, ElasticLine, FabricParams, FabricPreset, SUBSTEPS, SimScene, Solver,
    StepError, StepStats,
};

pub mod band;
mod clearance;
mod fold;
mod fronts;
mod hooped;
mod pins;
mod ring;
mod seat;
pub(crate) mod strap;

pub use fold::Fold;
pub(crate) use fold::{NoFold, folded, on_flap, roll_line};
pub use fronts::{Fronts, Overlap};
use hooped::Hooped;
pub use pins::{BadPin, PinFault, Pinned, follows_body, pins_on_body_of};
use ring::{Axis, Ring, Upright};
pub use seat::Seat;
pub(crate) use seat::seats;
use strap::Strap;

use crate::error::CommandError;
use crate::progress::{Progress, Status};
use crate::queries::{body_model, fitted};

/// Default distance between cloth vertices (mm): interactive on a laptop.
pub const DEFAULT_SPACING_MM: f64 = 25.0;
/// Triangles the placed pieces may take, by their bounding boxes: many
/// times what a computer simulates, well below what fills its memory.
const MAX_CLOTH_TRIANGLES: f64 = 4e6;
/// On a body shorter than this (cm), a child's, the cloth's vertices come
/// closer in proportion: a baby's arm is only a few spacings round.
const FINE_BELOW_CM: f64 = 150.0;
/// Grid step of the avatar's distance field on an adult (m); on a body
/// shorter than [`FINE_BELOW_CM`] it shrinks in proportion, as the
/// cloth's spacing does: at 5 mm a 4-year-old's fingers (about 8 mm) were
/// not a distance field, and a cuff resting on the hand stayed 2 mm in.
const BODY_VOXEL: f32 = 0.005;
/// Stature assumed when there is no avatar (m).
const DEFAULT_HEIGHT_M: f32 = 1.68;
/// Body radius assumed when there is no avatar (m).
const DEFAULT_BODY_RADIUS_M: f32 = 0.16;
/// An object's stuffing pressure at full stuffing (Pa): a 40 cm cotton
/// cushion half stuffed swells about 15 cm thick, its cloth stretched
/// well under 1 % (docs/physics.md, "Objects").
const FULL_STUFFING_PA: f64 = 400.0;

/// A built simulation scene.
#[derive(Debug, Clone)]
pub struct Drape {
    pub scene: SimScene,
    /// One entry per simulated panel, in particle order.
    pub pieces: Vec<Piece>,
    pub pins: Vec<Pinned>,
    /// The particles along each simulated contour edge, start to end.
    pub edges: BTreeMap<EdgeId, Vec<usize>>,
    /// Each seam's sewn pairs in `scene.seams`.
    pub seams: Vec<(SeamId, Range<usize>)>,
    /// The elastic, or the bias binding, of each of `scene.elastics`, in
    /// its order.
    pub elastics: Vec<DetailId>,
    /// How far each particle stands out of the cloth where it is quilted
    /// (m): the padding's puff between stitched lines, drawn, not
    /// simulated (docs/physics.md, "Composite cloth").
    pub puff: Vec<f32>,
    /// The pieces that start on another (spec 68).
    pub seats: BTreeMap<PanelId, Seat>,
    /// The pieces with a flap folded over (spec 78).
    pub folds: BTreeMap<PanelId, Fold>,
    /// The buttoned fronts with pieces lying on them (spec 85).
    pub fronts: Vec<Overlap>,
}

/// The [`Laid::layer`] of a piece that starts from others.
const SEATED: usize = usize::MAX;

impl Drape {
    /// `positions` with the quilted cloth puffed out along its normals;
    /// the positions themselves when nothing is quilted.
    pub fn puffed(&self, positions: &[Vec3]) -> Vec<Vec3> {
        if self.puff.iter().all(|p| *p == 0.0) {
            return positions.to_vec();
        }
        let normals = vertex_normals(self, positions);
        positions
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let out = self.puff.get(i).copied().unwrap_or(0.0);
                *p + normals.get(i).copied().unwrap_or(Vec3::ZERO) * out
            })
            .collect()
    }

    /// Start the cloth at `positions`, one per particle.
    pub fn start_at(&mut self, positions: &[Vec3]) {
        for (p, at) in self.scene.particles.iter_mut().zip(positions) {
            p.position = *at;
        }
    }

    /// The error of a step that failed: a blow-up says which piece gave
    /// way, and where on its pattern.
    pub fn step_failed(&self, project: &Project, error: &StepError) -> CommandError {
        let StepError::BlewUp { particle, time } = error else {
            return CommandError::internal(error.to_string());
        };
        let piece = self
            .pieces
            .iter()
            .find(|p| p.particles.contains(particle))
            .zip(self.scene.particles.get(*particle));
        let Some((piece, p)) = piece else {
            return CommandError::internal(error.to_string());
        };
        CommandError::BlewUp {
            panel: piece.panel,
            name: project
                .panel(piece.panel)
                .map(|p| p.name.clone())
                .unwrap_or_default(),
            at: project.from_shown(piece.panel, p.rest.as_dvec2() * 1000.0),
            time_s: f64::from(*time),
        }
    }

    /// The cloth that goes through cloth of its garment at `positions`, by
    /// pair of pieces (or one, through itself), the most crossed first.
    pub fn crossed(&self, project: &Project, positions: &[Vec3]) -> Vec<Crossed> {
        let model = r3d_sim::Model::new(self.scene.clone());
        let piece = |i: u32| {
            let on = |p: &&Piece| p.particles.contains(&(i as usize));
            self.pieces.iter().find(on).map(|p| p.panel)
        };
        let rest = |i: u32| self.scene.particles.get(i as usize).map(|p| p.rest);
        let mut pairs: BTreeMap<[PanelId; 2], Vec<Vec2>> = BTreeMap::new();
        for ([p, q], [a, b, c]) in r3d_sim::untangle::crossed(&model, positions) {
            let (Some(edge), Some(through)) = (piece(p), piece(a)) else {
                continue;
            };
            // Where, on the pattern of the first piece named.
            let (pair, on) = if edge <= through {
                (
                    [edge, through],
                    rest(p).zip(rest(q)).map(|(p, q)| (p + q) / 2.0),
                )
            } else {
                let centre = |((a, b), c)| (a + b + c) / 3.0;
                (
                    [through, edge],
                    rest(a).zip(rest(b)).zip(rest(c)).map(centre),
                )
            };
            pairs.entry(pair).or_default().extend(on);
        }
        let mut out: Vec<Crossed> = pairs
            .into_iter()
            .filter_map(|(panels, at)| {
                // The crossing in the middle of them: a place on the piece.
                let mean = at.iter().sum::<Vec2>() / at.len().max(1) as f32;
                let near = |p: &&Vec2, q: &&Vec2| p.distance(mean).total_cmp(&q.distance(mean));
                let middle = at.iter().min_by(near)?;
                Some(Crossed {
                    panels,
                    crossings: at.len(),
                    at: project.from_shown(panels[0], middle.as_dvec2() * 1000.0),
                })
            })
            .collect();
        out.sort_by_key(|c| std::cmp::Reverse(c.crossings));
        out
    }

    /// Each elastic's length on the cloth at `positions` and its relaxed
    /// length (m).
    pub fn elastic_lengths(&self, positions: &[Vec3]) -> Vec<(DetailId, f32, f32)> {
        self.elastics
            .iter()
            .zip(&self.scene.elastics)
            .map(|(id, line)| {
                let mut on = 0.0;
                let mut rest = 0.0;
                for w in line.particles.windows(2) {
                    let &[a, b] = w else { continue };
                    let (pa, pb) = (positions.get(a as usize), positions.get(b as usize));
                    if let (Some(pa), Some(pb)) = (pa, pb) {
                        on += pa.distance(*pb);
                    }
                    let flat = |i: u32| self.scene.particles.get(i as usize).map(|p| p.rest);
                    if let (Some(ra), Some(rb)) = (flat(a), flat(b)) {
                        rest += ra.distance(rb) * line.ratio;
                    }
                }
                (*id, on, rest)
            })
            .collect()
    }
}

/// Two pieces of a garment whose cloth goes through each other's, or one
/// piece twice.
#[derive(Debug, Clone, PartialEq)]
pub struct Crossed {
    pub panels: [PanelId; 2],
    /// How many edges of the mesh go through a triangle.
    pub crossings: usize,
    /// In the middle of them, on the first piece's pattern (mm).
    pub at: r3d_geom::DVec2,
}

/// The particles and triangles of one panel, to draw it on its own.
#[derive(Debug, Clone)]
pub struct Piece {
    pub panel: PanelId,
    /// Its layer in the scene, under (negative) or over its garment's main
    /// cloth ([`seat::layers`]).
    pub tier: i8,
    pub particles: Range<usize>,
    /// Triangle corners, indices local to `particles`.
    pub indices: Vec<u32>,
    /// Where the panel's outline corners are on the pattern (m, as the
    /// particles' rest positions): a piece moved on the board is told
    /// apart from a reshaped one when edits are carried over.
    pub corners: BTreeMap<PointId, Vec2>,
    /// How high it starts around the body, also once edits are carried
    /// over onto the cloth as it hangs.
    pub start: Option<Height>,
}

/// How high a piece's cloth is (m).
#[derive(Debug, Clone, Copy)]
pub struct Height {
    pub top: f32,
    pub mean: f32,
}

impl Height {
    /// Of points at the heights `ys`; `None` without any.
    fn of(ys: impl ExactSizeIterator<Item = f32>) -> Option<Self> {
        let n = ys.len();
        let (top, sum) = ys.fold((f32::MIN, 0.0), |(top, sum), y| (top.max(y), sum + y));
        (n > 0).then(|| Self {
            top,
            mean: sum / n as f32,
        })
    }
}

/// The dress form garments are draped on: the fitted body (m), its
/// profile, its arms and its distance field. Building one takes a
/// fraction of a second, so callers keep it for as long as the
/// measurements do not change.
#[derive(Debug, Clone)]
pub struct Form {
    pub positions: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
    /// The body's distance from its vertical axis, arms left out.
    radial: Profile,
    /// The same without the arms' shoulder caps: the torso the cloth
    /// below the crotch hangs from.
    torso: Profile,
    /// The left (+x) and right arms.
    arms: [Arm; 2],
    /// The left (+x) and right legs.
    legs: [Leg; 2],
    /// Height of the crotch (m): the lowest body point on the median
    /// plane, below which the legs are apart.
    crotch: f32,
    collider: StaticMesh,
    /// The body in its shoes as the cloth meets it, when it wears some.
    shod: Option<Arc<Shod>>,
    /// What moves the body, if it can move.
    rig: Option<Rig>,
    /// Heights (m) of the chest, waist and hips, for an imported body
    /// (its arrangement points); the built-in body's are found on it.
    pub levels: Option<[f32; 3]>,
    /// The body a hat was last draped on ([`Form::under_hat`]).
    hatted: Hatted,
}

/// The last body under a hat, and the looks it was made for.
type Hatted = Arc<Mutex<Option<(Appearance, Arc<Form>)>>>;

/// Where a body's limbs are (m): each arm's shoulder, elbow and wrist,
/// each leg's thigh and shin middles, left (+x) first, and the height of
/// the crotch. Found on the body ([`Parts::find`]) or given by an
/// imported body's arrangement points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Parts {
    pub arms: [[Vec3; 3]; 2],
    pub legs: [[Vec3; 2]; 2],
    pub crotch: f32,
}

/// A body's skeleton and skin weights.
#[derive(Debug, Clone)]
pub(crate) struct Rig {
    skeleton: Skeleton,
    weights: Vec<Influences>,
    /// The arms, kept clear of the body in every pose.
    arms: clearance::Arms,
    /// For a body that does not stand in the skeleton's rest pose (an
    /// imported one, spec 27): the pose it stands in.
    bound: Option<Bound>,
}

/// The pose a body stands in, and each bone's motion from the rest pose
/// to it and back.
#[derive(Debug, Clone)]
struct Bound {
    pose: Pose,
    transforms: Vec<Rigid>,
    inverse: Vec<Rigid>,
}

/// A body's rig, as an export sees it.
#[derive(Debug, Clone, Copy)]
pub struct Rigged<'a> {
    pub skeleton: &'a Skeleton,
    /// One per vertex of the body.
    pub weights: &'a [Influences],
    /// Each bone's motion from the skeleton's rest pose to where the body
    /// stands; `None` when it stands at rest.
    pub bind: Option<&'a [Rigid]>,
}

impl Rig {
    /// The rig of a body standing in pose `bind` of `skeleton`, its
    /// vertices (`positions`, as it stands) moved by `weights`.
    pub(crate) fn bound(
        skeleton: Skeleton,
        weights: Vec<Influences>,
        positions: &[Vec3],
        bind: Pose,
    ) -> Self {
        let transforms = skeleton.transforms(&bind);
        let inverse = transforms.iter().map(Rigid::inverse).collect();
        let arms = clearance::Arms::new(&skeleton, positions, &weights);
        Self {
            skeleton,
            weights,
            arms,
            bound: Some(Bound {
                pose: bind,
                transforms,
                inverse,
            }),
        }
    }

    /// Each bone's motion from where the body stands to `pose`.
    fn transforms(&self, pose: &Pose) -> Vec<Rigid> {
        let t = self.skeleton.transforms(pose);
        match &self.bound {
            None => t,
            Some(b) => t.iter().zip(&b.inverse).map(|(t, i)| t.after(i)).collect(),
        }
    }

    /// `pose`, `w` of the way from where the body stands.
    fn eased(&self, pose: Pose, w: f32) -> Pose {
        match &self.bound {
            None => pose.scaled(w),
            Some(b) => b.pose.towards(&pose, w),
        }
    }

    /// A motion's `pose` `since` seconds after it started. Motions grow
    /// from the rest pose; a body standing otherwise comes from its
    /// stance over the same time.
    fn started(&self, pose: Pose, since: f32) -> Pose {
        match &self.bound {
            None => pose,
            Some(b) => b.pose.towards(&pose, ease(since / EASE_IN_S)),
        }
    }
}

/// The solver gets a motion sampled this many times a second.
const MOTION_FPS: f32 = 60.0;
/// A motion starts once the garment has closed and settled on the body:
/// not before this much draping (s).
pub const MOTION_START_S: f32 = 1.5;
/// A stopped motion brings the body back to rest over this time (s).
pub const STOP_S: f32 = 1.0;

/// The avatar's motion over simulated time.
#[derive(Debug, Clone, PartialEq)]
pub struct Animation {
    pub motion: Motion,
    /// When it starts (simulated time, s).
    pub start: f32,
    /// When it was stopped, if it was: the body then comes back to rest
    /// over [`STOP_S`]...
    pub stop: Option<f32>,
    /// ...and starts this motion, if one was chosen meanwhile.
    pub then: Option<Motion>,
}

impl Animation {
    /// `motion`, from [`MOTION_START_S`] of draping or `now`, whichever
    /// comes later.
    pub fn starting(motion: Motion, now: f32) -> Self {
        Self {
            motion,
            start: now.max(MOTION_START_S),
            stop: None,
            then: None,
        }
    }

    /// What the body does once `to` (`None`: stand still) is chosen at
    /// `now`, after `current`: a motion that has begun first comes back
    /// to rest, so the body never jumps.
    pub fn switch(current: Option<Self>, to: Option<Motion>, now: f32) -> Option<Self> {
        match current.and_then(|a| a.settled(now)) {
            None => to.map(|m| Self::starting(m, now)),
            Some(a) if a.stop.is_none() && to.as_ref() == Some(&a.motion) => Some(a),
            Some(a) if now < a.start => to.map(|m| Self::starting(m, now)),
            Some(a) => Some(Self {
                stop: Some(a.stop.unwrap_or(now)),
                then: to,
                ..a
            }),
        }
    }

    /// The same animation seen from `now` on: once a stopped motion is
    /// back at rest, the next one (or nothing).
    pub fn settled(self, now: f32) -> Option<Self> {
        match self.stop {
            Some(stop) if now >= stop + STOP_S => self.then.map(|m| Self {
                motion: m,
                start: stop + STOP_S,
                stop: None,
                then: None,
            }),
            _ => Some(self),
        }
    }

    /// The same animation for a drape started again from the beginning.
    pub fn restarted(self) -> Option<Self> {
        self.chosen().map(|m| Self::starting(m, 0.0))
    }

    /// The motion chosen last, if any: playing, or next after a stop.
    pub fn chosen(&self) -> Option<Motion> {
        match self.stop {
            None => Some(self.motion.clone()),
            Some(_) => self.then.clone(),
        }
    }
}

/// An arm: an axis down the upper arm to the elbow, then down the
/// forearm, and how far the arm reaches from it.
#[derive(Debug, Clone)]
struct Arm {
    /// A point on the upper arm's axis (m).
    point: Vec3,
    /// Unit direction down the upper arm.
    down: Vec3,
    /// Distance from `point` down the upper arm to the elbow (m), where the
    /// axis turns to `fore`.
    elbow: f32,
    /// Unit direction down the forearm.
    fore: Vec3,
    /// Largest distance of the arm's surface from the axis (m), every
    /// `PROFILE_STEP` along it from `point - REACH_FROM * down`: the wrist
    /// is where it is smallest.
    reach: Vec<f32>,
    /// Body points closer than this to the axis (m) belong to the arm
    /// ([`ARM_RADIUS_M`], smaller on a child's).
    radius: f32,
}

/// Height step of the body profile (m).
const PROFILE_STEP: f32 = 0.01;
/// Angular bins of the body profile.
const ANGLE_BINS: usize = 36;
/// Body points farther from the axis than this are forearms and hands (in
/// the A pose the hands hang at hip height, about 0.4 m out).
const ARM_REACH_M: f32 = 0.3;
/// The upper arm, as fractions of stature in the A pose of the base body:
/// between these heights, points farther out than `ARM_SIDE` are the arm.
const UPPER_ARM_HEIGHTS: (f32, f32) = (0.69, 0.79);
const ARM_SIDE: f32 = 0.13;
/// The forearm, likewise: between the wrist and the elbow.
const FOREARM_HEIGHTS: (f32, f32) = (0.60, 0.66);
/// Points closer than this to an arm's axis, below the shoulder
/// (`SHOULDER` of stature), belong to the arm (m; the arm itself measures
/// 5–6 cm from its axis, the torso 13 cm or more).
const ARM_RADIUS_M: f32 = 0.08;
const SHOULDER: f32 = 0.78;
/// The arm profile starts this far up the axis from its point (m).
const REACH_FROM: f32 = 0.5;
/// Where to look for the wrist: this far past the elbow along the
/// forearm (m; a forearm is 0.14–0.15 of stature).
const WRIST_SEARCH: (f32, f32) = (0.12, 0.32);
/// A forearm's length, as a fraction of stature.
const FOREARM: f32 = 0.145;
/// The shoulder joint's height, as a fraction of stature (just below
/// the acromion, 0.81).
const SHOULDER_JOINT: f32 = 0.79;
/// How far above the upper arm's middle the shoulder is put on a raised
/// arm (m).
const RAISED_SHOULDER_M: f32 = 0.1;
/// Cloth narrower than a leg starts this far out from it (m).
const LIMB_CLEARANCE_M: f32 = 0.005;
/// A leg's axis runs through the middle of the thigh and of the shin at
/// these fractions of stature: well below the crotch (about 0.46 of
/// stature; a male body's genitals reach down to 0.40) and above the
/// ankle.
const LEG_SLICES: (f32, f32) = (0.34, 0.10);
/// Half the height of a slice (m).
const LEG_SLICE_M: f32 = 0.015;
/// Leg reach assumed without an avatar (m).
const DEFAULT_LEG_RADIUS_M: f32 = 0.07;
/// Cloth around a leg starts at least this far from the body's median
/// plane (m), so the two trouser legs start apart, the left on the left.
const MEDIAN_GAP_M: f32 = 0.006;
/// Around a leg, the cloth clears the body this far above and below its
/// own height (m).
const LEG_REACH_SPAN_M: f32 = 0.03;
/// The crotch as a fraction of stature, without an avatar; on one, the
/// lowest body point within `MEDIAN_POINT_M` of the median plane above
/// `CROTCH_ABOVE` of stature (the feet touch the plane in some poses).
const CROTCH_FRACTION: f32 = 0.46;
const MEDIAN_POINT_M: f32 = 0.01;
const CROTCH_ABOVE: f32 = 0.3;
/// A trouser leg goes from around the leg to around the body over this
/// height above the crotch, and a garment alone from around the body to
/// around the legs over this height below it (m).
const CROTCH_BLEND_M: f32 = 0.08;

/// How far a body part reaches from a vertical axis (m): every
/// `PROFILE_STEP` from the floor and every 360° / `ANGLE_BINS` around
/// (angle 0 = front, as placements count).
#[derive(Debug, Clone, Default)]
struct Profile(Vec<[f32; ANGLE_BINS]>);

impl Profile {
    /// The profile of `points`, each a height and an offset (x, z) from
    /// the axis at that height.
    fn new(height: f32, points: impl Iterator<Item = (f32, Vec2)>) -> Self {
        let steps = (height / PROFILE_STEP).ceil() as usize;
        let mut radial = vec![[0.0f32; ANGLE_BINS]; steps + 1];
        for (y, d) in points {
            let k = (y / PROFILE_STEP).round().max(0.0) as usize;
            if let Some(row) = radial.get_mut(k) {
                let bin = &mut row[angle_bin(d.x.atan2(d.y))];
                *bin = bin.max(d.length());
            }
        }
        // Few vertices fall in each 1 cm × 10° cell: fill the gaps (max over
        // ±2 cm and ±30°), then smooth the steps (twice the mean of
        // neighbours), so the start pose is a smooth surface.
        let rows = radial.len();
        let at = |r: &[[f32; ANGLE_BINS]], k: usize, b: usize, dk: usize, db: usize| {
            let k = (k + dk).saturating_sub(2).min(rows.saturating_sub(1));
            r.get(k)
                .map_or(0.0, |row| row[(b + ANGLE_BINS + db - 3) % ANGLE_BINS])
        };
        let mut smooth: Vec<[f32; ANGLE_BINS]> = (0..rows)
            .map(|k| {
                std::array::from_fn(|b| {
                    (0..5)
                        .flat_map(|dk| (0..7).map(move |db| (dk, db)))
                        .map(|(dk, db)| at(&radial, k, b, dk, db))
                        .fold(0.0, f32::max)
                })
            })
            .collect();
        for _ in 0..2 {
            for row in &mut smooth {
                let r = *row;
                *row = std::array::from_fn(|b| {
                    (r[(b + ANGLE_BINS - 1) % ANGLE_BINS] + r[b] + r[(b + 1) % ANGLE_BINS]) / 3.0
                });
            }
        }
        Self(smooth)
    }

    /// How far out the profile reaches at angle `theta`, anywhere between
    /// heights `top` and `top - below` (m): a garment hangs outside
    /// everything above it.
    fn reach(&self, top: f32, below: f32, theta: f32) -> f32 {
        let last = self.0.len().saturating_sub(1);
        let index = |y: f32| ((y / PROFILE_STEP).round().max(0.0) as usize).min(last);
        let bin = angle_bin(theta);
        self.0
            .get(index(top - below)..=index(top))
            .map_or(0.0, |rows| {
                rows.iter().map(|row| row[bin]).fold(0.0, f32::max)
            })
    }
}

/// A leg: a straight axis from the middle of the thigh to the middle of
/// the shin, carried on up to the waist, and how far that half of the
/// body reaches from it.
#[derive(Debug, Clone)]
struct Leg {
    /// A point on the axis (m).
    point: Vec3,
    /// Unit direction down the leg.
    down: Vec3,
    /// The body on this leg's side, around the axis.
    profile: Profile,
}

impl Leg {
    /// The leg on `side` (+1 left, −1 right) of a body of `height` (m),
    /// without an avatar.
    fn default(side: f32, height: f32) -> Self {
        Self {
            point: Vec3::new(side * 0.06 * height, 0.36 * height, 0.0),
            down: Vec3::new(side * 0.07, -1.0, 0.0).normalize(),
            profile: Profile::default(),
        }
    }

    /// The axis at height `y`.
    fn centre(&self, y: f32) -> Vec3 {
        if self.down.y.abs() < 1e-3 {
            return self.point;
        }
        self.point + self.down * ((y - self.point.y) / self.down.y)
    }

    /// The leg on `side` through the middles of its thigh and its shin
    /// (an imported body's arrangement points); `body` as for
    /// [`Leg::find`].
    fn through([thigh, shin]: [Vec3; 2], body: &[Vec3], height: f32, side: f32) -> Self {
        let mut leg = Self {
            point: thigh,
            down: (shin - thigh).normalize_or(Vec3::NEG_Y),
            profile: Profile::default(),
        };
        leg.profile = leg.profile_of(body, height, side);
        leg
    }

    /// The body on this leg's side around its axis.
    fn profile_of(&self, body: &[Vec3], height: f32, side: f32) -> Profile {
        let half = body.iter().filter(|p| side * p.x > 0.0).map(|p| {
            let c = self.centre(p.y);
            (p.y, Vec2::new(p.x - c.x, p.z - c.z))
        });
        Profile::new(height, half)
    }

    /// Find the leg on `side` of a body; `body` holds the points that are
    /// not arms or hands. The middle of a slice is the middle of its
    /// bounding box: the vertices are not spread evenly around a leg.
    fn find(body: &[Vec3], height: f32, side: f32) -> Self {
        let middle = |fraction: f32| {
            let y = fraction * height;
            let (lo, hi) = body
                .iter()
                .filter(|p| side * p.x > 0.0 && (p.y - y).abs() < LEG_SLICE_M)
                .fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| {
                    (lo.min(*p), hi.max(*p))
                });
            (lo.x <= hi.x).then(|| Vec3::new((lo.x + hi.x) / 2.0, y, (lo.z + hi.z) / 2.0))
        };
        let (Some(thigh), Some(shin)) = (middle(LEG_SLICES.0), middle(LEG_SLICES.1)) else {
            return Self::default(side, height);
        };
        let mut leg = Self {
            point: thigh,
            down: (shin - thigh).normalize_or(Vec3::NEG_Y),
            profile: Profile::default(),
        };
        leg.profile = leg.profile_of(body, height, side);
        leg
    }

    /// How far this half of the body reaches from the axis at `theta`
    /// near height `y` (m).
    fn reach(&self, y: f32, theta: f32) -> f32 {
        let r = self
            .profile
            .reach(y + LEG_REACH_SPAN_M, 2.0 * LEG_REACH_SPAN_M, theta);
        if r > 0.0 { r } else { DEFAULT_LEG_RADIUS_M }
    }
}

fn angle_bin(theta: f32) -> usize {
    let t = theta.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU;
    ((t * ANGLE_BINS as f32) as usize).min(ANGLE_BINS - 1)
}

/// Unit principal direction of `points` around their centroid (power
/// iteration from `start`).
fn principal_axis(points: &[Vec3], centre: Vec3, start: Vec3) -> Vec3 {
    let mut cov = glam::Mat3::ZERO;
    for p in points {
        let d = *p - centre;
        cov += glam::Mat3::from_cols(d * d.x, d * d.y, d * d.z);
    }
    let mut axis = start;
    for _ in 0..64 {
        axis = (cov * axis).normalize_or(start);
    }
    axis
}

impl Arm {
    /// The arm on `side` (+1 left, −1 right) of a body of `height` (m),
    /// without an avatar: a typical A pose.
    fn default(side: f32, height: f32) -> Self {
        let down = Vec3::new(side * 0.6, -0.8, 0.0);
        Self {
            point: Vec3::new(side * 0.17 * height, 0.72 * height, 0.0),
            down,
            elbow: 0.0,
            fore: down,
            reach: Vec::new(),
            radius: ARM_RADIUS_M,
        }
    }

    /// The point `t` along the axis, and the axis's direction there. The
    /// axis turns at the elbow along a curve (a quadratic Bézier) from
    /// `ELBOW_ROUND_M` before it to as far after it, at most a quarter of
    /// the upper arm: turned at a corner, a long sleeve's rows on the
    /// inside of the elbow started through each other.
    fn axis(&self, t: f32) -> (Vec3, Vec3) {
        let elbow = self.point + self.down * self.elbow;
        let b = ELBOW_ROUND_M.min(self.elbow / 4.0).max(0.0);
        if t <= self.elbow - b {
            (self.point + self.down * t, self.down)
        } else if t >= self.elbow + b || b <= 0.0 {
            (elbow + self.fore * (t - self.elbow), self.fore)
        } else {
            let (a, c) = (elbow - self.down * b, elbow + self.fore * b);
            let s = (t - (self.elbow - b)) / (2.0 * b);
            let at = a * (1.0 - s) * (1.0 - s) + elbow * 2.0 * s * (1.0 - s) + c * s * s;
            let d = (elbow - a) * (1.0 - s) + (c - elbow) * s;
            (at, d.normalize_or(self.fore))
        }
    }

    /// The arm through a shoulder, an elbow and a wrist (an imported
    /// body's arrangement points, a child's skeleton), its points within
    /// `radius` of the axis.
    fn through(
        [shoulder, elbow, wrist]: [Vec3; 3],
        positions: &[Vec3],
        height: f32,
        radius: f32,
    ) -> Self {
        let mut arm = Self {
            point: shoulder,
            down: (elbow - shoulder).normalize_or(Vec3::NEG_Y),
            elbow: shoulder.distance(elbow),
            fore: Vec3::NEG_Y,
            reach: Vec::new(),
            radius,
        };
        arm.fore = (wrist - elbow).normalize_or(arm.down);
        arm.measure(positions, height);
        arm
    }

    /// The shoulder, elbow and wrist of an arm found on a body: the axis
    /// where it reaches the shoulder's height (or a little above its
    /// upper arm when the arm is raised), the elbow, and the middle of
    /// the wrist (or a forearm's length past the elbow).
    fn joints(&self, positions: &[Vec3], height: f32) -> [Vec3; 3] {
        let elbow = self.point + self.down * self.elbow;
        let wrist = self
            .wrist(positions, height)
            .unwrap_or(elbow + self.fore * FOREARM * height);
        [self.shoulder(height), elbow, wrist]
    }

    /// The shoulder joint: the axis where it reaches the shoulder's
    /// height, or a little above the upper arm when the arm is raised.
    fn shoulder(&self, height: f32) -> Vec3 {
        let up = if self.down.y < -0.3 {
            (SHOULDER_JOINT * height - self.point.y) / self.down.y
        } else {
            -RAISED_SHOULDER_M
        };
        self.point + self.down * up
    }

    /// Whether `p` is the cap of this arm's shoulder: above the height
    /// where [`Arm::holds`] stops, farther out than the shoulder joint and
    /// near the upper arm's axis carried on up (the deltoid).
    fn caps(&self, p: Vec3, height: f32) -> bool {
        let joint = self.shoulder(height);
        let q = p - joint;
        let off_axis = (q - self.down * q.dot(self.down)).length();
        p.y >= SHOULDER * height && q.x * joint.x > 0.0 && off_axis < self.radius
    }

    /// Find the arm on `side` of a body (A pose).
    fn find(positions: &[Vec3], height: f32, side: f32) -> Self {
        let segment = |(lo, hi): (f32, f32), start: Vec3| {
            let points: Vec<Vec3> = positions
                .iter()
                .copied()
                .filter(|p| {
                    side * p.x > ARM_SIDE * height && p.y > lo * height && p.y < hi * height
                })
                .collect();
            (points.len() >= 3).then(|| {
                let centre = points.iter().copied().sum::<Vec3>() / points.len() as f32;
                let axis = principal_axis(&points, centre, start);
                (centre, if axis.y > 0.0 { -axis } else { axis })
            })
        };
        let Some((point, down)) =
            segment(UPPER_ARM_HEIGHTS, Vec3::new(side, -1.0, 0.0).normalize())
        else {
            return Self::default(side, height);
        };
        // The elbow: where the upper arm's axis comes closest to the
        // forearm's. Without a forearm (or parallel to it) the axis goes on
        // straight.
        let (elbow, fore) = segment(FOREARM_HEIGHTS, down)
            .and_then(|(centre, fore)| {
                let b = down.dot(fore);
                let w = point - centre;
                let parallel = 1.0 - b * b;
                (parallel > 1e-4).then(|| {
                    let t = (b * fore.dot(w) - down.dot(w)) / parallel;
                    (t.max(0.0), fore)
                })
            })
            .unwrap_or((0.0, down));
        let mut arm = Self {
            point,
            down,
            elbow,
            fore,
            reach: Vec::new(),
            radius: ARM_RADIUS_M,
        };
        arm.measure(positions, height);
        // The forearm's band is short and thick: its principal axis can be
        // off by tens of degrees, and the reach measured from it then
        // makes the wrist look as thick as the elbow. Aim the forearm from
        // the elbow at the middle of the wrist (its thinnest part) instead.
        if let Some(wrist) = arm.wrist(positions, height) {
            let elbow_point = arm.point + arm.down * arm.elbow;
            arm.fore = (wrist - elbow_point).normalize_or(arm.fore);
            arm.measure(positions, height);
        }
        arm
    }

    /// How far from the body's axis the horizontal ray at height `y` (m)
    /// and angle `theta` enters the arm, the cylinder of its `radius`
    /// about its axis there (`f32::MAX` if it misses it, or above the
    /// shoulder or below the hand).
    fn entered(&self, y: f32, theta: f32) -> f32 {
        let (elbow, steep) = (self.down.y * self.elbow, self.down.y.min(-0.1));
        let below = y - self.point.y;
        let (t, down) = if below >= elbow {
            (below / steep, self.down)
        } else {
            (
                self.elbow + (below - elbow) / self.fore.y.min(-0.1),
                self.fore,
            )
        };
        let along = |k: usize| k as f32 * PROFILE_STEP - REACH_FROM;
        let from = self.reach.iter().position(|r| *r > 0.0).map(along);
        let to = along(self.reach.len());
        if from.is_none_or(|from| t < from) || t > to {
            return f32::MAX;
        }
        let centre = self.axis(t).0;
        let radius = self.radius;
        // The slanted cylinder's cut: longer outwards, scaled to a circle.
        let scale = Vec2::new(down.y.abs().max(0.1) / radius, 1.0 / radius);
        let ray = Vec2::new(theta.sin(), theta.cos()) * scale;
        let c = Vec2::new(centre.x, centre.z) * scale;
        let (a, b) = (ray.length_squared(), ray.dot(c));
        let inside = b * b - a * (c.length_squared() - 1.0);
        if inside <= 0.0 || b <= 0.0 {
            return f32::MAX;
        }
        ((b - inside.sqrt()) / a).max(0.0)
    }

    /// Tabulate how far the arm reaches from its axis.
    fn measure(&mut self, positions: &[Vec3], height: f32) {
        self.reach.clear();
        for p in positions {
            if let Some((t, r)) = self.holds(*p, height) {
                let k = ((t + REACH_FROM) / PROFILE_STEP).round().max(0.0) as usize;
                if self.reach.len() <= k {
                    self.reach.resize(k + 1, 0.0);
                }
                if let Some(slot) = self.reach.get_mut(k) {
                    *slot = slot.max(r);
                }
            }
        }
    }

    /// The middle of the wrist: of the arm's points around the thinnest
    /// part of the forearm (`WRIST_SEARCH` past the elbow), the bounding
    /// box's centre.
    fn wrist(&self, positions: &[Vec3], height: f32) -> Option<Vec3> {
        let index = |t: f32| ((t + REACH_FROM) / PROFILE_STEP).round().max(0.0) as usize;
        let (from, to) = WRIST_SEARCH;
        let (k, _) = (index(self.elbow + from)..=index(self.elbow + to))
            .filter_map(|k| Some((k, *self.reach.get(k)?)))
            .filter(|(_, r)| *r > 0.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))?;
        let t = k as f32 * PROFILE_STEP - REACH_FROM;
        let (lo, hi) = positions
            .iter()
            .filter(|p| {
                self.holds(**p, height)
                    .is_some_and(|(s, _)| (s - t).abs() < PROFILE_STEP * 1.5)
            })
            .fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| {
                (lo.min(*p), hi.max(*p))
            });
        (lo.x <= hi.x).then(|| (lo + hi) / 2.0)
    }

    /// Where `p` is along the axis and how far from it, if it is part of
    /// this arm.
    fn holds(&self, p: Vec3, height: f32) -> Option<(f32, f32)> {
        let q = p - self.point;
        let t = q.dot(self.down);
        let (t, r) = if t <= self.elbow {
            (t, (q - self.down * t).length())
        } else {
            let q = q - self.down * self.elbow;
            let s = q.dot(self.fore).max(0.0);
            (self.elbow + s, (q - self.fore * s).length())
        };
        (r < self.radius && p.y < SHOULDER * height).then_some((t, r))
    }
}

/// The body's points that are not arms or hands (the torso and the legs).
fn torso_and_legs(positions: &[Vec3], arms: &[Arm; 2], height: f32) -> Vec<Vec3> {
    positions
        .iter()
        .copied()
        .filter(|p| {
            Vec2::new(p.x, p.z).length() < ARM_REACH_M
                && !arms.iter().any(|a| a.holds(*p, height).is_some())
        })
        .collect()
}

/// The height of the crotch: the lowest body point on the median plane,
/// above the feet.
fn crotch_of(body: &[Vec3], height: f32) -> f32 {
    body.iter()
        .filter(|p| p.x.abs() < MEDIAN_POINT_M && p.y > CROTCH_ABOVE * height)
        .map(|p| p.y)
        .fold(CROTCH_FRACTION * height, f32::min)
}

impl Parts {
    /// The limbs of a body standing with its arms down or in an A pose
    /// (positions in m, feet at y = 0, facing +Z): the guess for an
    /// imported body's arrangement points.
    pub fn find(positions: &[Vec3]) -> Self {
        let height = positions.iter().map(|p| p.y).fold(0.0, f32::max);
        let arms = [1.0, -1.0].map(|side| Arm::find(positions, height, side));
        let body = torso_and_legs(positions, &arms, height);
        let legs = [1.0, -1.0].map(|side| {
            let leg = Leg::find(&body, height, side);
            [leg.point, leg.centre(LEG_SLICES.1 * height)]
        });
        Self {
            arms: arms.map(|a| a.joints(positions, height)),
            legs,
            crotch: crotch_of(&body, height),
        }
    }
}

fn corners(t: [u32; 3], positions: &[Vec3]) -> Option<[Vec3; 3]> {
    let [a, b, c] = t.map(|v| positions.get(v as usize).copied());
    Some([a?, b?, c?])
}

/// The triangle nearest to `p` with its vertices at `positions`, how much
/// of each corner the nearest point is, and how far (m).
fn nearest_triangle(
    triangles: &[[u32; 3]],
    positions: &[Vec3],
    p: Vec3,
) -> Option<([u32; 3], Vec3, f32)> {
    let (distance, at, t) = triangles
        .iter()
        .filter_map(|t| {
            let [a, b, c] = corners(*t, positions)?;
            let at = closest_feature(p, a, b, c).0;
            Some((at.distance(p), at, *t))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))?;
    let [a, b, c] = corners(t, positions)?;
    let area = |u: Vec3, v: Vec3| (u - at).cross(v - at).length();
    let areas = Vec3::new(area(b, c), area(c, a), area(a, b));
    let total = areas.element_sum();
    let shares = if total > 0.0 { areas / total } else { Vec3::X };
    Some((t, shares, distance))
}

/// The built-in body of one size, as it stands: its vertices alone, the
/// same ones in every size, without what a drape needs besides.
#[derive(Debug)]
pub struct SizeBody {
    positions: Vec<Vec3>,
}

impl SizeBody {
    /// The body of `avatar` (`None` for an imported one). Seconds the
    /// first time.
    pub fn of(avatar: &r3d_core::Avatar) -> Result<Option<Self>, CommandError> {
        if avatar.mesh.is_some() {
            return Ok(None);
        }
        let fit = fitted(&avatar.body, &avatar.measures)?;
        let shaped = fitted_body_with_face(body_model()?, &fit, avatar.face);
        Ok(Some(Self {
            positions: shaped.positions,
        }))
    }

    /// The base size's, on which the pins of `project` are placed, when
    /// another size is shown on a body of its own.
    pub fn of_base(project: &Project) -> Result<Option<Self>, CommandError> {
        project
            .grading()
            .filter(|g| g.shown != g.base)
            .and(project.avatar())
            .map_or(Ok(None), Self::of)
    }

    /// How far `p` is from its skin (m).
    fn distance(&self, p: Vec3) -> Result<Option<f32>, CommandError> {
        let near = nearest_triangle(body_model()?.triangles(), &self.positions, p);
        Ok(near.map(|(_, _, d)| d))
    }

    /// Where `p`, by this body, is on the one with its vertices at `to`:
    /// as far from the same point of the skin, on the same side.
    fn same_place(&self, to: &[Vec3], p: Vec3) -> Option<Vec3> {
        same_place(body_model().ok()?.triangles(), &self.positions, to, p)
    }

    /// Where `p`, by `form` (this body in another size), is on this one.
    pub fn from_form(&self, form: &Form, p: Vec3) -> Option<Vec3> {
        same_place(&form.triangles, &form.positions, &self.positions, p)
    }
}

fn same_place(triangles: &[[u32; 3]], from: &[Vec3], to: &[Vec3], p: Vec3) -> Option<Vec3> {
    let (t, shares, _) = nearest_triangle(triangles, from, p)?;
    // The point of the skin there, and how its triangle is turned.
    let frame = |positions: &[Vec3]| -> Option<(Vec3, Mat3)> {
        let [a, b, c] = corners(t, positions)?;
        let along = (b - a).try_normalize()?;
        let out = (b - a).cross(c - a).try_normalize()?;
        Some((
            a * shares.x + b * shares.y + c * shares.z,
            Mat3::from_cols(along, out, along.cross(out)),
        ))
    };
    let ((from, turned), (to, turn)) = (frame(from)?, frame(to)?);
    Some(to + turn * (turned.transpose() * (p - from)))
}

fn skin_of(w: &Influences) -> Skin {
    Skin {
        bones: w.bones,
        weights: w.weights,
    }
}

/// The distance field of a body, moved by its `rig`, in its shoes.
fn collider(
    positions: &[Vec3],
    triangles: &[[u32; 3]],
    rig: Option<&Rig>,
    shod: Option<&Shod>,
) -> StaticMesh {
    if let Some(shod) = shod {
        // The body may be another one than the shoes were put on (a hat's).
        let mut all = positions.to_vec();
        all.extend_from_slice(shod.shoes());
        return field(&all, &shod.triangles, &shod.weights);
    }
    field(positions, triangles, rig.map_or(&[], |r| &r.weights))
}

fn field(positions: &[Vec3], triangles: &[[u32; 3]], weights: &[Influences]) -> StaticMesh {
    let height = positions.iter().map(|p| p.y).fold(0.0, f32::max);
    let skin: Vec<Skin> = weights.iter().map(skin_of).collect();
    let small = (height * 100.0 / FINE_BELOW_CM as f32).clamp(0.3, 1.0);
    StaticMesh::with_skin(
        positions.to_vec(),
        triangles.to_vec(),
        BODY_VOXEL * small,
        skin,
    )
}

impl Form {
    /// A dress form that stands still.
    pub fn new(positions: Vec<Vec3>, triangles: Vec<[u32; 3]>) -> Self {
        Self::with_rig(positions, triangles, None)
    }

    /// A dress form for an imported body: its limbs where `parts` says,
    /// its chest, waist and hips at `levels` (m); it does not move.
    pub(crate) fn imported(
        positions: Vec<Vec3>,
        triangles: Vec<[u32; 3]>,
        parts: &Parts,
        levels: [f32; 3],
        rig: Rig,
    ) -> Self {
        let mut form = Self::build(positions, triangles, Some(rig), Some(parts));
        form.levels = Some(levels);
        form
    }

    fn with_rig(positions: Vec<Vec3>, triangles: Vec<[u32; 3]>, rig: Option<Rig>) -> Self {
        Self::build(positions, triangles, rig, None)
    }

    fn build(
        positions: Vec<Vec3>,
        triangles: Vec<[u32; 3]>,
        rig: Option<Rig>,
        parts: Option<&Parts>,
    ) -> Self {
        let arms = arms_of(&positions, parts);
        Self::assemble(positions, triangles, rig, parts, arms, None)
    }

    /// The form around its arms, in shoes if it wears some.
    fn assemble(
        positions: Vec<Vec3>,
        triangles: Vec<[u32; 3]>,
        rig: Option<Rig>,
        parts: Option<&Parts>,
        arms: [Arm; 2],
        shod: Option<Shod>,
    ) -> Self {
        let height = positions.iter().map(|p| p.y).fold(0.0, f32::max);
        let mut body = torso_and_legs(&positions, &arms, height);
        body.extend_from_slice(shod.as_ref().map_or(&[], Shod::shoes));
        let radial = Profile::new(height, body.iter().map(|p| (p.y, Vec2::new(p.x, p.z))));
        let torso = Profile::new(
            height,
            body.iter()
                .filter(|p| !arms.iter().any(|a| a.caps(**p, height)))
                .map(|p| (p.y, Vec2::new(p.x, p.z))),
        );
        let legs = match parts {
            Some(p) => {
                let [left, right] = p.legs;
                [
                    Leg::through(left, &body, height, 1.0),
                    Leg::through(right, &body, height, -1.0),
                ]
            }
            None => [1.0, -1.0].map(|side| Leg::find(&body, height, side)),
        };
        let crotch = parts.map_or_else(|| crotch_of(&body, height), |p| p.crotch);
        let collider = collider(&positions, &triangles, rig.as_ref(), shod.as_ref());
        Self {
            positions,
            triangles,
            radial,
            torso,
            arms,
            legs,
            crotch,
            collider,
            shod: shod.map(Arc::new),
            rig,
            levels: None,
            hatted: Arc::default(),
        }
    }

    /// The body as its neck and its head are found on it; `None` without a
    /// skeleton.
    fn upright(&self) -> Option<Upright<'_>> {
        Some(Upright {
            positions: &self.positions,
            triangles: &self.triangles,
            neck: self.joint("neck")?,
            head: self.joint("head")?,
        })
    }

    /// The body as a hat meets it: swollen to its hair, as `appearance`
    /// says. Kept until that changes: its distance field takes a second.
    fn under_hat(&self, appearance: Appearance) -> Arc<Self> {
        let mut kept = self
            .hatted
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((_, form)) = kept.as_ref().filter(|(a, _)| *a == appearance) {
            return form.clone();
        }
        let positions = r3d_avatar::look::under_hat(&self.positions, appearance);
        let mut form = Self {
            hatted: Arc::default(),
            ..self.clone()
        };
        if positions != self.positions {
            form.collider = collider(
                &positions,
                &form.triangles,
                form.rig.as_ref(),
                form.shod.as_deref(),
            );
            form.positions = positions;
        }
        let form = Arc::new(form);
        *kept = Some((appearance, form.clone()));
        form
    }

    /// Where the joint at the root of `bone` is as the body stands (m).
    fn joint(&self, bone: &str) -> Option<Vec3> {
        let rig = self.rig.as_ref()?;
        let k = rig.skeleton.find(bone)?;
        let at = rig.skeleton.bones.get(k)?.head;
        Some(match &rig.bound {
            Some(bound) => bound.transforms.get(k)?.apply(at),
            None => at,
        })
    }

    /// The height of the floor it stands on (m): 0 barefoot, lower in
    /// shoes, the body staying where it is.
    pub fn floor(&self) -> f32 {
        self.rig.as_ref().map_or(0.0, |r| r.skeleton.floor())
    }

    /// The body's surface as it stands: its points and triangles.
    pub fn surface(&self) -> (&[Vec3], &[[u32; 3]]) {
        (&self.positions, &self.triangles)
    }

    /// The body's skeleton, each vertex's skin weights and the pose it
    /// stands in.
    pub fn rig(&self) -> Option<Rigged<'_>> {
        self.rig.as_ref().map(|r| Rigged {
            skeleton: &r.skeleton,
            weights: &r.weights,
            bind: r.bound.as_ref().map(|b| b.transforms.as_slice()),
        })
    }

    /// Each bone's motion at `time` (simulated, s) of `animation`; `None`
    /// for a form without a skeleton.
    pub fn transforms(&self, animation: &Animation, time: f32) -> Option<Vec<Rigid>> {
        let rig = self.rig.as_ref()?;
        let since = |t: f32| (t - animation.start).max(0.0);
        let playing =
            |motion: &Motion, since: f32| rig.started(motion.pose(&rig.skeleton, since), since);
        let mut pose = match animation.stop {
            Some(stop) if time >= stop => match &animation.then {
                Some(next) if time >= stop + STOP_S => playing(next, time - stop - STOP_S),
                _ => {
                    let left = playing(&animation.motion, since(stop));
                    rig.eased(left, 1.0 - ease((time - stop) / STOP_S))
                }
            },
            _ => playing(&animation.motion, since(time)),
        };
        rig.arms
            .clear(&self.collider, &mut pose, |p| rig.transforms(p));
        Some(rig.transforms(&pose))
    }

    /// The body's surface at `time` of `animation` (at rest without one).
    pub fn posed(&self, animation: Option<&Animation>, time: f32) -> Vec<Vec3> {
        match (animation.and_then(|a| self.transforms(a, time)), &self.rig) {
            (Some(t), Some(rig)) => skin(&self.positions, &rig.weights, &t),
            _ => self.positions.clone(),
        }
    }

    /// The point of the body's skin nearest to `p`, its parts moved by
    /// `bones` (`None`: as it stands), and how far it is (m). `None` for a
    /// body that cannot move.
    pub fn nearest_skin(&self, p: Vec3, bones: Option<&[Rigid]>) -> Option<(SkinPoint, f32)> {
        let weights = &self.rig.as_ref()?.weights;
        let moved = bones.map(|b| skin(&self.positions, weights, b));
        let positions = moved.as_deref().unwrap_or(&self.positions);
        let (t, shares, distance) = nearest_triangle(&self.triangles, positions, p)?;
        let [a, b, c] = corners(t, &self.positions)?;
        let [u, v, w] = t.map(|v| weights.get(v as usize).map(skin_of));
        let point = SkinPoint {
            corners: [(a, u?), (b, v?), (c, w?)],
            shares: shares.to_array(),
        };
        Some((point, distance))
    }

    /// `animation` as the solver runs it, sampled from where it starts (or
    /// was stopped) on; `None` for a form without a skeleton.
    pub fn body_motion(&self, animation: &Animation) -> Option<BodyMotion> {
        let frames = |from: f32, seconds: f32| -> Option<Vec<Vec<Rigid>>> {
            (0..(seconds * MOTION_FPS).round() as usize)
                .map(|k| self.transforms(animation, from + k as f32 / MOTION_FPS))
                .collect()
        };
        let (start, intro, cycle) = match (animation.stop, &animation.then) {
            // Back to rest, then the next motion.
            (Some(stop), Some(next)) => (
                stop,
                frames(stop, STOP_S + EASE_IN_S)?,
                frames(stop + STOP_S + EASE_IN_S, next.period())?,
            ),
            // Back to rest, then still (the last sample holds).
            (Some(stop), None) => (stop, frames(stop, STOP_S + 1.0 / MOTION_FPS)?, Vec::new()),
            (None, _) => (
                animation.start,
                frames(animation.start, EASE_IN_S)?,
                frames(animation.start + EASE_IN_S, animation.motion.period())?,
            ),
        };
        Some(BodyMotion {
            start,
            fps: MOTION_FPS,
            intro,
            cycle,
        })
    }

    /// The project's avatar fitted to its measurements, if it has one
    /// (in the shown size's).
    /// An imported body (spec 27) is draped as it is, in every size.
    pub fn of_project(project: &Project) -> Result<Option<Self>, CommandError> {
        if let Some(mesh) = project.avatar().and_then(|a| a.mesh.as_ref()) {
            return Ok(Some(crate::bodies::form(mesh)?.as_ref().clone()));
        }
        project
            .shown_avatar()
            .map(|a| Self::of_body(&a.body, &a.measures, a.face, a.shod()))
            .transpose()
    }

    /// The built-in body fitted to `body` and the measurements typed
    /// besides, with `face` (spec 62), its skeleton and `shoes` (spec 81)
    /// (seconds the first time).
    pub fn of_body(
        body: &r3d_core::Body,
        typed: &r3d_core::Measures,
        face: r3d_core::Face,
        shoes: r3d_core::ShoeStyle,
    ) -> Result<Self, CommandError> {
        let model = body_model()?;
        let shaped = fitted_body_with_face(model, &fitted(body, typed)?, face);
        let skeleton = Skeleton::new(model, &shaped);
        let arms = clearance::Arms::new(&skeleton, &shaped.positions, model.weights());
        // A child's arms from its skeleton: found as an adult's (by
        // fractions of the stature and distances in metres), a baby's
        // upper arm pointed forwards out of the shoulder, and its sleeves
        // were wrapped round that, the arm through their cloth. An
        // adult's are kept as found.
        let child_arms = body
            .age_years
            .and_then(|_| arm_joints(&skeleton))
            .map(|joints| {
                let height = shaped.positions.iter().map(|p| p.y).fold(0.0, f32::max);
                let radius = ARM_RADIUS_M * height / DEFAULT_HEIGHT_M;
                joints.map(|j| Arm::through(j, &shaped.positions, height, radius))
            });
        let shod = Shod::new(model, &shaped.positions, shoes);
        let skeleton = match &shod {
            Some(s) => skeleton.shod(s.soles(), s.floor()),
            None => skeleton,
        };
        let rig = Rig {
            skeleton,
            weights: model.weights().to_vec(),
            arms,
            bound: None,
        };
        let triangles = model.triangles().to_vec();
        let arms = child_arms.unwrap_or_else(|| arms_of(&shaped.positions, None));
        Ok(Self::assemble(
            shaped.positions,
            triangles,
            Some(rig),
            None,
            arms,
            shod,
        ))
    }
}

/// The project's built-in adult body at rest with each face offered it
/// (spec 62), for the Body panel's pictures; none for an imported body or
/// a child, or without an avatar.
pub fn faces_offered(project: &Project) -> Result<Vec<(Face, Vec<Vec3>)>, CommandError> {
    let Some(avatar) = project
        .shown_avatar()
        .filter(|a| a.mesh.is_none() && a.body.age_years.is_none())
    else {
        return Ok(Vec::new());
    };
    let model = body_model()?;
    let fit = fitted(&avatar.body, &avatar.measures)?;
    let faceless = fitted_positions(model, &fit);
    Ok(Face::offered(avatar.body.masculinity)
        .into_iter()
        .map(|face| {
            let mut positions = faceless.clone();
            add_face(model, &fit, &mut positions, face);
            (face, positions)
        })
        .collect())
}

/// The arms of a body, where `parts` says or found on it.
fn arms_of(positions: &[Vec3], parts: Option<&Parts>) -> [Arm; 2] {
    let height = positions.iter().map(|p| p.y).fold(0.0, f32::max);
    match parts {
        Some(p) => p
            .arms
            .map(|joints| Arm::through(joints, positions, height, ARM_RADIUS_M)),
        None => [1.0, -1.0].map(|side| Arm::find(positions, height, side)),
    }
}

/// Each arm's shoulder, elbow and wrist joints in `skeleton`, left
/// first.
fn arm_joints(skeleton: &Skeleton) -> Option<[[Vec3; 3]; 2]> {
    let head = |name: &str| {
        skeleton
            .bones
            .iter()
            .find(|b| b.name == name)
            .map(|b| b.head)
    };
    let arm = |side: &str| {
        Some([
            head(&format!("upper_arm_{side}"))?,
            head(&format!("forearm_{side}"))?,
            head(&format!("hand_{side}"))?,
        ])
    };
    Some([arm("l")?, arm("r")?])
}

/// How much lower a panel on an arm is placed per metre further down the
/// arm: `wrap_arm` measures along the upper arm's axis from the height
/// it is given, so a cuff below a sleeve `len` long starts `len × drop`
/// below the sleeve's top.
pub(crate) fn arm_drop(project: &Project) -> Result<f64, CommandError> {
    if let Some(mesh) = project.avatar().and_then(|a| a.mesh.as_ref()) {
        let form = crate::bodies::form(mesh)?;
        return Ok(form.arms.first().map_or(0.8, |a| f64::from(-a.down.y)));
    }
    let arm = match project.avatar() {
        Some(avatar) if avatar.body.age_years.is_some() => {
            // A child's arm from its skeleton (see `Form::of_body`).
            let model = body_model()?;
            let shaped = fitted_body(model, &fitted(&avatar.body, &avatar.measures)?);
            let Some([shoulder, elbow, _]) =
                arm_joints(&Skeleton::new(model, &shaped)).map(|[left, _]| left)
            else {
                return Ok(0.8);
            };
            return Ok(f64::from(-(elbow - shoulder).normalize_or(Vec3::NEG_Y).y));
        }
        Some(avatar) => {
            let model = body_model()?;
            let positions = fitted_positions(model, &fitted(&avatar.body, &avatar.measures)?);
            let height = positions.iter().map(|p| p.y).fold(0.0, f32::max);
            Arm::find(&positions, height, 1.0)
        }
        None => Arm::default(1.0, DEFAULT_HEIGHT_M),
    };
    Ok(f64::from(-arm.down.y))
}

/// Half the height a choker or a hat's band is measured over (m).
const WORN_HALF_M: f32 = 0.01;

/// Where a choker or a hat is worn: the height on the part's axis (cm) and
/// the girth there (cm).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct WornAt {
    pub height_cm: f64,
    pub girth_cm: f64,
}

/// Where something worn around the neck or the head goes on `project`'s
/// avatar, the head measured over its hair (spec 80).
pub(crate) fn worn_at(project: &Project, part: Around) -> Result<WornAt, CommandError> {
    let at = |body: Option<&Upright>| {
        let (axis, height) = match part {
            Around::Head => {
                let axis = Axis::head(body);
                let height = axis.at.y;
                (axis, height)
            }
            _ => {
                let axis = Axis::neck(body);
                let height = body.map_or(axis.at.y, |b| b.neck.lerp(b.head, NECK_MIDDLE).y);
                (axis, height)
            }
        };
        // The widest across what is worn: a neck spreads under the jaw.
        let girth = [-WORN_HALF_M, 0.0, WORN_HALF_M]
            .map(|up| axis.girth(height + up))
            .into_iter()
            .fold(0.0, f32::max);
        WornAt {
            height_cm: f64::from(height) * 100.0,
            girth_cm: f64::from(girth) * 100.0,
        }
    };
    let Some(avatar) = project.avatar() else {
        return Ok(at(None));
    };
    if let Some(mesh) = &avatar.mesh {
        return Ok(at(crate::bodies::form(mesh)?.upright().as_ref()));
    }
    let model = body_model()?;
    let shaped = fitted_body(model, &fitted(&avatar.body, &avatar.measures)?);
    let skeleton = Skeleton::new(model, &shaped);
    let joint = |bone: &str| Some(skeleton.bones.get(skeleton.find(bone)?)?.head);
    let (Some(neck), Some(head)) = (joint("neck"), joint("head")) else {
        return Ok(at(None));
    };
    let body = Upright {
        positions: &shaped.positions,
        triangles: model.triangles(),
        neck,
        head,
    };
    if part != Around::Head {
        return Ok(at(Some(&body)));
    }
    let positions = r3d_avatar::look::under_hat(&shaped.positions, Appearance::of(project));
    Ok(at(Some(&Upright {
        positions: &positions,
        ..body
    })))
}

/// Where a choker sits, from the neck's root to the head's.
const NECK_MIDDLE: f32 = 0.4;

/// What a garment's pieces start around: the body, how many garments
/// are worn under it, and whether others are draped with it.
struct Under<'a> {
    form: Option<&'a Form>,
    depth: usize,
    /// How many of the garments under it have sleeves: only those push a
    /// sleeve out (a sleeve started 25 mm wide of a bare arm slid up it).
    sleeves_under: usize,
    /// More than one garment is draped. Pieces around the body then start
    /// just outside it near their own height rather than at their
    /// placement offset outside everything above them: both open gaps at
    /// the seams (the panels keep their widths), and a seam closing across
    /// a gap cuts straight through the other garments.
    several: bool,
    /// How far the garments under it start from the body's axis (their
    /// pieces around the body and the legs). Loose trousers start wider
    /// than the body plus a layer gap at the front and back of the hips,
    /// and a T-shirt started inside them there.
    worn: Profile,
    /// The same without their fluted pieces, for a fluted piece: it nests
    /// in their folds instead ([`Flutes`]).
    unfluted: Profile,
    /// The fluted pieces under it, innermost first.
    flutes: &'a [Flutes],
}

/// A garment starts this much farther out per garment worn under it (m),
/// so the layers start in order. Layers touch through thin contacts
/// (`r3d_sim::layers`) and settle as close as their cloth is thick; the
/// gap is room for the first frames, when the seams close at up to
/// 20 m/s: at 10 mm, more than twice as much of a tucked shirt started
/// outside the trousers (docs/physics.md, Several garments).
const LAYER_GAP_M: f32 = 0.025;

impl Under<'_> {
    /// How far out the body reaches at angle `theta`, anywhere between
    /// heights `top` and `top - below` (m).
    fn radius(&self, top: f32, below: f32, theta: f32) -> f32 {
        self.form
            .map_or(DEFAULT_BODY_RADIUS_M, |f| f.radial.reach(top, below, theta))
    }

    /// How far out the torso reaches at angle `theta` anywhere between
    /// heights `top` and `y`, or the body near `y` (within
    /// `LEG_REACH_SPAN_M`; m).
    fn hangs_over(&self, y: f32, top: f32, theta: f32) -> f32 {
        self.form.map_or(DEFAULT_BODY_RADIUS_M, |f| {
            let near = f
                .radial
                .reach(y + LEG_REACH_SPAN_M, 2.0 * LEG_REACH_SPAN_M, theta);
            near.max(f.torso.reach(top, top - y, theta))
        })
    }

    /// How far out the arms begin at height `y` in each direction of a
    /// section (m; `f32::MAX` where there is none).
    fn arms(&self, y: f32) -> [f32; SECTION_SAMPLES] {
        std::array::from_fn(|i| {
            self.form
                .iter()
                .flat_map(|f| &f.arms)
                .map(|a| a.entered(y, i as f32 * SECTION_STEP))
                .fold(f32::MAX, f32::min)
        })
    }

    /// The height of the crotch (m).
    fn crotch(&self) -> f32 {
        self.form
            .map_or(CROTCH_FRACTION * DEFAULT_HEIGHT_M, |f| f.crotch)
    }

    /// The leg on `side` (+1 left).
    fn leg(&self, side: f32) -> Option<&Leg> {
        self.form.and_then(|f| f.legs.get(usize::from(side < 0.0)))
    }

    /// How far out a piece starts at angle `theta` between heights `top`
    /// and `top - below` (m), `alone` being where it would start with
    /// nothing under it: a layer gap per garment under it farther out,
    /// and a layer gap outside where those garments start.
    fn outside(&self, alone: f32, top: f32, below: f32, theta: f32) -> f32 {
        self.outside_of(&self.worn, alone, top, below, theta)
    }

    /// [`Self::outside`], the garments under it reaching as far as `worn`.
    fn outside_of(&self, worn: &Profile, alone: f32, top: f32, below: f32, theta: f32) -> f32 {
        let worn = worn.reach(top, below, theta);
        let worn = if worn > 0.0 { worn + LAYER_GAP_M } else { 0.0 };
        (alone + self.layered()).max(worn)
    }

    /// How far out a fluted piece starts at height `y` in each direction
    /// of a section, `gap` outside the body between `from` and `from -
    /// span`: outside the garments under it, in the folds of the fluted
    /// ones.
    fn fluted(&self, y: f32, (from, span): (f32, f32), gap: f32) -> [f32; SECTION_SAMPLES] {
        let outline = std::array::from_fn(|i| {
            let theta = i as f32 * SECTION_STEP;
            let alone = self.radius(from, span, theta) + gap;
            self.outside_of(&self.unfluted, alone, from, span, theta)
        });
        self.flutes
            .iter()
            .fold(outline, |outline, f| f.around(y, outline))
    }

    /// How much farther out than alone the garment starts (m).
    fn layered(&self) -> f32 {
        LAYER_GAP_M * self.depth as f32
    }
}

/// Leftmost and rightmost points of a closed polygon at height `y` (same
/// units), if it reaches that height.
fn span_ends(polygon: &[DVec2], y: f64) -> Option<(f64, f64)> {
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for (a, b) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
        if (a.y - y) * (b.y - y) <= 0.0 && a.y != b.y {
            let x = a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y);
            lo = lo.min(x);
            hi = hi.max(x);
        }
    }
    (hi >= lo).then_some((lo, hi))
}

/// Horizontal span of a closed polygon at height `y` (same units).
fn span_at(polygon: &[DVec2], y: f64) -> f64 {
    span_ends(polygon, y).map_or(0.0, |(lo, hi)| hi - lo)
}

/// A placed panel, meshed, before it is positioned in 3D.
struct Laid {
    panel: PanelId,
    /// Its garment's place among the garments simulated, next to the
    /// body first (the pieces of one under or over its main cloth count
    /// apart); [`SEATED`] when it starts from other pieces.
    layer: usize,
    place: r3d_core::Placement,
    boundary: Vec<DVec2>,
    /// The mesh vertices along each track of the panel (contour and hole
    /// edges, sewn internal lines), at its samples.
    tracks: BTreeMap<Track, Vec<u32>>,
    /// The mesh vertex of each button (end 0) and buttonhole (end 1) on
    /// the panel.
    trims: BTreeMap<(ButtonId, usize), u32>,
    mesh: r3d_geom::mesh::PanelMesh,
    /// The mesh vertices along each stitched line of its quiltings.
    quilted: Vec<Vec<u32>>,
    /// How far each mesh vertex puffs out (m).
    puff: Vec<f32>,
    /// Pattern height of the panel's top (mm).
    top: f64,
    /// Around the body, a top that is an arc: the panel starts as a cone.
    flare: Option<Flare>,
    /// Around the body, hoops run through it: it starts on them.
    hooped: Option<Hooped>,
    /// Its sides sewn to each other (a one-piece sleeve's underarm seam, a
    /// belt's ends), as pattern polylines (mm): its rows close into a tube
    /// only where both their ends lie on them.
    closing: Vec<Vec<DVec2>>,
    /// Around a leg, a piece placed on another (a back pocket, a pocket
    /// facing under the front: at an offset other than the leg's largest
    /// piece's), not counted in the leg's circumference.
    layered: bool,
    /// Around a leg, how much farther out than its innermost piece it
    /// starts (m): pieces lying on each other start their offsets apart.
    lift: f32,
    /// Its elastics (pattern polylines, mm) and their ratios: around a
    /// leg, an elastic waist or ankle starts gathered; around an arm, a
    /// cuff starts at the wrist.
    elastics: Vec<(Vec<DVec2>, f64)>,
}

/// A panel whose top is an arc, centre above it (a circle skirt's sector,
/// a flounce): a piece of a cone, laid flat. Wrapped as a cylinder, rows of
/// the same pattern height, its arc's ends hung as far below its middle as
/// the arc sags (57 cm on a flounce three metres long, under the floor),
/// and its width across the arc's hollow went around the body (a ring
/// 2.4 m wide, seams 4 m apart). It starts as the cone it comes from
/// instead (docs/physics.md, Starting positions).
#[derive(Debug, Clone, Copy)]
struct Flare {
    /// The arc's centre on the pattern (mm).
    centre: DVec2,
    /// The arc's radius (mm).
    radius: f64,
    /// The angle the panel spans about the centre (rad).
    sweep: f64,
    /// The direction about the centre that goes to the placement angle
    /// (rad, from straight down, towards +x).
    middle: f64,
}

/// Least angle a flared panel spans about its arc's centre: every
/// template is far from it (an A-line skirt's waist curves a few degrees).
const FLARE_MIN_SWEEP: f64 = std::f64::consts::FRAC_PI_4;
/// How far an edge may stray from its circle (share of its radius).
const FLARE_FIT: f64 = 0.01;

/// Share of a flared panel's sweep its top arc covers: a neckline is an
/// arc bulging down with the whole bodice outside its circle, but the
/// bodice reaches far past it on either side.
const FLARE_COVER: f64 = 0.9;

/// How far a flared panel's middle may be from straight below its arc's
/// centre (rad). A half bodice is a quarter of a cape about its round
/// neckline (from the centre front straight down to the shoulder across),
/// but it hangs from its shoulder, not from its neckline.
const FLARE_TILT: f64 = 15.0 * std::f64::consts::PI / 180.0;

/// The flare of a panel whose outline is `boundary` (mm), its edges
/// starting at `starts`: edges on one arc bulging down, across the whole
/// panel (`FLARE_COVER` of its sweep about the arc's centre), the panel
/// outside the circle and hanging below its centre (a sector's waist, a
/// flounce's sewn side), spanning at least `FLARE_MIN_SWEEP`. `centre_x`
/// (mm) goes to the placement angle.
fn flare(boundary: &[DVec2], starts: &[usize], centre_x: Option<f64>) -> Option<Flare> {
    let n = boundary.len().max(1);
    let edges: Vec<Vec<DVec2>> = starts
        .iter()
        .enumerate()
        .map(|(k, &from)| {
            let to = starts.get(k + 1).copied().unwrap_or(n);
            (from..=to)
                .filter_map(|i| boundary.get(i % n))
                .copied()
                .collect()
        })
        .collect();
    edges.iter().find_map(|edge| {
        let (centre, radius) = r3d_geom::fit::circle(edge)?;
        let on = |e: &Vec<DVec2>| {
            e.iter()
                .all(|p| (p.distance(centre) - radius).abs() <= FLARE_FIT * radius)
        };
        let mid = edge.get(edge.len() / 2)?;
        if mid.y >= centre.y
            || !on(edge)
            || boundary
                .iter()
                .any(|p| p.distance(centre) < radius * (1.0 - FLARE_FIT))
        {
            return None;
        }
        // Angles about the centre, from straight down, towards +x, within
        // half a turn of the arc's middle: seen from a neckline's centre,
        // the shoulders above it would wrap round.
        let down = |p: &DVec2| (p.x - centre.x).atan2(centre.y - p.y);
        let mid = down(mid);
        let angle = |p: &DVec2| mid + wrapped(down(p) - mid);
        let span = |pts: &mut dyn Iterator<Item = &DVec2>| {
            pts.map(angle)
                .fold((f64::MAX, f64::MIN), |(lo, hi), a| (lo.min(a), hi.max(a)))
        };
        let (from, to) = span(&mut boundary.iter());
        let sweep = to - from;
        // The edges on the arc: a sector's waist is a few of them.
        let covered: f64 = edges
            .iter()
            .filter(|e| e.len() > 2 && on(e))
            .map(|e| {
                let (lo, hi) = span(&mut e.iter());
                hi - lo
            })
            .sum();
        let hangs = ((from + to) / 2.0).abs() <= FLARE_TILT;
        (hangs && sweep >= FLARE_MIN_SWEEP && covered >= FLARE_COVER * sweep).then(|| Flare {
            centre,
            radius,
            sweep,
            middle: centre_x.map_or((from + to) / 2.0, |x| {
                ((x - centre.x) / radius).clamp(-1.0, 1.0).asin()
            }),
        })
    })
}

/// An angle brought within half a turn of 0 (rad).
fn wrapped(a: f64) -> f64 {
    let t = std::f64::consts::TAU;
    a - t * ((a + std::f64::consts::PI) / t).floor()
}

/// The sine of the half-angle of the cone each flared panel of `laid`
/// starts on: the panels of its garment flared about the same height
/// (within `FLARE_RING_M`) share one turn of the body, so their sweeps
/// add up to the turn times the sine; past a whole turn, a flat ring.
fn cones(laid: &[Laid]) -> Vec<Option<f64>> {
    laid.iter()
        .map(|l| {
            l.flare?;
            let sweeps: f64 = laid
                .iter()
                .filter(|o| {
                    o.layer == l.layer
                        && (o.place.top_cm - l.place.top_cm).abs() <= FLARE_RING_M * 100.0
                })
                .filter_map(|o| o.flare.map(|f| f.sweep))
                .sum();
            Some((sweeps / std::f64::consts::TAU).min(1.0))
        })
        .collect()
}

/// A piece gathered onto the one it hangs from around the body (a tier, a
/// flounce, a skirt on its bodice): it starts in folds as far round as the
/// edge it goes on, its lengths along the pattern kept. Started as wide as
/// it is cut, a bell, it swung in once sewn, and the waist above slid down
/// (docs/physics.md, Starting positions).
#[derive(Debug, Clone, Copy)]
struct Gather {
    /// How many times longer it is than the first edge, above all the
    /// gathered ones, it hangs from.
    times: f32,
    /// Its folds around the body.
    waves: f32,
}

/// Least gathering a piece starts in folds for: eased, it starts as wide
/// as it is.
const GATHER_LEAST: f64 = 1.15;
/// How many folds a gathered garment may start in (even, as `FLUTES`, and
/// a whole number of samples of a section each).
const GATHER_WAVES: [f32; 3] = [FLUTES, 12.0, 18.0];
/// Folds for each time it is gathered: fewer would be so deep that they
/// go through each other near the body.
const WAVES_PER_GATHER: f64 = 3.0;
/// Gathered more than this, it starts on a wider ring than its edge, for
/// the same reason.
const GATHER_MOST: f64 = 5.0;

/// How each panel of `laid` around the body is gathered, if it is: a tier
/// by its seam's ratio times that of the tier it hangs from, in the same
/// folds all over its garment.
fn gathers(project: &Project, laid: &[Laid]) -> Vec<Option<Gather>> {
    let mut times = vec![1.0; laid.len()];
    let mut order: Vec<(usize, &Laid)> = laid.iter().enumerate().collect();
    order.sort_by(|(_, a), (_, b)| b.place.top_cm.total_cmp(&a.place.top_cm));
    for (k, l) in order {
        if l.place.around != Around::Body || l.flare.is_some() || l.layer == SEATED {
            continue;
        }
        // Its gathered edge, what it goes on, and how long that is
        // gathered itself (mm).
        let (mut own, mut onto, mut first) = (0.0, 0.0, 0.0);
        for (side, other) in project
            .seams()
            .values()
            .filter(|s| s.gathered)
            .flat_map(|s| [(&s.a, &s.b), (&s.b, &s.a)])
            .filter(|(side, _)| project.side_panel(side) == Some(l.panel))
        {
            let above = laid.iter().zip(&times).find(|(o, _)| {
                project.side_panel(other) == Some(o.panel)
                    && o.layer == l.layer
                    && o.place.around == Around::Body
                    && o.place.top_cm > l.place.top_cm
            });
            let hangs = project
                .side_polyline(side)
                .is_some_and(|line| line.iter().all(|p| l.top - p.y < HANGS_FROM_MM));
            if let (Some((_, above)), true, Some(length), Some(edge)) = (
                above,
                hangs,
                project.side_length(side),
                project.side_length(other),
            ) {
                own += length;
                onto += edge;
                first += edge / above;
            }
        }
        if own > GATHER_LEAST * onto
            && first > 0.0
            && let Some(t) = times.get_mut(k)
        {
            *t = own / first;
        }
    }
    laid.iter()
        .zip(&times)
        .map(|(l, t)| {
            let most = laid
                .iter()
                .zip(&times)
                .filter(|(o, _)| o.layer == l.layer)
                .fold(1.0, |m: f64, (_, t)| m.max(*t));
            let [few, some, many] = GATHER_WAVES;
            let waves = [few, some]
                .into_iter()
                .find(|w| f64::from(*w) >= WAVES_PER_GATHER * most)
                .unwrap_or(many);
            (*t > 1.0).then_some(Gather {
                times: t.min(GATHER_MOST) as f32,
                waves,
            })
        })
        .collect()
}

/// In a gathered garment, a piece's width at its top and its hem is read
/// this far inside it (m).
const RING_READ_M: f32 = 0.001;

/// A piece hangs from an edge all of it this close to its top (mm).
const HANGS_FROM_MM: f64 = 20.0;

/// How far below a panel's lowest row its width is still read at that row
/// (mm): float error, not a shorter piece of the garment.
const HEM_READ_MM: f64 = 0.5;

/// Flared panels of a garment whose tops are this close (m) start on one
/// cone.
const FLARE_RING_M: f64 = 0.05;

impl Laid {
    /// Whether its row at pattern height `y` (mm) ends at both ends on its
    /// sides sewn to each other.
    fn closes_at(&self, y: f64) -> bool {
        let sewn = |x: f64| {
            let p = DVec2::new(x, y);
            self.closing.iter().any(|line| {
                line.windows(2).any(|w| match w {
                    [a, b] => r3d_geom::fit::distance_to_segment(p, *a, *b) <= CLOSING_MM,
                    _ => false,
                })
            })
        };
        !self.closing.is_empty()
            && span_ends(&self.boundary, y).is_some_and(|(lo, hi)| sewn(lo) && sewn(hi))
    }

    /// The whole turn its row `below` its top (m) makes around the body or
    /// a leg, as its length (m), when it closes on itself: `around` is how
    /// long the garment is at a height, its own length when it is the only
    /// piece there. Laid out at its length around a limb wider than itself,
    /// a gaiter or a belt in one piece started open (by up to 29 cm), and
    /// its seam then closed the shortest way, beside the body. Read inside
    /// the piece: at its very top, a float decides whether it counts.
    fn turn(&self, below: f32, around: &dyn Fn(f32) -> f32) -> Option<f32> {
        if self.closing.is_empty() {
            return None;
        }
        let bottom = self.boundary.iter().fold(self.top, |m, v| m.min(v.y));
        let depth = ((self.top - bottom) / 1000.0) as f32;
        let below = below.min(depth - RING_READ_M).max(RING_READ_M);
        let own = self.width_below(below);
        let all = around(self.place.top_cm as f32 / 100.0 - below);
        (own > 0.0
            && (all - own).abs() < RING_READ_M
            && self.closes_at(self.top - f64::from(below) * 1000.0))
        .then_some(own)
    }

    /// Width of the panel `below` its top (m). At its lowest row (a
    /// hem), read just above it: there `below`, back from metres in
    /// `f32`, lands a hair under the outline, whose span is then nothing,
    /// and a skirt's hem started on the body, its pieces lapped at the
    /// sides (an A-line skirt: 15 crossings).
    fn width_below(&self, below: f32) -> f32 {
        let bottom = self.boundary.iter().fold(self.top, |m, v| m.min(v.y));
        let y = self.top - f64::from(below) * 1000.0;
        let y = if y > bottom - HEM_READ_MM {
            y.max(bottom + HEM_READ_MM / 50.0)
        } else {
            y
        };
        (span_at(&self.boundary, y) / 1000.0) as f32
    }
}

/// The pattern abscissa of a laid panel that goes to its placement
/// angle (mm): the placement's, or the panel's horizontal centre.
fn centre_x(l: &Laid) -> f64 {
    if let Some(x) = l.place.centre_x_mm {
        return x;
    }
    let lo = l.mesh.vertices.iter().fold(f64::MAX, |m, v| m.min(v.x));
    let hi = l.mesh.vertices.iter().fold(f64::MIN, |m, v| m.max(v.x));
    (lo + hi) / 2.0
}

/// Directions a section of the start surface around the body is sampled
/// in (5° apart; the body profile has 10° bins).
const SECTION_SAMPLES: usize = 72;
/// Angle between two directions of a section (rad).
const SECTION_STEP: f32 = std::f32::consts::TAU / SECTION_SAMPLES as f32;

/// A horizontal section of a garment's start surface around the body: its
/// radius in `SECTION_SAMPLES` directions (angle 0 = the front, as
/// placements count) and the arc length along it from direction 0 to each.
struct Section {
    radius: [f32; SECTION_SAMPLES],
    arc: [f32; SECTION_SAMPLES + 1],
}

impl Section {
    fn new(radius: [f32; SECTION_SAMPLES]) -> Self {
        let mut arc = [0.0; SECTION_SAMPLES + 1];
        let mut sum = 0.0;
        for (i, a) in arc.iter_mut().enumerate().skip(1) {
            let (r0, r1) = (radius[i - 1], radius[i % SECTION_SAMPLES]);
            sum += Vec2::new((r0 + r1) / 2.0 * SECTION_STEP, r1 - r0).length();
            *a = sum;
        }
        Self { radius, arc }
    }

    fn perimeter(&self) -> f32 {
        self.arc[SECTION_SAMPLES]
    }

    /// Arc length from direction 0 to angle `theta` (rad).
    fn arc_at(&self, theta: f32) -> f32 {
        let u = theta.rem_euclid(std::f32::consts::TAU) / SECTION_STEP;
        let i = (u.floor() as usize).min(SECTION_SAMPLES - 1);
        let t = u - i as f32;
        self.arc[i] + t * (self.arc[i + 1] - self.arc[i])
    }

    /// The point (x, z) at arc length `s` from angle `from` along the
    /// section, towards increasing angles: on a circle, `s / r` from it.
    fn point(&self, from: f32, s: f32) -> Vec2 {
        let target = (self.arc_at(from) + s).rem_euclid(self.perimeter().max(1e-6));
        let i = self
            .arc
            .partition_point(|&a| a <= target)
            .saturating_sub(1)
            .min(SECTION_SAMPLES - 1);
        let length = self.arc[i + 1] - self.arc[i];
        let t = if length > 0.0 {
            ((target - self.arc[i]) / length).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let theta = (i as f32 + t) * SECTION_STEP;
        let r = self.radius[i] + t * (self.radius[(i + 1) % SECTION_SAMPLES] - self.radius[i]);
        Vec2::new(r * theta.sin(), r * theta.cos())
    }
}

/// The largest value in `lo..=hi` for which `holds` (true up to some
/// value, false past it), to within a millionth of the range; `lo` if it
/// never holds.
fn largest(holds: impl Fn(f32) -> bool, lo: f32, hi: f32) -> f32 {
    let (mut lo, mut hi) = (lo, hi);
    for _ in 0..20 {
        let mid = (lo + hi) / 2.0;
        if holds(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// Start positions of a panel wrapped around the body: its horizontal
/// centre goes to the placement angle, its top to the placement height;
/// distances along the pattern are kept as arc lengths. At each height the
/// radius is the larger of the body's (plus the gap) and the garment's own
/// (`around`: circumference at a height / 2π), so the panels start just
/// touching. Alone, below the crotch, the panel goes over to a section
/// around the legs ([`hanging_section`]), within `CROTCH_BLEND_M`. A
/// flared panel starts on its `cone` instead (the sine of its half-angle),
/// fluted past `FLARE_MAX_SIN` ([`fluted_section`]). A panel hanging over
/// others of its garment starts `PIECE_GAP_M` outside where they start
/// (`hung_over`): a hood started at the back's offset, but the back rises
/// to the neck, and the hood's halves started through it (620 crossings).
fn wrap_body(
    l: &Laid,
    under: &Under,
    around: &dyn Fn(f32) -> f32,
    cone: Option<f64>,
    gather: Option<Gather>,
    hung_over: &[Cover],
) -> Vec<Vec3> {
    let centre = centre_x(l);
    let gap = if under.several {
        LIMB_CLEARANCE_M
    } else {
        (l.place.offset_mm / 1000.0) as f32
    };
    let top_y = l.place.top_cm as f32 / 100.0;
    let angle0 = (l.place.angle_deg as f32).to_radians();
    let crotch = under.crotch();
    // Wide enough to go through the arms somewhere, where there is room
    // beside the torso (not at the shoulders, where a hood begins): between
    // them and the torso all the way down, so the rows start on one surface.
    let between_arms = cone.is_none()
        && gather.is_none()
        && l.mesh.vertices.iter().any(|v| {
            let y = top_y - ((l.top - v.y) / 1000.0) as f32;
            let own = around(y) / std::f32::consts::TAU;
            let arms = under.arms(y);
            arms.iter().any(|r| *r < own) && {
                let torso = beside_arms(under, y, gap);
                arms.iter().zip(torso).any(|(r, t)| t < *r && *r < own)
            }
        });
    // The mesh has rows of vertices at the same height: one section each.
    let mut between: HashMap<u64, Section> = HashMap::new();
    let mut hanging: HashMap<u64, Section> = HashMap::new();
    let mut flutings: HashMap<u64, Section> = HashMap::new();
    l.mesh
        .vertices
        .iter()
        .map(|v| {
            if let Some(at) = l.hooped.as_ref().and_then(|h| h.at(*v)) {
                // Its turn is the hoops': pushed out over the hips, it is
                // still closed.
                let (y, theta) = (top_y - at.drop, angle0 + at.angle);
                let near = (y + LEG_REACH_SPAN_M, 2.0 * LEG_REACH_SPAN_M);
                let body = under.radius(near.0, near.1, theta) + gap;
                let r = under.outside(body, near.0, near.1, theta).max(at.radius);
                return Vec3::new(r * theta.sin(), y, r * theta.cos());
            }
            // Down the pattern and along it (m), the radius the garment's
            // own width gives there and, on a cone opening wider than
            // `FLARE_MAX_SIN`, its fluted section's mean radius and length.
            let (below, arc, own, fluted) = match (l.flare, cone) {
                // On a cone: down its slant from the top arc, along the
                // circles about its centre, `sin` of the radius out.
                (Some(f), Some(sin)) => {
                    let d = *v - f.centre;
                    let (rho, top) = (d.length() / 1000.0, f.radius / 1000.0);
                    let slope = sin.min(FLARE_MAX_SIN);
                    let below = (rho - top).max(0.0) * (1.0 - slope * slope).sqrt();
                    let arc = wrapped(d.x.atan2(-d.y) - f.middle) * rho;
                    (
                        below as f32,
                        arc as f32,
                        (rho * sin) as f32,
                        (sin > FLARE_MAX_SIN).then(|| {
                            let (mean, length) = fluted_cone(top, rho, sin);
                            (FLUTES, mean, length)
                        }),
                    )
                }
                _ => {
                    let below = ((l.top - v.y) / 1000.0) as f32;
                    (
                        below,
                        ((v.x - centre) / 1000.0) as f32,
                        around(top_y - below) / std::f32::consts::TAU,
                        gather.map(|g| {
                            let ring = around(top_y) / std::f32::consts::TAU;
                            (g.waves, ring / g.times, around(top_y - below))
                        }),
                    )
                }
            };
            let y = top_y - below;
            // Arc lengths are kept (no stretch in the start pose), so the
            // angle depends on the radius and the radius on the body's
            // reach at that angle: a couple of fixed-point steps settle it.
            let own = own.max(1e-3);
            let mut r = own;
            // Alone, a garment starts outside everything above it (a skirt
            // over the hips); among others, outside the body near its own
            // height, as below the shoulders that is wide of the body and
            // the side seams then start far apart.
            let (from, span) = if under.several {
                (y + LEG_REACH_SPAN_M, 2.0 * LEG_REACH_SPAN_M)
            } else {
                (top_y, below)
            };
            if let Some((waves, mean, length)) = fluted {
                let section = flutings
                    .entry(v.y.to_bits() ^ f64::from(length).to_bits())
                    .or_insert_with(|| {
                        fluted_section(waves, mean, length, &under.fluted(y, (from, span), gap))
                    });
                let p = section.point(angle0, arc);
                return Vec3::new(p.x, y, p.y);
            }
            let turn = match cone {
                None => l.turn(below, around),
                Some(_) => None,
            };
            let theta =
                |r: f32| angle0 + turn.map_or(arc / r, |turn| arc / turn * std::f32::consts::TAU);
            let turns = if between_arms { 0 } else { 2 };
            for _ in 0..turns {
                let theta = theta(r);
                let alone = (under.radius(from, span, theta) + gap).max(own);
                r = under.outside(alone, from, span, theta);
                for over in hung_over {
                    if let Some(reach) = over.reach(y, theta) {
                        r = r.max(reach + PIECE_GAP_M);
                    }
                }
            }
            let theta = theta(r);
            let around_body = if between_arms {
                let section = between
                    .entry(v.y.to_bits())
                    .or_insert_with(|| inside_arms(under, y, gap, own));
                let arc = turn.map_or(arc, |turn| arc / turn * section.perimeter());
                let p = section.point(angle0, arc);
                Vec3::new(p.x, y, p.y)
            } else {
                Vec3::new(r * theta.sin(), y, r * theta.cos())
            };
            // A cone hangs out from its top: no section around the legs.
            let blend = if under.several || cone.is_some() {
                0.0
            } else {
                ((crotch - y) / CROTCH_BLEND_M).clamp(0.0, 1.0)
            };
            if blend <= 0.0 {
                return around_body;
            }
            let section = hanging
                .entry(v.y.to_bits())
                .or_insert_with(|| hanging_section(under, y, top_y, gap, around(y)));
            let p = section.point(angle0, arc);
            around_body.lerp(Vec3::new(p.x, y, p.y), blend)
        })
        .collect()
}

/// Widest half-angle of a cone a flared garment starts on (its sine): a
/// full circle skirt laid out flat at the waist cut through the hands,
/// and its hem caught on one. Wider, the cone is fluted instead.
const FLARE_MAX_SIN: f64 = 0.5;
/// Flutes around a fluted cone (even: a section is the same about the
/// front and the back, so pieces placed there meet).
const FLUTES: f32 = 8.0;

/// The mean radius and the length of a fluted cone's section `rho` from
/// its arc's centre, its top `top` from it (all m).
fn fluted_cone(top: f64, rho: f64, sin: f64) -> (f32, f32) {
    let mean = top * sin + (rho - top).max(0.0) * FLARE_MAX_SIN;
    (mean as f32, (std::f64::consts::TAU * rho * sin) as f32)
}

/// A section of a fluted cone or a gathered tier, `length` around (m):
/// `waves` (even) about
/// a circle of radius `mean`, as deep as the length needs, pushed out
/// where `body` (the least radius at an angle) is farther. A garment
/// fuller than its cone (a circle skirt, two half circles) starts in the
/// folds it falls into, its lengths along the pattern kept.
fn fluted_section(waves: f32, mean: f32, length: f32, body: &[f32; SECTION_SAMPLES]) -> Section {
    let at = |depth: f32| {
        Section::new(std::array::from_fn(|i| {
            let wave = (waves * i as f32 * SECTION_STEP).cos();
            (mean + depth * wave).max(body[i])
        }))
    };
    let depth = largest(|d| at(d).perimeter() <= length, 0.0, mean);
    at(depth)
}

/// Where a fluted piece starts, for another garment's to start around it:
/// its sections from its top down, `PROFILE_STEP` apart.
///
/// Pushed out of the whole reach of the skirt under it, its crests, a
/// circle skirt over another started a smooth ring too wide for its
/// cloth: its side seams were 45 cm open, 54 cm on a third, and snapped
/// shut through the others in the first frame. In the same folds, it
/// needs hardly more cloth than it has.
struct Flutes {
    top: f32,
    sections: Vec<[f32; SECTION_SAMPLES]>,
}

impl Flutes {
    /// The start of `l`, on a fluted cone of half-angle sine `sin`.
    fn new(l: &Laid, sin: f64, under: &Under) -> Option<Self> {
        let f = l.flare.filter(|_| sin > FLARE_MAX_SIN)?;
        let top = l.place.top_cm as f32 / 100.0;
        let radius = f.radius / 1000.0;
        let reach = l
            .boundary
            .iter()
            .map(|v| v.distance(f.centre) / 1000.0)
            .fold(radius, f64::max);
        let drop = (1.0 - FLARE_MAX_SIN * FLARE_MAX_SIN).sqrt();
        let rows = ((reach - radius) * drop / f64::from(PROFILE_STEP)).ceil() as usize;
        let sections = (0..=rows)
            .map(|k| {
                let below = k as f32 * PROFILE_STEP;
                let rho = radius + f64::from(below) / drop;
                let (mean, length) = fluted_cone(radius, rho, sin);
                let y = top - below;
                let span = (y + LEG_REACH_SPAN_M, 2.0 * LEG_REACH_SPAN_M);
                fluted_section(
                    FLUTES,
                    mean,
                    length,
                    &under.fluted(y, span, LIMB_CLEARANCE_M),
                )
                .radius
            })
            .collect();
        Some(Self { top, sections })
    }

    /// `outline`, pushed out around the piece at height `y`. Below its
    /// hem the folds go on as they are there: a longer skirt over it
    /// keeps its own.
    fn around(&self, y: f32, outline: [f32; SECTION_SAMPLES]) -> [f32; SECTION_SAMPLES] {
        if y > self.top + PROFILE_STEP {
            return outline;
        }
        let k = ((self.top - y) / PROFILE_STEP).max(0.0);
        let last = self.sections.len().saturating_sub(1);
        let (a, t) = ((k as usize).min(last), k.fract());
        let (Some(a), Some(b)) = (self.sections.get(a), self.sections.get((a + 1).min(last)))
        else {
            return outline;
        };
        let r: [f32; SECTION_SAMPLES] = std::array::from_fn(|i| a[i] + t * (b[i] - a[i]));
        let n = SECTION_SAMPLES;
        std::array::from_fn(|i| {
            // `NEST_GAP_M` across the cloth, farther along the radius on
            // a fold's side.
            let side =
                (r[(i + 1) % n] - r[(i + n - 1) % n]) / (2.0 * SECTION_STEP * r[i].max(1e-3));
            outline[i].max(r[i] + NEST_GAP_M * (1.0 + side * side).sqrt())
        })
    }
}

/// How far apart two fluted skirts worn one over the other start, across
/// the cloth (m): clear of their contacts (their thicknesses and
/// [`r3d_sim::layers::LAYER_SKIN`]) with the mesh's chords across a fold.
const NEST_GAP_M: f32 = 0.008;

/// The section of a garment's start surface around the legs, alone, at
/// height `y` below the crotch, the garment hanging from `top` (m) and
/// `length` around there: outside the torso above it by `gap`, and no
/// longer than the garment where the body leaves room.
///
/// Around the body, the start surface is a circle of the garment's own
/// radius pushed out where the body reaches farther, anywhere above, arms'
/// shoulder caps included. Down a long dress the deltoids, 25 cm from the
/// axis at the armpits, set the sides 28 cm out to the hem, and that
/// surface was 1.62 m around for 1.47 m of hem: the side seams started
/// 13 cm open at the hem, closed in the first frame at 13 m/s across the
/// gap between the legs, threw the front and the back through each other
/// and left the back caught between the legs. Above the crotch the torso
/// is in the way, and seams closing there pull the cloth over it. Below
/// it, the cloth hangs from the torso, not the arms, with the circle taken
/// in (at the front and the back, where the body leaves room) until the
/// section is as long as the garment; only where the body's outline plus
/// the gap is longer do the seams start open. The gap is kept: narrowed
/// onto the body, a waistband placed farther out than the rest of its
/// garment started inside it and its button stayed 2 cm open.
fn hanging_section(under: &Under, y: f32, top: f32, gap: f32, length: f32) -> Section {
    let body: [f32; SECTION_SAMPLES] =
        std::array::from_fn(|i| under.hangs_over(y, top, i as f32 * SECTION_STEP) + gap);
    let own = (length / std::f32::consts::TAU).max(1e-3);
    let fits = |r: f32| Section::new(body.map(|b| b.max(r))).perimeter() <= length * 1.0001;
    let r = if fits(own) {
        own
    } else {
        largest(fits, 0.0, own)
    };
    Section::new(body.map(|b| b.max(r)))
}

/// How steeply a section goes round an arm: its radius grows this much
/// per radian, relative to itself (60° from the circle).
const ARM_FLANK: f32 = 1.7;

/// How far out the torso and the garments under it reach at height `y` in
/// each direction of a section, `gap` added (m).
fn beside_arms(under: &Under, y: f32, gap: f32) -> [f32; SECTION_SAMPLES] {
    let (from, span) = (y + LEG_REACH_SPAN_M, 2.0 * LEG_REACH_SPAN_M);
    std::array::from_fn(|i| {
        let theta = i as f32 * SECTION_STEP;
        let torso = under.form.map_or(0.0, |f| f.torso.reach(from, span, theta));
        under.outside(torso + gap, from, span, theta)
    })
}

/// The section at height `y` of the start surface of a garment whose own
/// circle, of radius `own` there (m), would go through the arms: between
/// the torso and the arms at the sides, as long as the garment by standing
/// farther out at the front and the back.
///
/// A smocked top, 1.50 m around before its elastics draw it in, started
/// through both upper arms of the A pose: it drew in around them, its top
/// edge and its side seams caught on the arms.
fn inside_arms(under: &Under, y: f32, gap: f32, own: f32) -> Section {
    let angle = |i: usize| i as f32 * SECTION_STEP;
    let arms = under.arms(y);
    let least = beside_arms(under, y, gap);
    let most: [f32; SECTION_SAMPLES] = std::array::from_fn(|i| {
        let around = (0..SECTION_SAMPLES).filter(|j| arms[*j] < f32::MAX);
        around
            .map(|j| {
                let away = wrapped(f64::from(angle(i) - angle(j))).abs() as f32;
                arms[j] * (1.0 + ARM_FLANK * away)
            })
            .fold(f32::MAX, f32::min)
    });
    let at = |r: f32| Section::new(std::array::from_fn(|i| r.min(most[i]).max(least[i])));
    let length = own * std::f32::consts::TAU;
    at(largest(|r| at(r).perimeter() <= length, 0.0, 2.0 * own))
}

/// Start positions of a panel wrapped around the arm on `side` (+1
/// left, −1 right), like a sleeve: its top on the arm's axis at the
/// placement height, running down the upper arm, then the forearm past
/// the elbow, its horizontal centre at the
/// placement angle (0 = the outside of the arm). The radius is the
/// sleeve's own (its width / 2π): it starts as a closed tube, and where
/// the arm is thicker the collisions push it out. Starting outside the
/// arm's reach (as on the body, or with only a small gap) opened a narrow
/// sleeve or cuff into a part of a tube, which its seam then closed across
/// the arm, catching a fold; the reach, the farthest point from an axis
/// that is not quite centred, also overstates the arm near the elbow and
/// the wrist.
///
/// The pattern is seen from outside, as on the body: on the left arm its
/// right (+x) goes towards the back, on the right arm towards the front,
/// so a sleeve and its mirror copy dress both arms alike.
///
/// A sleeve in one piece closes into a tube only along its rows whose two
/// ends are sewn to each other (below the top of the underarm seam); its
/// cap stays open above it, at the tube's radius there, as worn. Every
/// row a whole turn of its own width, the cap closed into a cone whose
/// halves met through each other under the arm (66 crossings at the
/// start on the T-shirt).
///
/// A sleeve of several pieces (a front and a back) shares the turn: where
/// the pieces of its tier (see [`stacked`]; `sharing` holds the arm's
/// pieces, this one among them) overlap along the arm, the radius is
/// their widths together over 2π and they lie side by side in the order
/// of their placement angles, about those angles. Each piece a closed
/// tube of its own, two halves started as two thin tubes partly inside
/// the arm, and their seams snapped shut across it.
///
/// The arm's pieces also start stacked along it: a tier that would start
/// more than `ARM_GAP_M` below the lowest end of the tier above it (a
/// cuff laid out apart from its sleeve) moves up to it, and the pieces
/// below with it.
fn wrap_arm(l: &Laid, under: &Under, side: f32, sharing: &[&Laid]) -> Vec<Vec3> {
    let arm = match under.form.and_then(|f| f.arms.get(usize::from(side < 0.0))) {
        Some(a) => a.clone(),
        None => Arm::default(side, DEFAULT_HEIGHT_M),
    };
    // The directions out from the axis (away from the body) and across it
    // (towards the back on the left arm), for an axis going down `d`.
    let frame = |d: Vec3| {
        let out = (Vec3::X * side - d * (d.x * side)).normalize_or(Vec3::X * side);
        let front = (Vec3::Z - d * d.z - out * out.z).normalize_or(Vec3::Z);
        (out, -side * front)
    };
    // Where a piece's top lies along the axis.
    let t_top = |p: &Laid| {
        if arm.down.y.abs() > 1e-3 {
            (p.place.top_cm as f32 / 100.0 - arm.point.y) / arm.down.y
        } else {
            0.0
        }
    };
    let gap = LAYER_GAP_M * under.sleeves_under as f32;
    let angle0 = (l.place.angle_deg as f32).to_radians();
    let centre = centre_x(l);
    let tops = stacked(sharing, &t_top);
    let place_of = |p: &Laid| tops.iter().find(|(panel, _, _)| *panel == p.panel);
    let (own_top, own_tier) = place_of(l).map_or((t_top(l), 0), |(_, t, tier)| (*t, *tier));
    // The pieces of its tier with their tops along the axis, in angle
    // order.
    let mut others: Vec<(&Laid, f32, f32, f64)> = sharing
        .iter()
        .filter_map(|o| {
            let (_, top, tier) = place_of(o)?;
            let bottom = o.boundary.iter().fold(o.top, |m, v| m.min(v.y));
            (*tier == own_tier).then_some((
                *o,
                *top,
                (o.place.angle_deg as f32).to_radians(),
                bottom,
            ))
        })
        .collect();
    others.sort_by(|a, b| a.2.total_cmp(&b.2));
    // A one-piece sleeve: whether its row at pattern height `y` (mm) ends
    // on its sides sewn to each other at both ends.
    let one_piece = others.len() == 1 && !l.closing.is_empty();
    let closed = |y: f64| l.closes_at(y);
    // Its tube's radius where its rows close (pattern height in mm,
    // radius in m), every `TUBE_STEP_M` down the piece.
    let tube: Vec<(f64, f32)> = if one_piece {
        let bottom = l.boundary.iter().fold(l.top, |m, v| m.min(v.y));
        let steps = ((l.top - bottom) / (f64::from(TUBE_STEP_M) * 1000.0)).ceil() as usize;
        (0..=steps)
            .map(|k| (l.top - k as f64 * f64::from(TUBE_STEP_M) * 1000.0).max(bottom))
            .filter(|y| closed(*y))
            .map(|y| {
                (
                    y,
                    (span_at(&l.boundary, y) / 1000.0) as f32 / std::f32::consts::TAU,
                )
            })
            .collect()
    } else {
        Vec::new()
    };
    // An elastic cuff longer than the arm is worn at the wrist, the sleeve
    // loose above it: laid out at its length, it started through the root
    // of a child's thumb, and its elastic kept it hooked round it.
    let cuff = l
        .elastics
        .iter()
        .flat_map(|(line, _)| line)
        .map(|p| own_top + ((l.top - p.y) / 1000.0) as f32)
        .fold(f32::MIN, f32::max);
    let wrist = under.form.and_then(|f| {
        let height = f.positions.iter().map(|p| p.y).fold(0.0, f32::max);
        let elbow = arm.point + arm.down * arm.elbow;
        Some(arm.elbow + arm.wrist(&f.positions, height)?.distance(elbow))
    });
    let pushed_up = |t: f32| match wrist {
        Some(wrist) if cuff > wrist && t > arm.elbow => {
            arm.elbow + (t - arm.elbow) * (wrist - arm.elbow) / (cuff - arm.elbow)
        }
        _ => t,
    };
    l.mesh
        .vertices
        .iter()
        .map(|v| {
            let below = ((l.top - v.y) / 1000.0) as f32;
            let t = own_top + below;
            // A one-piece sleeve's rows not sewn to each other at both
            // ends (its cap, above the underarm seam) stay open on the
            // tube, at the radius of its nearest closed row.
            let least = if tube.is_empty() || closed(v.y) {
                0.0
            } else {
                tube.iter()
                    .min_by(|a, b| (a.0 - v.y).abs().total_cmp(&(b.0 - v.y).abs()))
                    .map_or(0.0, |(_, r)| *r)
            };
            let rows: Vec<(PanelId, f32, f32, f32)> = others
                .iter()
                .filter_map(|(o, top, angle, bottom)| {
                    // The row's height on the piece (mm); at its top or
                    // bottom, within rounding of it.
                    let y = if o.panel == l.panel {
                        v.y
                    } else {
                        let y = o.top - f64::from(t - top) * 1000.0;
                        if y > o.top + ROW_SLACK_MM || y < bottom - ROW_SLACK_MM {
                            return None;
                        }
                        y.clamp(*bottom, o.top)
                    };
                    let (lo, hi) = span_ends(&o.boundary, y)?;
                    (hi > lo).then_some((
                        o.panel,
                        (lo / 1000.0) as f32,
                        (hi / 1000.0) as f32,
                        *angle,
                    ))
                })
                .collect();
            let theta_r = if rows.len() > 1 {
                shared_turn(&rows, l.panel, (v.x / 1000.0) as f32, gap)
            } else {
                None
            };
            let (theta, r) = theta_r.unwrap_or_else(|| {
                let r = (l.width_below(below) / std::f32::consts::TAU)
                    .max(least)
                    .max(1e-3)
                    + gap;
                (angle0 + ((v.x - centre) / 1000.0) as f32 / r, r)
            });
            let (on_axis, d) = arm.axis(pushed_up(t));
            let (out, across) = frame(d);
            on_axis + (out * theta.cos() + across * theta.sin()) * r
        })
        .collect()
}

/// How far below the pieces above it an arm's piece may start (m).
const ARM_GAP_M: f32 = 0.01;

/// How far along the arm, before and after the elbow, its axis turns
/// (m).
const ELBOW_ROUND_M: f32 = 0.06;

/// How close to a sewn side a row's end lies on it (mm).
const CLOSING_MM: f64 = 2.0;

/// How far apart along the arm a one-piece sleeve's tube radius is
/// sampled (m).
const TUBE_STEP_M: f32 = 0.005;

/// Where a piece starts around the body, for another hanging over it to
/// start outside it: its farthest reach (m) per height (`PROFILE_STEP`)
/// and direction (`ANGLE_BINS`), 0 where it does not reach.
struct Cover(Vec<[f32; ANGLE_BINS]>);

impl Cover {
    fn new(height: f32, start: &[Vec3]) -> Self {
        let steps = (height / PROFILE_STEP).ceil() as usize;
        let mut rows = vec![[0.0f32; ANGLE_BINS]; steps + 1];
        for p in start {
            let k = (p.y / PROFILE_STEP).round().max(0.0) as usize;
            if let Some(row) = rows.get_mut(k) {
                let bin = &mut row[angle_bin(p.x.atan2(p.z))];
                *bin = bin.max(Vec2::new(p.x, p.z).length());
            }
        }
        Self(rows)
    }

    /// How far out the piece reaches near height `y` (within `COVER_ROWS`
    /// rows) in direction `theta` (within a direction), if it does.
    fn reach(&self, y: f32, theta: f32) -> Option<f32> {
        let k = (y / PROFILE_STEP).round().max(0.0) as usize;
        let rows = self.0.get(k.saturating_sub(COVER_ROWS)..=k + COVER_ROWS)?;
        let b = angle_bin(theta) as isize;
        let reach = (-1..=1)
            .map(|d| (b + d).rem_euclid(ANGLE_BINS as isize) as usize)
            .flat_map(|bin| rows.iter().map(move |row| row[bin]))
            .fold(0.0, f32::max);
        (reach > 0.0).then_some(reach)
    }
}

/// How many rows of a [`Cover`] above and below a height count as there.
const COVER_ROWS: usize = 2;

/// A piece around the body whose top is this much higher than another's
/// of its garment, and not sewn to it along a side running down, hangs
/// over it (cm): a hood over the back, a collar over the yoke.
const HANGS_OVER_CM: f64 = 1.0;

/// How far outside the pieces it hangs over a piece starts (m).
const PIECE_GAP_M: f32 = 0.006;

/// How far past a piece's top or bottom a row still meets it (mm): the
/// pieces of a tier end level, within rounding.
const ROW_SLACK_MM: f64 = 0.5;

/// An arm's pieces in tiers down the arm (a sleeve's pieces, then its
/// cuff's), stacked without gaps (see [`wrap_arm`]): each piece's top
/// along the arm (m, from `t_top`) and its tier. A piece belongs to the
/// tier above when it overlaps it along the arm by more than half the
/// shorter of the two; a cuff only meets its sleeve's hem, and sharing
/// the turn there with it, its corners started 15 cm from the hem's.
fn stacked(pieces: &[&Laid], t_top: &dyn Fn(&Laid) -> f32) -> Vec<(PanelId, f32, usize)> {
    let mut tops: Vec<(PanelId, f32, f32)> = pieces
        .iter()
        .map(|p| {
            let bottom = p.boundary.iter().fold(p.top, |m, v| m.min(v.y));
            (p.panel, t_top(p), ((p.top - bottom) / 1000.0) as f32)
        })
        .collect();
    tops.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut stacked = Vec::with_capacity(tops.len());
    // The current tier's ends along the arm and number, and how far the
    // pieces below have moved up.
    let mut tier: Option<(f32, f32, usize)> = None;
    let mut shift = 0.0f32;
    for (panel, top, length) in tops {
        let mut top = top - shift;
        tier = Some(match tier {
            None => (top, top + length, 0),
            Some((start, end, n)) => {
                let overlap = end.min(top + length) - top;
                if overlap > 0.5 * length.min(end - start) {
                    (start, end.max(top + length), n)
                } else {
                    if top > end + ARM_GAP_M {
                        shift += top - end;
                        top = end;
                    }
                    (top, top + length, n + 1)
                }
            }
        });
        stacked.push((panel, top, tier.map_or(0, |t| t.2)));
    }
    stacked
}

/// The angle and radius around the arm of a point at abscissa `x` (m) of
/// piece `own`, where the arm's pieces' rows (`rows`: piece, row ends in
/// m, placement angle; in angle order) share the turn: side by side, the
/// whole turned so that, on average, each piece's middle is at its angle.
fn shared_turn(
    rows: &[(PanelId, f32, f32, f32)],
    own: PanelId,
    x: f32,
    gap: f32,
) -> Option<(f32, f32)> {
    let total: f32 = rows.iter().map(|(_, lo, hi, _)| hi - lo).sum();
    let r = (total / std::f32::consts::TAU).max(1e-3);
    let (mut start, mut sin, mut cos) = (0.0f32, 0.0f32, 0.0f32);
    let mut own_start = None;
    for (panel, lo, hi, angle) in rows {
        let w = (hi - lo) / r;
        if *panel == own {
            own_start = Some((start, *lo));
        }
        let off = angle - (start + w / 2.0);
        sin += off.sin() * w;
        cos += off.cos() * w;
        start += w;
    }
    let (s, lo) = own_start?;
    Some((sin.atan2(cos) + s + (x - lo) / r, r + gap))
}

/// Start positions of a panel wrapped around the leg on `side` (+1 left,
/// −1 right), like a trouser leg. Below the crotch, as a sleeve: around
/// the leg's axis, the piece's crease (`centre_x_mm`) at the placement
/// angle, the leg's pieces a closed tube unless the leg reaches farther
/// (then just outside it). Above the crotch, around the body: the
/// piece's inner edge (centre front or back) at the placement angle, the
/// leg's pieces sharing the half turn out to the side in proportion to
/// their widths, so their side seams meet; just outside the body, or at
/// the radius of both legs' pieces together. The two blend over
/// `CROTCH_BLEND_M`. Around the leg, the cloth stays on its side of the
/// median plane, pressed flat against it where it would cross, and above
/// the crotch in front of the body (or behind it): the two legs start
/// apart. Pushed out there below the crotch too, where nothing lies
/// between the legs, the back crotch point started 18 cm behind the
/// front one and their seam swept through the gap.
///
/// A piece's share of the half turn is measured against the leg's
/// circumference no higher than `rim`, the lowest top of the leg's
/// pieces' sides ([`side_top`]): above the front's top, a back (which
/// rises higher) is the whole circumference, narrowing to nothing at its
/// top, so its share exploded there and its waist started in front of the
/// body, then swept round it (through a shirt tucked in). Measured at the
/// front's top, where a back's waist rising to the centre back is only a
/// few millimetres wide, the front's top row went half round the body
/// and through the back.
///
/// A piece lying on another (`layered`: a pocket) starts on the leg's
/// largest piece at its angle, `lift` farther out; elastics start
/// gathered, widening to the cut's width `ELASTIC_BAND_MM` from them.
fn wrap_leg(
    l: &Laid,
    under: &Under,
    side: f32,
    pieces: &[&Laid],
    rim: f32,
    around_leg: &dyn Fn(f32) -> f32,
    around_hips: &dyn Fn(f32) -> f32,
) -> Vec<Vec3> {
    let default;
    let leg = match under.leg(side) {
        Some(leg) => leg,
        None => {
            default = Leg::default(side, DEFAULT_HEIGHT_M);
            &default
        }
    };
    let crotch = under
        .form
        .map_or(CROTCH_FRACTION * DEFAULT_HEIGHT_M, |f| f.crotch);
    let centre = centre_x(l);
    let top_y = l.place.top_cm as f32 / 100.0;
    let angle0 = (l.place.angle_deg as f32).to_radians();
    // Pattern +x runs towards the body's left at the front and its right
    // at the back: the inner edge lies on +x where that is the median.
    let inner_on_plus = side * angle0.cos() < 0.0;
    // A piece on another lies as the largest piece of the leg at its
    // angle would there (its rows, its inner edge).
    let frame = if l.layered {
        pieces
            .iter()
            .filter(|o| !o.layered && o.place.angle_deg == l.place.angle_deg)
            .max_by_key(|o| o.mesh.vertices.len())
            .copied()
            .unwrap_or(l)
    } else {
        l
    };
    let frame_centre = centre_x(frame);
    let frame_top = frame.place.top_cm as f32 / 100.0;
    let outside = |y: f32, angle: f32| {
        let (top, span) = (y + LEG_REACH_SPAN_M, 2.0 * LEG_REACH_SPAN_M);
        under.outside(
            under.radius(top, span, angle) + LIMB_CLEARANCE_M,
            top,
            span,
            angle,
        )
    };
    l.mesh
        .vertices
        .iter()
        .map(|v| {
            let below = ((l.top - v.y) / 1000.0) as f32;
            let y = top_y - below;
            let gather = l
                .elastics
                .iter()
                .map(|(line, ratio)| {
                    let d = line
                        .windows(2)
                        .filter_map(|w| match w {
                            [a, b] => Some(r3d_geom::fit::distance_to_segment(*v, *a, *b)),
                            _ => None,
                        })
                        .fold(f64::INFINITY, f64::min);
                    ratio + (1.0 - ratio) * (d / ELASTIC_BAND_MM).clamp(0.0, 1.0)
                })
                .fold(1.0, f64::min) as f32;
            let on_leg = {
                let axis = leg.centre(y);
                let own = (gather * around_leg(y) / std::f32::consts::TAU).max(1e-3);
                let arc = ((v.x - centre) / 1000.0) as f32;
                let turn = l.turn(below, around_leg);
                let theta = |r: f32| {
                    angle0 + turn.map_or(arc / r, |turn| arc / turn * std::f32::consts::TAU)
                };
                let mut r = own;
                for _ in 0..2 {
                    r = (leg.reach(y, theta(r)) + LIMB_CLEARANCE_M).max(own)
                        + under.layered()
                        + l.lift;
                }
                let theta = theta(r);
                let (x, z) = (axis.x + r * theta.sin(), axis.z + r * theta.cos());
                if side * x >= MEDIAN_GAP_M {
                    Vec3::new(x, y, z)
                } else if y < crotch {
                    // Nothing lies between the legs below the crotch.
                    Vec3::new(side * MEDIAN_GAP_M, y, z)
                } else if theta.cos() >= 0.0 {
                    Vec3::new(side * MEDIAN_GAP_M, y, z.max(outside(y, 0.0)))
                } else {
                    let back = outside(y, std::f32::consts::PI);
                    Vec3::new(side * MEDIAN_GAP_M, y, z.min(-back))
                }
            };
            let blend = ((y - crotch) / CROTCH_BLEND_M).clamp(0.0, 1.0);
            if blend <= 0.0 {
                return on_leg;
            }
            // On its frame's pattern: the height of this row, the abscissa.
            let (frame_y, x) = if l.layered {
                (
                    frame.top - f64::from(frame_top - y) * 1000.0,
                    v.x - centre + frame_centre,
                )
            } else {
                (v.y, v.x)
            };
            // Above the top of its inner edge (a back under a yoke deeper
            // at the centre back), the row's inner end is on its top: the
            // edge's top is where the share starts.
            let frame_y = frame_y.min(edge_top(frame, inner_on_plus));
            let inner = span_ends(&frame.boundary, frame_y)
                .map_or(frame_centre, |(lo, hi)| if inner_on_plus { hi } else { lo });
            let own = (gather * around_hips(y) / std::f32::consts::TAU).max(1e-3);
            let share = ((x - inner) / 1000.0) as f32 / around_leg(y.min(rim)).max(1e-3);
            let theta = angle0 + std::f32::consts::PI * share;
            let r = outside(y, theta).max(own) + l.lift;
            let on_body = Vec3::new(r * theta.sin(), y, r * theta.cos());
            on_leg.lerp(on_body, blend)
        })
        .collect()
}

/// The pattern height of the top of a leg's piece's side seam (mm), on
/// the leg on `side` (+1 left): where its outer edge, steep, meets the
/// waist, across. A front's level waist meets it at its top; a back's
/// waist slopes down from the centre back to it.
fn side_top(l: &Laid, side: f32) -> f64 {
    let angle0 = l.place.angle_deg.to_radians() as f32;
    edge_top(l, side * angle0.cos() >= 0.0)
}

/// The pattern height of the top of a piece's edge running down its
/// right (`plus`) or left side (mm): the highest row from where the
/// row's end there moves less than a millimetre a millimetre down.
fn edge_top(l: &Laid, plus: bool) -> f64 {
    let end = |y: f64| span_ends(&l.boundary, y).map(|(lo, hi)| if plus { hi } else { lo });
    let bottom = l.boundary.iter().fold(l.top, |m, v| m.min(v.y));
    let mut y = l.top;
    while y - 1.0 > bottom {
        if let (Some(a), Some(b)) = (end(y), end(y - 1.0))
            && (a - b).abs() < 1.0
        {
            return y;
        }
        y -= 1.0;
    }
    l.top
}

/// Start positions of a panel around the neck or the head: on the ring its
/// pieces, `sharing` it, make about the `axis`, `around` being how long
/// they are together at a height (spec 80).
fn wrap_ring(l: &Laid, axis: &Axis, sharing: &[&Laid], around: &dyn Fn(f32) -> f32) -> Vec<Vec3> {
    let height = |o: &Laid, y: f64| (o.place.top_cm / 100.0 - (o.top - y) / 1000.0) as f32;
    let low = |o: &Laid| height(o, o.boundary.iter().fold(o.top, |m, v| m.min(v.y)));
    let ends = sharing.iter().fold((f32::MAX, f32::MIN), |(lo, hi), o| {
        (lo.min(low(o)), hi.max(height(o, o.top)))
    });
    // Read inside the pieces: at their very ends, and where one ends on
    // another (a hat's band under its gores), a float decides whether a
    // piece counts.
    let ends_of: Vec<f32> = sharing
        .iter()
        .flat_map(|o| [low(o), height(o, o.top)])
        .collect();
    let length = |y: f32| {
        let end = ends_of.iter().find(|e| (y - **e).abs() < RING_READ_M);
        around(match end {
            Some(e) if *e < ends.0 + RING_READ_M => e + RING_READ_M,
            Some(e) => e - RING_READ_M,
            None => y,
        })
    };
    let ring = Ring::new(axis, ends, &length, (l.place.offset_mm / 1000.0) as f32);
    let (centre, angle) = (centre_x(l), (l.place.angle_deg as f32).to_radians());
    l.mesh
        .vertices
        .iter()
        .map(|v| ring.place(height(l, v.y), angle, ((v.x - centre) / 1000.0) as f32))
        .collect()
}

/// How far from an elastic (a waist, an ankle) the cloth of a leg starts
/// gathered to it (mm), widening to the cut's own width.
const ELASTIC_BAND_MM: f64 = 40.0;

/// Start positions of a flat panel: a vertical sheet facing outward at the
/// placement angle, `offset_mm` from the body's axis, its top at the
/// placement height; seen from outside like the body's panels.
fn lay_flat(l: &Laid) -> Vec<Vec3> {
    let theta = (l.place.angle_deg as f32).to_radians();
    let out = Vec3::new(theta.sin(), 0.0, theta.cos());
    let across = Vec3::new(theta.cos(), 0.0, -theta.sin());
    let r = (l.place.offset_mm / 1000.0) as f32;
    let top_y = l.place.top_cm as f32 / 100.0;
    let centre = centre_x(l);
    l.mesh
        .vertices
        .iter()
        .map(|v| {
            let below = ((l.top - v.y) / 1000.0) as f32;
            out * r + across * ((v.x - centre) / 1000.0) as f32 + Vec3::Y * (top_y - below)
        })
        .collect()
}

/// What a cloth is in the drape: its fabric's preset with its own weight,
/// and what was measured on a sample (spec 49).
pub fn cloth_fabric(cloth: &r3d_core::Cloth) -> FabricParams {
    let mut params = fabric_preset(cloth.fabric).params();
    if let Some(w) = cloth.fabric_details.weight_gsm {
        // g/m² to kg/m².
        params.density = (w / 1000.0) as f32;
    }
    match &cloth.measured {
        Some(m) => crate::fabric_fit::apply(&m.fit, params),
        None => params,
    }
}

pub fn fabric_preset(f: Fabric) -> FabricPreset {
    match f {
        Fabric::Cotton => FabricPreset::Cotton,
        Fabric::Denim => FabricPreset::Denim,
        Fabric::Jersey => FabricPreset::Jersey,
        Fabric::Silk => FabricPreset::Silk,
        Fabric::Wool => FabricPreset::Wool,
        Fabric::Tulle => FabricPreset::Tulle,
        Fabric::StiffNet => FabricPreset::StiffNet,
        Fabric::Organza => FabricPreset::Organza,
        Fabric::Satin => FabricPreset::Satin,
        Fabric::Taffeta => FabricPreset::Taffeta,
        Fabric::Brocade => FabricPreset::Brocade,
        Fabric::Linen => FabricPreset::Linen,
        Fabric::Viscose => FabricPreset::Viscose,
        Fabric::Gabardine => FabricPreset::Gabardine,
        Fabric::Sweatshirting => FabricPreset::Sweatshirting,
        Fabric::StretchKnit => FabricPreset::StretchKnit,
        Fabric::Chiffon => FabricPreset::Chiffon,
        Fabric::Crepe => FabricPreset::Crepe,
        Fabric::Corduroy => FabricPreset::Corduroy,
        Fabric::Velvet => FabricPreset::Velvet,
        Fabric::Lace => FabricPreset::Lace,
        Fabric::Lambskin => FabricPreset::Lambskin,
        Fabric::Cowhide => FabricPreset::Cowhide,
        Fabric::Suede => FabricPreset::Suede,
        Fabric::ImitationLeather => FabricPreset::ImitationLeather,
        Fabric::Patent => FabricPreset::Patent,
    }
}

/// `n` segments shared among a seam side's stretches by their lengths,
/// at least one each (largest remainders).
fn split(n: usize, spans: &[Span]) -> Vec<usize> {
    let total: f64 = spans.iter().map(Span::length).sum();
    let spare = n.saturating_sub(spans.len());
    let share: Vec<f64> = spans
        .iter()
        .map(|s| {
            if total > 0.0 {
                spare as f64 * s.length() / total
            } else {
                0.0
            }
        })
        .collect();
    let mut out: Vec<usize> = share.iter().map(|x| 1 + x.floor() as usize).collect();
    let mut left = n.saturating_sub(out.iter().sum::<usize>());
    let mut order: Vec<usize> = (0..spans.len()).collect();
    order.sort_by(|a, b| {
        let frac = |i: &usize| share.get(*i).map_or(0.0, |x| x - x.floor());
        frac(b).total_cmp(&frac(a))
    });
    for i in order {
        if left == 0 {
            break;
        }
        if let Some(slot) = out.get_mut(i) {
            *slot += 1;
            left -= 1;
        }
    }
    out
}

/// Along an elastic the cloth is meshed this fine at most (mm), so its
/// gathers are small (docs/physics.md, "Elastic").
const ELASTIC_SPACING_MM: f64 = 8.0;
/// Rows of finer triangles on each side of an elastic.
const ELASTIC_ROWS: usize = 3;

/// `[from, to]` without the parts `taken` covers (sorted pieces).
fn subtract(from: f64, to: f64, taken: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut sorted: Vec<(f64, f64)> = taken.to_vec();
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = Vec::new();
    let mut cursor = from;
    for (a, b) in sorted {
        if a > cursor {
            out.push((cursor, a.min(to)));
        }
        cursor = cursor.max(b);
        if cursor >= to {
            break;
        }
    }
    if cursor < to {
        out.push((cursor, to));
    }
    out.retain(|(a, b)| b - a > 1e-9);
    out
}

/// The cloth under topstitching reaches this far past its last row (mm).
const TOPSTITCH_BAND_EXTRA_MM: f64 = 2.0;

/// What changes the cloth of a triangle (spec 31): the details covering
/// it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Covers {
    topstitched: bool,
    /// What the strips of the bias bindings there weigh (0.01 g/m²).
    bound: Option<u32>,
    interfacing: Option<(r3d_sim::InterfacingMake, r3d_sim::InterfacingWeight)>,
    /// A quilting's loft (0.1 mm) and padding (g/m²).
    quilted: Option<(u32, u32)>,
}

impl Covers {
    /// `base` changed by what covers it (docs/physics.md, "Composite
    /// cloth").
    fn fabric(self, base: r3d_sim::FabricParams) -> r3d_sim::FabricParams {
        let mut out = base;
        if let Some((loft, gsm)) = self.quilted {
            out = out.quilted(loft as f32 / 10.0, gsm as f32);
        }
        if let Some((make, weight)) = self.interfacing {
            out = out.fused(r3d_sim::fabric::interfacing(make, weight));
        }
        if let Some(weight) = self.bound {
            out.density += weight as f32 * 1e-5;
        }
        // Topstitched, bound, or both: the stiffer of the two.
        if self.topstitched || self.bound.is_some() {
            out = out.topstitched();
        }
        out
    }
}

/// The solver's interfacing for the document's.
fn interfacing_of(
    i: &r3d_core::Interfacing,
) -> (r3d_sim::InterfacingMake, r3d_sim::InterfacingWeight) {
    use r3d_core::{InterfacingFabric as F, InterfacingWeight as W};
    let make = match i.fabric {
        F::Woven => r3d_sim::InterfacingMake::Woven,
        F::NonWoven => r3d_sim::InterfacingMake::NonWoven,
        F::Knit => r3d_sim::InterfacingMake::Knit,
    };
    let weight = match i.weight {
        W::Light => r3d_sim::InterfacingWeight::Light,
        W::Medium => r3d_sim::InterfacingWeight::Medium,
        W::Heavy => r3d_sim::InterfacingWeight::Heavy,
    };
    (make, weight)
}

/// Where the details of `panel` change its cloth, on the pattern (mm).
struct PieceCovers {
    /// Each topstitch's side and how far from it its band reaches.
    stitched: Vec<(Vec<DVec2>, f64)>,
    /// Each interfacing's outline and what it is.
    interfaced: Vec<(
        Vec<DVec2>,
        (r3d_sim::InterfacingMake, r3d_sim::InterfacingWeight),
    )>,
    /// Each quilting's outline and its padding.
    quilted: Vec<(Vec<DVec2>, (u32, u32))>,
    bound: Vec<BoundBand>,
}

/// A binding's band on a piece.
struct BoundBand {
    /// Around the band and along its edge (mm).
    outline: Vec<DVec2>,
    edge: Vec<DVec2>,
    /// Its inner border is a mesh line; otherwise the triangles along the
    /// edge stand for it.
    meshed: bool,
    /// What the strip weighs there (g).
    mass_g: f64,
    /// The same over the triangles it covers (0.01 g/m²).
    weight: u32,
}

impl BoundBand {
    fn covers(&self, corners: [DVec2; 3]) -> bool {
        if self.meshed {
            let centroid = (corners[0] + corners[1] + corners[2]) / 3.0;
            return r3d_geom::polygon::contains(&self.outline, centroid);
        }
        corners.iter().any(|p| {
            self.edge.windows(2).any(|w| match w {
                [a, b] => r3d_geom::fit::distance_to_segment(*p, *a, *b) <= ON_EDGE_MM,
                _ => false,
            })
        })
    }
}

/// A mesh vertex this close to an edge is on it (mm): a curve is sampled
/// a little off its flattened line.
const ON_EDGE_MM: f64 = 0.5;
/// A binding's inner border is a mesh line from this share of the mesh
/// spacing: narrower, its triangles would be slivers.
const BINDING_LEAST_CELL: f64 = 0.4;

/// Whether a binding's band gets a row of triangles of its own.
fn band_meshed(b: &r3d_core::Binding, spacing: f64) -> bool {
    b.width_mm >= BINDING_LEAST_CELL * spacing
}

impl PieceCovers {
    /// On a mesh of `triangles` (their corners, mm), `spacing` mm apart.
    fn of(project: &Project, panel: PanelId, triangles: &[[DVec2; 3]], spacing: f64) -> Self {
        let quilted = project
            .quiltings()
            .filter(|(_, q)| q.panel == panel)
            .filter_map(|(_, q)| {
                let padding = (
                    (q.loft_mm * 10.0).round() as u32,
                    q.padding_gsm.round() as u32,
                );
                Some((project.quilting_outline(q)?, padding))
            })
            .collect();
        let interfaced = project
            .interfacings()
            .filter(|(_, i)| i.panel == panel)
            .filter_map(|(_, i)| Some((project.interfacing_outline(i)?, interfacing_of(i))))
            .collect();
        let stitched = project
            .topstitches()
            .filter(|(_, t)| project.side_panel(&t.side) == Some(panel))
            .filter_map(|(_, t)| {
                let line = project.side_polyline(&t.side)?;
                Some((line, t.reach_mm().abs() + TOPSTITCH_BAND_EXTRA_MM))
            })
            .collect();
        let mut bound = Vec::new();
        for (_, b) in project.bindings() {
            let gsm = project
                .binding_cloth(b)
                .and_then(|at| project.cloth(at))
                .map_or(0.0, r3d_core::Cloth::weight_gsm);
            for run in project
                .binding_runs(b)
                .into_iter()
                .filter(|r| r.panel == panel)
            {
                let length = r3d_core::seam::polyline_length(&run.outer) * b.length_pct / 100.0;
                let mut band = BoundBand {
                    outline: run.outline(),
                    meshed: band_meshed(b, spacing),
                    edge: run.outer,
                    mass_g: length * b.unfolded_mm() * 1e-6 * gsm,
                    weight: 0,
                };
                let area_mm2: f64 = triangles
                    .iter()
                    .filter(|t| band.covers(**t))
                    .map(|[a, b, c]| (*b - *a).perp_dot(*c - *a).abs() / 2.0)
                    .sum();
                if area_mm2 > 0.0 {
                    band.weight = (band.mass_g / (area_mm2 * 1e-6) * 100.0).round() as u32;
                }
                bound.push(band);
            }
        }
        Self {
            stitched,
            interfaced,
            quilted,
            bound,
        }
    }

    /// What covers the triangle with corners `corners` (mm).
    fn covers(&self, corners: [DVec2; 3]) -> Covers {
        let near = |line: &[DVec2], reach: f64| {
            corners.iter().any(|p| {
                line.windows(2).any(|w| match w {
                    [a, b] => r3d_geom::fit::distance_to_segment(*p, *a, *b) <= reach,
                    _ => false,
                })
            })
        };
        let centroid = (corners[0] + corners[1] + corners[2]) / 3.0;
        Covers {
            topstitched: self.stitched.iter().any(|(line, reach)| near(line, *reach)),
            bound: self
                .bound
                .iter()
                .filter(|b| b.covers(corners))
                .map(|b| b.weight)
                .reduce(|a, b| a + b),
            interfacing: self
                .interfaced
                .iter()
                .find(|(outline, _)| r3d_geom::polygon::contains(outline, centroid))
                .map(|(_, what)| *what),
            quilted: self
                .quilted
                .iter()
                .find(|(outline, _)| r3d_geom::polygon::contains(outline, centroid))
                .map(|(_, padding)| *padding),
        }
    }
}

/// A quilted piece is meshed this many points per spacing of its lines.
const QUILT_POINTS_PER_SPACING: f64 = 4.0;

/// `line` with points added so none are more than `step` apart, every
/// point of it kept.
fn subdivided(line: &[DVec2], step: f64) -> Vec<DVec2> {
    let mut out = Vec::new();
    for w in line.windows(2) {
        if let [a, b] = w {
            let n = ((a.distance(*b) / step).ceil() as usize).max(1);
            out.extend((0..n).map(|k| a.lerp(*b, k as f64 / n as f64)));
        }
    }
    out.extend(line.last());
    out
}

/// Points evenly along `line`, both ends included, at most `step` apart.
fn evenly(line: &[DVec2], step: f64) -> Vec<DVec2> {
    let len = r3d_core::seam::polyline_length(line);
    let n = ((len / step).ceil() as usize).max(1);
    (0..=n)
        .map(|k| r3d_core::seam::point_along(line, len * k as f64 / n as f64).0)
        .collect()
}

/// A seam side's stretches with some length.
fn spans(project: &Project, side: &SeamSide) -> Option<Vec<Span>> {
    let spans: Vec<Span> = project
        .side_spans(side)?
        .into_iter()
        .filter(|s| s.length() > 1e-9)
        .collect();
    (!spans.is_empty()).then_some(spans)
}

/// Around the neck and the head the cloth's vertices come this much closer:
/// at 25 mm a beret's rim was a polygon and a choker one row of cells.
const NECK_AND_HEAD_FINER: f64 = 0.5;

/// On a piece a hoop holds open, they are this much farther apart: it
/// hangs smooth, under other skirts, and costs them fewer contacts.
const HOOPED_COARSER: f64 = 2.0;

/// How far apart the vertices of each placed piece are (mm), `spacing`
/// apart in general.
fn cells(project: &Project, spacing: f64) -> BTreeMap<PanelId, f64> {
    let hooped: HashSet<PanelId> = project
        .hoops()
        .filter(|(_, h)| h.material == HoopMaterial::Steel && project.ring_of(&h.sides).is_some())
        .flat_map(|(_, h)| h.sides.iter().filter_map(|s| project.side_panel(s)))
        .collect();
    project
        .panels()
        .iter()
        .filter_map(|(id, panel)| {
            let finer = match panel.placement?.around {
                Around::Neck | Around::Head => NECK_AND_HEAD_FINER,
                _ if hooped.contains(id) => HOOPED_COARSER,
                _ => 1.0,
            };
            Some((*id, spacing * finer))
        })
        .collect()
}

/// Where each track of the placed panels is sampled for the mesh: arc
/// lengths from its start, both ends included. The two sides of a seam get
/// the same number of segments (the larger of what each needs), shared
/// among their stretches by length; the rest is cut at about the piece's
/// own distance in `cells`.
/// Contour and hole edges are tracks; internal lines are when sewn or
/// boned. A
/// strap's ends get [`strap::CELLS_ACROSS`] segments at least.
fn sample_tracks(
    project: &Project,
    cells: &BTreeMap<PanelId, f64>,
    straps: &BTreeMap<PanelId, Strap>,
) -> BTreeMap<Track, Vec<f64>> {
    let cell = |track: Track| {
        let panel = project.track_panel(track);
        panel
            .and_then(|p| cells.get(&p).copied())
            .unwrap_or(DEFAULT_SPACING_MM)
    };
    let count = |len: f64, cell: f64| ((len / cell).ceil() as usize).max(1);
    // The stretches elastics cover, sampled finer.
    let mut elastic: BTreeMap<Track, Vec<(f64, f64)>> = BTreeMap::new();
    for (_, e) in project.elastics() {
        if project
            .side_panel(&e.side)
            .and_then(|p| project.panel(p))
            .is_none_or(|p| p.placement.is_none())
        {
            continue;
        }
        for span in spans(project, &e.side).unwrap_or_default() {
            elastic
                .entry(span.track)
                .or_default()
                .push((span.from, span.to));
        }
    }
    // Segments a stretch needs: finer where an elastic covers it.
    let count_span = |span: &Span| {
        let covered: f64 = elastic.get(&span.track).map_or(0.0, |list| {
            list.iter()
                .map(|(a, b)| (b.min(span.to) - a.max(span.from)).max(0.0))
                .sum()
        });
        let rest = (span.length() - covered).max(0.0);
        let cell = cell(span.track);
        ((covered / cell.min(ELASTIC_SPACING_MM) + rest / cell).ceil() as usize).max(1)
    };
    let placed = |panel: Option<PanelId>| {
        panel
            .and_then(|p| project.panel(p))
            .is_some_and(|p| p.placement.is_some())
    };
    let mut fixed: BTreeMap<Track, Vec<(f64, f64, usize)>> = BTreeMap::new();
    let mut met: Vec<[Vec<Span>; 2]> = Vec::new();
    // Seams and zippers: their two sides meet point for point.
    let one = std::slice::from_ref::<SeamSide>;
    let joins = project
        .seams()
        .values()
        .map(|s| [one(&s.a), one(&s.b)])
        .chain(
            project
                .zippers()
                .values()
                .flat_map(|z| project.zipper_sections(z)),
        );
    for sides in joins {
        let on = || sides.into_iter().flatten().map(|s| project.side_panel(s));
        if !on().all(placed) {
            continue;
        }
        let run = |run: &[SeamSide]| -> Option<Vec<Span>> {
            let spans: Option<Vec<_>> = run.iter().map(|s| spans(project, s)).collect();
            Some(spans?.concat())
        };
        let [Some(a), Some(b)] = sides.map(run) else {
            continue;
        };
        let need = |side: &[Span]| side.iter().map(count_span).sum::<usize>();
        let least = on().flatten().any(|p| straps.contains_key(&p));
        let least = if least { strap::CELLS_ACROSS } else { 1 };
        let n = need(&a).max(need(&b)).max(least);
        for side in [&a, &b] {
            for (span, k) in side.iter().zip(split(n, side)) {
                match stretch(&mut fixed, span) {
                    Some(had) => *had = k.max(*had),
                    None => fixed
                        .entry(span.track)
                        .or_default()
                        .push((span.from, span.to, k)),
                }
            }
        }
        met.push([a, b]);
    }
    // A stretch several seams share has one count, the most any of them
    // needs: the others' sides follow, until all meet point for point.
    // Counts only grow, each time to one asked by another seam.
    for _ in 0..met.len() {
        let mut settled = true;
        for sides in &met {
            let [a, b] = sides.each_ref().map(|side| -> usize {
                side.iter()
                    .filter_map(|s| stretch(&mut fixed, s).copied())
                    .sum()
            });
            let short = if a < b { &sides[0] } else { &sides[1] };
            if a == b {
                continue;
            }
            settled = false;
            let longest = short
                .iter()
                .max_by(|x, y| x.length().total_cmp(&y.length()));
            if let Some(count) = longest.and_then(|s| stretch(&mut fixed, s)) {
                *count += a.abs_diff(b);
            }
        }
        if settled {
            break;
        }
    }
    // Elastics where seams have not set the samples already.
    for (track, list) in &elastic {
        let fine = cell(*track).min(ELASTIC_SPACING_MM);
        let taken: Vec<(f64, f64)> = fixed
            .get(track)
            .map(|l| l.iter().map(|(a, b, _)| (*a, *b)).collect())
            .unwrap_or_default();
        for (from, to) in list {
            for (a, b) in subtract(*from, *to, &taken) {
                let k = (((b - a) / fine).ceil() as usize).max(1);
                fixed.entry(*track).or_default().push((a, b, k));
            }
        }
    }
    let mut tracks: Vec<Track> = Vec::new();
    for panel in project.panels().values().filter(|p| p.placement.is_some()) {
        for e in panel.contour.iter().chain(panel.holes.iter().flatten()) {
            tracks.push(Track::Edge(*e));
        }
    }
    tracks.extend(fixed.keys().filter(|t| matches!(t, Track::Line(_))));
    tracks.extend(project.boned_lines().filter_map(|line| {
        let track = Track::Line(line);
        let on = project.internal_line(line).map(|l| l.panel);
        (placed(on) && !fixed.contains_key(&track)).then_some(track)
    }));
    let mut out = BTreeMap::new();
    for track in tracks {
        let len = project.track_length(track).unwrap_or_default();
        let mut intervals = fixed.get(&track).cloned().unwrap_or_default();
        intervals.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut positions = vec![0.0];
        let mut cursor = 0.0;
        let walk = |to: f64, n: usize, positions: &mut Vec<f64>, cursor: &mut f64| {
            let from = *cursor;
            for i in 1..=n {
                positions.push(from + (to - from) * i as f64 / n as f64);
            }
            *cursor = to;
        };
        for (from, to, k) in intervals {
            let from = from.max(cursor);
            if to <= from {
                continue;
            }
            if from - cursor > 1e-9 {
                walk(
                    from,
                    count(from - cursor, cell(track)),
                    &mut positions,
                    &mut cursor,
                );
            }
            walk(to, k, &mut positions, &mut cursor);
        }
        if len - cursor > 1e-9 {
            walk(
                len,
                count(len - cursor, cell(track)),
                &mut positions,
                &mut cursor,
            );
        }
        out.insert(track, positions);
    }
    out
}

/// The segments of a stretch among those `fixed`.
fn stretch<'a>(
    fixed: &'a mut BTreeMap<Track, Vec<(f64, f64, usize)>>,
    span: &Span,
) -> Option<&'a mut usize> {
    fixed
        .get_mut(&span.track)?
        .iter_mut()
        .find(|(from, to, _)| (from - span.from).abs() < 1e-6 && (to - span.to).abs() < 1e-6)
        .map(|(.., k)| k)
}

/// The index of `s` among sorted sample positions.
fn sample_index(positions: &[f64], s: f64) -> Option<usize> {
    positions.iter().position(|p| (p - s).abs() < 1e-6)
}

/// The index of the sample position nearest to `s`.
fn nearest_index(positions: &[f64], s: f64) -> Option<usize> {
    let gap = |i: &usize| positions.get(*i).map_or(f64::MAX, |p| (p - s).abs());
    (0..positions.len()).min_by(|a, b| gap(a).total_cmp(&gap(b)))
}

/// The project without the garments taken out of the drape: their
/// pieces unplaced, so nothing of them is simulated (spec 17).
fn draped_only(project: &Project) -> Cow<'_, Project> {
    let out: Vec<(PanelId, r3d_core::Panel)> = project
        .panels()
        .iter()
        .filter(|(_, p)| {
            p.placement.is_some()
                && project
                    .garments()
                    .get(&p.garment)
                    .is_some_and(|g| !g.draped)
        })
        .map(|(id, p)| {
            (
                *id,
                r3d_core::Panel {
                    placement: None,
                    ..p.clone()
                },
            )
        })
        .collect();
    if out.is_empty() {
        return Cow::Borrowed(project);
    }
    let mut copy = project.clone();
    let mut tx = Transaction::begin(&mut copy);
    for (id, panel) in out {
        tx.put_panel(id, panel);
    }
    tx.commit();
    Cow::Owned(copy)
}

/// Build the scene, in the project's shown size. Panels without a
/// placement, and the garments taken out of the drape, are left out.
pub fn build(
    project: &Project,
    form: Option<&Form>,
    spacing_mm: f64,
) -> Result<Drape, CommandError> {
    // Pins that follow the body are placed on the base size's.
    let base_body = match form {
        Some(_) if project.pins().values().any(|p| p.follows) => SizeBody::of_base(project)?,
        _ => None,
    };
    let shown = project.as_shown();
    let project = &*draped_only(&shown);
    let small = project
        .avatar()
        .map_or(1.0, |a| (a.body.height_cm / FINE_BELOW_CM).clamp(0.3, 1.0));
    let spacing = (spacing_mm * small).max(2.0);
    // A hat sits on the hair.
    let appearance = Appearance::of(project);
    let under_hat = form
        .filter(|_| appearance.hatted)
        .map(|f| f.under_hat(appearance));
    let form = under_hat.as_deref().or(form);
    // The pieces that start on others, not around the body, and those
    // that start over it from one piece to another.
    let seats = seats(project);
    let straps: BTreeMap<PanelId, Strap> = project
        .panels()
        .keys()
        .filter(|id| !seats.contains_key(id))
        .filter_map(|id| Some((*id, Strap::of(project, *id)?)))
        .collect();
    let cells = cells(project, spacing);
    let samples = sample_tracks(project, &cells, &straps);
    // One fabric per cloth, and the garments simulated (those with a
    // placed panel) in their layers.
    let cloths = project.cloths();
    let fabrics = cloths
        .iter()
        .map(|at| {
            project
                .cloth(*at)
                .map_or_else(|| fabric_preset(Fabric::default()).params(), cloth_fabric)
        })
        .collect();
    let garments = project.garments_by_layer();
    let layers = seat::layers(project, &seats);
    let tier_of = |id: PanelId| layers.get(&id).copied().unwrap_or(0);
    // Each garment's pieces placed, under or over its main cloth.
    let tiers = |g: GarmentId, seated: bool| -> BTreeSet<i8> {
        layers
            .iter()
            .filter(|(id, _)| {
                (seated || !seats.contains_key(id))
                    && project.panel(**id).is_some_and(|p| p.garment == g)
            })
            .map(|(_, tier)| *tier)
            .collect()
    };
    let worn: Vec<(GarmentId, i8)> = garments
        .iter()
        .flat_map(|g| tiers(*g, false).into_iter().map(|t| (*g, t)))
        .collect();
    // What the contacts between garments tell apart: the garments, and in
    // each the pieces under and over the others.
    let folds = fold::folds(project, &seats);
    let buttoned = Fronts::of(project, &seats);
    let front_of = |id: PanelId| fronts::front_of(&buttoned, &seats, id);
    let numbers: Vec<fronts::Layer> = garments
        .iter()
        .flat_map(|g| {
            let of_garment = |id: &PanelId| project.panel(*id).is_some_and(|p| p.garment == *g);
            let flat = layers.iter().map(|(id, tier)| (*id, Worn::Flat(*tier)));
            let folded = folds.keys().map(|id| (*id, Worn::folded(tier_of(*id))));
            let mut worn: BTreeSet<(Option<PanelId>, Worn)> = flat
                .chain(folded)
                .filter(|(id, _)| of_garment(id))
                .map(|(id, worn)| (front_of(id), worn))
                .collect();
            worn.insert((None, Worn::Flat(0)));
            worn.into_iter().map(|(front, worn)| (*g, front, worn))
        })
        .collect();
    let number = |id: PanelId, worn: Worn| -> usize {
        let garment = project.panel(id).map(|p| p.garment);
        let front = front_of(id);
        numbers
            .iter()
            .position(|(g, f, w)| Some(*g) == garment && *f == front && *w == worn)
            .unwrap_or(0)
    };

    // An object floats where it was laid, weightless, its closed parts
    // stuffed (spec 36).
    let object = project.object();
    let mut scene = SimScene {
        fabrics,
        ground: object.is_none().then(|| form.map_or(0.0, Form::floor)),
        weightless: object.is_some(),
        pressure: object.map_or(0.0, |o| (o.stuffing * FULL_STUFFING_PA) as f32),
        pairs: fronts::pairs(&buttoned, &numbers),
        ..SimScene::default()
    };
    let mut pieces = Vec::new();
    // Particle indices along each edge, start to end inclusive.
    let mut edge_vertices: BTreeMap<EdgeId, Vec<u32>> = BTreeMap::new();
    // Particle indices along each track, at its samples.
    let mut track_particles: BTreeMap<Track, Vec<u32>> = BTreeMap::new();
    // The particle of each button and buttonhole.
    let mut trim_particles: BTreeMap<(ButtonId, usize), u32> = BTreeMap::new();

    // Mesh every placed panel first: the starting radius depends on the
    // width of all of them.
    let mut laid = Vec::new();
    let mut triangles = 0.0;
    for (panel_id, panel) in project.panels() {
        let Some(place) = panel.placement else {
            continue;
        };
        // A loop of edges sampled: its points (each edge's but its last),
        // and where each edge starts among them.
        let sampled_loop = |edges: &[EdgeId]| -> Result<(Vec<DVec2>, Vec<usize>), CommandError> {
            let mut pts = Vec::new();
            let mut starts = Vec::with_capacity(edges.len());
            for e in edges {
                let at = samples
                    .get(&Track::Edge(*e))
                    .ok_or_else(|| CommandError::internal(format!("{e} is not sampled")))?;
                starts.push(pts.len());
                for s in at.iter().take(at.len().saturating_sub(1)) {
                    let (p, _) = project
                        .track_point(Track::Edge(*e), *s)
                        .ok_or_else(|| CommandError::internal(format!("{e} has no geometry")))?;
                    pts.push(p);
                }
            }
            Ok((pts, starts))
        };
        let spacing = cells.get(panel_id).copied().unwrap_or(spacing);
        let (boundary, starts) = sampled_loop(&panel.contour)?;
        let holes: Vec<(Vec<DVec2>, Vec<usize>)> = panel
            .holes
            .iter()
            .map(|h| sampled_loop(h))
            .collect::<Result<_, _>>()?;
        let lines: Vec<(Track, Vec<DVec2>)> = samples
            .iter()
            .filter(|(t, _)| project.track_panel(**t) == Some(*panel_id))
            .filter(|(t, _)| matches!(t, Track::Line(_)))
            .map(|(t, at)| {
                let pts = at
                    .iter()
                    .filter_map(|s| project.track_point(*t, *s).map(|(p, _)| p))
                    .collect();
                (*t, pts)
            })
            .collect();
        let hole_pts: Vec<Vec<DVec2>> = holes.iter().map(|(p, _)| p.clone()).collect();
        let mut line_pts: Vec<Vec<DVec2>> = lines.iter().map(|(_, p)| p.clone()).collect();
        // Buttons and buttonholes on the piece become mesh vertices (each
        // a line of one point), so a closure holds exactly there; those
        // too near the outline or a hole are left to the nearest vertex.
        let ends: Vec<((ButtonId, usize), DVec2)> = button_ends(project, *panel_id)
            .into_iter()
            .filter(|(_, p)| clear_of(*p, &boundary, &hole_pts, 0.25 * spacing))
            .collect();
        line_pts.extend(ends.iter().map(|(_, p)| vec![*p]));
        // A narrow strap's middle is a mesh line.
        line_pts.extend(
            straps
                .get(panel_id)
                .and_then(|strap| strap.middle_line(spacing)),
        );
        // Interfacings end on mesh lines (but on lines meshed already).
        for (_, i) in project.interfacings().filter(|(_, i)| i.panel == *panel_id) {
            if let r3d_core::InterfacingArea::Inside { line } = &i.area
                && samples.contains_key(&Track::Line(*line))
            {
                continue;
            }
            line_pts.extend(
                project
                    .interfacing_bounds(i)
                    .iter()
                    .map(|l| evenly(l, spacing)),
            );
        }
        // A lapel folds along one.
        line_pts.extend(folds.get(panel_id).map(|f| evenly(&f.own, spacing)));
        // So do the bands of bias bindings.
        for (_, b) in project.bindings().filter(|(_, b)| band_meshed(b, spacing)) {
            for bound in project.binding_bounds(b, *panel_id) {
                line_pts.push(evenly(&bound, spacing));
            }
        }
        // Finer triangles along the piece's elastics.
        let fine: Vec<FineZone> = project
            .elastics()
            .filter(|(_, e)| project.side_panel(&e.side) == Some(*panel_id))
            .filter_map(|(_, e)| {
                let mut line: Vec<DVec2> = Vec::new();
                for span in spans(project, &e.side)? {
                    let at = samples.get(&span.track)?;
                    for s in at
                        .iter()
                        .filter(|s| **s >= span.from - 1e-6 && **s <= span.to + 1e-6)
                    {
                        let (p, _) = project.track_point(span.track, *s)?;
                        if line.last().is_none_or(|q| q.distance(p) > 1e-9) {
                            line.push(p);
                        }
                    }
                }
                Some(FineZone {
                    line,
                    spacing: spacing.min(ELASTIC_SPACING_MM),
                    rows: ELASTIC_ROWS,
                })
            })
            .collect();
        // Quilted: the stitched lines are mesh lines, the piece meshed at
        // a quarter of the lines' spacing at most so the puffs show.
        let quilts: Vec<&r3d_core::Quilting> = project
            .quiltings()
            .filter(|(_, q)| q.panel == *panel_id)
            .map(|(_, q)| q)
            .collect();
        let piece_spacing = quilts
            .iter()
            .map(|q| q.spacing_mm / QUILT_POINTS_PER_SPACING)
            .fold(spacing, f64::min)
            .max(2.0);
        if let Some(b) = r3d_geom::polygon::bounding_box(&boundary) {
            let size = b.max - b.min;
            triangles += size.x * size.y / (3f64.sqrt() / 4.0 * piece_spacing * piece_spacing);
        }
        if triangles > MAX_CLOTH_TRIANGLES {
            return Err(CommandError::TooMuchCloth);
        }
        let quilt_start = line_pts.len();
        for q in &quilts {
            for line in project.quilting_lines(q) {
                line_pts.push(subdivided(&line, piece_spacing));
            }
        }
        let quilt_end = line_pts.len();
        let mesh =
            mesh_panel(&boundary, &hole_pts, &line_pts, &fine, piece_spacing).map_err(|e| {
                // An internal line moved out by an outline edit: the
                // user's to fix. Anything else is a bug.
                match e {
                    MeshError::LineOutside(k) => match lines.get(k) {
                        Some((Track::Line(line), _)) => CommandError::LineOutside {
                            line: (*line).into(),
                        },
                        _ => CommandError::internal(format!("{panel_id}: {e}")),
                    },
                    MeshError::InvalidBoundary => {
                        CommandError::internal(format!("{panel_id}: {e}"))
                    }
                }
            })?;
        let quilted: Vec<Vec<u32>> = mesh
            .lines
            .get(quilt_start..quilt_end)
            .map(<[Vec<u32>]>::to_vec)
            .unwrap_or_default();
        // How far each vertex puffs out: up to the loft halfway between
        // stitched lines, nothing on them or at the area's edge (sewn
        // flat there).
        let mut puff = vec![0.0f32; mesh.vertices.len()];
        for q in &quilts {
            let (Some(area), lines) = (project.quilting_outline(q), project.quilting_lines(q))
            else {
                continue;
            };
            for (v, out) in mesh.vertices.iter().zip(&mut puff) {
                if !r3d_geom::polygon::contains(&area, *v) {
                    continue;
                }
                let d = lines
                    .iter()
                    .flat_map(|l| l.windows(2))
                    .filter_map(|w| match w {
                        [a, b] => Some(r3d_geom::fit::distance_to_segment(*v, *a, *b)),
                        _ => None,
                    })
                    .fold(f64::INFINITY, f64::min)
                    .min(r3d_geom::polygon::distance_to_loop(&area, *v))
                    .min(q.spacing_mm / 2.0);
                let rise = q.loft_mm * (std::f64::consts::PI * d / q.spacing_mm).sin();
                *out = out.max((rise / 1000.0) as f32);
            }
        }
        // The lines' own vertices lie on them, even where the mesher moved
        // one a little (off the outline, onto a crossing).
        for v in quilted.iter().flatten() {
            if let Some(out) = puff.get_mut(*v as usize) {
                *out = 0.0;
            }
        }
        let mut trims: BTreeMap<(ButtonId, usize), u32> = BTreeMap::new();
        for (k, (key, _)) in ends.iter().enumerate() {
            if let Some(v) = mesh.lines.get(lines.len() + k).and_then(|l| l.first()) {
                trims.insert(*key, *v);
            }
        }
        // Each track's mesh vertices, at its samples.
        let mut tracks: BTreeMap<Track, Vec<u32>> = BTreeMap::new();
        let mut put_loop = |edges: &[EdgeId], starts: &[usize], indices: &[u32]| {
            let total = indices.len().max(1);
            for (e, start) in edges.iter().zip(starts) {
                let n = samples
                    .get(&Track::Edge(*e))
                    .map_or(1, |s| s.len().saturating_sub(1));
                let verts = (0..=n)
                    .filter_map(|k| indices.get((start + k) % total))
                    .copied()
                    .collect();
                tracks.insert(Track::Edge(*e), verts);
            }
        };
        put_loop(&panel.contour, &starts, &mesh.boundary);
        for ((hole, (_, starts)), indices) in panel.holes.iter().zip(&holes).zip(&mesh.holes) {
            put_loop(hole, starts, indices);
        }
        for ((track, _), indices) in lines.iter().zip(&mesh.lines) {
            tracks.insert(*track, indices.clone());
        }
        // The other ends: at the nearest vertex.
        for (key, at) in button_ends(project, *panel_id) {
            if trims.contains_key(&key) {
                continue;
            }
            let nearest = mesh
                .vertices
                .iter()
                .enumerate()
                .min_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at)))
                .map(|(i, _)| i as u32);
            if let Some(v) = nearest {
                trims.insert(key, v);
            }
        }
        let top = mesh.vertices.iter().fold(f64::MIN, |m, v| m.max(v.y));
        let seated = seats.contains_key(panel_id) || straps.contains_key(panel_id);
        let flare = if place.around == Around::Body && !seated {
            flare(&boundary, &starts, place.centre_x_mm)
        } else {
            None
        };
        let hooped = if place.around == Around::Body && !seated {
            Hooped::of(project, *panel_id, &boundary)
        } else {
            None
        };
        laid.push(Laid {
            panel: *panel_id,
            layer: if seated {
                SEATED
            } else {
                worn.iter()
                    .position(|w| *w == (panel.garment, tier_of(*panel_id)))
                    .unwrap_or(0)
            },
            place,
            boundary,
            tracks,
            trims,
            mesh,
            quilted,
            puff,
            top,
            flare,
            hooped,
            closing: Vec::new(),
            layered: false,
            lift: 0.0,
            elastics: Vec::new(),
        });
    }
    for (_, e) in project.elastics() {
        let (Some(panel), Some(line)) =
            (project.side_panel(&e.side), project.side_polyline(&e.side))
        else {
            continue;
        };
        if let Some(l) = laid.iter_mut().find(|l| l.panel == panel) {
            l.elastics.push((line, e.ratio));
        }
    }
    // Pieces on a leg's largest piece, at their offset from it.
    let area = |l: &Laid| {
        l.boundary
            .iter()
            .zip(l.boundary.iter().cycle().skip(1))
            .map(|(a, b)| a.perp_dot(*b))
            .sum::<f64>()
            .abs()
    };
    let offsets: Vec<Option<(f64, f64)>> = laid
        .iter()
        .map(|l| {
            matches!(l.place.around, Around::LeftLeg | Around::RightLeg).then(|| {
                let leg = || {
                    laid.iter()
                        .filter(|o| o.layer == l.layer && o.place.around == l.place.around)
                };
                let base = leg()
                    .max_by(|a, b| area(a).total_cmp(&area(b)))
                    .map_or(l.place.offset_mm, |o| o.place.offset_mm);
                let least = leg().map(|o| o.place.offset_mm).fold(f64::MAX, f64::min);
                (base, least)
            })
        })
        .collect();
    for (l, offsets) in laid.iter_mut().zip(offsets) {
        if let Some((base, least)) = offsets {
            l.layered = (l.place.offset_mm - base).abs() > 0.5;
            l.lift = ((l.place.offset_mm - least) / 1000.0) as f32;
        }
    }
    let mut side_by_side: HashSet<(PanelId, PanelId)> = HashSet::new();
    for seam in project.seams().values() {
        let (Some(a), Some(b)) = (project.side_panel(&seam.a), project.side_panel(&seam.b)) else {
            continue;
        };
        // A piece's sides sewn to each other (a sleeve, a gaiter, a belt).
        if a == b
            && let Some(l) = laid.iter_mut().find(|l| l.panel == a)
        {
            l.closing.extend(
                [&seam.a, &seam.b]
                    .into_iter()
                    .filter_map(|side| project.side_polyline(side)),
            );
        }
        // Pieces sewn along a side running down one of them (a front and
        // a back at the side seam) lie side by side: neither hangs over
        // the other.
        let runs_down = |side: &SeamSide| {
            project.side_polyline(side).is_some_and(|line| {
                let (lo, hi) = line.iter().fold((DVec2::MAX, DVec2::MIN), |(lo, hi), p| {
                    (lo.min(*p), hi.max(*p))
                });
                hi.y - lo.y > hi.x - lo.x
            })
        };
        if runs_down(&seam.a) || runs_down(&seam.b) {
            side_by_side.insert((a, b));
            side_by_side.insert((b, a));
        }
    }
    let cones = cones(&laid);
    let gathers = gathers(project, &laid);
    // A garment's circumference at a height around the body or a leg: all
    // its panels wrapped around it side by side.
    let around = |layer: usize, kind: Around, y: f32| {
        laid.iter()
            .filter(|l| {
                let held = l.flare.is_some() || l.hooped.is_some();
                l.layer == layer && l.place.around == kind && !held && !l.layered
            })
            .map(|l| l.width_below(l.place.top_cm as f32 / 100.0 - y))
            .sum::<f32>()
    };
    // Start positions, garment by garment, each a little farther out
    // than the ones under it.
    let mut starts: Vec<Vec<Vec3>> = laid
        .iter()
        .map(|l| match l.layer {
            SEATED => vec![Vec3::ZERO; l.mesh.vertices.len()],
            _ => Vec::new(),
        })
        .collect();
    let height = form.map_or(DEFAULT_HEIGHT_M, |f| {
        f.positions.iter().map(|p| p.y).fold(0.0, f32::max)
    });
    let is_fluted = |k: usize| {
        cones
            .get(k)
            .is_some_and(|c| c.is_some_and(|s| s > FLARE_MAX_SIN))
    };
    let mut flutes: Vec<Flutes> = Vec::new();
    // Found when a piece goes around them.
    let upright = form.and_then(Form::upright);
    let (mut neck, mut head): (Option<Axis>, Option<Axis>) = (None, None);
    for layer in 0..worn.len() {
        // Where the garments under this one start, around the body.
        let reach_under = |fluted: bool| {
            let below = laid
                .iter()
                .zip(&starts)
                .enumerate()
                .filter(|(k, (l, _))| {
                    l.layer < layer
                        && (fluted || !is_fluted(*k))
                        && matches!(
                            l.place.around,
                            Around::Body | Around::LeftLeg | Around::RightLeg
                        )
                })
                .flat_map(|(_, (_, s))| s.iter().map(|p| (p.y, Vec2::new(p.x, p.z))));
            Profile::new(height, below)
        };
        let fluted_here =
            (0..laid.len()).any(|k| laid.get(k).is_some_and(|l| l.layer == layer) && is_fluted(k));
        let sleeves_under = (0..layer)
            .filter(|below| {
                laid.iter().any(|l| {
                    l.layer == *below
                        && matches!(l.place.around, Around::LeftArm | Around::RightArm)
                })
            })
            .count();
        let under = Under {
            form,
            depth: layer,
            sleeves_under,
            several: worn.len() > 1,
            worn: if layer > 0 {
                reach_under(true)
            } else {
                Profile::default()
            },
            unfluted: if layer > 0 && fluted_here {
                reach_under(false)
            } else {
                Profile::default()
            },
            flutes: &flutes,
        };
        // A tier's top is where the piece above ends: read there, the
        // garment's width is both, or neither, at a float's whim.
        let gathered_here = laid
            .iter()
            .zip(&gathers)
            .any(|(l, g)| l.layer == layer && g.is_some());
        let inside = |l: &Laid, y: f32| {
            let top = l.place.top_cm as f32 / 100.0;
            let low = l.boundary.iter().fold(l.top, |m, v| m.min(v.y));
            let hem = top - ((l.top - low) / 1000.0) as f32;
            y.min(top - RING_READ_M).max(hem + RING_READ_M)
        };
        let around_hips =
            |y: f32| around(layer, Around::LeftLeg, y) + around(layer, Around::RightLeg, y);
        // The lowest top of a leg's pieces' sides (m).
        let rim = |kind: Around| {
            let side = if kind == Around::LeftLeg { 1.0 } else { -1.0 };
            laid.iter()
                .filter(|l| l.layer == layer && l.place.around == kind && !l.layered)
                .map(|l| {
                    l.place.top_cm as f32 / 100.0 - ((l.top - side_top(l, side)) / 1000.0) as f32
                })
                .fold(f32::MAX, f32::min)
        };
        // The pieces around an arm, which share its turn, or a leg.
        let arm = |kind: Around| -> Vec<&Laid> {
            laid.iter()
                .filter(|l| l.layer == layer && l.place.around == kind)
                .collect()
        };
        // Lowest tops first: a piece hanging over others of its garment
        // (a hood over the back's shoulders, a collar over the yoke)
        // starts outside them.
        let mut order: Vec<usize> = (0..laid.len())
            .filter(|k| laid.get(*k).is_some_and(|l| l.layer == layer))
            .collect();
        order.sort_by(|a, b| {
            let top = |k: &usize| laid.get(*k).map_or(0.0, |l| l.place.top_cm);
            top(a).total_cmp(&top(b))
        });
        for k in order {
            let (Some(l), Some(cone), Some(gather)) = (laid.get(k), cones.get(k), gathers.get(k))
            else {
                continue;
            };
            let hung_over: Vec<Cover> = if l.place.around == Around::Body {
                laid.iter()
                    .zip(&starts)
                    .filter(|(o, _)| {
                        o.layer == layer
                            && o.place.around == Around::Body
                            && o.place.top_cm < l.place.top_cm - HANGS_OVER_CM
                            && !side_by_side.contains(&(l.panel, o.panel))
                    })
                    .map(|(_, s)| Cover::new(height, s))
                    .collect()
            } else {
                Vec::new()
            };
            let start = match l.place.around {
                Around::Body => wrap_body(
                    l,
                    &under,
                    &|y| {
                        let y = if gathered_here { inside(l, y) } else { y };
                        around(layer, Around::Body, y)
                    },
                    *cone,
                    *gather,
                    &hung_over,
                ),
                Around::LeftArm => wrap_arm(l, &under, 1.0, &arm(Around::LeftArm)),
                Around::RightArm => wrap_arm(l, &under, -1.0, &arm(Around::RightArm)),
                Around::LeftLeg => wrap_leg(
                    l,
                    &under,
                    1.0,
                    &arm(Around::LeftLeg),
                    rim(Around::LeftLeg),
                    &|y| around(layer, Around::LeftLeg, y),
                    &around_hips,
                ),
                Around::RightLeg => wrap_leg(
                    l,
                    &under,
                    -1.0,
                    &arm(Around::RightLeg),
                    rim(Around::RightLeg),
                    &|y| around(layer, Around::RightLeg, y),
                    &around_hips,
                ),
                Around::Neck => wrap_ring(
                    l,
                    neck.get_or_insert_with(|| Axis::neck(upright.as_ref())),
                    &arm(Around::Neck),
                    &|y| around(layer, Around::Neck, y),
                ),
                Around::Head => wrap_ring(
                    l,
                    head.get_or_insert_with(|| Axis::head(upright.as_ref())),
                    &arm(Around::Head),
                    &|y| around(layer, Around::Head, y),
                ),
                Around::Flat => lay_flat(l),
            };
            if let Some(slot) = starts.get_mut(k) {
                *slot = start;
            }
        }
        let folds: Vec<Flutes> = laid
            .iter()
            .zip(&cones)
            .filter(|(l, _)| l.layer == layer)
            .filter_map(|(l, cone)| Flutes::new(l, (*cone)?, &under))
            .collect();
        flutes.extend(folds);
    }

    // Fabrics of the cloth under details, after the cloths' own.
    let mut composite: BTreeMap<(u16, Covers), u16> = BTreeMap::new();
    let mut puff: Vec<f32> = Vec::new();
    for (l, start) in laid.iter().zip(starts) {
        let Some(panel) = project.panel(l.panel) else {
            continue;
        };
        let mesh = &l.mesh;
        let offset = scene.particles.len() as u32;
        for (track, verts) in &l.tracks {
            let verts: Vec<u32> = verts.iter().map(|v| offset + v).collect();
            if let Track::Edge(e) = track {
                edge_vertices.insert(*e, verts.clone());
            }
            track_particles.insert(*track, verts);
        }
        for (key, v) in &l.trims {
            trim_particles.insert(*key, offset + v);
        }

        puff.extend(&l.puff);
        scene.particles.extend(
            mesh.vertices
                .iter()
                .zip(start)
                .map(|(v, position)| Particle {
                    position,
                    rest: Vec2::new((v.x / 1000.0) as f32, (v.y / 1000.0) as f32),
                    pinned: false,
                }),
        );
        pieces.push(Piece {
            panel: l.panel,
            tier: tier_of(l.panel),
            particles: offset as usize..scene.particles.len(),
            indices: mesh.triangles.iter().flatten().copied().collect(),
            corners: panel
                .contour
                .iter()
                .filter_map(|e| {
                    let id = project.edge(*e)?.start;
                    let at = project.point(id)?.pos;
                    Some((
                        id,
                        Vec2::new((at.x / 1000.0) as f32, (at.y / 1000.0) as f32),
                    ))
                })
                .collect(),
            start: None,
        });
        let grain = (panel.grain_angle_deg as f32).to_radians();
        let warp = Vec2::new(grain.cos(), grain.sin());
        let layer = |worn| u16::try_from(number(l.panel, worn)).unwrap_or(0);
        let garment = layer(Worn::Flat(tier_of(l.panel)));
        // The flap of a lapel is a layer of its own, over the others.
        let fold = folds.get(&l.panel);
        let flap = layer(Worn::folded(tier_of(l.panel)));
        if let Some(fold) = fold {
            let on_line = |i: &u32| {
                let at = mesh.vertices.get(*i as usize);
                at.is_some_and(|p| fold.past(*p).abs() < fold::ON_LINE_MM)
            };
            for [a, b, c] in &mesh.triangles {
                for pair in [[a, b], [b, c], [c, a]] {
                    if pair.into_iter().all(on_line) {
                        scene.folds.push(pair.map(|i| offset + i));
                    }
                }
            }
        }
        let cloth = project
            .cloth_ref(l.panel)
            .and_then(|at| cloths.iter().position(|c| *c == at))
            .and_then(|k| u16::try_from(k).ok())
            .unwrap_or(0);
        let corners_of =
            |t: &[u32; 3]| t.map(|i| mesh.vertices.get(i as usize).copied().unwrap_or_default());
        let triangles: Vec<[DVec2; 3]> = mesh.triangles.iter().map(corners_of).collect();
        let spacing = cells.get(&l.panel).copied().unwrap_or(spacing);
        let covers = PieceCovers::of(project, l.panel, &triangles, spacing);
        // The contacts between layers need every triangle facing out of
        // the garment, whichever side of the cloth is the right one.
        let turned = seats.get(&l.panel).is_some_and(Seat::turned);
        // The stitched lines fold with the shell and lining alone.
        if let Some(base) = scene.fabrics.get(usize::from(cloth)).copied() {
            for line in &l.quilted {
                for w in line.windows(2) {
                    if let [a, b] = w {
                        scene
                            .creases
                            .push(([offset + a, offset + b], base.quilted_crease()));
                    }
                }
            }
        }
        for t in &mesh.triangles {
            let cover = covers.covers(corners_of(t));
            let fabric = if cover == Covers::default() {
                cloth
            } else {
                // A fabric of its own per cloth and covers.
                match composite.get(&(cloth, cover)) {
                    Some(k) => *k,
                    None => {
                        let base = scene.fabrics.get(usize::from(cloth)).copied();
                        let k = u16::try_from(scene.fabrics.len()).unwrap_or(cloth);
                        if let Some(base) = base {
                            scene.fabrics.push(cover.fabric(base));
                            composite.insert((cloth, cover), k);
                        }
                        k
                    }
                }
            };
            let [a, b, c] = t.map(|i| offset + i);
            let folded = fold.is_some_and(|fold| {
                let centre = corners_of(t).iter().sum::<DVec2>() / 3.0;
                fold.past(centre) > 0.0
            });
            scene.triangles.push(Triangle {
                vertices: if turned != folded {
                    [a, c, b]
                } else {
                    [a, b, c]
                },
                fabric,
                garment: if folded { flap } else { garment },
                warp,
            });
        }
    }

    // A seam side's particles, in the order it is walked: its stretches'
    // samples one after the other (a corner between two edges once).
    type Index = fn(&[f64], f64) -> Option<usize>;
    let particles_of = |s: &SeamSide, index: Index| -> Option<Vec<u32>> {
        let mut out: Vec<u32> = Vec::new();
        for span in spans(project, s)? {
            let at = samples.get(&span.track)?;
            let parts = track_particles.get(&span.track)?;
            let (i0, i1) = (index(at, span.from)?, index(at, span.to)?);
            for k in i0..=i1 {
                let v = *parts.get(k)?;
                if out.last() != Some(&v) {
                    out.push(v);
                }
            }
        }
        if s.reversed {
            out.reverse();
        }
        Some(out)
    };
    let side_particles = |s: &SeamSide| particles_of(s, sample_index);
    let mut seams = Vec::new();
    for (id, seam) in project.seams() {
        if let (Some(a), Some(b)) = (side_particles(&seam.a), side_particles(&seam.b)) {
            let first = scene.seams.len();
            scene.seams.extend(
                a.iter()
                    .zip(&b)
                    .filter(|(x, y)| x != y)
                    .map(|(x, y)| [*x, *y]),
            );
            seams.push((*id, first..scene.seams.len()));
        }
    }

    // Elastics, along their sides' particles.
    let mut elastics = Vec::new();
    for (id, e) in project.elastics() {
        if let Some(particles) = side_particles(&e.side) {
            elastics.push(id);
            scene.elastics.push(ElasticLine {
                particles,
                ratio: e.ratio as f32,
                stiffness: e.stiffness_n() as f32,
            });
        }
    }

    // Bias bindings shorter than their edge: a tie along it, side by side
    // (docs/physics.md, "Bias bindings").
    for (id, b) in project.bindings().filter(|(_, b)| b.length_pct < 100.0) {
        for particles in b.sides.iter().filter_map(side_particles) {
            elastics.push(id);
            scene.elastics.push(ElasticLine {
                particles,
                ratio: (b.length_pct / 100.0) as f32,
                stiffness: b.stiffness_n() as f32,
            });
        }
    }

    // A bone on a part of a side ends at the nearest particles.
    for (_, b) in project.bones() {
        if let Some(particles) = particles_of(&b.side, nearest_index) {
            let rest = |i: &u32| scene.particles.get(*i as usize).map(|p| p.rest);
            let particles = boned(&particles, rest, (b.end_mm / 1000.0) as f32);
            let lengths = particles.windows(2).filter_map(|w| match w {
                [a, b] => Some(rest(a)?.distance(rest(b)?)),
                _ => None,
            });
            scene.bones.push(BoneLine {
                lengths: lengths.collect(),
                particles,
                bending: b.material.bending() as f32,
                closed: false,
                kg_per_m: 0.0,
            });
        }
    }

    // A hoop goes from each piece it crosses to the next by the point they
    // are sewn at: the next one's own is left out. Open, it holds nothing.
    for (_, h) in project.hoops() {
        let Some(ring) = project.ring_of(&h.sides) else {
            continue;
        };
        let Some(sides) = ring.iter().map(side_particles).collect::<Option<Vec<_>>>() else {
            continue;
        };
        let rest = |i: &u32| scene.particles.get(*i as usize).map(|p| p.rest);
        let (mut particles, mut lengths) = (Vec::new(), Vec::new());
        for w in sides.iter().flat_map(|side| side.windows(2)) {
            let &[a, b] = w else { continue };
            let Some((pa, pb)) = rest(&a).zip(rest(&b)) else {
                continue;
            };
            particles.push(a);
            lengths.push(pa.distance(pb));
        }
        scene.bones.push(BoneLine {
            particles,
            lengths,
            bending: h.material.bending() as f32,
            closed: true,
            kg_per_m: h.material.kg_per_m() as f32,
        });
    }

    // Closures: buttoned buttons, and zippers from their bottom stop up
    // to the slider (the stop always holds, as on a real zipper).
    // Bands that lie on each other point for point are kept apart by
    // their stacks ([`stacks`]); a lone button's cloth by a patch; faced
    // fronts by the contacts between layers.
    let mut laps = laps(project);
    for (id, b) in project.buttons() {
        if let (true, Some(a), Some(h)) = (
            b.closed,
            trim_particles.get(&(*id, 0)),
            trim_particles.get(&(*id, 1)),
        ) {
            let stacked = laps.contains_key(&(b.hole.panel, b.panel));
            let faced = buttoned.iter().find(|f| f.closed_by(b));
            let length = faced.map_or(0.0, |f| f.length(project, &seats, &pieces, &scene, b));
            scene.closures.push(Closure {
                length,
                pair: [*a, *h],
                overlap: if stacked || faced.is_some() {
                    0.0
                } else {
                    BUTTON_OVERLAP_M
                },
            });
        }
    }
    for z in project.zippers().values() {
        let Some(rungs) = zipper_rungs(project, z, &side_particles) else {
            continue;
        };
        let last = rungs.len().saturating_sub(1).max(1) as f64;
        let closed = project.zipper_closed(z);
        scene.closures.extend(
            rungs
                .iter()
                .enumerate()
                .filter(|(k, _)| *k == 0 || *k as f64 / last <= closed + 1e-9)
                .flat_map(|(_, pairs)| pairs)
                .map(|pair| Closure {
                    length: 0.0,
                    pair: *pair,
                    overlap: 0.0,
                }),
        );
    }

    let fronts: Vec<Overlap> = buttoned
        .iter()
        .filter_map(|f| {
            let off = project
                .buttons()
                .values()
                .filter(|b| f.closed_by(b))
                .map(|b| f.length(project, &seats, &pieces, &scene, b))
                .fold(0.0, f32::max);
            Some(Overlap {
                fronts: *f,
                lap: laps.remove(&(f.over, f.under))?,
                off,
            })
        })
        .collect();
    for on in &fronts {
        on.lift(&pieces, &mut scene.particles);
    }
    seat_pieces(&seats, &pieces, &mut scene.particles, |_| true);
    // Straps, once what they are sewn to is in place.
    for piece in &pieces {
        let Some(strap) = straps.get(&piece.panel) else {
            continue;
        };
        // The middle of what each end is sewn to.
        let at = strap.ends.each_ref().map(|(id, _)| {
            let on: Vec<Vec3> = seams
                .iter()
                .find(|(seam, _)| seam == id)
                .and_then(|(_, range)| scene.seams.get(range.clone()))
                .unwrap_or_default()
                .iter()
                .flatten()
                .map(|v| *v as usize)
                .filter(|v| !piece.particles.contains(v))
                .filter_map(|v| scene.particles.get(v).map(|p| p.position))
                .collect();
            (!on.is_empty()).then(|| on.iter().copied().sum::<Vec3>() / on.len() as f32)
        });
        let ([Some(a), Some(b)], Some(own)) =
            (at, scene.particles.get_mut(piece.particles.clone()))
        else {
            continue;
        };
        let rest: Vec<DVec2> = own.iter().map(|p| p.rest.as_dvec2() * 1000.0).collect();
        for (p, start) in own.iter_mut().zip(strap.starts(form, [a, b], &rest)) {
            p.position = start;
        }
    }

    scene.collider = form.map(|f| f.collider.clone());
    // Pins: the cloth around each pin starts at the pin's place, keeping
    // its local shape, and stays there or goes along with the body.
    let mut pins = Vec::new();
    let rest: Vec<Vec2> = scene.particles.iter().map(|p| p.rest).collect();
    let starts: Vec<Vec3> = scene.particles.iter().map(|p| p.position).collect();
    for (id, pin) in project.pins() {
        let Some(piece) = pieces.iter().find(|p| p.panel == pin.panel) else {
            continue;
        };
        let at = (pin.at / 1000.0).as_vec2();
        let held = pinned_by(piece, &rest, at, (pin.radius_mm / 1000.0) as f32);
        let Some(&center) = held.first() else {
            continue;
        };
        let origin = scene.particles[center].position;
        let follows = form.filter(|_| pin.follows);
        let placed = pin.position.as_vec3();
        let position = follows
            .zip(base_body.as_ref())
            .and_then(|(form, base)| base.same_place(&form.positions, placed))
            .unwrap_or(placed);
        let on = follows
            .and_then(|f| f.nearest_skin(position, None))
            .map(|(on, _)| on);
        for i in &held {
            let p = &mut scene.particles[*i];
            p.position = position + (p.position - origin);
            p.pinned = true;
            scene.followers.extend(on.map(|on| Follower {
                particle: *i as u32,
                place: p.position,
                on,
            }));
        }
        pins.push(Pinned {
            id: *id,
            panel: pin.panel,
            at,
            position,
            on,
            held,
            from: starts[center],
            kept: false,
        });
    }
    // Where the pins took their hosts.
    if !pins.is_empty() {
        seat_pieces(&seats, &pieces, &mut scene.particles, |_| true);
    }
    fold::fold_over(
        &folds,
        &pieces,
        &mut scene.particles,
        |piece| Worn::folded(piece.tier).rank(),
        |_, _| true,
    );
    let edges = edge_vertices
        .into_iter()
        .map(|(e, v)| (e, v.into_iter().map(|i| i as usize).collect()))
        .collect();
    for piece in &mut pieces {
        piece.start = scene
            .particles
            .get(piece.particles.clone())
            .and_then(|p| Height::of(p.iter().map(|p| p.position.y)));
    }
    let mut drape = Drape {
        scene,
        pieces,
        pins,
        edges,
        seams,
        elastics,
        puff,
        seats,
        folds,
        fronts,
    };
    drape.scene.stacks = stacks(&laps, &drape.pieces, &Locator::new(&drape));
    Ok(drape)
}

/// A layer of a garment, from the body out: its pieces lying flat, by
/// tier, then the flaps folded over them, where the pieces under the main
/// cloth come over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Worn {
    Flat(i8),
    /// Minus the tier.
    Folded(i8),
}

impl Worn {
    fn folded(tier: i8) -> Self {
        Self::Folded(-tier)
    }

    /// How many steps a flap starts over the front it is folded on.
    fn rank(self) -> f32 {
        match self {
            Self::Flat(_) => 0.0,
            Self::Folded(over) => 1.0 + f32::from(over.max(0)),
        }
    }
}

/// Start the pieces of `seats` that are `chosen` on their hosts, where
/// the `particles` of these are.
fn seat_pieces(
    seats: &BTreeMap<PanelId, Seat>,
    pieces: &[Piece],
    particles: &mut [Particle],
    chosen: impl Fn(&Piece) -> bool,
) {
    let on: Vec<(&Seat, &Piece)> = pieces
        .iter()
        .filter(|p| chosen(p))
        .filter_map(|p| Some((seats.get(&p.panel)?, p)))
        .collect();
    if on.is_empty() {
        return;
    }
    let rest: Vec<Vec2> = particles.iter().map(|p| p.rest).collect();
    let positions: Vec<Vec3> = particles.iter().map(|p| p.position).collect();
    let locator = Locator::of(rest.clone(), pieces);
    for (seat, piece) in on {
        for (i, at) in seat::starts(seat, piece, &locator, &rest, &positions) {
            if let Some(p) = particles.get_mut(i).filter(|p| !p.pinned) {
                p.position = at;
            }
        }
    }
}

/// How each buttonhole piece lies on the piece of its buttons, by
/// (buttonhole piece, button piece): two pieces buttoned by two buttons
/// or more whose buttonholes a rigid motion of the pattern takes onto
/// their buttons.
fn laps(project: &Project) -> BTreeMap<(PanelId, PanelId), Lap> {
    let mut bands: BTreeMap<(PanelId, PanelId), Vec<(DVec2, DVec2)>> = BTreeMap::new();
    for b in project.buttons().values() {
        if b.closed && b.panel != b.hole.panel {
            bands
                .entry((b.hole.panel, b.panel))
                .or_default()
                .push((b.hole.at, b.at));
        }
    }
    bands
        .into_iter()
        .filter_map(|(k, ends)| Some((k, Lap::fit(&ends, false, LAP_TOLERANCE_MM)?)))
        .collect()
}

/// Buttoned bands, point for point (docs/physics.md, "Closures"): two
/// pieces of `laps` lie on each other where their patterns overlap once
/// each buttonhole is on its button, the buttonhole's piece over the
/// button's. Each particle there stays on its side of the other piece's
/// cloth at the same pattern point, from the neck down to the hem.
fn stacks(
    laps: &BTreeMap<(PanelId, PanelId), Lap>,
    pieces: &[Piece],
    locator: &Locator,
) -> Vec<Stack> {
    laps.iter()
        .flat_map(|((over, under), lap)| {
            [(*over, *under, true), (*under, *over, false)]
                .into_iter()
                .flat_map(|(from, to, outside)| lying(from, to, lap, outside, pieces, locator))
        })
        .collect()
}

/// The points of piece `from` that lie on piece `to`, by the `lap` that takes
/// the buttonholes' piece onto the buttons': `from` is the first when
/// `outside`.
fn lying(
    from: PanelId,
    to: PanelId,
    lap: &Lap,
    outside: bool,
    pieces: &[Piece],
    locator: &Locator,
) -> Vec<Stack> {
    let Some(piece) = pieces.iter().find(|p| p.panel == from) else {
        return Vec::new();
    };
    piece
        .particles
        .clone()
        .filter_map(|i| {
            let mm = locator.rest.get(i)?.as_dvec2() * 1000.0;
            let on = if outside { lap.apply(mm) } else { lap.undo(mm) };
            let (t, w) = locator.locate(to, (on / 1000.0).as_vec2())?;
            (w.min_element() >= -1e-4).then(|| Stack {
                particle: i as u32,
                triangle: t.map(|v| v as u32),
                bary: w.to_array(),
                outside,
            })
        })
        .collect()
}

/// Where a piece lies on another: the rigid motion of the pattern taking
/// points of the one onto points of the other (a buttonhole piece's holes
/// onto their buttons, a facing's edge onto the one it is sewn to), after
/// mirroring it (x to −x) when it lies face to face (least squares,
/// Kabsch), mm.
#[derive(Debug, Clone)]
struct Lap {
    mirrored: bool,
    rotation: DVec2,
    from: DVec2,
    to: DVec2,
}

/// The buttonholes must land within this of their buttons (mm): else the
/// pieces do not simply lie on each other (buttons on a curve, a hole
/// moved off its line) and are not stacked.
const LAP_TOLERANCE_MM: f64 = 2.0;

impl Lap {
    /// From pairs of points of the two pieces; `None` for fewer than two,
    /// or when the motion leaves one farther than `within` (mm) from its
    /// own.
    fn fit(ends: &[(DVec2, DVec2)], mirrored: bool, within: f64) -> Option<Self> {
        if ends.len() < 2 {
            return None;
        }
        let n = ends.len() as f64;
        let from = ends.iter().map(|e| e.0).sum::<DVec2>() / n;
        let to = ends.iter().map(|e| e.1).sum::<DVec2>() / n;
        let (mut c, mut s) = (0.0, 0.0);
        for (h, b) in ends {
            let (h, b) = (facing(*h - from, mirrored), *b - to);
            c += h.dot(b);
            s += h.perp_dot(b);
        }
        let rotation = DVec2::new(c, s).try_normalize()?;
        let lap = Self {
            mirrored,
            rotation,
            from,
            to,
        };
        ends.iter()
            .all(|(h, b)| lap.apply(*h).distance(*b) <= within)
            .then_some(lap)
    }

    fn apply(&self, p: DVec2) -> DVec2 {
        self.to + self.rotation.rotate(facing(p - self.from, self.mirrored))
    }

    fn undo(&self, p: DVec2) -> DVec2 {
        let back = DVec2::new(self.rotation.x, -self.rotation.y).rotate(p - self.to);
        self.from + facing(back, self.mirrored)
    }
}

/// `p`, mirrored or not.
fn facing(p: DVec2, mirrored: bool) -> DVec2 {
    if mirrored { DVec2::new(-p.x, p.y) } else { p }
}

/// Around a buttoned button that is not stacked ([`laps`]: a cuff's lone
/// button) and its buttonhole, the cloth within this distance (m) lies on
/// the other side on purpose. They do not repel there.
const BUTTON_OVERLAP_M: f32 = 0.08;

/// The buttons (end 0) and buttonholes (end 1) on `panel`, where the
/// closure holds them (mm).
fn button_ends(project: &Project, panel: PanelId) -> Vec<((ButtonId, usize), DVec2)> {
    let mut out = Vec::new();
    for (id, b) in project.buttons() {
        if b.panel == panel {
            out.push(((*id, 0), b.at));
        }
        if b.hole.panel == panel {
            out.push(((*id, 1), b.hole.at));
        }
    }
    out
}

/// Whether `p` lies inside `boundary`, outside every hole and at least
/// `margin` from all of them (mm).
fn clear_of(p: DVec2, boundary: &[DVec2], holes: &[Vec<DVec2>], margin: f64) -> bool {
    let far = |ring: &[DVec2]| {
        (0..ring.len()).all(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            r3d_geom::fit::distance_to_segment(p, a, b) >= margin
        })
    };
    r3d_geom::polygon::contains(boundary, p)
        && far(boundary)
        && holes
            .iter()
            .all(|h| !r3d_geom::polygon::contains(h, p) && far(h))
}

/// The particles of `piece` a pin at `at` (pattern, m) holds: those within
/// `radius` of it (m), the closest first, one at least. `rest` is every
/// particle's pattern position.
pub fn pinned_by(piece: &Piece, rest: &[Vec2], at: Vec2, radius: f32) -> Vec<usize> {
    let mut near: Vec<(f32, usize)> = piece
        .particles
        .clone()
        .filter_map(|i| Some((rest.get(i)?.distance(at), i)))
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.into_iter()
        .enumerate()
        .filter(|(k, (d, _))| *k == 0 || *d < radius)
        .map(|(_, (_, i))| i)
        .collect()
}

/// The pairs a zipper holds, height by height from its bottom stop. Where
/// it crosses a seam there are two: the seam's two pieces each have a
/// particle there. `None` when a piece of it is not in the drape.
fn zipper_rungs(
    project: &Project,
    z: &r3d_core::Zipper,
    particles: &impl Fn(&SeamSide) -> Option<Vec<u32>>,
) -> Option<Vec<Vec<[u32; 2]>>> {
    // A run's particles height by height.
    let heights = |run: &[SeamSide]| -> Option<Vec<Vec<u32>>> {
        let mut out: Vec<Vec<u32>> = Vec::new();
        for side in run {
            let own = particles(side)?;
            let met = match (out.last_mut(), own.first()) {
                (Some(tip), Some(first)) => {
                    if !tip.contains(first) {
                        tip.push(*first);
                    }
                    1
                }
                _ => 0,
            };
            out.extend(own.into_iter().skip(met).map(|v| vec![v]));
        }
        Some(out)
    };
    let mut rungs: Vec<Vec<[u32; 2]>> = Vec::new();
    for [a, b] in project.zipper_sections(z) {
        let section = heights(a)?.into_iter().zip(heights(b)?).map(|(a, b)| {
            // Facing each other, or both to the one there is.
            let of = |side: &[u32], k: usize| side.get(k).or(side.last()).copied();
            (0..a.len().max(b.len()))
                .filter_map(|k| Some([of(&a, k)?, of(&b, k)?]))
                .filter(|[x, y]| x != y)
                .collect::<Vec<_>>()
        });
        for (k, pairs) in section.enumerate() {
            match rungs.last_mut() {
                // The seams it starts at are where the one below ends.
                Some(tip) if k == 0 => tip.extend(pairs),
                _ => rungs.push(pairs),
            }
        }
    }
    rungs.retain(|pairs| !pairs.is_empty());
    Some(rungs)
}

/// Build the scene for the project as it is, at the default spacing.
pub fn prepare(project: &Project, form: Option<&Form>) -> Result<Drape, CommandError> {
    build(project, form, DEFAULT_SPACING_MM)
}

/// Where pattern points lie in a drape: for a point of a panel (pattern
/// coordinates, m), the triangle of its piece that contains it, or the
/// nearest one outside, and its barycentric weights there. A drape's 3D
/// position of the point is then the weighted sum of the corners.
#[derive(Debug)]
pub struct Locator<'a> {
    rest: Vec<Vec2>,
    pieces: Vec<(&'a Piece, PieceGrid)>,
}

/// A piece's triangles (global particle indices), binned by their pattern
/// bounding box so a point inside the shape only tests a few.
#[derive(Debug)]
struct PieceGrid {
    corners: Vec<[usize; 3]>,
    grid: HashMap<[i32; 2], Vec<usize>>,
}

fn cell(p: Vec2) -> [i32; 2] {
    (p / CARRY_CELL_M).floor().as_ivec2().to_array()
}

impl<'a> Locator<'a> {
    pub fn new(drape: &'a Drape) -> Self {
        let rest = drape.scene.particles.iter().map(|p| p.rest).collect();
        Self::of(rest, &drape.pieces)
    }

    /// Of `pieces`, whose particles are at `rest` on the pattern (m).
    fn of(rest: Vec<Vec2>, pieces: &'a [Piece]) -> Self {
        let pieces = pieces
            .iter()
            .map(|piece| {
                let corners: Vec<[usize; 3]> = piece
                    .indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| piece.particles.start + i as usize))
                    .collect();
                let mut grid: HashMap<[i32; 2], Vec<usize>> = HashMap::new();
                for (k, t) in corners.iter().enumerate() {
                    let pts: Vec<Vec2> = t.iter().filter_map(|i| rest.get(*i).copied()).collect();
                    let lo = pts.iter().fold(Vec2::MAX, |a, b| a.min(*b));
                    let hi = pts.iter().fold(Vec2::MIN, |a, b| a.max(*b));
                    let (a, b) = (cell(lo), cell(hi));
                    for x in a[0]..=b[0] {
                        for y in a[1]..=b[1] {
                            grid.entry([x, y]).or_default().push(k);
                        }
                    }
                }
                (piece, PieceGrid { corners, grid })
            })
            .collect();
        Self { rest, pieces }
    }

    /// The triangle of `panel`'s piece holding pattern point `p` (m), and
    /// the point's weights in it; `None` if the panel is not simulated.
    pub fn locate(&self, panel: PanelId, p: Vec2) -> Option<([usize; 3], Vec3)> {
        let (_, g) = self.pieces.iter().find(|(piece, _)| piece.panel == panel)?;
        let weights = |t: &[usize; 3]| {
            let [a, b, c] = t.map(|k| self.rest.get(k).copied());
            barycentric(p, a?, b?, c?)
        };
        // The triangle whose smallest weight is largest: the one containing
        // the point, or the closest one outside.
        let best_of = |candidates: &mut dyn Iterator<Item = &[usize; 3]>| {
            candidates
                .filter_map(|t| Some((*t, weights(t)?)))
                .max_by(|x, y| x.1.min_element().total_cmp(&y.1.min_element()))
        };
        let near = g.grid.get(&cell(p)).map(Vec::as_slice).unwrap_or_default();
        best_of(&mut near.iter().filter_map(|k| g.corners.get(*k)))
            .filter(|(_, w)| w.min_element() >= -1e-4)
            .or_else(|| best_of(&mut g.corners.iter()))
    }

    /// Where pattern point `p` of `panel` is in 3D, for the drape's
    /// particle `positions`.
    pub fn position(&self, panel: PanelId, p: Vec2, positions: &[Vec3]) -> Option<Vec3> {
        let (t, w) = self.locate(panel, p)?;
        let [a, b, c] = t.map(|k| positions.get(k).copied());
        Some(a? * w.x + b? * w.y + c? * w.z)
    }
}

/// The cloth's normal at each particle (out of the garment), from its
/// triangles at `positions`.
fn vertex_normals(drape: &Drape, positions: &[Vec3]) -> Vec<Vec3> {
    let mut normals = vec![Vec3::ZERO; positions.len()];
    for piece in &drape.pieces {
        for t in piece.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| piece.particles.start + i as usize);
            if let (Some(pa), Some(pb), Some(pc)) =
                (positions.get(a), positions.get(b), positions.get(c))
            {
                let n = (*pb - *pa).cross(*pc - *pa);
                for i in [a, b, c] {
                    if let Some(slot) = normals.get_mut(i) {
                        *slot += n;
                    }
                }
            }
        }
    }
    for n in &mut normals {
        *n = n.normalize_or(Vec3::Y);
    }
    normals
}

/// Internal lines are sampled this often along the pattern (mm).
const LINE_STEP_MM: f64 = 10.0;

/// A line on the draped cloth: points with the cloth's normal there.
pub type ClothLine = Vec<(Vec3, Vec3)>;

/// A topstitch on the draped cloth: each stitch's two ends (with the
/// cloth's normal), the thread's colour (`0xRRGGBB`) and width (m).
pub type ClothStitches = (Vec<[(Vec3, Vec3); 2]>, u32, f32);

/// The cloth as drawn at one frame: quilted parts puffed, with the
/// cloth's normal at each particle.
#[derive(Debug)]
pub struct ClothAt {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
}

impl ClothAt {
    /// `drape`'s cloth with its particles at `positions`.
    pub fn new(drape: &Drape, positions: &[Vec3]) -> Self {
        let positions = drape.puffed(positions);
        let normals = vertex_normals(drape, &positions);
        Self { positions, normals }
    }

    fn normal(&self, i: usize) -> Vec3 {
        self.normals.get(i).copied().unwrap_or(Vec3::Y)
    }

    /// The point at `anchor`, with the cloth's normal there.
    fn at(&self, (t, w): &Anchor) -> Option<(Vec3, Vec3)> {
        let [a, b, c] = t.map(|k| self.positions.get(k).copied());
        let at = a? * w.x + b? * w.y + c? * w.z;
        let [na, nb, nc] = t.map(|k| self.normal(k));
        Some((at, (na * w.x + nb * w.y + nc * w.z).normalize_or(Vec3::Y)))
    }

    /// How far the curved surface photos draw stands off the flat triangle
    /// at `anchor`, along the cloth's normal `n` there (m; Phong
    /// tessellation, Boubekeur and Alexa 2008, as
    /// `r3d_render::photo` does it).
    fn swell(&self, (t, w): &Anchor, (at, n): (Vec3, Vec3)) -> f32 {
        const SHAPE: f32 = 0.75;
        t.iter()
            .zip(w.to_array())
            .filter_map(|(k, w)| {
                let normal = self.normal(*k);
                let off = (at - *self.positions.get(*k)?).dot(normal);
                Some(-SHAPE * w * off * normal.dot(n))
            })
            .sum()
    }

    fn line(&self, anchors: &[Anchor]) -> ClothLine {
        anchors.iter().filter_map(|a| self.at(a)).collect()
    }

    /// A contour edge of a simulated panel of `drape`.
    pub fn edge(&self, drape: &Drape, edge: EdgeId) -> Option<ClothLine> {
        let particles = drape.edges.get(&edge)?;
        Some(
            particles
                .iter()
                .filter_map(|i| Some((*self.positions.get(*i)?, self.normal(*i))))
                .collect(),
        )
    }
}

/// A pattern point on a drape: the triangle holding it (particles) and
/// its weights there.
type Anchor = ([usize; 3], Vec3);

/// The pattern's style lines, buttons, zippers and stitches where they lie
/// on a drape's cloth, found once for a drape and a document and then
/// placed on the cloth at every frame ([`ClothAt`]): the thousands of
/// stitches of a quilted piece are not looked up again each frame.
#[derive(Debug, Default)]
pub struct ClothMarks {
    /// Each mark with the panel it lies on.
    lines: Vec<(PanelId, Vec<Anchor>)>,
    /// Each button and its radius (m).
    buttons: Vec<(PanelId, Anchor, f32)>,
    /// Each zipper's closed part, over the pieces it runs on.
    zippers: Vec<(Vec<PanelId>, Vec<Anchor>)>,
    /// Each topstitch's or quilting's stitches, its thread's colour
    /// (`0xRRGGBB`) and width (m).
    stitches: Vec<(PanelId, Vec<[Anchor; 2]>, u32, f32)>,
    bands: band::Bands,
}

impl ClothMarks {
    /// The marks of `project` on `drape`.
    pub fn new(drape: &Drape, project: &Project) -> Self {
        let project = project.as_shown();
        let locator = Locator::new(drape);
        let anchor = |panel: PanelId, p: DVec2| locator.locate(panel, (p / 1000.0).as_vec2());
        // A boned line shows as its channel's stitches.
        let boned: Vec<_> = project.boned_lines().collect();
        let lines = project
            .internal_lines()
            .iter()
            .filter(|(id, _)| !boned.contains(id))
            .filter_map(|(id, line)| {
                let polyline = project.internal_line_polyline(*id)?;
                let mut points = Vec::new();
                for (a, b) in polyline.iter().zip(polyline.iter().skip(1)) {
                    let steps = ((a.distance(*b) / LINE_STEP_MM).ceil() as usize).max(1);
                    points.extend((0..steps).map(|k| a.lerp(*b, k as f64 / steps as f64)));
                }
                points.extend(polyline.last());
                let on: Vec<Anchor> = points
                    .iter()
                    .filter_map(|p| anchor(line.panel, *p))
                    .collect();
                (on.len() > 1).then_some((line.panel, on))
            })
            .collect();
        // A buttoned button sits where it is sewn; so does an unbuttoned
        // one (its buttonhole is not drawn in 3D).
        let buttons = project
            .buttons()
            .values()
            .filter_map(|b| {
                let at = anchor(b.panel, b.at)?;
                Some((b.panel, at, (b.diameter_mm / 2000.0) as f32))
            })
            .collect();
        // A zipper's closed stretch, along its first side (both sides
        // meet there).
        let zippers = project
            .zippers()
            .values()
            .filter_map(|z| {
                let run: Vec<(PanelId, Vec<DVec2>)> =
                    z.a.iter()
                        .map(|s| Some((project.side_panel(s)?, project.side_polyline(s)?)))
                        .collect::<Option<_>>()?;
                let length = |line: &[DVec2]| r3d_core::seam::polyline_length(line);
                let total: f64 = run.iter().map(|(_, line)| length(line)).sum();
                let mut left = total * project.zipper_closed(z);
                let (mut on, mut line) = (Vec::new(), Vec::new());
                for (panel, side) in &run {
                    let closed = left.min(length(side));
                    if closed <= 0.0 {
                        break;
                    }
                    left -= closed;
                    let steps = ((closed / LINE_STEP_MM).ceil() as usize).max(1);
                    // Across a seam it goes on from the point it is at.
                    let first = usize::from(!line.is_empty());
                    let along = (first..=steps).map(|k| closed * k as f64 / steps as f64);
                    line.extend(
                        r3d_core::seam::points_along(side, along)
                            .into_iter()
                            .filter_map(|p| anchor(*panel, p)),
                    );
                    on.push(*panel);
                }
                (line.len() > 1).then_some((on, line))
            })
            .collect();
        let stitched = |panel: PanelId, rows: &[Vec<DVec2>], stitch_mm: f64, rgb: u32, width| {
            let dashes: Vec<[Anchor; 2]> = rows
                .iter()
                .flat_map(|row| r3d_core::seam::stitches(row, stitch_mm))
                .filter_map(|[a, b]| Some([anchor(panel, a)?, anchor(panel, b)?]))
                .collect();
            (!dashes.is_empty()).then_some((panel, dashes, rgb, width))
        };
        let rows = project.sewn_rows().filter_map(|t| {
            let panel = project.side_panel(&t.side)?;
            let rows = project.topstitch_rows(&t);
            let width = (t.thread.width_mm() / 1000.0) as f32;
            stitched(panel, &rows, t.stitch_mm, project.thread_rgb(&t), width)
        });
        let quiltings = project.quiltings().filter_map(|(_, q)| {
            let rows = project.quilting_lines(q);
            let width = (r3d_core::Thread::Normal.width_mm() / 1000.0) as f32;
            stitched(q.panel, &rows, q.stitch_mm, project.quilting_rgb(q), width)
        });
        let bindings = project.bindings().flat_map(|(_, b)| {
            let width = (r3d_core::Thread::Normal.width_mm() / 1000.0) as f32;
            let rgb = project.binding_thread_rgb(b);
            project
                .binding_stitches(b)
                .into_iter()
                .filter_map(move |(panel, row)| {
                    stitched(panel, &[row], BINDING_STITCH_MM, rgb, width)
                })
                .collect::<Vec<_>>()
        });
        let stitches = rows.chain(quiltings).chain(bindings).collect();
        let bands = band::Bands::located(&locator, &project);
        Self {
            lines,
            buttons,
            zippers,
            stitches,
            bands,
        }
    }

    /// Only the marks on the panels `keep` accepts (the garments shown in
    /// the app's 3D view, spec 60).
    pub fn retain(&mut self, keep: impl Fn(PanelId) -> bool) {
        self.lines.retain(|(panel, _)| keep(*panel));
        self.buttons.retain(|(panel, _, _)| keep(*panel));
        self.zippers
            .retain(|(panels, _)| panels.iter().all(|p| keep(*p)));
        self.stitches.retain(|(panel, ..)| keep(*panel));
        self.bands.retain(keep);
    }

    /// The bias bindings on `cloth`, piece by piece.
    pub fn bands(&self, cloth: &ClothAt) -> Vec<band::Band> {
        self.bands.on(cloth)
    }

    /// Every internal line of the simulated panels on `cloth`.
    pub fn internal_lines(&self, cloth: &ClothAt) -> Vec<ClothLine> {
        self.lines.iter().map(|(_, l)| cloth.line(l)).collect()
    }

    /// The buttons on `cloth`: centre, the cloth's normal and radius (m).
    pub fn buttons(&self, cloth: &ClothAt) -> Vec<(Vec3, Vec3, f32)> {
        self.buttons
            .iter()
            .filter_map(|(_, a, r)| {
                let (at, n) = cloth.at(a)?;
                Some((at, n, *r))
            })
            .collect()
    }

    /// The zippers' closed stretches on `cloth`.
    pub fn zippers(&self, cloth: &ClothAt) -> Vec<ClothLine> {
        self.zippers.iter().map(|(_, z)| cloth.line(z)).collect()
    }

    /// Every topstitch and quilting on `cloth`, stitch by stitch.
    pub fn stitches(&self, cloth: &ClothAt) -> Vec<ClothStitches> {
        self.stitches
            .iter()
            .map(|(_, dashes, rgb, width)| {
                let on = dashes
                    .iter()
                    .filter_map(|[a, b]| Some([cloth.at(a)?, cloth.at(b)?]))
                    .collect();
                (on, *rgb, *width)
            })
            .collect()
    }
}

/// Start `new` where `old` is now (`positions`): each particle takes the
/// position of the same pattern point in the old drape, interpolated in
/// the old triangle that contains it, or extrapolated from the nearest one
/// when the panel grew. Particles of new panels, and pinned ones, keep
/// their own start. This is how pattern edits reach a running simulation
/// without a jump (architecture §7.8). A piece only moved on the board
/// (every corner by the same displacement) is looked up where it was:
/// where it lies on the board does not change the drape.
pub fn carry_over(old: &Drape, positions: &[Vec3], new: &mut Drape) {
    let locator = Locator::new(old);
    let moved = |piece: &Piece| {
        let before = old.pieces.iter().find(|o| o.panel == piece.panel);
        before
            .and_then(|o| moved_by(&o.corners, &piece.corners))
            .unwrap_or(Vec2::ZERO)
    };
    for piece in &new.pieces {
        let moved = moved(piece);
        for i in piece.particles.clone() {
            let Some(p) = new.scene.particles.get_mut(i) else {
                continue;
            };
            if p.pinned {
                continue;
            }
            if let Some(at) = locator.position(piece.panel, p.rest - moved, positions) {
                p.position = at;
            }
        }
        // The pins hold on, or come to the cloth where it hangs.
        for pin in new.pins.iter_mut().filter(|p| p.panel == piece.panel) {
            pin.kept = old
                .pins
                .iter()
                .any(|o| o.id == pin.id && o.position == pin.position);
            if let Some(at) = locator.position(piece.panel, pin.at - moved, positions) {
                pin.from = at;
            }
        }
    }
    // A piece just sewn on, or put under or over another, goes to its
    // place on the cloth as it hangs: left on the wrong side of it, it
    // would stay there.
    let host = |d: &Drape, id: PanelId| d.seats.get(&id).map(|s| s.host);
    let new_place = |piece: &Piece| {
        let before = old.pieces.iter().find(|o| o.panel == piece.panel);
        before.is_none_or(|o| o.tier != piece.tier)
            || host(old, piece.panel) != new.seats.get(&piece.panel).map(|s| s.host)
    };
    // A flap turned back, then those folded over now.
    let particles = &mut new.scene.particles;
    let folds = &new.folds;
    fold::unfold(&old.folds, &new.pieces, particles, |piece| {
        !folds.contains_key(&piece.panel)
    });
    // What comes between two buttoned fronts needs room there.
    let had = |on: &Overlap| old.fronts.iter().any(|o| o.fronts == on.fronts);
    let between = |on: &Overlap| {
        let Fronts { under, over } = on.fronts;
        new.pieces.iter().filter(|p| new_place(p)).any(|p| {
            let host = new.seats.get(&p.panel).map(|s| s.host);
            (host == Some(over) && p.tier < 0) || (host == Some(under) && p.tier > 0)
        })
    };
    let making_room: Vec<&Overlap> = new
        .fronts
        .iter()
        .filter(|on| !had(on) || between(on))
        .collect();
    for on in &making_room {
        on.lift(&new.pieces, particles);
    }
    let lifted = |piece: &Piece| {
        let host = new.seats.get(&piece.panel).map(|s| s.host);
        making_room.iter().any(|on| host == Some(on.fronts.over))
    };
    seat_pieces(&new.seats, &new.pieces, particles, |piece| {
        new_place(piece) || lifted(piece)
    });
    fold::fold_over(
        folds,
        &new.pieces,
        particles,
        |piece| Worn::folded(piece.tier).rank(),
        |piece, fold| new_place(piece) || fold.newly(&old.folds, piece, moved(piece)),
    );
}

/// The displacement every corner of a piece shares from `old` to `new`
/// (the same corners, all moved alike), if any.
fn moved_by(old: &BTreeMap<PointId, Vec2>, new: &BTreeMap<PointId, Vec2>) -> Option<Vec2> {
    /// How far apart two corners' moves may be and still be one (m).
    const SAME_M: f32 = 1e-5;
    if old.len() != new.len() || old.is_empty() {
        return None;
    }
    let mut by = None;
    for (id, to) in new {
        let d = *to - *old.get(id)?;
        match by {
            None => by = Some(d),
            Some(b) if (d - b).length() > SAME_M => return None,
            Some(_) => {}
        }
    }
    by
}

/// Bin size of the carry-over grid on the pattern (m).
const CARRY_CELL_M: f32 = 0.02;

/// Barycentric weights of `p` in triangle `abc` (2D); `None` if it is flat.
fn barycentric(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> Option<Vec3> {
    let (v0, v1, v2) = (b - a, c - a, p - a);
    let det = v0.perp_dot(v1);
    if det.abs() < 1e-12 {
        return None;
    }
    let v = v2.perp_dot(v1) / det;
    let w = v0.perp_dot(v2) / det;
    Some(Vec3::new(1.0 - v - w, v, w))
}

/// A headless drape as it goes on, for a front-end to show.
#[derive(Debug, Clone, Copy)]
pub enum Draping<'a> {
    /// It starts, made from the document with this [`fingerprint`].
    Start {
        drape: &'a Drape,
        fingerprint: u64,
        /// The avatar's motion, if it moves.
        animation: Option<&'a Animation>,
    },
    /// The cloth, one position per particle, at `time` (s).
    Frame { positions: &'a [Vec3], time: f32 },
    /// Finished, or stopped before.
    End,
}

/// What a headless drape produced.
#[derive(Debug, Clone)]
pub struct Simulated {
    pub drape: Drape,
    pub form: Option<Form>,
    pub positions: Vec<Vec3>,
    pub frames: u32,
    pub ms_per_frame: f64,
    pub stats: StepStats,
    /// How far a point of the cloth strayed over the last second (m), the
    /// most restless one; `None` when less was simulated.
    pub strayed: Option<f32>,
    /// The avatar's motion, if it moved.
    pub animation: Option<Animation>,
}

impl Simulated {
    /// Whether the cloth has come to rest: over the last second every
    /// point stayed within [`SETTLED_M`]. Not read from the speed of one
    /// frame: a few points held between thick layers (a collar on its
    /// lapels and yoke) tremble for good, by millimetres, on cloth at rest.
    pub fn settled(&self) -> bool {
        self.strayed.is_some_and(|m| m < SETTLED_M)
    }
}

/// Cloth whose points all stay within this distance for a second is at
/// rest (m).
const SETTLED_M: f32 = 0.015;
/// The frames of that second.
const SETTLED_FRAMES: u32 = 60;

/// The box each point of the cloth moves in.
struct Extents(Vec<(Vec3, Vec3)>);

impl Extents {
    fn new(positions: &[Vec3]) -> Self {
        Self(positions.iter().map(|p| (*p, *p)).collect())
    }

    fn add(&mut self, positions: &[Vec3]) {
        for ((lo, hi), p) in self.0.iter_mut().zip(positions) {
            *lo = lo.min(*p);
            *hi = hi.max(*p);
        }
    }

    /// The diagonal of the largest box.
    fn largest(&self) -> f32 {
        self.0
            .iter()
            .map(|(lo, hi)| lo.distance(*hi))
            .fold(0.0, f32::max)
    }
}

/// The particles of a side (in order along it) that a bone stopping `end`
/// short of both its ends holds: those of every stretch it covers half
/// of.
fn boned(particles: &[u32], rest: impl Fn(&u32) -> Option<Vec2>, end: f32) -> Vec<u32> {
    let free = |ends: &mut dyn Iterator<Item = &[u32]>| {
        let mut gone = 0.0;
        ends.take_while(|w| {
            let l = match w {
                [a, b] => rest(a).zip(rest(b)).map_or(0.0, |(a, b)| a.distance(b)),
                _ => 0.0,
            };
            gone += l;
            gone - l / 2.0 < end
        })
        .count()
    };
    let low = free(&mut particles.windows(2));
    let high = particles.len() - free(&mut particles.windows(2).rev());
    particles.get(low..high).unwrap_or_default().to_vec()
}

/// A piece has fallen when its top and its middle are both this much lower
/// than where it started (m): a garment that settles, or a hood that drops
/// on the back, moves less.
const FALLEN_M: f32 = 0.3;

/// The pieces that fell off the body, the cloth at `positions`; none
/// while a captured motion plays, which may sit or lie the body down.
pub fn fallen(drape: &Drape, positions: &[Vec3], animation: Option<&Animation>) -> Vec<PanelId> {
    if animation.is_some_and(|a| matches!(a.motion, Motion::Captured(_))) {
        return Vec::new();
    }
    drape
        .pieces
        .iter()
        .filter(|piece| {
            let now = positions
                .get(piece.particles.clone())
                .and_then(|p| Height::of(p.iter().map(|p| p.y)));
            piece.start.zip(now).is_some_and(|(start, now)| {
                start.top - now.top > FALLEN_M && start.mean - now.mean > FALLEN_M
            })
        })
        .map(|piece| piece.panel)
        .collect()
}

/// Simulate `frames` frames of 1/60 s from the starting positions, on the
/// CPU backend: deterministic, so a cached drape can be reproduced. With a
/// `motion`, the avatar starts moving after [`MOTION_START_S`].
pub fn simulate(
    project: &Project,
    frames: u32,
    motion: Option<Motion>,
    progress: &Progress,
) -> Result<Simulated, CommandError> {
    let form = Form::of_project(project)?;
    let mut drape = prepare(project, form.as_ref())?;
    if drape.pieces.is_empty() {
        return Err(CommandError::NothingToSimulate);
    }
    drape.check_pins(project, form.as_ref().map(Form::surface), None)?;
    let animation = motion
        .filter(|_| form.is_some())
        .map(|m| Animation::starting(m, 0.0));
    if let (Some(f), Some(a)) = (&form, &animation) {
        drape.scene.motion = f.body_motion(a);
    }
    let mut solver = CpuSolver::new(drape.scene.clone());
    if let Some(watch) = progress.watch() {
        watch(Draping::Start {
            drape: &drape,
            fingerprint: fingerprint(project)?,
            animation: animation.as_ref(),
        });
    }
    let start = Instant::now();
    let failed = |e| drape.step_failed(project, &e);
    let stepped = step_frames(&mut solver, frames, &failed, progress);
    if let Some(watch) = progress.watch() {
        watch(Draping::End);
    }
    let strayed = stepped?;
    let ms_per_frame = start.elapsed().as_secs_f64() * 1000.0 / f64::from(frames.max(1));
    Ok(Simulated {
        positions: solver.positions().to_vec(),
        stats: solver.stats(),
        drape,
        form,
        frames,
        ms_per_frame,
        strayed,
        animation,
    })
}

/// Step `frames` frames, telling `progress`, until it asks to stop.
/// Returns how far the cloth strayed over the last second
/// ([`Simulated::strayed`]).
fn step_frames(
    solver: &mut CpuSolver,
    frames: u32,
    failed: &dyn Fn(StepError) -> CommandError,
    progress: &Progress,
) -> Result<Option<f32>, CommandError> {
    let last_second = frames.checked_sub(SETTLED_FRAMES);
    let mut extents = None;
    for frame in 1..=frames {
        progress.check()?;
        if last_second == Some(frame - 1) {
            extents = Some(Extents::new(solver.positions()));
        }
        solver.step(1.0 / 60.0).map_err(failed)?;
        if let Some(extents) = &mut extents {
            extents.add(solver.positions());
        }
        if let Some(watch) = progress.watch() {
            watch(Draping::Frame {
                positions: solver.positions(),
                time: frame as f32 / 60.0,
            });
        }
        if frame % PROGRESS_FRAMES == 0 || frame == frames {
            progress.report(&Status {
                task: "simulate.frames",
                done: frame,
                total: frames,
                item: String::new(),
            });
        }
    }
    Ok(extents.map(|e| e.largest()))
}

/// How often a headless drape reports its progress (frames).
const PROGRESS_FRAMES: u32 = 10;

/// Where the last headless drape is cached, relative to the project folder.
pub const CACHE_FILE: &str = ".r3d-cache/drape.bin";
const CACHE_MAGIC: &[u8; 8] = b"R3DDRP03";
/// The cache's motion tag for a captured motion (after the built-in ones).
const CAPTURED_TAG: u32 = Motion::BUILT_IN.len() as u32 + 1;

/// Fingerprint of everything a drape depends on: the document (schema
/// JSON) without what only changes its looks
/// ([`Project::draped_as`]), the mesh spacing and the solver's substeps. FNV-1a, stable
/// across runs and platforms.
pub fn fingerprint(project: &Project) -> Result<u64, CommandError> {
    let json = r3d_core::file::to_json(&project.draped_as())
        .map_err(|e| CommandError::internal(e.to_string()))?;
    let tail = [
        DEFAULT_SPACING_MM.to_le_bytes(),
        u64::from(SUBSTEPS).to_le_bytes(),
    ];
    Ok(fnv(json.as_bytes().iter().chain(tail.iter().flatten())))
}

fn fnv<'a>(bytes: impl Iterator<Item = &'a u8>) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        hash = (hash ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// The motion captured in the BVH file at `path` (its name), read from
/// `bytes`.
pub fn captured_motion(path: &str, bytes: &[u8]) -> Result<Motion, CommandError> {
    let motion = CapturedMotion::from_bvh(path, &String::from_utf8_lossy(bytes))?;
    Ok(Motion::Captured(Arc::new(motion)))
}

/// A cached drape: where the cloth was at `time`, and how the avatar
/// moved, if it did.
#[derive(Debug, Clone, PartialEq)]
pub struct Cached {
    pub positions: Vec<Vec3>,
    pub animation: Option<Animation>,
    /// Simulated time at the end (s).
    pub time: f32,
}

/// Encode a drape for [`CACHE_FILE`]: the fingerprint, the time, the
/// motion (0 for none, a built-in one's index in [`Motion::BUILT_IN`]
/// plus one, or a captured one's file, relative to the project folder,
/// and a hash of its bytes: `motion_file`; it started at
/// [`MOTION_START_S`]), the positions.
pub fn encode_cache(
    fingerprint: u64,
    out: &Simulated,
    motion_file: Option<(&str, &[u8])>,
) -> Vec<u8> {
    let positions = &out.positions;
    let mut bytes = Vec::with_capacity(64 + positions.len() * 12);
    bytes.extend_from_slice(CACHE_MAGIC);
    bytes.extend_from_slice(&fingerprint.to_le_bytes());
    bytes.extend_from_slice(&(out.frames as f32 / 60.0).to_le_bytes());
    let motion = out.animation.as_ref().map(|a| &a.motion);
    match (motion, motion_file) {
        (Some(Motion::Captured(_)), Some((path, file))) => {
            bytes.extend_from_slice(&CAPTURED_TAG.to_le_bytes());
            bytes.extend_from_slice(&(path.len() as u32).to_le_bytes());
            bytes.extend_from_slice(path.as_bytes());
            bytes.extend_from_slice(&fnv(file.iter()).to_le_bytes());
        }
        (m, _) => {
            let tag = m
                .and_then(|m| Motion::BUILT_IN.iter().position(|b| b == m))
                .map_or(0, |i| i as u32 + 1);
            bytes.extend_from_slice(&tag.to_le_bytes());
        }
    }
    for p in positions {
        for c in p.to_array() {
            bytes.extend_from_slice(&c.to_le_bytes());
        }
    }
    bytes
}

/// Reads a cache front to back.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
}

/// The cached drape in the project folder `dir`, if it was made from this
/// exact document (and motion file); `None` otherwise (stale, missing or
/// damaged cache: it is only a cache).
pub fn load_cache(dir: &Path, project: &Project, particles: usize) -> Option<Cached> {
    let bytes = crate::workspace::read_inside(dir, CACHE_FILE).ok()?;
    let mut r = Reader(&bytes);
    if r.take(8)? != CACHE_MAGIC || r.take(8)? != fingerprint(project).ok()?.to_le_bytes() {
        return None;
    }
    let time = f32::from_le_bytes(r.take(4)?.try_into().ok()?);
    let motion = match r.u32()? {
        0 => None,
        CAPTURED_TAG => {
            let len = r.u32()? as usize;
            let path = std::str::from_utf8(r.take(len)?).ok()?;
            let hash = r.take(8)?;
            let file = crate::workspace::read_inside(dir, path).ok()?;
            if fnv(file.iter()).to_le_bytes() != hash {
                return None;
            }
            Some(captured_motion(path, &file).ok()?)
        }
        i => Some(Motion::BUILT_IN.get(i as usize - 1)?.clone()),
    };
    if r.0.len() != particles * 12 {
        return None;
    }
    let positions = r
        .0
        .as_chunks::<12>()
        .0
        .iter()
        .map(|c| {
            let (xyz, _) = c.as_chunks::<4>();
            let [x, y, z] = [0, 1, 2].map(|i| xyz.get(i).map_or(0.0, |b| f32::from_le_bytes(*b)));
            Vec3::new(x, y, z)
        })
        .collect();
    Some(Cached {
        positions,
        animation: motion.map(|m| Animation::starting(m, 0.0)),
        time,
    })
}

/// The garment as it was last draped headless (renders, exports, fit):
/// the cached drape if it was made from this exact document, otherwise
/// where the simulation starts.
#[derive(Debug, Clone)]
pub struct Latest {
    pub drape: Drape,
    pub form: Option<Form>,
    /// One per particle of `drape`.
    pub positions: Vec<Vec3>,
    /// The avatar's surface at that moment (posed if it moved).
    pub body: Option<Vec<Vec3>>,
    /// The avatar's motion and the simulated time (s) at that moment.
    pub animation: Option<Animation>,
    pub time: f32,
    /// From the cache (`true`) or the starting positions.
    pub simulated: bool,
}

impl Latest {
    /// The latest drape of `project`, whose folder is `dir`.
    pub fn load(dir: &Path, project: &Project) -> Result<Self, CommandError> {
        let form = Form::of_project(project)?;
        let drape = prepare(project, form.as_ref())?;
        let start: Vec<Vec3> = drape.scene.particles.iter().map(|p| p.position).collect();
        let cached = load_cache(dir, project, start.len());
        let body = form.as_ref().map(|f| match &cached {
            Some(c) => f.posed(c.animation.as_ref(), c.time),
            None => f.positions.clone(),
        });
        let simulated = cached.is_some();
        let (animation, time) = cached
            .as_ref()
            .map_or((None, 0.0), |c| (c.animation.clone(), c.time));
        Ok(Self {
            positions: cached.map_or(start, |c| c.positions),
            drape,
            form,
            body,
            animation,
            time,
            simulated,
        })
    }

    /// `simulated` or `start`, for results.
    pub fn state(&self) -> &'static str {
        if self.simulated { "simulated" } else { "start" }
    }
}

/// Where the points of each piece [`scene3d`] makes, and then of each of
/// the project's bindings and trims (`marks`), are with the cloth at
/// `positions`.
pub(crate) fn cloth_positions(
    drape: &Drape,
    marks: &ClothMarks,
    positions: &[Vec3],
) -> Vec<Vec<[f32; 3]>> {
    let cloth = ClothAt::new(drape, positions);
    let array = |at: &[Vec3]| at.iter().map(|p| p.to_array()).collect();
    drape
        .pieces
        .iter()
        .filter_map(|piece| cloth.positions.get(piece.particles.clone()))
        .map(array)
        .chain(marks.bands(&cloth).iter().map(|b| array(&b.positions)))
        .chain(
            trims(marks, &cloth)
                .iter()
                .map(|(.., t)| array(&t.positions)),
        )
        .collect()
}

/// Moves `positions` from above a floor at `floor` (m) to above one at 0.
pub(crate) fn above(floor: f32, positions: &mut [[f32; 3]]) {
    for p in positions {
        p[1] -= floor;
    }
}

/// A binding's meshes in exports, and the trims' (English default; i18n:
/// docs/architecture.md §7.7).
const BAND_NAME: &str = "Binding";
const BUTTONS_NAME: &str = "Buttons";
const ZIPPERS_NAME: &str = "Zippers";
const STITCHES_NAME: &str = "Stitches";

/// The trims of `marks` on `cloth`: for each kind and colour, its name,
/// its colour (`0xRRGGBB`) and its triangles.
fn trims(marks: &ClothMarks, cloth: &ClothAt) -> Vec<(&'static str, u32, Trim)> {
    let (mut buttons, mut zippers) = (Trim::default(), Trim::default());
    for b in marks.buttons(cloth) {
        buttons.add_button(b);
    }
    for z in marks.zippers(cloth) {
        zippers.add_zipper(&z);
    }
    let mut threads: BTreeMap<u32, Trim> = BTreeMap::new();
    for (stitches, rgb, width) in marks.stitches(cloth) {
        let thread = threads.entry(rgb).or_default();
        for s in &stitches {
            thread.add_stitch(s, width);
        }
    }
    let mut out = vec![
        (BUTTONS_NAME, BUTTON_RGB, buttons),
        (ZIPPERS_NAME, ZIPPER_RGB, zippers),
    ];
    out.extend(threads.into_iter().map(|(rgb, t)| (STITCHES_NAME, rgb, t)));
    out.retain(|(.., t)| !t.indices.is_empty());
    out
}

/// Add the trims of `marks` on `cloth` to `scene`.
pub(crate) fn add_trims(scene: &mut Scene3d, marks: &ClothMarks, cloth: &ClothAt) {
    for (name, rgb, trim) in trims(marks, cloth) {
        let array = |v: &[Vec3]| v.iter().map(|p| p.to_array()).collect();
        scene.trims.push(Mesh3d {
            name: name.into(),
            positions: array(&trim.positions),
            normals: array(&trim.normals),
            uvs: Vec::new(),
            relief_uvs: Vec::new(),
            indices: trim.indices,
            material: scene.materials.len(),
        });
        scene.materials.push(Material3d {
            name: name.into(),
            rgb,
            sheen: 0.0,
            sheen_roughness: 0.0,
            sheen_lift: 0.0,
            roughness: TRIM_ROUGHNESS,
            double_sided: true,
            alpha: TextureAlpha::Unused,
            opacity: 1.0,
            texture: None,
            relief: None,
        });
    }
}

/// How rough the trims are in exports: horn, brass and thread alike.
const TRIM_ROUGHNESS: f32 = 0.6;

/// The tool an export names as its maker.
pub(crate) fn generator() -> String {
    format!("Rustle3D {}", env!("CARGO_PKG_VERSION"))
}

/// The avatar's colour in exports: its skin tone, or a dress form's.
pub(crate) fn avatar_rgb(project: &Project) -> u32 {
    project
        .avatar()
        .and_then(|a| a.skin.rgb())
        .unwrap_or(0xC9C6C1)
}

/// The garment draped at `positions` (one per particle of `drape`), as
/// meshes to export: one per piece, named after it, with texture
/// coordinates on its cloth's print and relief (`looks`, see
/// [`crate::prints::Prints`] and [`crate::reliefs::Reliefs`]); a piece
/// with images on it has a material and a texture of its own, where they
/// are painted; then one per bias binding and piece it runs along, in
/// its cloth's material; the trims; the avatar (`form`) too when `avatar`, its surface
/// as it stands, is given. The floor `form` stands on is at 0 in the scene.
pub fn scene3d(
    project: &Project,
    drape: &Drape,
    positions: &[Vec3],
    form: Option<&Form>,
    avatar: Option<&[Vec3]>,
    looks: &crate::prints::Looks,
) -> Scene3d {
    let image = |f: &crate::reliefs::ImageFile| Image3d {
        bytes: f.bytes.clone(),
        mime: f.mime,
    };
    // One material per cloth, named after it.
    let cloths = project.cloths();
    let mut materials: Vec<Material3d> = cloths
        .iter()
        .filter_map(|at| {
            Some((
                *at,
                project.cloth(*at)?,
                looks.prints.get(at),
                looks.reliefs.get(at),
            ))
        })
        .map(|(at, cloth, print, relief)| {
            let look = cloth.fabric.look();
            Material3d {
                name: project.cloth_name(at),
                rgb: print.map_or(cloth.rgb(), |p| p.mean_rgb),
                sheen: look.sheen,
                sheen_roughness: look.sheen_roughness,
                sheen_lift: look.sheen_lift,
                roughness: relief.map_or(look.roughness, |r| r.roughness_factor),
                double_sided: true,
                alpha: match print {
                    Some(p) if p.openwork => TextureAlpha::Opacity,
                    _ => TextureAlpha::Unused,
                },
                opacity: 1.0 - look.openness,
                texture: print.map(|p| p.file()),
                relief: relief.map(|r| Relief3d {
                    normal: r.image.normal.as_ref().map(image),
                    roughness: r.image.roughness.as_ref().map(image),
                    strength: r.strength,
                }),
            }
        })
        .collect();
    let material_of = |panel: PanelId| {
        project
            .cloth_ref(panel)
            .and_then(|at| cloths.iter().position(|c| *c == at))
            .unwrap_or(0)
    };
    // Its cloth's material, with its own texture.
    let painted = crate::ink::painted(project, looks);
    let mut own = std::collections::HashMap::new();
    for piece in &drape.pieces {
        let (Some(p), Some(name), Some(cloth)) = (
            painted.get(&piece.panel),
            project.panel(piece.panel).map(|p| &p.name),
            materials.get(material_of(piece.panel)).cloned(),
        ) else {
            continue;
        };
        own.insert(piece.panel, materials.len());
        materials.push(Material3d {
            name: format!("{} {name}", cloth.name),
            texture: Some(Image3d {
                bytes: r3d_io::texture::encode_png(&p.texture),
                mime: "image/png",
            }),
            ..cloth
        });
    }
    let cloth = ClothAt::new(drape, positions);
    let mut pieces: Vec<Mesh3d> = drape
        .pieces
        .iter()
        .filter_map(|piece| {
            let at = cloth.positions.get(piece.particles.clone())?;
            Some(Mesh3d {
                name: project
                    .panel(piece.panel)
                    .map_or_else(|| piece.panel.to_string(), |p| p.name.clone()),
                positions: at.iter().map(|p| p.to_array()).collect(),
                normals: Vec::new(),
                uvs: match painted.get(&piece.panel) {
                    Some(p) => crate::prints::uvs_in(drape, piece, &p.frame),
                    None => crate::prints::piece_uvs(
                        project,
                        drape,
                        piece,
                        crate::prints::aspect_of(project, &looks.prints, piece),
                    ),
                },
                relief_uvs: match project
                    .cloth_ref(piece.panel)
                    .filter(|at| looks.reliefs.contains_key(at))
                {
                    Some(_) => crate::reliefs::piece_uvs(
                        project,
                        drape,
                        piece,
                        crate::reliefs::aspect_of(project, &looks.reliefs, piece),
                    ),
                    None => Vec::new(),
                },
                indices: piece.indices.clone(),
                material: own
                    .get(&piece.panel)
                    .copied()
                    .unwrap_or_else(|| material_of(piece.panel)),
            })
        })
        .collect();
    let marks = ClothMarks::new(drape, project);
    pieces.extend(marks.bands(&cloth).into_iter().map(|b| {
        let print = looks.prints.get(&b.cloth).map_or(1.0, |p| p.aspect);
        let relief = looks.reliefs.get(&b.cloth).map(|r| r.image.aspect);
        let uvs = |frame: Option<r3d_core::UvFrame>| frame.map(|f| b.uvs(&f)).unwrap_or_default();
        Mesh3d {
            name: BAND_NAME.into(),
            normals: Vec::new(),
            uvs: uvs(project.strip_print_frame(b.cloth, print)),
            relief_uvs: uvs(relief.and_then(|a| project.strip_relief_frame(b.cloth, a))),
            material: cloths.iter().position(|c| *c == b.cloth).unwrap_or(0),
            positions: b.positions.iter().map(|p| p.to_array()).collect(),
            indices: b.indices,
        }
    }));
    let mut scene = Scene3d {
        generator: generator(),
        name: project.name().to_owned(),
        pieces,
        trims: Vec::new(),
        avatar: Vec::new(),
        materials,
    };
    add_trims(&mut scene, &marks, &cloth);
    if let Some((form, surface)) = form.zip(avatar) {
        add_avatar(&mut scene, project, form, surface);
    }
    scene.lower(form.map_or(0.0, Form::floor));
    scene
}

/// Add the avatar `form`, its surface at `surface`, to `scene`.
pub(crate) fn add_avatar(scene: &mut Scene3d, project: &Project, form: &Form, surface: &[Vec3]) {
    let (parts, looks) = crate::avatar_look::export_look(project, form, surface);
    let first = scene.materials.len();
    let png = |bytes| Image3d {
        bytes,
        mime: "image/png",
    };
    scene
        .materials
        .extend(looks.into_iter().map(|m| Material3d {
            name: m.name.into(),
            rgb: m.rgb,
            sheen: 0.0,
            sheen_roughness: 0.0,
            sheen_lift: 0.0,
            roughness: m.roughness,
            double_sided: m.double_sided,
            alpha: m.alpha,
            opacity: 1.0,
            texture: m.png.map(png),
            relief: m.relief.map(|bytes| Relief3d {
                normal: Some(png(bytes)),
                roughness: None,
                strength: 1.0,
            }),
        }));
    scene
        .avatar
        .extend(parts.into_iter().map(|(part, material)| Mesh3d {
            name: part.name.into(),
            positions: part.positions.iter().map(|p| p.to_array()).collect(),
            normals: Vec::new(),
            relief_uvs: match part.relief {
                Some(_) => part.uvs.clone(),
                None => Vec::new(),
            },
            uvs: part.uvs,
            indices: part.triangles.into_iter().flatten().collect(),
            material: first + material,
        }));
}

#[cfg(test)]
mod child_sleeves {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::*;

    /// A tube wide enough to reach the arms of the A pose starts between
    /// them and the torso, its length kept.
    #[test]
    fn a_wide_top_starts_between_the_torso_and_the_arms() {
        let mut s = crate::Session::new(Project::new("U"));
        let step = r#"{"type":"avatar.set","body":{"masculinity":0,"height_cm":168,"bust_cm":96,"waist_cm":78,"hips_cm":104}}"#;
        s.run_step(&crate::Step::from_value(serde_json::from_str(step).unwrap()).unwrap())
            .unwrap();
        let form = Form::of_project(s.project()).unwrap().unwrap();
        let under = Under {
            form: Some(&form),
            depth: 0,
            sleeves_under: 0,
            several: false,
            worn: Profile::default(),
            unfluted: Profile::default(),
            flutes: &[],
        };
        // 1.50 m around, as a smocked top before its elastics draw it in.
        let own = 1.5 / std::f32::consts::TAU;
        let mut met = 0;
        for y in [1.1, 1.15, 1.2] {
            let section = inside_arms(&under, y, LIMB_CLEARANCE_M, own);
            assert!((section.perimeter() - 1.5).abs() < 0.01, "{y}");
            for (i, (r, arm)) in section.radius.iter().zip(under.arms(y)).enumerate() {
                let torso = form.torso.reach(
                    y + LEG_REACH_SPAN_M,
                    2.0 * LEG_REACH_SPAN_M,
                    i as f32 * SECTION_STEP,
                );
                assert!(*r >= torso, "{y} {i}: {r} inside the torso ({torso})");
                if arm < own && arm > torso + LIMB_CLEARANCE_M {
                    met += 1;
                    assert!(*r <= arm + 1e-4, "{y} {i}: {r} in the arm ({arm})");
                }
            }
        }
        assert!(met > 0);
    }

    /// A baby's sleeves start all round its upper arms. Found as an
    /// adult's, a 6-month-old's arm axis pointed forwards out of the
    /// shoulder: its sleeves started off the arm (0 of 12 sectors round
    /// it), a 12-month-old's with the arm out through one side (10).
    #[test]
    fn a_babys_sleeves_start_round_its_arms() {
        for body in [
            r#"{"masculinity":0.5,"height_cm":68,"bust_cm":44,"waist_cm":44,"hips_cm":46,"age_years":0.5}"#,
            r#"{"masculinity":0.5,"height_cm":76,"bust_cm":47,"waist_cm":46,"hips_cm":48,"age_years":1}"#,
        ] {
            let mut s = crate::Session::new(Project::new("U"));
            for step in [
                format!(r#"{{"type":"avatar.set","body":{body}}}"#),
                r#"{"type":"template.apply","template":"bodysuit"}"#.to_owned(),
            ] {
                let value = serde_json::from_str(&step).unwrap();
                s.run_step(&crate::Step::from_value(value).unwrap())
                    .unwrap();
            }
            let form = Form::of_project(s.project()).unwrap().unwrap();
            let joints = arm_joints(&form.rig.as_ref().unwrap().skeleton).unwrap();
            let built = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
            for piece in &built.pieces {
                let name = &s.project().panel(piece.panel).unwrap().name;
                if !name.starts_with("Sleeve") {
                    continue;
                }
                // Sectors of 30° round the upper arm that the sleeve's
                // cloth reaches below the shoulder and below its cap (open
                // under the arm above the underarm seam).
                let project = s.project();
                let underarm = project
                    .seams()
                    .values()
                    .filter(|seam| {
                        project.side_panel(&seam.a) == Some(piece.panel)
                            && project.side_panel(&seam.b) == Some(piece.panel)
                    })
                    .flat_map(|seam| project.side_polyline(&seam.a).unwrap())
                    .fold(f64::MIN, |m, p| m.max(p.y));
                let [shoulder, elbow, _] = joints[usize::from(name.ends_with("right"))];
                let d = (elbow - shoulder).normalize();
                let x = (Vec3::Y - d * d.y).normalize();
                let z = d.cross(x);
                let mut sectors = [false; 12];
                for q in &built.scene.particles[piece.particles.clone()] {
                    let v = q.position - shoulder;
                    if f64::from(q.rest.y) * 1000.0 > underarm || v.dot(d) < 0.0 {
                        continue;
                    }
                    let a = v.dot(z).atan2(v.dot(x)) + std::f32::consts::PI;
                    sectors[((a / std::f32::consts::TAU * 12.0) as usize).min(11)] = true;
                }
                let round = sectors.iter().filter(|s| **s).count();
                assert_eq!(round, 12, "{body}: {name} reaches {round} of 12 sectors");
            }
        }
    }
}

#[cfg(test)]
mod laps {
    #![allow(clippy::unwrap_used)]
    use super::*;

    /// The buttonholes of a front 800 mm to the left, turned 2°, land on
    /// their buttons; a lone button, or a hole off the line, has no lap.
    #[test]
    fn buttonholes_are_laid_on_their_buttons() {
        let turn = DVec2::from_angle(2f64.to_radians());
        let buttons = [DVec2::new(810.0, 70.0), DVec2::new(810.0, 610.0)];
        let ends: Vec<(DVec2, DVec2)> = buttons
            .iter()
            .map(|b| (turn.rotate(*b - DVec2::new(800.0, 0.0)), *b))
            .collect();
        let lap = Lap::fit(&ends, false, LAP_TOLERANCE_MM).unwrap();
        for (h, b) in &ends {
            assert!(lap.apply(*h).distance(*b) < 1e-9);
            assert!(lap.undo(*b).distance(*h) < 1e-9);
        }
        let p = DVec2::new(3.0, 300.0);
        assert!(lap.undo(lap.apply(p)).distance(p) < 1e-9);
        assert!(Lap::fit(&ends[..1], false, LAP_TOLERANCE_MM).is_none());
        let mut off = ends.clone();
        off.push((DVec2::new(30.0, 340.0), DVec2::new(810.0, 340.0)));
        assert!(Lap::fit(&off, false, LAP_TOLERANCE_MM).is_none());
    }
}
