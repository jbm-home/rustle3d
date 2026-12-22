//! Bias bindings on the draped cloth (spec 69): each a band of its own
//! cloth folded over the edge, for the 3D view, the photos and the
//! exports.

use glam::Vec3;
use r3d_core::{BindingFold, ClothRef, DetailId, PanelId, Project, UvFrame};
use r3d_geom::DVec2;

use super::{Anchor, ClothAt, Drape, Locator};

/// The band lies this far off the cloth (m), off its flat triangles as
/// off the curved surface photos draw between its points.
const LIFT_M: f32 = 0.0012;
/// The band follows its edge this closely along it (mm).
const STEP_MM: f64 = 8.0;
/// Its points across one face: its inner border, its middle, the edge.
const ACROSS: usize = 3;

/// A band on a piece: where it lies on the cloth.
#[derive(Debug, Clone)]
struct Laid {
    binding: DetailId,
    panel: PanelId,
    cloth: ClothRef,
    fold: BindingFold,
    /// The piece's cloth is on the left of the way it runs.
    left: bool,
    /// Station by station along the edge: how far along the strip (mm),
    /// and its inner border, middle and edge on the cloth.
    stations: Vec<(f64, [Anchor; ACROSS])>,
    /// Finished width (mm).
    width_mm: f64,
}

/// The bindings of a project where they lie on a drape's cloth, found once
/// and then placed on the cloth at every frame.
#[derive(Debug, Clone, Default)]
pub struct Bands(Vec<Laid>);

/// A binding's band on one piece, on the cloth at one frame.
#[derive(Debug, Clone)]
pub struct Band {
    pub binding: DetailId,
    pub panel: PanelId,
    /// What it is cut in.
    pub cloth: ClothRef,
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    /// Where each point is on the strip (mm): along it, then across.
    pub strip: Vec<DVec2>,
    /// Counter-clockwise seen from outside.
    pub indices: Vec<u32>,
}

impl Bands {
    pub fn new(drape: &Drape, project: &Project) -> Self {
        // No locator to build without bindings.
        if project.bindings().next().is_none() {
            return Self::default();
        }
        Self::located(&Locator::new(drape), &project.as_shown())
    }

    /// Of `project` as shown, on the drape `locator` is of.
    pub(super) fn located(locator: &Locator<'_>, project: &Project) -> Self {
        let mut out = Vec::new();
        for (id, b) in project.bindings() {
            let Some(cloth) = project.binding_cloth(b) else {
                continue;
            };
            let mut along = 0.0;
            for run in project.binding_runs(b) {
                let mut stations = Vec::new();
                let mut station = |s: f64, edge: DVec2, inner: DVec2| {
                    let on = |t: f64| {
                        locator.locate(run.panel, (inner.lerp(edge, t) / 1000.0).as_vec2())
                    };
                    if let (Some(a), Some(m), Some(e)) = (on(0.0), on(0.5), on(1.0)) {
                        stations.push((s, [a, m, e]));
                    }
                };
                let sides = run.outer.windows(2).zip(run.inner.windows(2));
                for (edge, inner) in sides {
                    let (&[a, b], &[c, d]) = (edge, inner) else {
                        continue;
                    };
                    let length = a.distance(b);
                    let steps = ((length / STEP_MM).ceil() as usize).max(1);
                    for k in 0..steps {
                        let t = k as f64 / steps as f64;
                        station(along + length * t, a.lerp(b, t), c.lerp(d, t));
                    }
                    along += length;
                }
                if let (Some(edge), Some(inner)) = (run.outer.last(), run.inner.last()) {
                    station(along, *edge, *inner);
                }
                let left = match (run.outer.as_slice(), run.inner.first()) {
                    ([a, b, ..], Some(inner)) => (*b - *a).perp_dot(*inner - *a) > 0.0,
                    _ => continue,
                };
                if stations.len() > 1 {
                    out.push(Laid {
                        binding: id,
                        panel: run.panel,
                        cloth,
                        fold: b.fold,
                        left,
                        stations,
                        width_mm: b.width_mm,
                    });
                }
            }
        }
        Self(out)
    }

    /// Only the bands on the panels `keep` accepts.
    pub fn retain(&mut self, keep: impl Fn(PanelId) -> bool) {
        self.0.retain(|b| keep(b.panel));
    }

    /// Each band on `cloth`, piece by piece.
    pub fn on(&self, cloth: &ClothAt) -> Vec<Band> {
        self.0.iter().map(|b| b.on(cloth)).collect()
    }
}

impl Laid {
    fn on(&self, cloth: &ClothAt) -> Band {
        let mut out = Band {
            binding: self.binding,
            panel: self.panel,
            cloth: self.cloth,
            positions: Vec::new(),
            normals: Vec::new(),
            strip: Vec::new(),
            indices: Vec::new(),
        };
        let mut rows = 0;
        for (along, anchors) in &self.stations {
            let on = anchors.each_ref().map(|a| {
                let (p, n) = cloth.at(a)?;
                Some((p, n, cloth.swell(a, (p, n))))
            });
            let [Some(inner), Some(middle), Some(edge)] = on else {
                continue;
            };
            let past = (edge.0 - inner.0).normalize_or_zero();
            let mut points: Vec<(Vec3, Vec3)> = Vec::new();
            let face = |(p, n, swell): (Vec3, Vec3, f32), side: f32| {
                let lift = LIFT_M + (side * swell).max(0.0);
                (p + n * side * lift, n * side)
            };
            // Over the outside, round the edge, back over the inside; a
            // single fold shows at the edge only.
            match self.fold {
                BindingFold::Double => {
                    points.extend([inner, middle, edge].map(|p| face(p, 1.0)));
                }
                BindingFold::Single => points.push((edge.0, edge.1)),
            }
            points.push((edge.0 + past * LIFT_M, past));
            points.extend([edge, middle, inner].map(|p| face(p, -1.0)));
            rows = points.len();
            let half = self.width_mm / 2.0;
            for (k, (p, n)) in points.into_iter().enumerate() {
                out.positions.push(p);
                out.normals.push(n);
                out.strip.push(DVec2::new(*along, half * k as f64));
            }
        }
        if rows < 2 {
            return out;
        }
        let row = rows as u32;
        let stations = (out.positions.len() / rows) as u32;
        for s in 0..stations.saturating_sub(1) {
            for k in 0..row - 1 {
                let a = s * row + k;
                let (b, c, d) = (a + 1, a + row + 1, a + row);
                if self.left {
                    out.indices.extend([a, b, c, a, c, d]);
                } else {
                    out.indices.extend([a, c, b, a, d, c]);
                }
            }
        }
        out
    }
}

impl Band {
    /// Its points in `frame`, a frame of its strip
    /// ([`Project::strip_print_frame`]).
    pub fn uvs(&self, frame: &UvFrame) -> Vec<[f32; 2]> {
        self.strip
            .iter()
            .map(|p| {
                let uv = frame.uv(*p);
                [uv.x as f32, uv.y as f32]
            })
            .collect()
    }
}
