//! Garments' prints as pixels and texture coordinates (spec 25): the
//! built-ins drawn in the cloth's colour, images read from the project
//! folder, and where each cloth vertex falls on the print. Shared by the
//! app, the headless renders and the 3D exports. A lace's motif (spec 84)
//! goes the same way, in place of a print. The images placed on a
//! piece (spec 66) too, and where they fall on its vertices.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use glam::DVec2;
use r3d_core::print::{BuiltinPrint, builtin};
use r3d_core::project_dir::inside;
use r3d_core::{
    ClothRef, DetailId, LaceMotif, LaceSource, Motif, PanelId, PrintSource, Project, Texture,
    UvFrame, lace,
};

use r3d_io::scene3d::Image3d;

use crate::drape::{Drape, Piece};

/// Largest side of a print as drawn (pixels); bigger images are halved
/// until they fit. The exports carry the original file.
pub const MAX_DRAWN_SIDE: u32 = 2048;

/// A cloth's print, its lace's motif, or an image placed on a piece, ready to draw.
#[derive(Debug)]
pub struct PrintImage {
    /// Changes whenever the pixels do (another print, colour or file).
    pub key: u64,
    /// The pixels, at most [`MAX_DRAWN_SIDE`] a side.
    pub texture: Arc<Texture>,
    /// Their average colour (sRGB `0xRRGGBB`): the sheen's tint.
    pub mean_rgb: u32,
    /// Whether it is a lace's motif: its alpha is then how much of the
    /// light the cloth stops at each point.
    pub openwork: bool,
    /// The image file as the user gave it and its type, when it shows as
    /// it is.
    original: Option<(Vec<u8>, &'static str)>,
    /// The original image's height over its width.
    pub aspect: f64,
}

impl PrintImage {
    /// What the exports embed: the user's file, or the pixels as PNG.
    pub fn file(&self) -> Image3d {
        let (bytes, mime) = match &self.original {
            Some((bytes, mime)) => (bytes.clone(), *mime),
            None => (r3d_io::texture::encode_png(&self.texture), "image/png"),
        };
        Image3d { bytes, mime }
    }

    /// `texture`, which `key` stands for, drawn by our code.
    fn drawn(key: &Key, texture: Texture) -> Self {
        Self {
            key: hash(key),
            mean_rgb: texture.mean_rgb(),
            openwork: matches!(key, Key::Lace(..) | Key::LaceImage(..)),
            original: None,
            aspect: texture.aspect(),
            texture: Arc::new(texture),
        }
    }
}

/// The proportions of the image of `cloth`'s print (height over width), read
/// from its header in the project folder `dir`.
pub(crate) fn image_aspect(project: &Project, dir: &Path, cloth: ClothRef) -> Option<f64> {
    let motif = project.cloth(cloth)?.motif()?;
    let path = inside(dir, motif.image()?).ok()?;
    r3d_io::texture::aspect(&std::fs::read(path).ok()?)
}

/// What a print's pixels depend on.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Key {
    Builtin(BuiltinPrint, u32),
    /// An image repeated over the cloth.
    Image(File),
    /// The same for an image placed on a piece: its transparent parts
    /// count.
    Placed(File),
    /// A lace's built-in motif, in a colour.
    Lace(LaceMotif, u32),
    /// An image as a lace's motif, in a colour.
    LaceImage(File, u32),
}

/// An image file as it was read: its path in the project, its length and
/// when it was last changed.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct File {
    path: String,
    len: u64,
    modified: Option<std::time::SystemTime>,
}

impl File {
    fn of(dir: Option<&Path>, path: &str) -> Option<Self> {
        if !r3d_core::print::image_path_ok(path) {
            return None;
        }
        let meta = std::fs::metadata(inside(dir?, path).ok()?).ok()?;
        Some(File {
            path: path.to_owned(),
            len: meta.len(),
            modified: meta.modified().ok(),
        })
    }
}

