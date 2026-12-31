//! The CPU backend: XPBD constraints solved serially (Gauss–Seidel in a
//! fixed order), contacts in parallel per particle. Deterministic, for any
//! number of threads: the reference the other backends are checked against.
//!
//! Constraints (docs/physics.md §3):
//! - membrane, per triangle, in the fabric's material frame (warp u, weft v):
//!   stretch `|F·u| − 1`, `|F·v| − 1` and shear `F·u · F·v`, where `F` is the
//!   deformation gradient (Strain Based Dynamics, Müller et al. 2014);
//! - bending: dihedral angle on each interior edge (rest: flat), gradients
//!   from Bridson et al. 2003, stiffness from the bending rigidity as in
//!   discrete shells (Grinspun et al. 2003);
//! - seams: zero-length distances whose compliance ramps down while the
//!   garment closes; closed, a pair is welded into one particle
//!   ([`crate::weld`]);
//! - closures (buttons, zippers): stiff zero-length distances that close
//!   at a bounded speed, so they can be fastened at any time;
//! - contacts with the body and the ground, with friction; mesh edges
//!   between two particles near the body are kept out of it at their
//!   middle too (a straight edge cuts into a convex body such as the bust);
//! - self-collision between distant parts of the cloth (`selfcollide`);
//! - thin contacts between garments worn in layers (`layers`);
//! - grab: the user pulls a patch of cloth towards a moving target with a
//!   soft zero-length constraint per particle (offsets kept).

use glam::{Vec2, Vec3};
use rayon::prelude::*;

use crate::bone::{self, Band};
use crate::collide::BAND;
use crate::layers::RECOVERY_SPEED;
use crate::layers::{Cloth, Dressing, Lie, Touch};
use crate::model::{ElasticLink, Hinge, Membrane, Model, UNSEWN};
use crate::motion::{Posed, touch};
use crate::scene::{SimScene, Stack};
use crate::selfcollide;
use crate::solver::{
    BAND_COMPLIANCE, CLOSING_SPEED, CLOSURE_COMPLIANCE, Drift, GRAB_COMPLIANCE, NEAR, SKIN, Solver,
    StepError, StepStats, air_drag, closure_target, damped, dihedral, elastic_target, grabbed,
    hinge_compliance, inflation, quiet, sewing, stiffening, stuffing, substeps,
};
use crate::untangle::{self, Tangles, Untangling};
use crate::weld::Welds;

/// A patch of cloth held by the user.
#[derive(Debug, Clone)]
struct Grab {
    /// Particles and their offsets from the target.
    particles: Vec<(usize, Vec3)>,
    target: Vec3,
}

/// The CPU cloth solver.
pub struct CpuSolver {
    model: Model,
    x: Vec<Vec3>,
    prev: Vec<Vec3>,
    v: Vec<Vec3>,
    /// Self-collision candidates, gathered once per frame.
    pairs: Vec<[u32; 2]>,
    /// Contacts between garments, gathered at least once per frame, and
    /// where the cloth was then.
    /// Where the particles were when `pairs` were gathered.
    paired: Vec<Vec3>,
    touches: Vec<Touch>,
    gathered: Vec<Vec3>,
    /// How each triangle lay at the last gathering.
    lies: Vec<Lie>,
    /// Particles dressed ([`crate::layers::LayerContact::candidates`]): all of them
    /// without seams.
    dressed: Vec<bool>,
    /// How close to the body each particle was in the last contact pass: 1
    /// within its contact distance, down to 0 at [`NEAR`] more.
    near: Vec<f32>,
    /// Per particle: the sums of its edges' pushes out of the body and of
    /// the moves of the skin there, and how many, in a substep (reused
    /// buffer).
    edge_push: Vec<(Vec3, Vec3, u32)>,
    /// Per particle: the pull of the elastics on it this substep (N), so
    /// friction knows how hard they press it on the body.
    press: Vec<Vec3>,
    /// Scratch for the bones.
    band: Band,
    /// Per particle: what friction adds to its own motion this substep to
    /// hold it as one with the particle it is sewn to (half the
    /// difference of their motions; zero when held alone; reused buffer).
    slide: Vec<Vec3>,
    /// Per particle: the push on it of the stuffing and of the air this
    /// substep (N; reused buffer).
    pushed: Vec<Vec3>,
    /// Where the particles were at the start of the last frame.
    start: Vec<Vec3>,
    grab: Option<Grab>,
    /// Untangling, and the tangles found at the start of the frame.
    untangling: Untangling,
    /// Sewn pairs welded so far; the model's constraints are on their
    /// groups' particles.
    welds: Welds,
    tangles: Tangles,
    time: f32,
    /// When the closures began to close.
    closing_since: f32,
    stats: StepStats,
}

