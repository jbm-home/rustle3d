//! What the engine keeps of the loaded simulation, outside the bridge's
//! public API (the code generator exposes everything in `api`).

use std::time::{Duration, Instant};

use r3d_commands::fit::FitMap;
use r3d_core::{EdgeId, PanelId, PointId, SeamId};
use r3d_geom::DVec2;

/// Pattern edits not yet carried into the running simulation.
pub(crate) struct Sync {
    pub pending: bool,
    pub last: Instant,
}

impl Default for Sync {
    fn default() -> Self {
        Self {
            pending: false,
            last: Instant::now(),
        }
    }
}

/// How often pattern edits are carried into the running simulation at
/// most: each rebuild remeshes and restarts the solver.
pub(crate) const RESYNC_EVERY: Duration = Duration::from_millis(100);

/// Pick radius on the cloth (physical pixels).
pub(crate) const PICK_PX: f32 = 24.0;

/// Cloth under a pressed pointer, and what dragging it does.
#[derive(Clone, Copy)]
pub(crate) struct Held {
    pub particle: usize,
    /// Where it was when pressed: the dragging plane goes through it.
    pub anchor: glam::Vec3,
    pub tool: Tool,
}

#[derive(Clone, Copy)]
pub(crate) enum Tool {
    /// Pull the cloth. The grab starts on the first move, so a simple
    /// click only selects.
    Pull { pulling: bool },
    /// Lengthen or shorten the garment at an open edge (`edge.lengthen`):
    /// `applied` mm so far.
    Length { edge: EdgeId, applied: f64 },
    /// Take in or let out a seam (`seam.take_in`), at one end (`at`) or
    /// along all of it: `applied` mm so far.
    Fit {
        seam: SeamId,
        at: Option<PointId>,
        applied: f64,
    },
    /// Move a piece around the body (`panel.place`): its placement when
    /// the drag started, and whether the drape was running.
    Move {
        panel: PanelId,
        from: r3d_core::Placement,
        running: bool,
    },
    /// On the board: move a corner (`point.move`) from where it was; `grab`
    /// is where the pointer pressed (mm).
    Corner {
        point: PointId,
        from: DVec2,
        grab: DVec2,
    },
    /// On the board: move an edge (`edge.move`), `applied` mm so far.
    Edge {
        edge: EdgeId,
        grab: DVec2,
        applied: DVec2,
    },
    /// On the board: move a whole piece (`panel.translate`), `applied` mm
    /// so far.
    Piece {
        panel: PanelId,
        grab: DVec2,
        applied: DVec2,
    },
    /// On the board: slide the point where a piece's print is matched
    /// along its seam (`panel.match_print`), held on side b, or a.
    PrintMark {
        panel: PanelId,
        seam: SeamId,
        on_b: bool,
        /// Where along side a it was (mm).
        from: f64,
    },
}

/// On the board, corners within this distance of the pointer are picked
/// before edges (px).
pub(crate) const CORNER_PICK_PX: f64 = 10.0;
/// How close (pixels) a dragged corner must come to something to snap.
pub(crate) const SNAP_PX: f64 = 8.0;

/// What ⇧-dragging a particle on a contour edge adjusts.
#[derive(Clone, Copy)]
pub(crate) enum Adjust {
    Length(EdgeId),
    Fit(SeamId, Option<PointId>),
}

/// Along a seam, grabbing within this fraction of an end adjusts that end
/// only.
pub(crate) const SEAM_END: f32 = 0.3;

/// A cloth particle under the cursor.
pub(crate) struct Hit {
    pub particle: usize,
    pub position: glam::Vec3,
    pub panel: Option<PanelId>,
}

/// The body's surface as it is now (posed while it moves), with its
/// form.
pub(crate) type LiveBody = (Vec<glam::Vec3>, std::sync::Arc<r3d_commands::drape::Form>);

/// A click near a contour edge selects it: on the board (physical pixels)
/// and on the garment (mm on the pattern).
pub(crate) const EDGE_PICK_PX: f64 = 10.0;
pub(crate) const EDGE_PICK_MM: f64 = 20.0;

/// Points of a line drawn on the garment are kept this far apart on the
/// pattern (mm).
pub(crate) const STROKE_STEP_MM: f64 = 8.0;

/// Where a ray meets the cloth.
pub(crate) struct ClothHit {
    pub panel: PanelId,
    /// The point on the panel's pattern (mm).
    pub at: r3d_geom::DVec2,
    /// The point in space (m).
    pub point: glam::Vec3,
}

