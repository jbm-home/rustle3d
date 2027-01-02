//! The protected 3D export (spec 92): the draped garment to look at,
//! without its flat pieces.
//!
//! A plain export gives the pattern away: its texture coordinates are the
//! pieces at full scale, and it has a mesh per piece. Here the seams are
//! welded, the points and triangles put in an order that comes from the
//! 3D shape alone, and the print baked through texture coordinates found
//! from that shape: patches facing about the same way, each projected on
//! a plane (the charts of Lévy, Petitjean, Ray and Maillot, "Least
//! Squares Conformal Maps for Automatic Texture Atlas Generation",
//! SIGGRAPH 2002, grown from a seed's direction and projected instead of
//! parameterised). What is left is the draped surface: it can still be
//! flattened by who sets about it.

use std::collections::HashMap;
use std::path::Path;

use glam::{Vec2, Vec3};
use r3d_core::{ClothRef, GarmentId, PanelId, Project, Skin};
use r3d_geom::bake::bake_colour;
use r3d_io::gltf::to_glb;
use r3d_io::scene3d::{Image3d, Material3d, Mesh3d, Scene3d, TextureAlpha};

use crate::commands::AvatarSetSkin;
use crate::drape::{ClothAt, ClothMarks, Drape, Form, Latest, MOTION_START_S};
use crate::game::{pack, png};
use crate::ink::{Ink, is_openwork};
use crate::prints::Looks;
use crate::registry::Command;
use crate::session::Session;
use crate::skinning::corners;

/// Sewn points closer than this (m) are one in the file; farther apart,
/// the seam is open and stays so.
const WELD_M: f32 = 0.006;
/// Two triangles at a point are the two sides of a fold when they turn
/// more than this (cosine: 135°). A mere crease is not: two normals there
/// would show where the seams are.
const FOLDED: f32 = -0.7;
/// How far a patch's triangles turn from its first one (cosine: 35°).
const PATCH_TURN: f32 = 0.82;
/// Most triangles in a patch: small ones do not fold over themselves.
const PATCH_TRIANGLES: usize = 256;
/// Largest side of a baked print (pixels), and its finest grain: about
/// what a screen shows of a whole garment.
const MAX_SIDE: u32 = 2048;
const PIXELS_PER_MM: f64 = 2.0;
/// Pixels grown around each patch, and the gap between two, as a share
/// of the patches' total side.
const PADDING: u32 = 2;
const PATCH_GAP: f32 = 0.003;
/// The cells along a side of the box the triangles are sorted in.
const CELLS: f32 = 1024.0;

/// The garment's name in the file, and its fabrics' (English default;
/// i18n: docs/architecture.md §7.7).
const GARMENT_NAME: &str = "Garment";
const FABRIC_NAME: &str = "Fabric";

/// A triangle of the garment.
#[derive(Clone, Copy)]
struct Facet {
    /// Its corners in [`Sewn::points`].
    at: [u32; 3],
    /// Where they are on the pattern, or along a bias strip (mm).
    flat: [Vec2; 3],
    /// What it is cut in, in [`Sewn::cloths`].
    cloth: usize,
    /// What colours it, in [`Sewn::sources`].
    source: usize,
}

/// What colours a stretch of cloth.
enum Source {
    Piece(PanelId),
    Strip(ClothRef),
}

/// The draped garment with its seams welded.
struct Sewn {
    points: Vec<Vec3>,
    facets: Vec<Facet>,
    cloths: Vec<ClothRef>,
    sources: Vec<Source>,
}