impl std::fmt::Debug for CpuSolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CpuSolver")
            .field("particles", &self.x.len())
            .field("membranes", &self.model.membranes.len())
            .field("hinges", &self.model.hinges.len())
            .field("seams", &self.model.seams.len())
            .field("time", &self.time)
            .finish()
    }
}

impl CpuSolver {
    pub fn new(scene: SimScene) -> Self {
        Self::from_model(Model::new(scene))
    }

    pub fn from_model(model: Model) -> Self {
        let n = model.positions.len();
        Self {
            x: model.positions.clone(),
            prev: model.positions.clone(),
            v: vec![Vec3::ZERO; n],
            pairs: Vec::new(),
            paired: Vec::new(),
            touches: Vec::new(),
            gathered: Vec::new(),
            lies: Vec::new(),
            dressed: vec![model.seams.is_empty(); n],
            near: vec![0.0; n],
            edge_push: vec![(Vec3::ZERO, Vec3::ZERO, 0); n],
            press: vec![Vec3::ZERO; n],
            band: Band::default(),
            slide: vec![Vec3::ZERO; n],
            pushed: vec![Vec3::ZERO; n],
            start: model.positions.clone(),
            grab: None,
            untangling: Untangling::new(&model),
            welds: Welds::new(&model.inv_mass),
            tangles: Tangles::default(),
            time: 0.0,
            closing_since: 0.0,
            stats: StepStats::default(),
            model,
        }
    }

