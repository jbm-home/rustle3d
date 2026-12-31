//! The 2D pattern board: grid, filled panels, outlines, notches, internal
//! lines and selection, in board millimetres (y up).

use bytemuck::{Pod, Zeroable};
use glam::camera::rh::proj::directx;
use r3d_core::{EdgeId, PanelId, Project};
use r3d_geom::{Aabb, DVec2, polygon};
use wgpu::util::DeviceExt;

use crate::gpu::Gpu;
use crate::print::{Kind, PrintCache};
use crate::targets::Attachments;
use crate::theme::{PIECE_COLORS, Rgba, SEAM_COLORS, Theme, WARNING};
use crate::{MSAA_SAMPLES, Target};

const NOTCH_MM: f64 = 6.0;
/// Stitches shorter than this on screen (px) are drawn as a line.
const STITCH_MIN_PX: f64 = 4.0;
/// Zippers on the board: a brass tone, readable on both themes.
const ZIPPER: Rgba = crate::theme::hex(0xB8862B);
/// Elastic: a muted teal zigzag, apart from seams and trims.
const ELASTIC: Rgba = crate::theme::hex(0x2F8F83);
const MINOR_GRID_MM: f64 = 10.0;
const MAJOR_GRID_MM: f64 = 100.0;

/// What the board shows for one panel, extracted from the document.
#[derive(Debug, Clone, PartialEq)]
pub struct BoardPanel {
    pub id: PanelId,
    /// Index into [`Theme::pieces`].
    pub color: usize,
    /// Flattened contour, counter-clockwise.
    pub outline: Vec<DVec2>,
    /// Flattened holes.
    pub holes: Vec<Vec<DVec2>>,
    /// The fill: points and triangles over them.
    pub fill: Vec<DVec2>,
    pub triangles: Vec<[u32; 3]>,
    pub internal_lines: Vec<Vec<DVec2>>,
    /// Notch position and outward normal.
    pub notches: Vec<(DVec2, DVec2)>,
    /// The panel's outline in the other sizes of the project's range (the
    /// graded nest), and whether each is the size shown in 3D.
    pub sizes: Vec<(Vec<DVec2>, bool)>,
    /// Its cloth's print (index into [`BoardScene::prints`]) and where
    /// each fill point falls on it.
    pub print: Option<(usize, Vec<[f32; 2]>)>,
    /// The images on it, from the bottom one to the top one.
    pub images: Vec<BoardImage>,
}

/// An image placed on a piece: its pixels, a key that changes with them,
/// and where each fill point of the piece falls on it (0 to 1 inside).
#[derive(Debug, Clone, PartialEq)]
pub struct BoardImage {
    pub key: u64,
    pub texture: std::sync::Arc<r3d_core::Texture>,
    pub uvs: Vec<[f32; 2]>,
}

/// A cloth's print for the board: its pixels, a key that changes with
/// them, and the image's height over width.
#[derive(Debug, Clone, PartialEq)]
pub struct BoardPrint {
    pub cloth: r3d_core::ClothRef,
    pub key: u64,
    pub texture: std::sync::Arc<r3d_core::Texture>,
    pub aspect: f64,
    /// Lace: the piece's plain fill shows where it is transparent.
    pub openwork: bool,
}

/// What is under the pointer while a tool's dialog picks (spec 71).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pointed {
    Edge(EdgeId),
    Piece(PanelId),
}

/// Everything the board draws.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BoardScene {
    pub panels: Vec<BoardPanel>,
    pub selected: Vec<PanelId>,
    /// Every contour and hole edge, for picking.
    pub edges: Vec<BoardEdge>,
    /// Every seam side, to draw.
    pub seam_sides: Vec<BoardSeamSide>,
    /// Edges picked (one, or two to constrain together).
    pub selected_edges: Vec<EdgeId>,
    /// Pieces picked for the other thing a tool asks for, drawn paler.
    pub paler: Vec<PanelId>,
    /// What a click would pick, under the pointer.
    pub pointed: Option<Pointed>,
    /// Construction lines: each the line through two points, drawn across
    /// the board.
    pub guides: Vec<[DVec2; 2]>,
    /// Symmetric pieces' axes, between the drawn half's two ends, and
    /// lapels' roll lines.
    pub axes: Vec<[DVec2; 2]>,
    /// The cloths' prints the pieces are filled with.
    pub prints: Vec<BoardPrint>,
    pub buttons: Vec<BoardButton>,
    pub zippers: Vec<BoardZipper>,
    /// Bias bindings' bands.
    pub bindings: Vec<BoardBinding>,
    /// Where each elastic runs (mm).
    pub elastics: Vec<Vec<DVec2>>,
    /// Topstitches and bones' channels, then quiltings' stitched lines.
    pub topstitches: Vec<BoardTopstitch>,
    /// Each interfacing's outline (mm), hatched.
    pub interfacings: Vec<Vec<DVec2>>,
    /// Where prints are matched on seams, drawn with the seam picked.
    pub print_marks: Vec<BoardPrintMark>,
}

/// The point of a seam where a print is matched.
#[derive(Debug, Clone, PartialEq)]
pub struct BoardPrintMark {
    /// The seam's edges, on both pieces.
    pub edges: Vec<EdgeId>,
    /// The point on each piece (mm).
    pub at: [DVec2; 2],
}

/// A bias binding on one piece: its band between the edge and its inner
/// border, point for point (mm), in its cloth's colour (`0xRRGGBB`).
#[derive(Debug, Clone, PartialEq)]
pub struct BoardBinding {
    pub outer: Vec<DVec2>,
    pub inner: Vec<DVec2>,
    pub rgb: u32,
}

