//! What the solver simulates: plain data, built by the caller from the
//! document (the "sim bridge"), so the solver knows nothing of patterns.

use glam::{Vec2, Vec3};

use crate::collide::StaticMesh;
use crate::fabric::FabricParams;
use crate::motion::{BodyMotion, SkinPoint};

/// A cloth vertex.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Particle {
    /// Initial position (m).
    pub position: Vec3,
    /// Rest position on the flat pattern (m): the shape the cloth wants.
    pub rest: Vec2,
    /// Held in place (infinite mass), or carried along ([`Follower`]).
    pub pinned: bool,
}

/// A pinned particle that goes along with a point of a moving body's skin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Follower {
    pub particle: u32,
    /// Where it is while the body stands in its rest pose (m).
    pub place: Vec3,
    pub on: SkinPoint,
}

/// A cloth triangle. Its normal `(b − a) × (c − a)` points out of its
/// garment (the pattern seen from its right side): contacts between
/// garments ([`crate::layers`]) keep each garment on the outer face of
/// those worn under it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Triangle {
    pub vertices: [u32; 3],
    /// Index into [`SimScene::fabrics`].
    pub fabric: u16,
    /// The garment it belongs to, numbered from the body out: a garment
    /// is worn over those with lower numbers, but for the
    /// [`SimScene::pairs`]. Cloth of different
    /// garments touches through thin layer contacts ([`crate::layers`]),
    /// cloth of one garment through particle repulsion
    /// ([`crate::selfcollide`]).
    pub garment: u16,
    /// Warp (grainline) direction on the pattern, unit length.
    pub warp: Vec2,
}

/// How two layers ([`Triangle::garment`]) lie to each other, whatever their
/// numbers. A buttoned front lies over the other one with a facing between
/// them, and beside the back that both are sewn to: no numbering says all
/// three (docs/physics.md, "Buttoned fronts, both faced").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerPair {
    /// Side by side: one cloth, whose particles repel each other.
    Beside([u16; 2]),
    /// The first is worn under the second.
    Under([u16; 2]),
}

/// Two points held together by a closure: a button through its
/// buttonhole, or a closed stretch of zipper. A stiff tie that closes at
/// a bounded speed ([`crate::solver::CLOSING_SPEED`]), so a garment can be
/// fastened at any time, not only while its seams close.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Closure {
    pub pair: [u32; 2],
    /// The cloth within this distance of each end, on its pattern (m),
    /// lies on the cloth around the other end on purpose (a cuff's lap
    /// buttoned over the other end; bands buttoned by several buttons are
    /// [`Stack`]ed instead): the two patches do not repel each other.
    /// 0: only the usual neighbourhood of a seam.
    pub overlap: f32,
    /// The closure holds its two points no farther than this apart (m), as
    /// a button's shank does over what lies under the buttonhole. 0: held
    /// at one point.
    pub length: f32,
}

/// A point of a buttoned band kept on its side of the band buttoned to
/// it (docs/physics.md, "Closures"): the band with the buttonholes lies
/// over the one with the buttons, from the neck down to the hem. The
/// point of the other band it lies on is fixed by the pattern: `bary` in
/// `triangle` (its vertices as in [`SimScene::triangles`], facing out).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stack {
    pub particle: u32,
    pub triangle: [u32; 3],
    pub bary: [f32; 3],
    /// The particle belongs on the outer face of the triangle's cloth
    /// (it is on the buttonhole band); else on its inner face.
    pub outside: bool,
}

/// An elastic sewn along a line of particles (in order along it): it
/// pulls each stretch of the line to `ratio` of its length on the pattern
/// (docs/physics.md, "Elastic").
#[derive(Debug, Clone, PartialEq)]
pub struct ElasticLine {
    pub particles: Vec<u32>,
    /// Relaxed length over the line's length on the pattern (0–1].
    pub ratio: f32,
    /// Newtons per unit strain.
    pub stiffness: f32,
}

/// A bone sewn along a line of particles (in order along it): a narrow
/// strip, straight at rest, that keeps its length and resists bending
/// (docs/physics.md, "Bones").
#[derive(Debug, Clone, PartialEq)]
pub struct BoneLine {
    pub particles: Vec<u32>,
    /// From each particle to the next on the pattern (m), a hoop's last one
    /// to its first.
    pub lengths: Vec<f32>,
    /// The strip's bending stiffness E·I (N·m²).
    pub bending: f32,
    /// A hoop: its ends are joined.
    pub closed: bool,
    /// What it weighs a metre (kg); 0: too little to count.
    pub kg_per_m: f32,
}

/// A complete scene.
#[derive(Debug, Clone, Default)]
pub struct SimScene {
    pub particles: Vec<Particle>,
    pub triangles: Vec<Triangle>,
    pub fabrics: Vec<FabricParams>,
    /// Vertex pairs sewn together.
    pub seams: Vec<[u32; 2]>,
    /// Vertex pairs held by a closure (a button, a closed zipper).
    pub closures: Vec<Closure>,
    /// Buttoned bands kept in order, point for point.
    pub stacks: Vec<Stack>,
    /// Elastics along lines of particles.
    pub elastics: Vec<ElasticLine>,
    /// Bones along lines of particles.
    pub bones: Vec<BoneLine>,
    /// Mesh edges that bend differently from the cloth around them (a
    /// quilting's stitched lines): their two particles and the bending
    /// rigidity there (N·m).
    pub creases: Vec<([u32; 2], f32)>,
    /// Mesh edges where the cloth is folded over at rest, a lapel's roll
    /// line (docs/physics.md, "A folded lapel").
    pub folds: Vec<[u32; 2]>,
    /// How layers lie where their numbers do not say it.
    pub pairs: Vec<LayerPair>,
    /// The body, if any.
    pub collider: Option<StaticMesh>,
    /// How the body's parts move; `None`: it stands still. Needs a
    /// collider built with its parts.
    pub motion: Option<BodyMotion>,
    /// Pinned particles the moving body carries.
    pub followers: Vec<Follower>,
    /// Collide with the ground, the plane at this height (m).
    pub ground: Option<f32>,
    /// No gravity: an object shown in the shape its seams give it rather
    /// than hanging (docs/physics.md, "Objects").
    pub weightless: bool,
    /// Pressure pushing the cloth closed all around towards its right
    /// side, as stuffing does (Pa); 0: none.
    pub pressure: f32,
}