    fn substep(&mut self, h: f32) {
        let (gravity, seam_alpha) = sewing(self.time, !self.model.seams.is_empty());
        let gravity = if self.model.weightless {
            Vec3::ZERO
        } else {
            gravity
        };
        let pressure = self.model.pressure * inflation(self.time);
        self.pushed.fill(Vec3::ZERO);
        let cloth = self.model.inflated.len();
        let triangles = self.model.layers.triangles.get(..cloth).unwrap_or_default();
        air_drag(
            &self.x,
            &self.v,
            &self.model.inv_mass,
            triangles,
            h,
            &mut self.pushed,
        );
        if pressure > 0.0 {
            stuffing(
                &self.x,
                triangles,
                &self.model.inflated,
                pressure,
                &mut self.pushed,
            );
        }
        // Where the body's parts are at the start and the end of the
        // substep.
        let posed = self
            .model
            .motion
            .as_ref()
            .map(|m| Posed::new(m.at(self.time), m.at(self.time + h)));
        let w = &self.model.inv_mass;
        for i in 0..self.x.len() {
            self.prev[i] = self.x[i];
            if w[i] > 0.0 {
                self.v[i] += (gravity + self.pushed[i] * w[i]) * h;
                self.x[i] += self.v[i] * h;
            }
        }
        self.carry(self.time + h);
        let w = &self.model.inv_mass;
        // The cloth's constraints act on each welded group's particle,
        // with the group's mass; contacts on every particle.
        self.welds.fold(&mut self.x);
        let joined = self.welds.inv_mass();
        let h2 = h * h;
        for m in &self.model.membranes {
            membrane(&mut self.x, joined, m, h2);
        }
        let stiff = stiffening(self.time, !self.model.seams.is_empty());
        for hinge in &self.model.hinges {
            bend(
                &mut self.x,
                joined,
                hinge,
                hinge_compliance(hinge, stiff),
                h2,
            );
        }
        for rod in &self.model.bones {
            bone::solve(&mut self.x, joined, rod, h2, &mut self.band);
        }
        self.press.fill(Vec3::ZERO);
        for link in &self.model.elastics {
            stretch(
                &mut self.x,
                joined,
                &mut self.press,
                link,
                elastic_target(link, self.time),
                h2,
            );
        }
        // The seams after the elastics: an elastic ends at a seam, and
        // solved after it pulled the seam open again every substep
        // (docs/physics.md §5, "Friction on a seam").
        for [a, b] in &self.model.seams {
            let (a, b) = (*a as usize, *b as usize);
            let d = self.x[b] - self.x[a];
            let len = d.length();
            if len > 1e-9 {
                let n = d / len;
                project(&mut self.x, joined, &[a, b], &[-n, n], len, seam_alpha / h2);
            }
        }
        let made = CLOSING_SPEED * (self.time - self.closing_since);
        let m = &self.model;
        for (([a, b], gap), length) in m
            .closures
            .iter()
            .zip(&m.closure_gaps)
            .zip(&m.closure_lengths)
        {
            close(
                &mut self.x,
                &self.prev,
                joined,
                [*a as usize, *b as usize],
                gap - made,
                *length,
                h,
            );
        }
        for s in &self.model.stacks {
            stack(&mut self.x, &self.prev, joined, &self.model.thickness, s, h);
        }
        self.welds.spread(&mut self.x);
        self.model.self_contact.solve(&self.pairs, &mut self.x, w);
        untangle::solve(
            &self.tangles.fixes,
            self.untangling.triangles(),
            &self.model.self_contact,
            &mut self.x,
            &self.prev,
            w,
            h,
        );
        let m = &self.model;
        m.layers.solve(
            &self.touches,
            &mut self.x,
            &mut self.prev,
            Cloth {
                w,
                thickness: &m.thickness,
                friction: &m.friction,
                on_body: &self.near,
                dressed: &self.dressed,
                quiet: quiet(self.time, !m.seams.is_empty()),
            },
            h,
        );
        if let Some(g) = &self.grab {
            let alpha = GRAB_COMPLIANCE / h2;
            for (i, offset) in &g.particles {
                let wi = w[*i];
                // XPBD on |x − goal| = 0 with a single moving particle.
                let pull = (g.target + *offset - self.x[*i]) * (wi / (wi + alpha));
                self.x[*i] += pull;
            }
        }
        self.share_sliding();
        self.collide(posed.as_ref(), h);
        self.welds.fold(&mut self.x);
        if quiet(self.time, !self.model.seams.is_empty()) {
            self.v.fill(Vec3::ZERO);
        } else {
            // The predicted velocity plus what the corrections added:
            // (x − prev) / h, written v + (x − (prev + v·h)) / h, the
            // prediction recomputed as it was made (the same rounding;
            // `prev` carries the contacts' pre-stabilisation). The plain
            // difference loses gravity: at 60 substeps it moves a
            // particle g·h² ≈ 0.8 µm a substep, a few units in the last
            // place of a position in f32 (a free fall at 0.7 g with
            // smaller steps).
            let w = &self.model.inv_mass;
            for i in 0..self.x.len() {
                let v = if w[i] > 0.0 {
                    self.v[i] + (self.x[i] - (self.prev[i] + self.v[i] * h)) / h
                } else {
                    (self.x[i] - self.prev[i]) / h
                };
                self.v[i] = damped(v, self.model.damping[i], h);
            }
        }
    }

    /// Put the pinned particles the body carries where it has them at `t`.
    fn carry(&mut self, t: f32) {
        let Some(motion) = &self.model.motion else {
            return;
        };
        if self.model.followers.is_empty() {
            return;
        }
        let bones = motion.at(t);
        for f in &self.model.followers {
            if let Some(x) = self.x.get_mut(f.particle as usize) {
                *x = f.at(&bones);
            }
        }
    }