/// Prints already drawn or read, so an app redrawing every frame does
/// not decode a file or draw a built-in again. A file that cannot be read
/// is remembered too (as nothing) until it changes.
#[derive(Debug, Default)]
pub struct Prints {
    cache: HashMap<Key, Option<Arc<PrintImage>>>,
}

fn hash(key: &Key) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    key.hash(&mut h);
    h.finish()
}

impl Prints {
    /// The print of `cloth`, its image read from `dir` (the project
    /// folder; none: images are left out). `None` for a plain cloth or
    /// an image that is missing or unreadable: the cloth shows its
    /// colour.
    pub fn of(
        &mut self,
        project: &Project,
        dir: Option<&Path>,
        cloth: ClothRef,
    ) -> Option<Arc<PrintImage>> {
        let g = project.cloth(cloth)?;
        let key = match g.motif()? {
            Motif::Print(print) => match &print.source {
                PrintSource::Builtin(b) => Key::Builtin(*b, g.rgb()),
                PrintSource::Image(path) => Key::Image(File::of(dir, path)?),
            },
            Motif::Lace(lace) => match lace.source {
                LaceSource::Builtin(m) => Key::Lace(m, g.rgb()),
                LaceSource::Image(path) => Key::LaceImage(File::of(dir, &path)?, g.rgb()),
            },
        };
        self.made(key, dir)
    }

    /// What `key` stands for, drawn or read now if it is new.
    fn made(&mut self, key: Key, dir: Option<&Path>) -> Option<Arc<PrintImage>> {
        if let Some(found) = self.cache.get(&key) {
            return found.clone();
        }
        let made = match &key {
            Key::Builtin(b, rgb) => Some(PrintImage::drawn(&key, builtin(*b, *rgb))),
            Key::Lace(m, rgb) => Some(PrintImage::drawn(&key, lace::builtin(*m, *rgb))),
            Key::LaceImage(file, rgb) => dir.and_then(|d| {
                let bytes = std::fs::read(inside(d, &file.path).ok()?).ok()?;
                let image = r3d_io::texture::decode(&bytes).ok()?;
                let texture = lace::from_image(&image, *rgb).fitted(MAX_DRAWN_SIDE);
                Some(PrintImage::drawn(&key, texture))
            }),
            Key::Image(file) | Key::Placed(file) => dir.and_then(|d| {
                let bytes = std::fs::read(inside(d, &file.path).ok()?).ok()?;
                let texture = r3d_io::texture::decode(&bytes).ok()?;
                let aspect = texture.aspect();
                let texture = match &key {
                    Key::Placed(_) => texture.for_placing(MAX_DRAWN_SIDE),
                    _ => texture.fitted(MAX_DRAWN_SIDE),
                };
                Some(PrintImage {
                    key: hash(&key),
                    openwork: false,
                    aspect,
                    mean_rgb: texture.mean_rgb(),
                    texture: Arc::new(texture),
                    original: Some((bytes.clone(), r3d_io::texture::mime(&bytes)?)),
                })
            }),
        }
        .map(Arc::new);
        // Old versions of an edited file are dropped.
        self.cache.retain(|k, _| match (k, &key) {
            (Key::Image(old), Key::Image(new)) | (Key::Placed(old), Key::Placed(new)) => {
                old.path != new.path
            }
            (Key::LaceImage(old, _), Key::LaceImage(new, _)) => old.path != new.path || old == new,
            _ => true,
        });
        self.cache.insert(key, made.clone());
        made
    }

    /// The print of every cloth that has one (and can be read).
    pub fn all(
        &mut self,
        project: &Project,
        dir: Option<&Path>,
    ) -> HashMap<ClothRef, Arc<PrintImage>> {
        let all: HashMap<_, _> = project
            .cloths()
            .into_iter()
            .filter_map(|at| Some((at, self.of(project, dir, at)?)))
            .collect();
        // Large: a lace in a colour no longer worn is dropped.
        self.cache.retain(|key, made| match (key, made) {
            (Key::Lace(..) | Key::LaceImage(..), Some(made)) => {
                all.values().any(|p| p.key == made.key)
            }
            _ => true,
        });
        all
    }