/// A topstitch on the board: its rows (mm), its stitch length (mm), its
/// thread's colour (`0xRRGGBB`) and width (mm).
#[derive(Debug, Clone, PartialEq)]
pub struct BoardTopstitch {
    pub rows: Vec<Vec<DVec2>>,
    pub stitch_mm: f64,
    pub rgb: u32,
    pub width_mm: f64,
}

/// A button and its buttonhole on the board (mm).
#[derive(Debug, Clone, PartialEq)]
pub struct BoardButton {
    pub id: r3d_core::ButtonId,
    pub at: DVec2,
    pub diameter: f64,
    /// The buttonhole: where the button sits, then the slit's other end.
    pub slit: [DVec2; 2],
    pub closed: bool,
}

/// A zipper on the board: its two sides from the bottom stop, a line per
/// stretch (mm), and the share closed from there (0–1).
#[derive(Debug, Clone, PartialEq)]
pub struct BoardZipper {
    pub id: r3d_core::ZipperId,
    pub sides: [Vec<Vec<DVec2>>; 2],
    pub closed: f64,
}

/// A contour edge on the board.
#[derive(Debug, Clone, PartialEq)]
pub struct BoardEdge {
    pub id: EdgeId,
    pub panel: PanelId,
    /// From its start to its end (mm).
    pub points: Vec<DVec2>,
}

/// One side of a seam on the board.
#[derive(Debug, Clone, PartialEq)]
pub struct BoardSeamSide {
    /// Index of the seam (both sides share one colour).
    pub index: usize,
    /// Where it runs, in the direction the seam walks it (mm).
    pub points: Vec<DVec2>,
    /// The two sides differ in length by more than [`SEAM_TOLERANCE_MM`]
    /// beyond the seam's ease.
    pub mismatch: bool,
    /// How many seams drawn before it run along the same line.
    pub beside: usize,
}

/// How far apart seams along the same line are drawn (px).
const SEAM_STEP_PX: f64 = 5.0;

impl BoardSeamSide {
    /// Whether both run along the same line, either way.
    fn same_line(&self, other: &Self) -> bool {
        let meet = |a: Option<&DVec2>, b: Option<&DVec2>| matches!((a, b), (Some(a), Some(b)) if a.distance(*b) < 1e-6);
        let (a, b) = (&self.points, &other.points);
        a.len() == b.len()
            && ((meet(a.first(), b.first()) && meet(a.last(), b.last()))
                || (meet(a.first(), b.last()) && meet(a.last(), b.first())))
    }

    /// Its line, moved `step` (mm) aside per seam before it there.
    fn drawn(&self, step: f64) -> Vec<DVec2> {
        let (Some(first), Some(last)) = (self.points.first(), self.points.last()) else {
            return Vec::new();
        };
        // The same side whichever way each seam runs.
        let ahead = (first.x, first.y) < (last.x, last.y);
        let by = self.beside as f64 * if ahead { step } else { -step };
        let at = |i: usize| self.points.get(i).copied();
        (0..self.points.len())
            .filter_map(|i| {
                let p = at(i)?;
                let along = at(i + 1).unwrap_or(p) - i.checked_sub(1).and_then(at).unwrap_or(p);
                Some(p + along.normalize_or_zero().perp() * by)
            })
            .collect()
    }
}

/// Seam sides whose lengths differ by more than this are flagged (mm).
pub const SEAM_TOLERANCE_MM: f64 = 2.0;

/// The matches made on seams between printed pieces.
fn print_marks(project: &Project) -> Vec<BoardPrintMark> {
    let mark = |(id, panel): (&PanelId, &r3d_core::Panel)| {
        let r3d_core::PrintMatch::Seam { id: seam, .. } = panel.print.follows? else {
            return None;
        };
        project.cloth_of(*id)?.print.as_ref()?;
        let seam = project.seams().get(&seam)?;
        let f = project.print_followed(*id)?;
        Some(BoardPrintMark {
            edges: [&seam.a.edges[..], &seam.b.edges].concat(),
            at: [f.here, f.there],
        })
    };
    project.panels().iter().filter_map(mark).collect()
}