    /// Put the cloth's constraints on the welded groups' particles.
    fn join(&mut self) {
        let welds = &self.welds;
        let rep = |i: u32| welds.rep(i);
        let m = &mut self.model;
        for c in &mut m.membranes {
            c.v = c.v.map(rep);
        }
        for c in &mut m.hinges {
            c.v = c.v.map(rep);
        }
        for c in &mut m.elastics {
            c.v = c.v.map(rep);
        }
        for i in m.bones.iter_mut().flat_map(|b| &mut b.particles) {
            *i = rep(*i);
        }
        for c in m.seams.iter_mut().chain(&mut m.closures) {
            *c = c.map(rep);
        }
        for s in &mut m.stacks {
            s.particle = rep(s.particle);
            s.triangle = s.triangle.map(rep);
        }
        m.partner = welds.partners(&m.partner);
    }

    /// What friction adds to each particle's own motion this substep.
    /// Where an elastic pulls on a seam's end, it holds the two ends' common
    /// motion: the elastic's pressure made friction hold each end where
    /// it was, cancelling the seam's closing (docs/physics.md §5,
    /// "Friction on a seam"). Elsewhere each end's own: shared on every
    /// seam, a waist's side seams shifted against each other and trousers
    /// slid down.
    fn share_sliding(&mut self) {
        let (x, prev, press) = (&self.x, &self.prev, &self.press);
        let moved = |i: usize| match (x.get(i), prev.get(i)) {
            (Some(a), Some(b)) => *a - *b,
            _ => Vec3::ZERO,
        };
        let pulled = |i: usize| press.get(i).is_some_and(|p| *p != Vec3::ZERO);
        for (i, (slide, partner)) in self.slide.iter_mut().zip(&self.model.partner).enumerate() {
            let j = *partner as usize;
            *slide = if *partner != UNSEWN && (pulled(i) || pulled(j)) {
                (moved(j) - moved(i)) / 2.0
            } else {
                Vec3::ZERO
            };
        }
    }

    /// Contacts with the body and the ground. Independent per particle:
    /// solved in parallel, with the same result for any number of threads.
    /// `posed`: where a moving body's parts are this substep; `h`: the
    /// substep.
    fn collide(&mut self, posed: Option<&Posed>, h: f32) {
        let m = &self.model;
        let (w, thickness, friction) = (&m.inv_mass, &m.thickness, &m.friction);
        let (collider, ground) = (m.collider.as_ref(), m.ground);
        self.x
            .par_iter_mut()
            .zip(self.prev.par_iter_mut())
            .zip(self.near.par_iter_mut())
            .zip(self.press.par_iter())
            .zip(self.slide.par_iter())
            .enumerate()
            .with_min_len(64)
            .for_each(|(i, ((((x, prev), near), press), slide))| {
                *near = 0.0;
                let (Some(w), Some(thickness), Some(friction)) =
                    (w.get(i), thickness.get(i), friction.get(i))
                else {
                    return;
                };
                if *w == 0.0 {
                    return;
                }
                // The contact's normal, how far the particle was pushed
                // out along it (the normal force, in position terms) and
                // how far the surface it touches moved this substep.
                let mut contact: Option<(Vec3, f32, Vec3)> = None;
                // The body's distance field sees penetrations up to its band
                // (2 cm) deep, far more than a particle moves in a substep.
                let distance = thickness + SKIN;
                if let Some(body) = collider
                    && let Some((c, carried)) = touch(body, posed, *x)
                    && c.distance < distance + NEAR
                {
                    *near = (1.0 - (c.distance - distance) / NEAR).min(1.0);
                    if c.distance < distance {
                        let depth = distance - c.distance;
                        *x += c.normal * depth;
                        // Pre-stabilisation (Macklin et al. 2014):
                        // the push gives the cloth no more speed along the
                        // normal than the surface touched has; the rest of
                        // it, a penetration the cloth already had (cloth
                        // caught where a moving skin folds), is undone
                        // without throwing the cloth out. Only for a
                        // body that moves: a still one drapes as before.
                        let gained = (*x - *prev).dot(c.normal);
                        let allowed = carried.dot(c.normal).max(0.0);
                        if posed.is_some() && gained > allowed {
                            *prev += c.normal * (gained - allowed);
                        }
                        contact = Some((c.normal, depth, carried));
                    }
                }
                if let Some(rest) = ground.map(|y| y + thickness)
                    && x.y < rest
                {
                    let depth = rest - x.y;
                    x.y = rest;
                    // Pre-stabilisation, as for the body: cloth that was
                    // under the floor when the substep began (a long piece
                    // laid out below it) comes up without the speed of
                    // the push; pushed up 0.5 m in a substep, a dress
                    // flew off at 170 m/s. Falling onto the floor is
                    // unchanged.
                    if x.y > prev.y {
                        prev.y = x.y;
                    }
                    contact = Some((Vec3::Y, depth, Vec3::ZERO));
                }
                if let Some((n, depth, carried)) = contact {
                    // Coulomb friction in positions (Macklin et al. 2014,
                    // §6.1): the sliding this substep, relative to the
                    // surface touched, is cancelled up to `friction` × the
                    // push out of it, so the cloth holds where it presses
                    // (and goes along with a moving body) and slides where
                    // it only rests. An elastic presses harder than its
                    // push shows (docs/physics.md, "Elastic"): its pull
                    // into the surface counts, as the displacement it
                    // would give in a substep.
                    let pressed = (-press.dot(n)).max(0.0) * w * h * h;
                    let moved = *x - *prev + *slide - carried;
                    let tangential = moved - n * moved.dot(n);
                    let sliding = tangential.length();
                    if sliding > 0.0 {
                        *x -= tangential * (friction * (depth + pressed) / sliding).min(1.0);
                    }
                }
            });
        self.collide_edges(posed);
    }

