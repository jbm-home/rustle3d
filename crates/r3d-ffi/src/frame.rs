//! What a view's frame is drawn from. A view whose key has not changed
//! since its last frame is not drawn again: an idle app costs nothing.

use std::collections::BTreeSet;

use glam::Vec3;
use r3d_core::{ClothRef, DetailId, EdgeId, GarmentId, PanelId};
use r3d_render::board::{BoardView, Pointed};
use r3d_render::{OrbitCamera, Theme};

use crate::cloth::ClothView;

/// What the views light up: the selection, or in its place what a tool's
/// dialog picks (spec 71).
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Picked {
    pub edges: Vec<EdgeId>,
    pub panels: Vec<PanelId>,
    /// Picked for the other thing the tool asks for.
    pub paler: Vec<PanelId>,
    pub pointed: Option<Pointed>,
}

/// Every input of a frame: the same key, the same picture.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FrameKey {
    /// The document's revision.
    pub revision: u64,
    pub size: (u32, u32),
    pub theme: Theme,
    pub picked: Picked,
    /// Each cloth's print, by the key that changes with its pixels.
    pub prints: Vec<(ClothRef, u64)>,
    /// Each cloth's relief, the same way.
    pub reliefs: Vec<(ClothRef, u64)>,
    /// Each image on a piece, the same way.
    pub images: Vec<(DetailId, u64)>,
    pub shown: Shown,
}

/// What only one kind of view is drawn from.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Shown {
    Board {
        /// `None` fits the pattern (which the revision covers).
        view: Option<BoardView>,
        sizes: bool,
    },
    Garment {
        camera: OrbitCamera,
        /// The simulation's publication serial: the cloth, the time (so
        /// the moving body), the loaded drape.
        sim: u64,
        /// The fitted avatar drawn (`FormKey::id`), `None` while fitting.
        avatar: Option<u64>,
        cloth_view: ClothView,
        tape: Option<Vec<(Vec3, Vec3)>>,
        /// The garments hidden in the view (spec 60).
        hidden: BTreeSet<GarmentId>,
        /// A finished photo shown, by its samples.
        photo: Option<u32>,
    },
}