impl BoardScene {
    pub fn from_project(project: &Project, selected: &[PanelId]) -> Self {
        let order: Vec<PanelId> = project.panels().keys().copied().collect();
        let color_of = |id: PanelId, panel: &r3d_core::Panel| {
            let owner = panel.mirror_of.as_ref().map_or(id, |l| l.source);
            order.iter().position(|p| *p == owner).unwrap_or_default() % PIECE_COLORS
        };
        let panels = project
            .panels()
            .iter()
            .filter_map(|(id, panel)| {
                let outline = project.panel_outline(*id)?;
                let notches = project
                    .notches()
                    .iter()
                    .filter(|(_, n)| panel.contour.contains(&n.edge))
                    .filter_map(|(nid, _)| project.notch_placement(*nid))
                    .map(|at| (at.pos, DVec2::new(at.tangent.y, -at.tangent.x)))
                    .collect();
                let internal_lines = project
                    .internal_lines()
                    .iter()
                    .filter(|(_, l)| l.panel == *id)
                    .filter_map(|(lid, _)| project.internal_line_polyline(*lid))
                    .collect();
                let holes = project.hole_outlines(*id);
                let (fill, triangles) = r3d_geom::mesh::fill(&outline, &holes)?;
                Some(BoardPanel {
                    id: *id,
                    color: color_of(*id, panel),
                    holes,
                    fill,
                    triangles,
                    outline,
                    internal_lines,
                    notches,
                    sizes: Vec::new(),
                    print: None,
                    images: Vec::new(),
                })
            })
            .collect();
        let edges = project
            .panels()
            .iter()
            .flat_map(|(id, panel)| {
                panel
                    .contour
                    .iter()
                    .chain(panel.holes.iter().flatten())
                    .map(move |e| (*id, *e))
            })
            .filter_map(|(panel, e)| {
                Some(BoardEdge {
                    id: e,
                    panel,
                    points: project.edge_polyline(e)?,
                })
            })
            .collect();
        let mut seam_sides: Vec<BoardSeamSide> = project
            .seams()
            .values()
            .enumerate()
            .flat_map(|(index, seam)| {
                let length = |s| project.side_length(s).unwrap_or_default();
                // A gathered seam's sides differ on purpose.
                let mismatch = !seam.gathered
                    && (length(&seam.a) - length(&seam.b) - seam.ease_mm).abs() > SEAM_TOLERANCE_MM;
                [&seam.a, &seam.b]
                    .into_iter()
                    .filter_map(move |side| {
                        Some(BoardSeamSide {
                            index,
                            points: project.side_polyline(side)?,
                            mismatch,
                            beside: 0,
                        })
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        // Seams along the same line are drawn side by side.
        for i in 1..seam_sides.len() {
            let (before, rest) = seam_sides.split_at_mut(i);
            if let Some(side) = rest.first_mut() {
                side.beside = before.iter().filter(|b| b.same_line(side)).count();
            }
        }
        let pos = |p| project.point(p).map(|p| p.pos);
        let axes = project
            .panels()
            .values()
            .filter_map(|panel| {
                let sym = panel.symmetry.as_ref()?;
                Some([pos(sym.start)?, pos(sym.end)?])
            })
            .chain(
                project
                    .panels()
                    .keys()
                    .filter_map(|id| project.lapel_line(*id)),
            )
            .collect();
        let buttons = project
            .buttons()
            .iter()
            .map(|(id, b)| BoardButton {
                id: *id,
                at: b.at,
                diameter: b.diameter_mm,
                slit: b.slit(),
                closed: b.closed,
            })
            .collect();
        let zippers = project
            .zippers()
            .iter()
            .filter_map(|(id, z)| {
                let run = |run: &[r3d_core::SeamSide]| {
                    let lines = run.iter().map(|s| project.side_polyline(s));
                    lines.collect::<Option<Vec<_>>>()
                };
                Some(BoardZipper {
                    id: *id,
                    sides: [run(&z.a)?, run(&z.b)?],
                    closed: project.zipper_closed(z),
                })
            })
            .collect();
        let bindings = project
            .bindings()
            .flat_map(|(_, b)| {
                let cloth = project.binding_cloth(b).and_then(|at| project.cloth(at));
                let rgb = cloth.map_or(0x80_8080, r3d_core::Cloth::rgb);
                project
                    .binding_runs(b)
                    .into_iter()
                    .map(move |run| BoardBinding {
                        outer: run.outer,
                        inner: run.inner,
                        rgb,
                    })
            })
            .collect();
        let elastics = project
            .elastics()
            .filter_map(|(_, e)| project.side_polyline(&e.side))
            .collect();
        let interfacings = project
            .interfacings()
            .filter_map(|(_, i)| project.interfacing_outline(i))
            .collect();
        let topstitches = project
            .sewn_rows()
            .map(|t| BoardTopstitch {
                rows: project.topstitch_rows(&t),
                stitch_mm: t.stitch_mm,
                rgb: project.thread_rgb(&t),
                width_mm: t.thread.width_mm(),
            })
            .chain(project.quiltings().map(|(_, q)| BoardTopstitch {
                rows: project.quilting_lines(q),
                stitch_mm: q.stitch_mm,
                rgb: project.quilting_rgb(q),
                width_mm: r3d_core::Thread::Normal.width_mm(),
            }))
            .collect();
        Self {
            panels,
            selected: selected.to_vec(),
            edges,
            seam_sides,
            selected_edges: Vec::new(),
            paler: Vec::new(),
            pointed: None,
            guides: project.guides().values().map(|g| [g.a, g.b]).collect(),
            axes,
            print_marks: print_marks(project),
            prints: Vec::new(),
            buttons,
            zippers,
            bindings,
            elastics,
            topstitches,
            interfacings,
        }
    }

    /// The button whose button or buttonhole is within `max_mm` of `p`.
    pub fn button_at(&self, p: DVec2, max_mm: f64) -> Option<r3d_core::ButtonId> {
        self.buttons
            .iter()
            .map(|b| {
                let [s0, s1] = b.slit;
                let d = (b.at.distance(p) - b.diameter / 2.0)
                    .max(0.0)
                    .min(r3d_geom::fit::distance_to_segment(p, s0, s1));
                (d, b.id)
            })
            .filter(|(d, _)| *d <= max_mm)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id)| id)
    }

    /// The zipper with a side within `max_mm` of `p`.
    pub fn zipper_at(&self, p: DVec2, max_mm: f64) -> Option<r3d_core::ZipperId> {
        self.zippers
            .iter()
            .map(|z| {
                let d = z
                    .sides
                    .iter()
                    .flatten()
                    .flat_map(|s| s.windows(2))
                    .filter_map(|w| match w {
                        [a, b] => Some(r3d_geom::fit::distance_to_segment(p, *a, *b)),
                        _ => None,
                    })
                    .fold(f64::MAX, f64::min);
                (d, z.id)
            })
            .filter(|(d, _)| *d <= max_mm)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id)| id)
    }