    /// Edges whose two particles are near the body: keep their middle out
    /// of it too, pushing both ends outward (by their inverse masses).
    /// Cloth edges (~25 mm) are chords: across a convex part of the body
    /// their middle sinks in while their ends rest on the skin. Only edges
    /// near the body are sampled, so the cost follows the contact area.
    ///
    /// The edges stay active while their ends are near ([`NEAR`]), not only
    /// touching: gated on touching, an edge pushed its ends off the skin,
    /// let go of them, they fell back and were pushed again, every
    /// substep, and the garment never came to rest. A particle ends about
    /// six edges: their pushes are averaged (constraint averaging, Macklin
    /// et al. 2014 §4.2), not summed. They give the cloth no speed away
    /// from the body (pre-stabilisation, as for a particle): that speed,
    /// given again every substep, kept a slack jersey fluttering for good.
    /// They hold it by friction as a particle's do: they lift the ends off
    /// the skin, so where the cloth is tight they carry most of what
    /// presses it on, and without friction tight leggings slid down. Not
    /// while the seams close, as between garments: a top laid out across
    /// the arms stayed caught on them.
    fn collide_edges(&mut self, posed: Option<&Posed>) {
        let m = &self.model;
        let Some(body) = m.collider.as_ref() else {
            return;
        };
        let sewing = quiet(self.time, !m.seams.is_empty());
        self.edge_push.fill((Vec3::ZERO, Vec3::ZERO, 0));
        for [a, b] in &m.edges {
            let (a, b) = (*a as usize, *b as usize);
            if self.near[a] <= 0.0 || self.near[b] <= 0.0 {
                continue;
            }
            let (wa, wb) = (m.inv_mass[a], m.inv_mass[b]);
            if wa + wb == 0.0 {
                continue;
            }
            let middle = (self.x[a] + self.x[b]) / 2.0;
            let distance = (m.thickness[a] + m.thickness[b]) / 2.0 + SKIN;
            if let Some((c, carried)) = touch(body, posed, middle)
                && c.distance < distance
            {
                // Moving a by 2δ·wa/(wa+wb) and b by 2δ·wb/(wa+wb) moves
                // the middle by δ.
                let push = c.normal * (2.0 * (distance - c.distance) / (wa + wb));
                for (i, wi) in [(a, wa), (b, wb)] {
                    if let Some((sum, along, count)) = self.edge_push.get_mut(i) {
                        *sum += push * wi;
                        *along += carried;
                        *count += 1;
                    }
                }
            }
        }
        for (((x, prev), (sum, along, count)), friction) in self
            .x
            .iter_mut()
            .zip(&mut self.prev)
            .zip(&self.edge_push)
            .zip(&m.friction)
        {
            if *count == 0 {
                continue;
            }
            let push = *sum / *count as f32;
            *x += push;
            let depth = push.length();
            if depth > 0.0 {
                let n = push / depth;
                *prev += n * (*x - *prev).dot(n).clamp(0.0, depth);
                if sewing {
                    continue;
                }
                // Friction, as for a particle.
                let moved = *x - *prev - *along / *count as f32;
                let tangential = moved - n * moved.dot(n);
                let sliding = tangential.length();
                if sliding > 0.0 {
                    *x -= tangential * (friction * depth / sliding).min(1.0);
                }
            }
        }
    }
}