    /// The image file `path` of the project as it is placed on a piece.
    pub fn placed(&mut self, dir: Option<&Path>, path: &str) -> Option<Arc<PrintImage>> {
        self.made(Key::Placed(File::of(dir, path)?), dir)
    }

    /// Every image placed on a piece that can be read.
    pub fn all_placed(
        &mut self,
        project: &Project,
        dir: Option<&Path>,
    ) -> HashMap<DetailId, Arc<PrintImage>> {
        project
            .placed_images()
            .filter_map(|(id, i)| Some((id, self.placed(dir, &i.file)?)))
            .collect()
    }
}

/// Texture coordinates of `piece`'s particles on its cloth's print
/// (spec 25), in repeats; one unit per metre along the grain without a
/// print. `aspect` is the print image's height over width (1 when
/// unknown).
pub fn piece_uvs(project: &Project, drape: &Drape, piece: &Piece, aspect: f64) -> Vec<[f32; 2]> {
    project
        .print_frame(piece.panel, aspect)
        .map(|frame| uvs_in(drape, piece, &frame))
        .unwrap_or_default()
}

/// Where `piece`'s particles are in `frame`.
pub(crate) fn uvs_in(drape: &Drape, piece: &Piece, frame: &UvFrame) -> Vec<[f32; 2]> {
    drape
        .scene
        .particles
        .get(piece.particles.clone())
        .unwrap_or_default()
        .iter()
        .map(|p| {
            // Particles rest on the pattern in metres.
            let mm = DVec2::new(f64::from(p.rest.x), f64::from(p.rest.y)) * 1000.0;
            let uv = frame.uv(mm);
            [uv.x as f32, uv.y as f32]
        })
        .collect()
}

/// The aspect of `piece`'s cloth's print among `prints` (1 without).
pub fn aspect_of(
    project: &Project,
    prints: &HashMap<ClothRef, Arc<PrintImage>>,
    piece: &Piece,
) -> f64 {
    project
        .cloth_ref(piece.panel)
        .and_then(|at| prints.get(&at))
        .map_or(1.0, |p| p.aspect)
}

/// Every cloth's print and relief, and the images on the pieces: what the
/// 3D views and exports draw cloth with.
#[derive(Debug, Default, Clone)]
pub struct Looks {
    pub prints: HashMap<ClothRef, Arc<PrintImage>>,
    pub reliefs: HashMap<ClothRef, crate::reliefs::ClothRelief>,
    pub images: HashMap<DetailId, Arc<PrintImage>>,
}

/// An image on a piece's mesh: each of its coordinates (0 to 1 across,
/// then down) is a row's `x·u + y·v + z` of the mesh's own.
#[derive(Debug, Clone)]
pub struct MeshImage {
    pub image: Arc<PrintImage>,
    pub map: [[f32; 3]; 2],
}

impl Looks {
    /// Read afresh (no cache) for `project`, its images from `dir`.
    pub fn read(project: &Project, dir: Option<&Path>) -> Self {
        let mut prints = Prints::default();
        Self {
            prints: prints.all(project, dir),
            reliefs: crate::reliefs::Reliefs::default().all(project, dir),
            images: prints.all_placed(project, dir),
        }
    }

    /// The images on `panel`, from the bottom one to the top one, over
    /// the texture coordinates [`piece_uvs`] gives its vertices for a
    /// print of `aspect`.
    pub fn images_on(&self, project: &Project, panel: PanelId, aspect: f64) -> Vec<MeshImage> {
        let Some(mesh) = project.print_frame(panel, aspect) else {
            return Vec::new();
        };
        project
            .placed_images()
            .filter(|(_, i)| i.panel == panel)
            .filter_map(|(id, i)| {
                let image = self.images.get(&id)?;
                let map = i.frame(image.aspect).after(&mesh)?;
                Some(MeshImage {
                    image: image.clone(),
                    map: map.map(|row| row.map(|x| x as f32)),
                })
            })
            .collect()
    }
}
