//! A piece's colours painted into one texture for the 3D and game
//! exports (spec 66), whose formats have no images laid over a material:
//! its cloth's colour or print, then the images placed on it.

use std::collections::HashMap;
use std::sync::Arc;

use glam::DVec2;
use r3d_core::{ClothRef, PanelId, Project, Texture, UvFrame};

use crate::prints::{Looks, PrintImage};

/// Longest side of a piece's texture (pixels).
const MAX_SIDE: f64 = 4096.0;
/// The fewest pixels per millimetre of a piece's texture, so that the
/// edge of a coarse image stays clean.
const MIN_DENSITY: f64 = 2.0;

/// An image and where it lies on the pattern.
struct Laid {
    texture: Arc<Texture>,
    frame: UvFrame,
}

impl Laid {
    /// `image` in `frame`, made coarser until it has about `density`
    /// pixels per millimetre: more would be skipped over.
    fn new(image: &PrintImage, frame: UvFrame, density: f64) -> Self {
        let mut texture = image.texture.clone();
        while texture.width.min(texture.height) > 1 && fineness(&texture, &frame) > 1.5 * density {
            texture = Arc::new(texture.halved());
        }
        Self { texture, frame }
    }
}

/// How many pixels of `texture` lie on a millimetre across `frame`.
fn fineness(texture: &Texture, frame: &UvFrame) -> f64 {
    f64::from(texture.width) * frame.u.length()
}

/// What colours a piece, from the pattern's point of view.
pub(crate) struct Ink {
    plain: [u8; 4],
    print: Option<Laid>,
    /// The print is a lace's motif, open where it is transparent.
    openwork: bool,
    images: Vec<Laid>,
}

impl Ink {
    /// The colours of `panel`, to be read about `density` times per
    /// millimetre.
    pub(crate) fn of(project: &Project, panel: PanelId, looks: &Looks, density: f64) -> Self {
        let rgb = project.cloth_of(panel).map_or(0x80_8080, |c| c.rgb());
        let [_, r, g, b] = rgb.to_be_bytes();
        let print = project
            .cloth_ref(panel)
            .and_then(|at| looks.prints.get(&at))
            .and_then(|p| Some(Laid::new(p, project.print_frame(panel, p.aspect)?, density)));
        let images = placed_on(project, panel, looks)
            .map(|(image, frame)| Laid::new(image, frame, density))
            .collect();
        Self {
            plain: [r, g, b, 255],
            print,
            openwork: project
                .cloth_ref(panel)
                .is_some_and(|at| is_openwork(looks, at)),
            images,
        }
    }

    /// The colours of a bias strip cut in `cloth`, at a point along it,
    /// then across (mm).
    pub(crate) fn strip(project: &Project, cloth: ClothRef, looks: &Looks, density: f64) -> Self {
        let rgb = project.cloth(cloth).map_or(0x80_8080, |c| c.rgb());
        let [_, r, g, b] = rgb.to_be_bytes();
        let print = looks.prints.get(&cloth).and_then(|p| {
            let frame = project.strip_print_frame(cloth, p.aspect)?;
            Some(Laid::new(p, frame, density))
        });
        Self {
            plain: [r, g, b, 255],
            print,
            openwork: is_openwork(looks, cloth),
            images: Vec::new(),
        }
    }

    /// The colour at the pattern point `mm`.
    pub(crate) fn at(&self, mm: DVec2) -> [u8; 4] {
        let ground = self.print.as_ref().map_or(self.plain, |p| {
            let [r, g, b, a] = p.texture.sampled(p.frame.uv(mm), true);
            [r, g, b, if self.openwork { a } else { 255 }]
        });
        self.images.iter().fold(ground, |under, i| {
            let uv = i.frame.uv(mm);
            if uv != uv.clamp(DVec2::ZERO, DVec2::ONE) {
                return under;
            }
            let over = i.texture.sampled(uv, false);
            // Over a lace, the image fills the openings (Porter and Duff
            // 1984).
            let a = f64::from(over[3]) / 255.0;
            let covered = a + (1.0 - a) * f64::from(under[3]) / 255.0;
            let share = if covered > 0.0 { a / covered } else { 0.0 };
            let mix = |k: usize| {
                let (u, o) = (f64::from(under[k]), f64::from(over[k]));
                (u + (o - u) * share).round() as u8
            };
            [mix(0), mix(1), mix(2), (covered * 255.0).round() as u8]
        })
    }
}

/// Whether `cloth` shows a lace's motif.
pub(crate) fn is_openwork(looks: &Looks, cloth: ClothRef) -> bool {
    looks.prints.get(&cloth).is_some_and(|p| p.openwork)
}

/// The images on `panel` that can be read, from the bottom one to the
/// top one, and where each lies.
fn placed_on<'a>(
    project: &'a Project,
    panel: PanelId,
    looks: &'a Looks,
) -> impl Iterator<Item = (&'a Arc<PrintImage>, UvFrame)> {
    project
        .placed_images()
        .filter(move |(_, i)| i.panel == panel)
        .filter_map(|(id, i)| {
            let image = looks.images.get(&id)?;
            Some((image, i.frame(image.aspect)))
        })
}

/// A piece's colours in one texture.
pub(crate) struct Painted {
    pub texture: Texture,
    /// Where it lies on the pattern.
    pub frame: UvFrame,
}

/// Each piece that has an image, painted.
pub(crate) fn painted(project: &Project, looks: &Looks) -> HashMap<PanelId, Painted> {
    project
        .panels()
        .keys()
        .filter_map(|panel| Some((*panel, paint(project, *panel, looks)?)))
        .collect()
}

fn paint(project: &Project, panel: PanelId, looks: &Looks) -> Option<Painted> {
    let images = placed_on(project, panel, looks).map(|(i, f)| fineness(&i.texture, &f));
    let finest = images.reduce(f64::max)?;
    let bounds = project.panel_bounding_box(panel)?;
    let print = project
        .cloth_ref(panel)
        .and_then(|at| looks.prints.get(&at))
        .and_then(|p| Some(fineness(&p.texture, &project.print_frame(panel, p.aspect)?)))
        .unwrap_or_default();
    let size = bounds.max - bounds.min;
    let density = finest
        .max(print)
        .max(MIN_DENSITY)
        .min((MAX_SIDE - 2.0) / size.max_element().max(1.0));
    // A pixel more all around: the piece's edge is never blended with
    // the other side of the texture.
    let pixels = (size * density).ceil() + 2.0;
    let top_left = DVec2::new(bounds.min.x, bounds.max.y) + DVec2::new(-1.0, 1.0) / density;
    let ink = Ink::of(project, panel, looks, density);
    let (width, height) = (pixels.x as u32, pixels.y as u32);
    let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
    for y in 0..height {
        for x in 0..width {
            let at = DVec2::new(f64::from(x) + 0.5, -(f64::from(y) + 0.5)) / density;
            rgba.extend(ink.at(top_left + at));
        }
    }
    Some(Painted {
        texture: Texture {
            width,
            height,
            rgba,
        },
        frame: UvFrame::new(90.0, top_left, pixels / density),
    })
}