impl Solver for CpuSolver {
    fn backend(&self) -> &'static str {
        "cpu"
    }

    fn step(&mut self, frame_dt: f32) -> Result<(), StepError> {
        let substeps = substeps(self.time, !self.model.seams.is_empty());
        let h = frame_dt / substeps as f32;
        // A free weightless cloth keeps no rigid motion.
        if self.model.weightless
            && let Some(drift) = Drift::of(&self.x, &self.v, &self.model.inv_mass)
        {
            for ((v, x), w) in self.v.iter_mut().zip(&self.x).zip(&self.model.inv_mass) {
                if *w > 0.0 {
                    *v -= drift.at(*x);
                }
            }
        }
        self.start.clone_from(&self.x);
        if self
            .welds
            .update(&self.model.seams, &self.model.weldable, &self.x, self.time)
        {
            self.join();
        }
        self.tangles = self
            .untangling
            .frame(&self.x, self.time)
            .unwrap_or_default();
        for s in 0..substeps {
            if s == 0 || selfcollide::moved(&self.x, &self.paired) {
                self.model.self_contact.candidates(
                    &self.x,
                    &self.model.inv_mass,
                    &self.tangles.loose,
                    &mut self.pairs,
                );
                self.paired.clone_from(&self.x);
            }
            if s == 0 || self.model.layers.moved_on(&self.x, &self.gathered) {
                let m = &self.model;
                // Only layers between garments read how triangles lie.
                if let Some(body) = m.collider.as_ref().filter(|_| m.layers.reach > 0.0) {
                    let posed = m.motion.as_ref().map(|mo| {
                        let now = mo.at(self.time);
                        Posed::new(now.clone(), now)
                    });
                    m.layers.lies(
                        &self.x,
                        |p| {
                            touch(body, posed.as_ref(), p)
                                .filter(|(c, _)| c.distance < BAND)
                                .map(|(c, _)| c.normal)
                        },
                        &mut self.lies,
                    );
                }
                m.layers.candidates(
                    &self.x,
                    &m.inv_mass,
                    &m.thickness,
                    &self.lies,
                    Dressing {
                        sewing: stiffening(self.time, !m.seams.is_empty()) >= 1.0,
                        dressed: &mut self.dressed,
                    },
                    &mut self.touches,
                );
                self.gathered.clone_from(&self.x);
            }
            self.substep(h);
            self.time += h;
            if !self.x.iter().all(|p| p.is_finite()) {
                break; // Blown up: named below.
            }
        }
        if let Some(particle) = self.model.reach.left(&self.x) {
            self.x.clone_from(&self.start);
            return Err(StepError::BlewUp {
                particle,
                time: self.time,
            });
        }
        self.stats = StepStats::measure(
            &self.x,
            &self.start,
            frame_dt,
            &self.model.seams,
            &self.model.closures,
        );
        Ok(())
    }

    fn positions(&self) -> &[Vec3] {
        &self.x
    }

    fn time(&self) -> f32 {
        self.time
    }

    fn stats(&self) -> StepStats {
        self.stats
    }

    fn continue_at(&mut self, t: f32) {
        self.time = t.max(0.0);
        self.closing_since = self.time;
        self.untangling.restart(self.time);
        // Past the sewing, it continues a dressing already done.
        let past = stiffening(self.time, !self.model.seams.is_empty()) < 1.0;
        self.dressed.fill(past);
        self.carry(self.time);
    }

    fn untangle(&mut self) {
        self.untangling.restart(self.time);
    }

    fn crossings(&self) -> usize {
        self.untangling.crossings()
    }

    fn untangling(&self) -> bool {
        self.untangling.active(self.time)
    }

    fn grab(&mut self, index: usize) {
        if let Some((target, particles)) = grabbed(&self.x, &self.model.inv_mass, index) {
            self.grab = Some(Grab { particles, target });
        }
    }

    fn move_grab(&mut self, target: Vec3) {
        if let Some(g) = &mut self.grab {
            self.model.reach.include(target);
            g.target = target;
        }
    }

    fn release(&mut self) {
        self.grab = None;
    }
}