    /// The same scene with the graded nest: each piece's outline in the
    /// other sizes of `project`'s range.
    pub fn with_sizes(mut self, project: &Project) -> Self {
        let Some(g) = project.grading() else {
            return self;
        };
        for k in (0..g.sizes.len()).filter(|k| *k != g.base) {
            let sized = project.at_size(k);
            for panel in &mut self.panels {
                if let Some(outline) = sized.panel_outline(panel.id) {
                    panel.sizes.push((outline, k == g.shown));
                }
            }
        }
        self
    }

    /// Fill each piece with its cloth's print, if `prints` has it
    /// (spec 25): along its grainline, at the print's real size.
    pub fn with_prints(mut self, project: &Project, prints: Vec<BoardPrint>) -> Self {
        for panel in &mut self.panels {
            let Some(cloth) = project.cloth_ref(panel.id) else {
                continue;
            };
            let Some(at) = prints.iter().position(|p| p.cloth == cloth) else {
                continue;
            };
            let Some(frame) = prints
                .get(at)
                .and_then(|p| project.print_frame(panel.id, p.aspect))
            else {
                continue;
            };
            let uvs = panel
                .fill
                .iter()
                .map(|p| {
                    let uv = frame.uv(*p);
                    [uv.x as f32, uv.y as f32]
                })
                .collect();
            panel.print = Some((at, uvs));
        }
        self.prints = prints;
        self
    }

    /// Lay the images placed on the pieces over them (spec 66); `of`
    /// gives each one's key, pixels and proportions, if it can be read.
    pub fn with_images(
        mut self,
        project: &Project,
        of: impl Fn(r3d_core::DetailId) -> Option<(u64, std::sync::Arc<r3d_core::Texture>, f64)>,
    ) -> Self {
        for (id, image) in project.placed_images() {
            let Some(panel) = self.panels.iter_mut().find(|p| p.id == image.panel) else {
                continue;
            };
            let Some((key, texture, aspect)) = of(id) else {
                continue;
            };
            let frame = image.frame(aspect);
            let uvs = panel.fill.iter().map(|p| frame.uv(*p).as_vec2().into());
            panel.images.push(BoardImage {
                key,
                texture,
                uvs: uvs.collect(),
            });
        }
        self
    }

    /// The same scene with `edges` highlighted.
    pub fn with_selected_edges(mut self, edges: &[EdgeId]) -> Self {
        self.selected_edges = edges.to_vec();
        self
    }

    /// The same scene with the `paler` pieces and what is `pointed` at.
    pub fn with_picking(mut self, paler: &[PanelId], pointed: Option<Pointed>) -> Self {
        self.paler = paler.to_vec();
        self.pointed = pointed;
        self
    }

    /// The edge nearest to a board point, within `max_mm`.
    pub fn edge_at(&self, p: DVec2, max_mm: f64) -> Option<&BoardEdge> {
        self.edges
            .iter()
            .filter_map(|e| {
                let d = e
                    .points
                    .windows(2)
                    .map(|w| {
                        let ab = w[1] - w[0];
                        let t = if ab.length_squared() > 0.0 {
                            ((p - w[0]).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        p.distance(w[0] + ab * t)
                    })
                    .fold(f64::MAX, f64::min);
                (d <= max_mm).then_some((d, e))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, e)| e)
    }

    pub fn bounds(&self) -> Option<Aabb> {
        let all: Vec<DVec2> = self
            .panels
            .iter()
            .flat_map(|p| {
                p.outline
                    .iter()
                    .chain(p.sizes.iter().flat_map(|(o, _)| o.iter()))
                    .copied()
            })
            .collect();
        polygon::bounding_box(&all)
    }

    /// The topmost panel under a board point.
    pub fn panel_at(&self, p: DVec2) -> Option<PanelId> {
        self.panels
            .iter()
            .rev()
            .find(|panel| polygon::contains(&panel.outline, p))
            .map(|panel| panel.id)
    }
}

/// Which part of the board is visible.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoardView {
    /// Board point at the centre of the target (mm).
    pub center: DVec2,
    /// Zoom: millimetres per pixel.
    pub mm_per_px: f64,
}

impl BoardView {
    /// Fit `bounds` in a `width × height` target with a margin.
    pub fn fit(bounds: Option<Aabb>, width: u32, height: u32) -> Self {
        let Some(b) = bounds else {
            return Self {
                center: DVec2::ZERO,
                mm_per_px: 1.0,
            };
        };
        let margin_px = 48.0;
        let size = (b.max - b.min).max(DVec2::splat(1.0));
        let avail = DVec2::new(
            (width as f64 - 2.0 * margin_px).max(1.0),
            (height as f64 - 2.0 * margin_px).max(1.0),
        );
        Self {
            center: (b.min + b.max) * 0.5,
            mm_per_px: (size.x / avail.x).max(size.y / avail.y),
        }
    }

    /// Board point under a pixel (origin top-left, y down).
    pub fn to_board(&self, x: f64, y: f64, width: u32, height: u32) -> DVec2 {
        self.center + DVec2::new(x - width as f64 / 2.0, height as f64 / 2.0 - y) * self.mm_per_px
    }