/// The garment draped at `positions` and, when `avatar` is given, what it
/// is draped on, as [`crate::drape::scene3d`], but without what tells
/// its pieces apart.
pub fn protected_scene(
    project: &Project,
    drape: &Drape,
    positions: &[Vec3],
    form: Option<&Form>,
    avatar: Option<&[Vec3]>,
    looks: &Looks,
) -> Scene3d {
    let cloth = ClothAt::new(drape, positions);
    let marks = ClothMarks::new(drape, project);
    let sewn = Sewn::new(project, drape, &cloth, &marks);
    let normals = sewn.normals();
    let mut scene = Scene3d {
        generator: crate::drape::generator(),
        name: project.name().to_owned(),
        pieces: Vec::new(),
        trims: Vec::new(),
        avatar: Vec::new(),
        materials: Vec::new(),
    };
    // Cloths that look the same are one: what separates them would be
    // where a piece ends.
    let mut groups: Vec<(Material3d, bool, Vec<usize>)> = Vec::new();
    for (k, cloth) in sewn.cloths.iter().enumerate() {
        let Some(material) = plain(project, *cloth, looks) else {
            continue;
        };
        let baked = looks.prints.contains_key(cloth)
            || project.placed_images().any(|(id, i)| {
                looks.images.contains_key(&id) && project.cloth_ref(i.panel) == Some(*cloth)
            });
        match groups
            .iter_mut()
            .find(|(m, b, _)| *m == material && *b == baked)
        {
            Some((.., cloths)) => cloths.push(k),
            None => groups.push((material, baked, vec![k])),
        }
    }
    for (mut material, baked, cloths) in groups {
        let facets: Vec<usize> = (0..sewn.facets.len())
            .filter(|f| {
                sewn.facets
                    .get(*f)
                    .is_some_and(|f| cloths.contains(&f.cloth))
            })
            .collect();
        let patches = if baked {
            sewn.patches(&facets)
        } else {
            vec![facets.clone()]
        };
        let atlas = baked.then(|| Atlas::new(&sewn, &patches));
        if let Some(atlas) = &atlas {
            material.texture = Some(atlas.bake(project, looks, &sewn));
        }
        material.name = format!("{FABRIC_NAME} {}", scene.materials.len() + 1);
        scene.pieces.push(sewn.mesh(
            &normals,
            &facets,
            &patches,
            atlas.as_ref(),
            scene.materials.len(),
        ));
        scene.materials.push(material);
    }
    crate::drape::add_trims(&mut scene, &marks, &cloth);
    if let Some((form, surface)) = form.zip(avatar) {
        crate::drape::add_avatar(&mut scene, project, form, surface);
    }
    scene.lower(form.map_or(0.0, Form::floor));
    scene
}

/// A moment of a drape.
#[derive(Clone, Copy, Debug)]
pub struct Moment<'a> {
    pub drape: &'a Drape,
    /// One per particle of `drape`.
    pub positions: &'a [Vec3],
    pub form: Option<&'a Form>,
    /// The avatar's surface.
    pub body: Option<&'a [Vec3]>,
    /// How long the cloth has draped (s).
    pub time: f32,
}

/// What a pattern file shows of `garment` (spec 92): that garment alone,
/// protected, on a plain body, as a GLB; `None` when it is not sewn up
/// yet. A body imported from a file, which may be someone's scan, is
/// left out.
pub fn view(
    project: &Project,
    garment: GarmentId,
    now: &Moment<'_>,
    looks: &Looks,
) -> Option<Vec<u8>> {
    if now.time < MOTION_START_S {
        return None;
    }
    let mut drape = now.drape.clone();
    drape
        .pieces
        .retain(|p| project.panel(p.panel).is_some_and(|p| p.garment == garment));
    let mut plain = Session::new(project.clone());
    if project.avatar().is_some() {
        let skin = Skin::Mannequin;
        plain
            .execute(&Command::AvatarSetSkin(AvatarSetSkin { skin }))
            .ok()?;
    }
    let imported = project.avatar().is_some_and(|a| a.mesh.is_some());
    let body = now.body.filter(|_| !imported);
    let scene = protected_scene(
        plain.project(),
        &drape,
        now.positions,
        now.form,
        body,
        looks,
    );
    (!scene.pieces.is_empty()).then(|| to_glb(&scene))
}

/// [`view`] of the drape cached in the folder `dir` of `project`, if it
/// is still the project's.
pub fn latest_view(dir: &Path, project: &Project, garment: GarmentId) -> Option<Vec<u8>> {
    let latest = Latest::load(dir, project).ok().filter(|l| l.simulated)?;
    let now = Moment {
        drape: &latest.drape,
        positions: &latest.positions,
        form: latest.form.as_ref(),
        body: latest.body.as_deref(),
        time: latest.time,
    };
    view(project, garment, &now, &Looks::read(project, Some(dir)))
}