/// One XPBD update of a scalar constraint `c` with gradients `grads` on
/// particles `idx`; `alpha_tilde` = compliance / h².
fn project(x: &mut [Vec3], w: &[f32], idx: &[usize], grads: &[Vec3], c: f32, alpha_tilde: f32) {
    project_up_to(x, w, idx, grads, c, alpha_tilde, f32::INFINITY);
}

/// [`project`], its multiplier at most `most`.
fn project_up_to(
    x: &mut [Vec3],
    w: &[f32],
    idx: &[usize],
    grads: &[Vec3],
    c: f32,
    alpha_tilde: f32,
    most: f32,
) {
    let denom: f32 = idx
        .iter()
        .zip(grads)
        .map(|(i, g)| w[*i] * g.length_squared())
        .sum::<f32>()
        + alpha_tilde;
    if denom <= 1e-12 || !c.is_finite() {
        return;
    }
    let dl = (-c / denom).min(most);
    for (i, g) in idx.iter().zip(grads) {
        x[*i] += *g * (dl * w[*i]);
    }
}

/// A closure between particles `a` and `b`: XPBD on the distance
/// `|x_b − x_a| = target` (Macklin et al. 2016), the target shrinking to
/// zero at the closing speed from where the pair was at the substep's
/// start (`prev`), or should be by now (`due`). One with a `length` only
/// pulls, down to it.
fn close(
    x: &mut [Vec3],
    prev: &[Vec3],
    w: &[f32],
    [a, b]: [usize; 2],
    due: f32,
    length: f32,
    h: f32,
) {
    let (wa, wb) = (w[a], w[b]);
    let target = closure_target(prev[b].distance(prev[a]), due, length, h);
    let d = x[b] - x[a];
    let len = d.length();
    let denom = wa + wb + CLOSURE_COMPLIANCE / (h * h);
    if len <= 1e-9 || denom <= 1e-12 || (length > 0.0 && len <= target) {
        return;
    }
    let n = d / len;
    let dl = (len - target) / denom;
    x[a] += n * (dl * wa);
    x[b] -= n * (dl * wb);
}