    /// The pixel showing board point `p` (mm): the inverse of
    /// [`Self::to_board`].
    pub fn to_pixels(&self, p: DVec2, width: u32, height: u32) -> DVec2 {
        let d = (p - self.center) / self.mm_per_px;
        DVec2::new(width as f64 / 2.0 + d.x, height as f64 / 2.0 - d.y)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    pos: [f32; 2],
    color: [f32; 4],
}

/// A vertex of a printed fill: the tint mixed over the print (its
/// amount in alpha) and where it falls on the print.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PrintVertex {
    pos: [f32; 2],
    tint: [f32; 4],
    uv: [f32; 2],
    /// 1 for a lace, whose transparent parts show what is under.
    openwork: f32,
}

/// Triangles accumulated for one frame.
#[derive(Default)]
struct Batch {
    vertices: Vec<Vertex>,
}

impl Batch {
    fn tri(&mut self, a: DVec2, b: DVec2, c: DVec2, color: Rgba) {
        for p in [a, b, c] {
            self.vertices.push(Vertex {
                pos: [p.x as f32, p.y as f32],
                color,
            });
        }
    }

    /// A straight stroke of `width` mm with square caps.
    /// A filled disc.
    fn dot(&mut self, at: DVec2, radius: f64, color: Rgba) {
        const SIDES: usize = 16;
        let corner = |k: usize| {
            let a = std::f64::consts::TAU * k as f64 / SIDES as f64;
            at + DVec2::new(a.cos(), a.sin()) * radius
        };
        for k in 0..SIDES {
            self.tri(at, corner(k), corner(k + 1), color);
        }
    }

    fn segment(&mut self, a: DVec2, b: DVec2, width: f64, color: Rgba) {
        let Some(d) = (b - a).try_normalize() else {
            return;
        };
        let h = width / 2.0;
        let (n, e) = (d.perp() * h, d * h);
        let (p0, p1, p2, p3) = (a - e + n, a - e - n, b + e - n, b + e + n);
        self.tri(p0, p1, p2, color);
        self.tri(p0, p2, p3, color);
    }

    /// Dashes of `dash` with gaps of `gap` from `a` to `b`.
    fn dashed(&mut self, a: DVec2, b: DVec2, dash: f64, gap: f64, width: f64, color: Rgba) {
        let length = a.distance(b);
        let period = dash + gap;
        if length <= 0.0 || period <= 0.0 {
            return;
        }
        let dir = (b - a) / length;
        // At most a few thousand dashes, whatever the zoom.
        let count = (length / period).ceil().min(4000.0) as usize;
        for k in 0..count {
            let s = k as f64 * period;
            self.segment(a + dir * s, a + dir * (s + dash).min(length), width, color);
        }
    }

    fn polyline(&mut self, pts: &[DVec2], closed: bool, width: f64, color: Rgba) {
        for w in pts.windows(2) {
            self.segment(w[0], w[1], width, color);
        }
        if let (true, Some(first), Some(last)) = (closed, pts.first(), pts.last()) {
            self.segment(*last, *first, width, color);
        }
    }
}

fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

/// The point halfway along a polyline and the unit direction there.
fn midpoint(points: &[DVec2]) -> Option<(DVec2, DVec2)> {
    let total: f64 = points.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut left = total / 2.0;
    for w in points.windows(2) {
        let len = w[0].distance(w[1]);
        if len > 0.0 && left <= len {
            let dir = (w[1] - w[0]) / len;
            return Some((w[0] + dir * left, dir));
        }
        left -= len;
    }
    None
}

/// Renders the board into a texture of the format given at creation.
pub struct BoardRenderer {
    format: wgpu::TextureFormat,
    pipeline: wgpu::RenderPipeline,
    /// Printed fills, drawn between the grid and the rest.
    printed: wgpu::RenderPipeline,
    /// The images over the fills.
    laid: wgpu::RenderPipeline,
    images: PrintCache,
    prints: PrintCache,
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    attachments: Option<Attachments>,
}

impl std::fmt::Debug for BoardRenderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BoardRenderer")
            .field("format", &self.format)
            .finish()
    }
}