/// Ray / triangle intersection (Möller & Trumbore, "Fast, minimum storage
/// ray-triangle intersection", 1997): distance along the ray and the
/// barycentric weights of `b` and `c`. Both faces count.
pub(crate) fn ray_triangle(
    origin: glam::Vec3,
    dir: glam::Vec3,
    a: glam::Vec3,
    b: glam::Vec3,
    c: glam::Vec3,
) -> Option<(f32, f32, f32)> {
    let (e1, e2) = (b - a, c - a);
    let p = dir.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-12 {
        return None;
    }
    let inv = 1.0 / det;
    let s = origin - a;
    let u = s.dot(p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let w = dir.dot(q) * inv;
    if w < 0.0 || u + w > 1.0 {
        return None;
    }
    let t = e2.dot(q) * inv;
    (t > 0.0).then_some((t, u, w))
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    #[test]
    fn plain_grey_hides_the_colour_the_print_and_the_sheerness() {
        let mut session = r3d_commands::Session::new(r3d_core::Project::new("t"));
        for step in [
            serde_json::json!({"type": "panel.create_rect", "width": 100, "height": 100}),
            serde_json::json!({"type": "garment.set_fabric", "fabric": "tulle"}),
            serde_json::json!({"type": "garment.set_color", "color": "#FF0000"}),
        ] {
            let step = r3d_commands::Step::from_value(step).unwrap_or_else(|e| panic!("{e}"));
            session.run_step(&step).unwrap_or_else(|e| panic!("{e}"));
        }
        let project = session.project();
        let pieces = project.panels().keys().map(|panel| ClothPiece {
            panel: *panel,
            cloth: project.cloth_ref(*panel),
            mesh: r3d_render::Mesh::default(),
            print: None,
            relief: None,
            overlays: Vec::new(),
        });
        for piece in pieces {
            let fabric = piece.drawn(project, ClothView::Fabric, None).material;
            assert!(fabric.opacity < 1.0 && fabric.base[1] < 0.1);
            // Selected or not.
            for tint in [None, Some([0.0, 0.0, 1.0, 1.0])] {
                let grey = piece.drawn(project, ClothView::Grey, tint);
                assert_eq!(grey.material.base, PLAIN_GREY);
                assert_eq!(grey.material.opacity, 1.0);
                assert_eq!(grey.material.sheen_amount, 0.0);
                assert!(grey.print.is_none() && grey.relief.is_none());
            }
        }
    }

    #[test]
    fn rays_hit_triangles_with_barycentric_weights() {
        let (a, b, c) = (Vec3::ZERO, Vec3::X, Vec3::Y);
        let hit = ray_triangle(Vec3::new(0.25, 0.5, 1.0), -Vec3::Z, a, b, c);
        let (t, u, w) = hit.unwrap_or_default();
        assert!((t - 1.0).abs() < 1e-6 && (u - 0.25).abs() < 1e-6 && (w - 0.5).abs() < 1e-6);
        assert!(ray_triangle(Vec3::new(0.8, 0.8, 1.0), -Vec3::Z, a, b, c).is_none());
        assert!(ray_triangle(Vec3::new(0.2, 0.2, 1.0), Vec3::Z, a, b, c).is_none());
    }
}

/// What the 3D view shows of the cloth's surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ClothView {
    /// Its fabric: colour, print, relief, sheen.
    #[default]
    Fabric,
    /// One matt grey for every garment, to judge the shape (spec 64).
    Grey,
    /// The colours of a fit map (spec 24).
    Fit(FitMap),
}

/// The plain grey of [`ClothView::Grey`] (sRGB).
const PLAIN_GREY: [f32; 4] = [0.72, 0.72, 0.72, 1.0];

impl ClothView {
    /// `fabric`, `grey`, or a fit map's name.
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        match name {
            "fabric" => Some(ClothView::Fabric),
            "grey" => Some(ClothView::Grey),
            _ => FitMap::from_name(name).map(ClothView::Fit),
        }
    }

    pub(crate) fn fit_map(self) -> Option<FitMap> {
        match self {
            ClothView::Fit(map) => Some(map),
            ClothView::Fabric | ClothView::Grey => None,
        }
    }
}

/// One piece of the cloth, or a bias binding on it, as the views draw it:
/// its panel, its mesh (with
/// texture coordinates when its cloth has a print or a relief, or it has
/// images), that print and relief, and the images on it.
#[derive(Debug)]
pub(crate) struct ClothPiece {
    pub panel: PanelId,
    /// The cloth it is cut in: its panel's, or its binding's.
    pub cloth: Option<r3d_core::ClothRef>,
    pub mesh: r3d_render::Mesh,
    pub print: Option<std::sync::Arc<r3d_commands::prints::PrintImage>>,
    pub relief: Option<r3d_commands::reliefs::ClothRelief>,
    pub overlays: Vec<r3d_render::Overlay>,
}

