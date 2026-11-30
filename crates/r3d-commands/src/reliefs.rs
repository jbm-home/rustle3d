//! Garments' reliefs as maps and texture coordinates (spec 40): the
//! built-in weaves drawn once, the user's normal and roughness images
//! read from the project folder, and where each cloth vertex falls on the
//! relief. Shared by the app, the headless renders and the glTF export.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use glam::DVec2;
use r3d_core::{GarmentId, Project, ReliefImages, ReliefSource, Texture, Weave, relief};

use crate::drape::{Drape, Piece};
use crate::prints::MAX_DRAWN_SIDE;

/// An image file as the exports embed it.
#[derive(Debug)]
pub struct ImageFile {
    pub bytes: Vec<u8>,
    /// `image/png` or `image/jpeg`.
    pub mime: &'static str,
}

/// A relief's maps, ready to draw.
#[derive(Debug)]
pub struct ReliefImage {
    /// Changes whenever the pixels do.
    pub key: u64,
    /// RGB the normal (glTF encoding), alpha the roughness; at most
    /// [`MAX_DRAWN_SIDE`] a side. Data, not sRGB colours.
    pub texture: Arc<Texture>,
    /// Is alpha the roughness itself (the user's roughness map), rather
    /// than a share of the fabric's?
    pub absolute_roughness: bool,
    /// The normal map's height over its width (the roughness map's
    /// without one).
    pub aspect: f64,
    /// The normal map the exports embed (none: only a roughness map).
    pub normal: Option<ImageFile>,
    /// The roughness map the exports embed, roughness in green.
    pub roughness: Option<ImageFile>,
}

/// A garment's relief to draw: its maps, how strong, how rough.
#[derive(Debug, Clone)]
pub struct GarmentRelief {
    pub image: Arc<ReliefImage>,
    /// 0 (smooth, never given here) to 2.
    pub strength: f32,
    /// What multiplies the map's roughness: the fabric's roughness, or 1
    /// for the user's roughness map.
    pub roughness_factor: f32,
}

/// What a relief's pixels depend on.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Key {
    Weave(Weave),
    /// Each file with its length and when it last changed.
    Images(
        Vec<(String, u64, Option<std::time::SystemTime>)>,
        ReliefImages,
    ),
}

/// Reliefs already drawn or read, as [`crate::prints::Prints`] does for
/// prints.
#[derive(Debug, Default)]
pub struct Reliefs {
    cache: HashMap<Key, Option<Arc<ReliefImage>>>,
}

fn hash(key: &Key) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    // Apart from the prints' keys.
    "relief".hash(&mut h);
    key.hash(&mut h);
    h.finish()
}

/// `texture`'s alpha as a roughness map (green; red and blue 0, so a
/// glTF reader finds no metal).
fn roughness_png(texture: &Texture) -> Vec<u8> {
    let rgba = texture
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [0, p[3], 0, 255])
        .collect();
    r3d_io::texture::encode_png(&Texture {
        width: texture.width,
        height: texture.height,
        rgba,
    })
}

/// `texture`'s normals alone (alpha 255).
fn normal_png(texture: &Texture) -> Vec<u8> {
    let rgba = texture
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[0], p[1], p[2], 255])
        .collect();
    r3d_io::texture::encode_png(&Texture {
        width: texture.width,
        height: texture.height,
        rgba,
    })
}