/// The look of `cloth` without its print nor its relief, whose texture
/// coordinates are the pieces' own; nameless.
fn plain(project: &Project, cloth: ClothRef, looks: &Looks) -> Option<Material3d> {
    let c = project.cloth(cloth)?;
    let look = c.fabric.look();
    Some(Material3d {
        name: String::new(),
        rgb: looks.prints.get(&cloth).map_or(c.rgb(), |p| p.mean_rgb),
        sheen: look.sheen,
        sheen_roughness: look.sheen_roughness,
        sheen_lift: look.sheen_lift,
        roughness: look.roughness,
        double_sided: true,
        alpha: if is_openwork(looks, cloth) {
            TextureAlpha::Opacity
        } else {
            TextureAlpha::Unused
        },
        opacity: 1.0 - look.openness,
        texture: None,
        relief: None,
    })
}

impl Sewn {
    fn new(project: &Project, drape: &Drape, cloth: &ClothAt, marks: &ClothMarks) -> Self {
        // Each particle's point: the first of those it is sewn to.
        let mut root: Vec<u32> = (0..cloth.positions.len() as u32).collect();
        for [a, b] in &drape.scene.seams {
            let (Some(pa), Some(pb)) = (
                cloth.positions.get(*a as usize),
                cloth.positions.get(*b as usize),
            ) else {
                continue;
            };
            if pa.distance(*pb) > WELD_M {
                continue;
            }
            let (ra, rb) = (find(&mut root, *a), find(&mut root, *b));
            if let Some(r) = root.get_mut(ra.max(rb) as usize) {
                *r = ra.min(rb);
            }
        }
        let mut sums = vec![(Vec3::ZERO, 0.0f32); root.len()];
        for (i, p) in cloth.positions.iter().enumerate() {
            let r = find(&mut root, i as u32);
            if let Some((sum, n)) = sums.get_mut(r as usize) {
                *sum += *p;
                *n += 1.0;
            }
        }
        let mut sewn = Self {
            points: sums.iter().map(|(s, n)| *s / n.max(1.0)).collect(),
            facets: Vec::new(),
            cloths: project.cloths(),
            sources: Vec::new(),
        };
        let cloths = project.cloths();
        let index = |at: ClothRef| cloths.iter().position(|c| *c == at);
        for piece in &drape.pieces {
            let Some(of) = project.cloth_ref(piece.panel).and_then(index) else {
                continue;
            };
            for t in piece.indices.as_chunks::<3>().0 {
                let t = t.map(|i| i + piece.particles.start as u32);
                let flat = corners(&drape.scene.particles, t).map(|c| c.map(|p| p.rest * 1000.0));
                let at = t.map(|i| find(&mut root, i));
                sewn.add(at, flat, of);
            }
            sewn.sources.push(Source::Piece(piece.panel));
        }
        for band in marks.bands(cloth) {
            let Some(of) = index(band.cloth) else {
                continue;
            };
            let first = sewn.points.len() as u32;
            sewn.points.extend_from_slice(&band.positions);
            for t in band.indices.as_chunks::<3>().0 {
                let flat = corners(&band.strip, *t).map(|c| c.map(|p| p.as_vec2()));
                sewn.add(t.map(|i| i + first), flat, of);
            }
            sewn.sources.push(Source::Strip(band.cloth));
        }
        sewn.sort();
        sewn
    }

    /// Add a triangle of the source to come; one the welding closed up
    /// is dropped.
    fn add(&mut self, at: [u32; 3], flat: Option<[Vec2; 3]>, cloth: usize) {
        let [a, b, c] = at;
        if let Some(flat) = flat.filter(|_| a != b && b != c && c != a) {
            self.facets.push(Facet {
                at,
                flat,
                cloth,
                source: self.sources.len(),
            });
        }
    }

    fn place(&self, f: &Facet) -> [Vec3; 3] {
        corners(&self.points, f.at).unwrap_or_default()
    }

    /// The triangles in an order that says nothing of the pieces: along
    /// a Z-order curve through the garment's box (Morton 1966).
    fn sort(&mut self) {
        let (lo, hi) = self
            .facets
            .iter()
            .flat_map(|f| self.place(f))
            .fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
        let side = (hi - lo).max_element().max(1e-6);
        let mut keyed: Vec<(u64, Facet)> = self
            .facets
            .iter()
            .map(|f| {
                let [a, b, c] = self.place(f);
                let cell = ((a + b + c) / 3.0 - lo) / side * CELLS;
                let spread = |v: f32| {
                    (0..11).fold(0u64, |key, bit| key | ((v as u64 >> bit) & 1) << (3 * bit))
                };
                let key = spread(cell.x) | spread(cell.y) << 1 | spread(cell.z) << 2;
                (key, *f)
            })
            .collect();
        keyed.sort_by_key(|(key, _)| *key);
        self.facets = keyed.into_iter().map(|(_, f)| f).collect();
    }