impl BoardRenderer {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        let device = &gpu.device;
        let shader = device.create_shader_module(wgpu::include_wgsl!("shaders/board.wgsl"));
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("board uniforms"),
            size: std::mem::size_of::<[[f32; 4]; 4]>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("board"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("board"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("board"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let prints = PrintCache::new(gpu, wgpu::ShaderStages::FRAGMENT, Kind::Print);
        let images = PrintCache::new(gpu, wgpu::ShaderStages::FRAGMENT, Kind::Overlay);
        let printed_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("board prints"),
            bind_group_layouts: &[Some(&layout), Some(prints.layout())],
            immediate_size: 0,
        });
        let make =
            |label, layout: &wgpu::PipelineLayout, vs, fs, buffer: wgpu::VertexBufferLayout<'_>| {
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(label),
                    layout: Some(layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some(vs),
                        compilation_options: Default::default(),
                        buffers: &[Some(buffer)],
                    },
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState {
                        count: MSAA_SAMPLES,
                        ..Default::default()
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some(fs),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format,
                            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    multiview_mask: None,
                    cache: None,
                })
            };
        let pipeline = make(
            "board",
            &pipeline_layout,
            "vs_main",
            "fs_main",
            wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Vertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4],
            },
        );
        let print_vertices = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<PrintVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x2, 1 => Float32x4, 2 => Float32x2, 3 => Float32
            ],
        };
        let printed = make(
            "board prints",
            &printed_layout,
            "vs_print",
            "fs_print",
            print_vertices.clone(),
        );
        let laid = make(
            "board images",
            &printed_layout,
            "vs_print",
            "fs_image",
            print_vertices,
        );
        Self {
            format,
            pipeline,
            printed,
            laid,
            images,
            prints,
            uniforms,
            bind_group,
            attachments: None,
        }
    }

    pub fn render(
        &mut self,
        gpu: &Gpu,
        target: Target<'_>,
        scene: &BoardScene,
        view: &BoardView,
        theme: &Theme,
    ) -> wgpu::SubmissionIndex {
        let Target {
            view: target,
            width,
            height,
        } = target;
        let px = view.mm_per_px;
        let half = DVec2::new(width as f64, height as f64) * 0.5 * px;
        let (lo, hi) = (view.center - half, view.center + half);
        let mut batch = Batch::default();

        // Grid: minor lines only when they are far enough apart to read.
        for (step, color) in [
            (MINOR_GRID_MM, theme.grid_minor),
            (MAJOR_GRID_MM, theme.grid_major),
        ] {
            if step / px < 6.0 {
                continue;
            }
            let mut x = (lo.x / step).floor() * step;
            while x <= hi.x {
                batch.segment(DVec2::new(x, lo.y), DVec2::new(x, hi.y), px, color);
                x += step;
            }
            let mut y = (lo.y / step).floor() * step;
            while y <= hi.y {
                batch.segment(DVec2::new(lo.x, y), DVec2::new(hi.x, y), px, color);
                y += step;
            }
        }

        // Construction lines, dashed across the whole board, in a soft
        // tint of the selection colour.
        let guide = mix(theme.board_background, theme.selection, 0.55);
        for [a, b] in &scene.guides {
            let Some(dir) = (*b - *a).try_normalize() else {
                continue;
            };
            let reach = (hi - lo).length();
            let from = *a + dir * dir.dot(view.center - *a) - dir * reach;
            batch.dashed(
                from,
                from + dir * 2.0 * reach,
                8.0 * px,
                5.0 * px,
                px,
                guide,
            );
        }
        // The fills: plain ones over the grid and the guides, then printed
        // ones, then the images on the pieces; every line goes over them.
        let mut printed: Vec<PrintVertex> = Vec::new();
        // By print, then by image: (key, first vertex, count).
        let mut runs: Vec<(u64, u32, u32)> = Vec::new();
        let mut laid: Vec<(u64, u32, u32)> = Vec::new();
        for panel in &scene.panels {
            let selected = scene.selected.contains(&panel.id);
            let tint = if selected {
                let [r, g, b, _] = theme.selection;
                [r, g, b, 0.25]
            } else {
                [0.0; 4]
            };
            let mut textured = |uvs: &[[f32; 2]], openwork: bool| {
                let first = printed.len() as u32;
                for i in panel.triangles.iter().flatten() {
                    if let (Some(p), Some(uv)) = (panel.fill.get(*i as usize), uvs.get(*i as usize))
                    {
                        printed.push(PrintVertex {
                            pos: [p.x as f32, p.y as f32],
                            tint,
                            uv: *uv,
                            openwork: f32::from(u8::from(openwork)),
                        });
                    }
                }
                (first, printed.len() as u32 - first)
            };
            let base = theme.pieces[panel.color % PIECE_COLORS];
            let fill = if selected {
                mix(base, theme.selection, 0.18)
            } else if scene.paler.contains(&panel.id) {
                mix(base, theme.selection, 0.07)
            } else {
                base
            };
            let print = panel
                .print
                .as_ref()
                .and_then(|(at, uvs)| Some((scene.prints.get(*at)?, uvs)))
                .filter(|(_, uvs)| uvs.len() == panel.fill.len());
            if let Some((print, uvs)) = print {
                self.prints.prepare(gpu, print.key, &print.texture);
                let (first, count) = textured(uvs, print.openwork);
                runs.push((print.key, first, count));
            }
            if print.is_none_or(|(p, _)| p.openwork) {
                for t in &panel.triangles {
                    if let [Some(a), Some(b), Some(c)] = t.map(|i| panel.fill.get(i as usize)) {
                        batch.tri(*a, *b, *c, fill);
                    }
                }
            }
            for image in &panel.images {
                self.images.prepare(gpu, image.key, &image.texture);
                let (first, count) = textured(&image.uvs, false);
                laid.push((image.key, first, count));
            }
        }
        let under = batch.vertices.len();
        for panel in &scene.panels {
            let selected = scene.selected.contains(&panel.id);
            let mut faint = theme.panel_line;
            faint[3] *= 0.45;
            for line in &panel.internal_lines {
                batch.polyline(line, false, px, faint);
            }
            // The graded nest: the other sizes' outlines, the one shown in
            // 3D stronger.
            for (outline, shown) in &panel.sizes {
                let (color, width) = if *shown {
                    (theme.panel_line, 1.5 * px)
                } else {
                    (faint, px)
                };
                batch.polyline(outline, true, width, color);
            }
            let pointed = scene.pointed == Some(Pointed::Piece(panel.id));
            let (line_color, width) = if selected {
                (theme.selection, if pointed { 4.0 * px } else { 2.5 * px })
            } else if pointed || scene.paler.contains(&panel.id) {
                (theme.pointed(), 2.5 * px)
            } else {
                (theme.panel_line, 1.5 * px)
            };
            batch.polyline(&panel.outline, true, width, line_color);
            for hole in &panel.holes {
                batch.polyline(hole, true, width, line_color);
            }
            for (pos, outward) in &panel.notches {
                batch.segment(*pos, *pos - *outward * NOTCH_MM, width, line_color);
            }
        }
        // Seams: both sides in the same colour, over the outlines, with a
        // chevron at the middle pointing the way the seam walks the side
        // (matching sides point alike when the pieces lie side by side).
        // Sides of different lengths are red, with a dot.
        for seam in &scene.seam_sides {
            let color = if seam.mismatch {
                WARNING
            } else {
                SEAM_COLORS[seam.index % SEAM_COLORS.len()]
            };
            let points = seam.drawn(SEAM_STEP_PX * px);
            batch.polyline(&points, false, 2.5 * px, color);
            if let Some((mid, dir)) = midpoint(&points) {
                let side = DVec2::new(-dir.y, dir.x);
                let size = 7.0 * px;
                let tip = mid + dir * size * 0.5;
                for wing in [side, -side] {
                    batch.segment(tip, tip - dir * size + wing * size * 0.7, 2.0 * px, color);
                }
                if seam.mismatch {
                    batch.dot(mid + side * 9.0 * px, 4.5 * px, WARNING);
                }
            }
        }
        // Trims. Zippers: a band of teeth along each side, solid where it
        // is closed, dashed where it is open, a bar at the bottom stop.
        for z in &scene.zippers {
            for run in &z.sides {
                let length = |side: &Vec<DVec2>| r3d_core::seam::polyline_length(side);
                let mut left = run.iter().map(length).sum::<f64>() * z.closed;
                for side in run {
                    let total = length(side);
                    let cut = left.clamp(0.0, total);
                    left -= cut;
                    let closed = r3d_core::seam::sub_polyline(side, 0.0, cut);
                    let open = r3d_core::seam::sub_polyline(side, cut, total);
                    if cut > 0.0 {
                        batch.polyline(&closed, false, 4.0 * px, ZIPPER);
                    }
                    for w in open.windows(2) {
                        if let [a, b] = w {
                            batch.dashed(*a, *b, 4.0 * px, 3.0 * px, 3.0 * px, ZIPPER);
                        }
                    }
                }
                if let Some([a, b, ..]) = run.first().map(Vec::as_slice)
                    && let Some(dir) = (*b - *a).try_normalize()
                {
                    let across = DVec2::new(-dir.y, dir.x) * 5.0 * px;
                    batch.segment(*a - across, *a + across, 2.5 * px, ZIPPER);
                }
            }
        }
        // Bindings: a band of their cloth inside the edge, its inner
        // border drawn.
        for b in &scene.bindings {
            let color = crate::theme::hex(b.rgb);
            for (o, i) in b.outer.windows(2).zip(b.inner.windows(2)) {
                if let ([a, b], [c, d]) = (o, i) {
                    batch.tri(*a, *b, *d, color);
                    batch.tri(*a, *d, *c, color);
                }
            }
            batch.polyline(&b.inner, false, 1.0 * px, theme.panel_line);
            batch.polyline(&b.outer, false, 1.5 * px, theme.panel_line);
        }
        // Elastics: a zigzag along their side, as a few pixels on screen.
        for line in &scene.elastics {
            let total = r3d_core::seam::polyline_length(line);
            let step = 4.0 * px;
            let n = (total / step).floor() as usize;
            let zigzag: Vec<DVec2> = (0..=n)
                .filter_map(|k| {
                    let s = (k as f64 * step).min(total);
                    let (p, dir) = r3d_core::seam::point_along(line, s);
                    let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                    Some(p + dir.try_normalize()?.perp() * (3.0 * px * side))
                })
                .collect();
            batch.polyline(&zigzag, false, 1.5 * px, ELASTIC);
        }
        // Interfacings: hatched at 45°, a few pixels apart on screen.
        for outline in &scene.interfacings {
            let mut color = theme.panel_line;
            color[3] *= 0.3;
            for (a, b) in hatch(outline, 7.0 * px) {
                batch.segment(a, b, 1.0 * px, color);
            }
        }
        // Topstitches: their stitches at their real length, a gap where
        // the thread goes in, in the thread's colour over a faint dark
        // edge (a white thread shows on a white piece).
        for t in &scene.topstitches {
            let color = crate::theme::hex(t.rgb);
            let mut edge = theme.panel_line;
            edge[3] *= 0.45;
            let width = t.width_mm.max(1.5 * px);
            // Stitches too small to tell apart on screen: a line.
            if t.stitch_mm < STITCH_MIN_PX * px {
                for row in &t.rows {
                    batch.polyline(row, false, width + 1.5 * px, edge);
                    batch.polyline(row, false, width, color);
                }
                continue;
            }
            for row in &t.rows {
                for [a, b] in r3d_core::seam::stitches(row, t.stitch_mm) {
                    batch.segment(a, b, width + 1.5 * px, edge);
                    batch.segment(a, b, width, color);
                }
            }
        }
        // Buttons at their real size (a ring and the thread's dot), and
        // buttonholes as slits with bar tacks; unbuttoned ones fainter.
        for b in &scene.buttons {
            let mut color = theme.panel_line;
            if !b.closed {
                color[3] *= 0.5;
            }
            let r = (b.diameter / 2.0).max(2.0 * px);
            let ring: Vec<DVec2> = (0..24)
                .map(|k| b.at + DVec2::from_angle(k as f64 / 24.0 * std::f64::consts::TAU) * r)
                .collect();
            batch.polyline(&ring, true, 1.5 * px, color);
            batch.dot(b.at, 2.0 * px, color);
            let [s0, s1] = b.slit;
            batch.segment(s0, s1, 2.0 * px, color);
            if let Some(dir) = (s1 - s0).try_normalize() {
                let across = DVec2::new(-dir.y, dir.x) * 3.0 * px;
                for end in [s0, s1] {
                    batch.segment(end - across, end + across, 2.0 * px, color);
                }
            }
        }
        // Symmetry axes: long dash, dot.
        for [a, b] in &scene.axes {
            batch.dashed(*a, *b, 12.0 * px, 3.0 * px, 1.5 * px, theme.panel_line);
        }
        if let Some(Pointed::Edge(id)) = scene.pointed
            && let Some(edge) = scene.edges.iter().find(|e| e.id == id)
        {
            batch.polyline(&edge.points, false, 9.0 * px, theme.pointed());
        }
        for edge in scene
            .edges
            .iter()
            .filter(|e| scene.selected_edges.contains(&e.id))
        {
            batch.polyline(&edge.points, false, 4.5 * px, theme.selection);
        }
        // Where the print is matched on the seam picked: a ring to slide.
        let picked = |m: &&BoardPrintMark| m.edges.iter().any(|e| scene.selected_edges.contains(e));
        for at in scene.print_marks.iter().filter(picked).flat_map(|m| m.at) {
            batch.dot(at, 7.0 * px, theme.selection);
            batch.dot(at, 4.0 * px, theme.board_background);
        }

        let transform = directx::orthographic(
            lo.x as f32,
            hi.x as f32,
            lo.y as f32,
            hi.y as f32,
            -1.0,
            1.0,
        );
        gpu.queue.write_buffer(
            &self.uniforms,
            0,
            bytemuck::cast_slice(&transform.to_cols_array()),
        );
        let vertex_buffer = (!batch.vertices.is_empty()).then(|| {
            gpu.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("board vertices"),
                    contents: bytemuck::cast_slice(&batch.vertices),
                    usage: wgpu::BufferUsages::VERTEX,
                })
        });
        let print_buffer = (!printed.is_empty()).then(|| {
            gpu.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("board prints"),
                    contents: bytemuck::cast_slice(&printed),
                    usage: wgpu::BufferUsages::VERTEX,
                })
        });

        let att = Attachments::get(
            &mut self.attachments,
            &gpu.device,
            self.format,
            width,
            height,
        );
        let bg = theme.board_background;
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("board"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("board"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &att.msaa,
                    depth_slice: None,
                    resolve_target: Some(target),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: bg[0] as f64,
                            g: bg[1] as f64,
                            b: bg[2] as f64,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.bind_group, &[]);
            let all = batch.vertices.len() as u32;
            let under = under as u32;
            if let Some(vb) = &vertex_buffer {
                pass.set_pipeline(&self.pipeline);
                pass.set_vertex_buffer(0, vb.slice(..));
                pass.draw(0..under, 0..1);
            }
            if let Some(pb) = &print_buffer {
                pass.set_pipeline(&self.printed);
                pass.set_vertex_buffer(0, pb.slice(..));
                for (key, first, count) in &runs {
                    pass.set_bind_group(1, self.prints.get(Some(*key)), &[]);
                    pass.draw(*first..first + count, 0..1);
                }
                pass.set_pipeline(&self.laid);
                for (key, first, count) in &laid {
                    pass.set_bind_group(1, self.images.get(Some(*key)), &[]);
                    pass.draw(*first..first + count, 0..1);
                }
            }
            if let Some(vb) = &vertex_buffer {
                pass.set_pipeline(&self.pipeline);
                pass.set_vertex_buffer(0, vb.slice(..));
                pass.draw(under..all, 0..1);
            }
        }
        let work = gpu.queue.submit([encoder.finish()]);
        let used: Vec<u64> = runs.iter().map(|r| r.0).collect();
        self.prints.retain(&used);
        let used: Vec<u64> = laid.iter().map(|r| r.0).collect();
        self.images.retain(&used);
        work
    }
}