impl Reliefs {
    /// The relief `garment` shows, its images read from `dir` (the
    /// project folder; none: images are left out). `None` when it is
    /// smooth (strength 0) or its images are all missing or unreadable.
    pub fn of(
        &mut self,
        project: &Project,
        dir: Option<&Path>,
        garment: GarmentId,
    ) -> Option<GarmentRelief> {
        let g = project.garments().get(&garment)?;
        let relief = g.shown_relief();
        if relief.strength <= 0.0 {
            return None;
        }
        let key = match &relief.source {
            ReliefSource::Weave(w) => Key::Weave(*w),
            ReliefSource::Images(images) => {
                let dir = dir?;
                let files = images
                    .paths()
                    .filter(|p| r3d_core::print::image_path_ok(p))
                    .filter_map(|p| {
                        let meta = std::fs::metadata(dir.join(p)).ok()?;
                        Some((p.clone(), meta.len(), meta.modified().ok()))
                    })
                    .collect();
                Key::Images(files, images.clone())
            }
        };
        let image = match self.cache.get(&key) {
            Some(found) => found.clone(),
            None => {
                let made = Self::make(&key, dir).map(Arc::new);
                // Old versions of edited files are dropped.
                if let Key::Images(_, images) = &key {
                    self.cache
                        .retain(|k, _| !matches!(k, Key::Images(_, i) if i == images));
                }
                self.cache.insert(key, made.clone());
                made
            }
        }?;
        let roughness_factor = if image.absolute_roughness {
            1.0
        } else {
            g.fabric.look().roughness
        };
        Some(GarmentRelief {
            image,
            strength: relief.strength as f32,
            roughness_factor,
        })
    }

    fn make(key: &Key, dir: Option<&Path>) -> Option<ReliefImage> {
        match key {
            Key::Weave(w) => {
                let texture = relief::weave(*w);
                Some(ReliefImage {
                    key: hash(key),
                    absolute_roughness: false,
                    aspect: 1.0,
                    normal: Some(ImageFile {
                        bytes: normal_png(&texture),
                        mime: "image/png",
                    }),
                    roughness: Some(ImageFile {
                        bytes: roughness_png(&texture),
                        mime: "image/png",
                    }),
                    texture: Arc::new(texture),
                })
            }
            Key::Images(_, images) => {
                let dir = dir?;
                let read = |path: &Option<String>| -> Option<(Texture, ImageFile)> {
                    let path = path.as_ref()?;
                    let bytes = std::fs::read(dir.join(path)).ok()?;
                    let texture = r3d_io::texture::decode(&bytes).ok()?;
                    let mime = r3d_io::texture::mime(&bytes)?;
                    Some((texture, ImageFile { bytes, mime }))
                };
                let normal = read(&images.normal);
                let roughness = read(&images.roughness);
                if normal.is_none() && roughness.is_none() {
                    return None;
                }
                let aspect = normal
                    .as_ref()
                    .or(roughness.as_ref())
                    .map_or(1.0, |(t, _)| t.aspect());
                let texture = relief::combine(
                    normal.as_ref().map(|(t, _)| t),
                    roughness.as_ref().map(|(t, _)| t),
                )
                .fitted_raw(MAX_DRAWN_SIDE);
                Some(ReliefImage {
                    key: hash(key),
                    texture: Arc::new(texture),
                    absolute_roughness: roughness.is_some(),
                    aspect,
                    normal: normal.map(|(_, f)| f),
                    roughness: roughness.map(|(_, f)| f),
                })
            }
        }
    }

    /// The relief of every garment that shows one.
    pub fn all(
        &mut self,
        project: &Project,
        dir: Option<&Path>,
    ) -> HashMap<GarmentId, GarmentRelief> {
        project
            .garments()
            .keys()
            .filter_map(|id| Some((*id, self.of(project, dir, *id)?)))
            .collect()
    }
}

/// Texture coordinates of `piece`'s particles on its garment's relief
/// (spec 40), in repeats along the grain; `aspect` is the normal map's
/// height over width (1 when unknown).
pub fn piece_uvs(project: &Project, drape: &Drape, piece: &Piece, aspect: f64) -> Vec<[f32; 2]> {
    let Some(frame) = project.relief_frame(piece.panel, aspect) else {
        return Vec::new();
    };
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

/// The aspect of `piece`'s garment's relief among `reliefs` (1 without).
pub fn aspect_of(
    project: &Project,
    reliefs: &HashMap<GarmentId, GarmentRelief>,
    piece: &Piece,
) -> f64 {
    project
        .panel(piece.panel)
        .and_then(|p| reliefs.get(&p.garment))
        .map_or(1.0, |r| r.image.aspect)
}