    /// Each triangle's corners' normals: the sum of the area normals of
    /// the triangles around a point that face the same side, so that
    /// a seam is smooth and a hem folded back is not.
    fn normals(&self) -> Vec<[Vec3; 3]> {
        let area = |f: &Facet| {
            let [a, b, c] = self.place(f);
            (b - a).cross(c - a)
        };
        // At each point, the side its first triangle faces, and the other.
        let mut sides = vec![[Vec3::ZERO; 2]; self.points.len()];
        let mut first = vec![Vec3::ZERO; self.points.len()];
        let side_of = |first: Vec3, n: Vec3| {
            let turn = first.normalize_or_zero().dot(n.normalize_or_zero());
            usize::from(turn < FOLDED)
        };
        for f in &self.facets {
            let n = area(f);
            for v in f.at {
                let v = v as usize;
                if let (Some(s), Some(one)) = (sides.get_mut(v), first.get_mut(v)) {
                    if *one == Vec3::ZERO {
                        *one = n;
                    }
                    s[side_of(*one, n)] += n;
                }
            }
        }
        self.facets
            .iter()
            .map(|f| {
                let n = area(f);
                f.at.map(|v| {
                    let one = first.get(v as usize).copied().unwrap_or(n);
                    sides
                        .get(v as usize)
                        .map_or(n, |s| s[side_of(one, n)])
                        .normalize_or(Vec3::Y)
                })
            })
            .collect()
    }

    /// `facets` in patches that face about the same way, in one piece
    /// each.
    fn patches(&self, facets: &[usize]) -> Vec<Vec<usize>> {
        let edges = |f: &Facet| {
            let [a, b, c] = f.at;
            [(a, b), (b, c), (c, a)].map(|(a, b)| (a.min(b), a.max(b)))
        };
        let mut around: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
        for i in facets {
            for e in self.facets.get(*i).map(edges).into_iter().flatten() {
                around.entry(e).or_default().push(*i);
            }
        }
        let facing = |i: usize| {
            self.facets.get(i).map_or(Vec3::Y, |f| {
                let [a, b, c] = self.place(f);
                (b - a).cross(c - a).normalize_or(Vec3::Y)
            })
        };
        let mut taken = vec![false; self.facets.len()];
        let mut take = |i: usize| {
            taken
                .get_mut(i)
                .is_some_and(|t| !std::mem::replace(t, true))
        };
        let mut patches = Vec::new();
        for seed in facets {
            if !take(*seed) {
                continue;
            }
            let way = facing(*seed);
            let mut patch = vec![*seed];
            let mut next = 0;
            while let Some(f) = patch.get(next).and_then(|i| self.facets.get(*i)) {
                next += 1;
                for beside in edges(f).iter().filter_map(|e| around.get(e)).flatten() {
                    if patch.len() < PATCH_TRIANGLES
                        && facing(*beside).dot(way) > PATCH_TURN
                        && take(*beside)
                    {
                        patch.push(*beside);
                    }
                }
            }
            patches.push(patch);
        }
        patches
    }

    /// The mesh of `facets`, in their order, its points numbered as they
    /// come.
    fn mesh(
        &self,
        normals: &[[Vec3; 3]],
        facets: &[usize],
        patches: &[Vec<usize>],
        atlas: Option<&Atlas>,
        material: usize,
    ) -> Mesh3d {
        let mut patch_of = vec![0u32; self.facets.len()];
        for (k, patch) in patches.iter().enumerate() {
            for f in patch {
                if let Some(p) = patch_of.get_mut(*f) {
                    *p = k as u32;
                }
            }
        }
        let mut mesh = Mesh3d {
            name: GARMENT_NAME.into(),
            positions: Vec::new(),
            normals: Vec::new(),
            uvs: Vec::new(),
            relief_uvs: Vec::new(),
            indices: Vec::new(),
            material,
        };
        let mut numbers: HashMap<(u32, u32, [u32; 3]), u32> = HashMap::new();
        for i in facets {
            let (Some(f), Some(normals)) = (self.facets.get(*i), normals.get(*i)) else {
                continue;
            };
            let patch = patch_of.get(*i).copied().unwrap_or(0);
            for (k, (v, n)) in f.at.iter().zip(normals).enumerate() {
                let key = (*v, patch, n.to_array().map(f32::to_bits));
                let number = *numbers.entry(key).or_insert_with(|| {
                    let p = self.points.get(*v as usize).copied().unwrap_or_default();
                    mesh.positions.push(p.to_array());
                    mesh.normals.push(n.to_array());
                    if let Some(uv) = atlas.and_then(|a| a.uvs.get(*i)) {
                        mesh.uvs.push(uv[k].to_array());
                    }
                    mesh.positions.len() as u32 - 1
                });
                mesh.indices.push(number);
            }
        }
        mesh
    }
}