/// Segments at 45° every `gap` that fill the closed `outline` (even–odd).
fn hatch(outline: &[DVec2], gap: f64) -> Vec<(DVec2, DVec2)> {
    let Some(bb) = r3d_geom::polygon::bounding_box(outline) else {
        return Vec::new();
    };
    if gap.is_nan() || gap <= 0.0 {
        return Vec::new();
    }
    // Lines x − y = c, from the box's lowest c to its highest.
    let dir = DVec2::new(1.0, 1.0).normalize();
    let (c0, c1) = (bb.min.x - bb.max.y, bb.max.x - bb.min.y);
    let step = gap * std::f64::consts::SQRT_2;
    let n = outline.len();
    let mut out = Vec::new();
    let mut c = c0 + step / 2.0;
    while c < c1 {
        let origin = DVec2::new(c, 0.0);
        let mut hits: Vec<f64> = (0..n)
            .filter_map(|i| {
                let (a, b) = (*outline.get(i)?, *outline.get((i + 1) % n)?);
                let e = b - a;
                let denom = dir.perp_dot(e);
                if denom.abs() < 1e-12 {
                    return None;
                }
                let w = a - origin;
                let s = w.perp_dot(dir) / denom;
                (0.0..1.0).contains(&s).then(|| w.perp_dot(e) / denom)
            })
            .collect();
        hits.sort_by(f64::total_cmp);
        for pair in hits.as_chunks::<2>().0 {
            out.push((origin + dir * pair[0], origin + dir * pair[1]));
        }
        c += step;
    }
    out
}