/// A buttoned band's point held on the other band (docs/physics.md,
/// "Closures"), `q` its point there and `n` that cloth's normal: XPBD
/// on the sliding `(p − q)` across `n`, with [`BAND_COMPLIANCE`] (the
/// bands do not tear apart between the buttons while the seams close),
/// then on `side·(p − q)·n ≥ gap` without compliance (they stay in
/// order), the normal held constant as between garments
/// ([`crate::layers`]). A point already on the wrong side at the
/// substep's start comes back at most at [`RECOVERY_SPEED`].
fn stack(x: &mut [Vec3], prev: &[Vec3], w: &[f32], thickness: &[f32], s: &Stack, h: f32) {
    let p = s.particle as usize;
    let t = s.triangle.map(|v| v as usize);
    let foot = |x: &[Vec3]| -> (Vec3, Vec3) {
        let [a, b, c] = t.map(|v| x[v]);
        let n = (b - a).cross(c - a).normalize_or_zero();
        (a * s.bary[0] + b * s.bary[1] + c * s.bary[2], n)
    };
    let (q, n) = foot(x);
    let wq = t
        .iter()
        .zip(s.bary)
        .map(|(v, b)| b * b * w[*v])
        .sum::<f32>();
    if n == Vec3::ZERO || w[p] + wq <= 1e-12 {
        return;
    }
    let apply = |x: &mut [Vec3], push: Vec3| {
        x[p] += push * w[p];
        for (v, b) in t.iter().zip(s.bary) {
            x[*v] -= push * (b * w[*v]);
        }
    };
    let d = x[p] - q;
    let sliding = d - n * d.dot(n);
    apply(x, -sliding / (w[p] + wq + BAND_COMPLIANCE / (h * h)));

    let (q, n) = foot(x);
    let side = if s.outside { 1.0 } else { -1.0 };
    let sheet = t.iter().map(|v| thickness[*v]).sum::<f32>() / 3.0;
    let gap = (thickness[p] + sheet) / 2.0;
    let mut depth = gap - side * (x[p] - q).dot(n);
    if depth <= 0.0 {
        return;
    }
    let (q0, n0) = foot(prev);
    if side * (prev[p] - q0).dot(n0) < 0.0 {
        depth = depth.min(RECOVERY_SPEED * h);
    }
    apply(x, n * (side * depth / (w[p] + wq)));
}

/// An elastic segment: XPBD on `|x_b − x_a| ≤ target` (it only pulls),
/// with the compliance of a spring of `stiffness / target` N/m.
/// An elastic segment: pulls its ends to `target` apart if they are
/// further, and adds its tension (N) to their `press`.
fn stretch(
    x: &mut [Vec3],
    w: &[f32],
    press: &mut [Vec3],
    link: &ElasticLink,
    target: f32,
    h2: f32,
) {
    let [a, b] = link.v.map(|i| i as usize);
    let d = x[b] - x[a];
    let len = d.length();
    if len <= target || len <= 1e-9 {
        return;
    }
    let n = d / len;
    let tension = n * (link.stiffness * (len - target) / target);
    press[a] += tension;
    press[b] -= tension;
    project(
        x,
        w,
        &[a, b],
        &[-n, n],
        len - target,
        target / link.stiffness / h2,
    );
}

fn membrane(x: &mut [Vec3], w: &[f32], m: &Membrane, h2: f32) {
    let [i0, i1, i2] = m.v.map(|i| i as usize);
    let idx = [i0, i1, i2];
    let deform = |x: &[Vec3], c: Vec2| (x[i1] - x[i0]) * c.x + (x[i2] - x[i0]) * c.y;
    for (coef, alpha) in [(m.cu, m.alpha_u), (m.cv, m.alpha_v)] {
        let f = deform(x, coef);
        let len = f.length();
        if len > 1e-9 {
            let n = f / len;
            let (g1, g2) = (n * coef.x, n * coef.y);
            // Compressed (a positive multiplier), up to the buckling load.
            let grads = [-(g1 + g2), g1, g2];
            project_up_to(x, w, &idx, &grads, len - 1.0, alpha / h2, m.buckling * h2);
        }
    }
    let (fu, fv) = (deform(x, m.cu), deform(x, m.cv));
    let g1 = fv * m.cu.x + fu * m.cv.x;
    let g2 = fv * m.cu.y + fu * m.cv.y;
    project(
        x,
        w,
        &idx,
        &[-(g1 + g2), g1, g2],
        fu.dot(fv),
        m.alpha_s / h2,
    );
}

fn bend(x: &mut [Vec3], w: &[f32], hinge: &Hinge, alpha: f32, h2: f32) {
    let idx = hinge.v.map(|i| i as usize);
    let Some((theta, grads)) = dihedral(idx.map(|i| x[i])) else {
        return;
    };
    // Measured from folded over, it is the same whichever side it opens to.
    let off = if hinge.folded {
        theta - std::f32::consts::PI.copysign(theta)
    } else {
        theta
    };
    project(x, w, &idx, &grads, off, alpha / h2);
}