/// The patches laid side by side in the unit square.
struct Atlas {
    /// Each of the garment's triangles' corners there; zero when it is
    /// in no patch.
    uvs: Vec<[Vec2; 3]>,
    /// The square's side (mm).
    side_mm: f64,
}

impl Atlas {
    fn new(sewn: &Sewn, patches: &[Vec<usize>]) -> Self {
        let mut flats = Vec::with_capacity(patches.len());
        let mut n = 0;
        for patch in patches {
            let way = patch
                .first()
                .and_then(|i| sewn.facets.get(*i))
                .map_or(Vec3::Y, |f| {
                    let [a, b, c] = sewn.place(f);
                    (b - a).cross(c - a).normalize_or(Vec3::Y)
                });
            let (u, v) = way.any_orthonormal_pair();
            let flat: Vec<Vec2> = patch
                .iter()
                .filter_map(|i| sewn.facets.get(*i))
                .flat_map(|f| sewn.place(f))
                .map(|p| Vec2::new(p.dot(u), p.dot(v)))
                .collect();
            let first = n;
            n += flat.len();
            flats.push((first, flat));
        }
        let (at, side) = pack(&flats, n, PATCH_GAP);
        let mut uvs = vec![[Vec2::ZERO; 3]; sewn.facets.len()];
        for (i, c) in patches.iter().flatten().zip(at.as_chunks::<3>().0) {
            if let Some(uv) = uvs.get_mut(*i) {
                *uv = *c;
            }
        }
        Self {
            uvs,
            side_mm: f64::from(side) * 1000.0,
        }
    }

    /// The print and the images, as the patches see them.
    fn bake(&self, project: &Project, looks: &Looks, sewn: &Sewn) -> Image3d {
        let size = ((self.side_mm * PIXELS_PER_MM) as u32)
            .next_power_of_two()
            .min(MAX_SIDE);
        let density = f64::from(size) / self.side_mm.max(1.0);
        let inks: Vec<Ink> = sewn
            .sources
            .iter()
            .map(|s| match s {
                Source::Piece(panel) => Ink::of(project, *panel, looks, density),
                Source::Strip(cloth) => Ink::strip(project, *cloth, looks, density),
            })
            .collect();
        // Every corner of its own: a seam's two sides are at two places
        // of the pattern.
        let used: Vec<(&Facet, &[Vec2; 3])> = sewn
            .facets
            .iter()
            .zip(&self.uvs)
            .filter(|(_, uv)| **uv != [Vec2::ZERO; 3])
            .collect();
        let uvs: Vec<Vec2> = used.iter().flat_map(|(_, uv)| **uv).collect();
        let flat: Vec<Vec2> = used.iter().flat_map(|(f, _)| f.flat).collect();
        let triangles: Vec<[u32; 3]> = (0..used.len() as u32)
            .map(|k| [3 * k, 3 * k + 1, 3 * k + 2])
            .collect();
        let none = [0, 0, 0, 255];
        let rgba = bake_colour(&uvs, &triangles, &flat, size, PADDING, none, |t, mm| {
            used.get(t[0] as usize / 3)
                .and_then(|(f, _)| inks.get(f.source))
                .map_or(none, |ink| ink.at(mm.as_dvec2()))
        });
        png(size, rgba)
    }
}

/// The particle that stands for `i` and those it is sewn to.
fn find(root: &mut [u32], i: u32) -> u32 {
    let mut at = i;
    while let Some(up) = root.get(at as usize).copied().filter(|up| *up != at) {
        // Halve the way up for the next time.
        let over = root.get(up as usize).copied().unwrap_or(up);
        if let Some(r) = root.get_mut(at as usize) {
            *r = over;
        }
        at = over;
    }
    at
}