impl ClothPiece {
    pub(crate) fn printed(&self) -> Option<r3d_render::Printed<'_>> {
        self.print.as_ref().map(|p| r3d_render::Printed {
            key: p.key,
            texture: &p.texture,
            openwork: p.openwork,
        })
    }

    pub(crate) fn relief_map(&self) -> Option<r3d_render::ReliefMap<'_>> {
        relief_map(self.relief.as_ref())
    }

    /// Its fabric's look in the 3D view, without its print.
    fn fabric(&self, project: &r3d_core::Project) -> r3d_render::Material {
        let cloth = self.cloth.and_then(|at| project.cloth(at));
        r3d_render::Material::fabric(
            cloth.map(|c| c.fabric).unwrap_or_default(),
            cloth.and_then(|c| c.color.as_deref()),
        )
    }

    /// Its fabric's look in the 3D view, the print over it.
    pub(crate) fn material(&self, project: &r3d_core::Project) -> r3d_render::Material {
        let material = self.fabric(project);
        match &self.print {
            Some(p) => material.printed(p.mean_rgb),
            None => material,
        }
    }

    /// How the 3D view draws it. `tint`: the selection's colour, when the
    /// piece is selected; a fit map and the plain grey keep theirs.
    pub(crate) fn drawn(
        &self,
        project: &r3d_core::Project,
        view: ClothView,
        tint: Option<[f32; 4]>,
    ) -> r3d_render::Draw<'_> {
        let (material, print, relief, overlays) = match view {
            ClothView::Fabric => {
                let material = self.material(project);
                (
                    match tint {
                        Some(colour) => material.tinted(colour, 0.45),
                        None => material,
                    },
                    self.printed(),
                    self.relief_map(),
                    &self.overlays[..],
                )
            }
            ClothView::Grey => (
                r3d_render::Material::matte(PLAIN_GREY, PLAIN_GREY, 0.0),
                None,
                None,
                &[][..],
            ),
            // Its colours, no sheen and nothing over them.
            ClothView::Fit(_) => (
                r3d_render::Material {
                    sheen_amount: 0.0,
                    ..self.fabric(project)
                },
                None,
                None,
                &[][..],
            ),
        };
        r3d_render::Draw {
            mesh: &self.mesh,
            material,
            print,
            relief,
            overlays,
        }
    }

    /// Its fabric's surface in photos, coloured as the print on average.
    pub(crate) fn surface(&self, project: &r3d_core::Project) -> r3d_render::photo::Surface {
        let cloth = self.cloth.and_then(|at| project.cloth(at));
        let mean = self.print.as_ref().map(|p| format!("#{:06X}", p.mean_rgb));
        r3d_render::photo::Surface::fabric(
            cloth.map(|c| c.fabric).unwrap_or_default(),
            mean.as_deref().or(cloth.and_then(|c| c.color.as_deref())),
        )
    }
}

/// `relief` as the renderers take it.
pub(crate) fn relief_map(
    relief: Option<&r3d_commands::reliefs::ClothRelief>,
) -> Option<r3d_render::ReliefMap<'_>> {
    relief.map(|r| r3d_render::ReliefMap {
        key: r.image.key,
        texture: &r.image.texture,
        strength: r.strength,
        roughness: r.roughness_factor,
    })
}

/// The marks of the garments shown in the 3D view on the loaded drape,
/// and what they were found for.
pub(crate) struct MarksFor {
    /// The document's revision.
    pub revision: u64,
    /// The garments hidden in the 3D view (spec 60).
    pub hidden: std::collections::BTreeSet<r3d_core::GarmentId>,
    pub marks: std::sync::Arc<r3d_commands::drape::ClothMarks>,
}

/// The cloths' prints as the board fills pieces with them.
pub(crate) fn board_prints(
    prints: &std::collections::HashMap<
        r3d_core::ClothRef,
        std::sync::Arc<r3d_commands::prints::PrintImage>,
    >,
) -> Vec<r3d_render::board::BoardPrint> {
    prints
        .iter()
        .map(|(cloth, p)| r3d_render::board::BoardPrint {
            cloth: *cloth,
            key: p.key,
            texture: p.texture.clone(),
            aspect: p.aspect,
            openwork: p.openwork,
        })
        .collect()
}
