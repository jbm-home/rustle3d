//! Images placed on a piece (spec 66): a logo, a motif, an engineered
//! print. Its pixels are decoded elsewhere, as a print's
//! ([`crate::print`]).

use glam::{DMat2, DVec2};
use r3d_geom::polygon;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::id::{DetailId, PanelId};
use crate::model::Project;
use crate::print::{UvFrame, image_path_ok};
use crate::{Detail, Texture};

/// The smallest and largest side of a placed image (mm).
pub const IMAGE_SIDE_MM: (f64, f64) = (1.0, 5000.0);

/// An image on one piece, over its cloth's colour and print.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlacedImage {
    pub panel: PanelId,
    /// A PNG or JPEG file, relative to the project folder.
    pub file: String,
    /// Where its middle is (mm, on the board).
    #[schemars(with = "[f64; 2]")]
    pub at: DVec2,
    pub width_mm: f64,
    /// `None`: the image's proportions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_mm: Option<f64>,
    /// Its turn (degrees, counter-clockwise); 0: upright on the board.
    pub angle_deg: f64,
}

impl PlacedImage {
    /// Its values within their ranges.
    pub fn valid(&self) -> bool {
        let side = |v: f64| (IMAGE_SIDE_MM.0..=IMAGE_SIDE_MM.1).contains(&v);
        image_path_ok(&self.file)
            && self.at.is_finite()
            && side(self.width_mm)
            && self.height_mm.is_none_or(side)
            && self.angle_deg.is_finite()
    }

    /// Its width and height (mm); `aspect` is the image's height over its
    /// width, used when no height is given.
    pub fn size_mm(&self, aspect: f64) -> DVec2 {
        let aspect = if aspect.is_finite() && aspect > 0.0 {
            aspect
        } else {
            1.0
        };
        DVec2::new(
            self.width_mm,
            self.height_mm.unwrap_or(self.width_mm * aspect),
        )
    }

    /// Its corners on the board (mm), counter-clockwise from the bottom
    /// left one.
    pub fn corners(&self, aspect: f64) -> [DVec2; 4] {
        let half = self.size_mm(aspect) / 2.0;
        let turn = DMat2::from_angle(self.angle_deg.to_radians());
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(x, y)| self.at + turn * (half * DVec2::new(x, y)))
    }

    /// The map from the board (mm) to the image: 0 to 1 across it and
    /// down it, beyond outside it.
    pub fn frame(&self, aspect: f64) -> UvFrame {
        let [_, _, _, top_left] = self.corners(aspect);
        UvFrame::new(self.angle_deg + 90.0, top_left, self.size_mm(aspect))
    }

    /// Whether it touches the piece `outline`; without a height, as a
    /// square (its file is not read).
    pub fn touches(&self, outline: &[DVec2]) -> bool {
        let corners = self.corners(1.0);
        polygon::contains(outline, self.at)
            || corners.iter().any(|c| polygon::contains(outline, *c))
            || outline.iter().any(|p| polygon::contains(&corners, *p))
            || crossing(outline, &corners)
    }
}

/// Whether two loops' sides cross.
fn crossing(a: &[DVec2], b: &[DVec2]) -> bool {
    let sides = |l: &[DVec2]| -> Vec<(DVec2, DVec2)> {
        l.iter()
            .copied()
            .zip(l.iter().copied().cycle().skip(1))
            .collect()
    };
    let b = sides(b);
    sides(a).iter().any(|(p, q)| {
        b.iter().any(|(r, s)| {
            let apart = |o: DVec2, d: DVec2, x: DVec2, y: DVec2| {
                (d - o).perp_dot(x - o) * (d - o).perp_dot(y - o) < 0.0
            };
            apart(*p, *q, *r, *s) && apart(*r, *s, *p, *q)
        })
    })
}

impl Project {
    /// Every image placed on a piece, from the bottom one to the top one.
    pub fn placed_images(&self) -> impl Iterator<Item = (DetailId, &PlacedImage)> {
        self.details().iter().filter_map(|(id, d)| match d {
            Detail::Image(i) => Some((*id, i)),
            _ => None,
        })
    }

    /// The project as a drape sees it: without what only changes how it
    /// looks or is called (placed images, the avatar's skin, hair and
    /// underwear, colours, prints, laces' motifs and reliefs, the photo scene, names and
    /// notes), whichever IDs come next. The face stays: it shapes the head
    /// the cloth rests on; so do the shoes worn. For comparing two states:
    /// without its skin, this one would be draped barefoot.
    pub fn draped_as(&self) -> Project {
        let mut p = self.clone();
        p.details.retain(|_, d| !matches!(d, Detail::Image(_)));
        p.next_id = 0;
        p.name.clear();
        p.display_unit = Default::default();
        p.photo = None;
        if let Some(a) = &mut p.avatar {
            // The cloth meets the shoes worn, whatever their colour.
            a.shoes = crate::Shoes {
                style: a.shod(),
                ..Default::default()
            };
            a.skin = Default::default();
            a.hair = Default::default();
            a.underwear = Default::default();
        }
        for g in p.garments.values_mut() {
            g.name.clear();
            g.notes.clear();
            let contrasts = g.contrasts.values_mut().map(|c| {
                c.name.clear();
                &mut c.cloth
            });
            for cloth in std::iter::once(&mut g.cloth).chain(contrasts) {
                cloth.color = None;
                cloth.print = None;
                cloth.lace = None;
                cloth.relief = None;
            }
        }
        for panel in p.panels.values_mut() {
            panel.name.clear();
            panel.print = Default::default();
        }
        p
    }
}

impl Texture {
    /// Half the size, each pixel's colour the average of the 2 × 2 it
    /// covers weighted by how opaque they are: transparent pixels do not
    /// darken the edge of a motif (Porter and Duff 1984, premultiplied
    /// colours).
    fn halved_by_alpha(&self) -> Texture {
        let (w, h) = ((self.width / 2).max(1), (self.height / 2).max(1));
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let mut colour = [0.0f32; 3];
                let mut alpha = 0u32;
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let sx = (2 * x + dx).min(self.width.saturating_sub(1));
                    let sy = (2 * y + dy).min(self.height.saturating_sub(1));
                    let [r, g, b, a] = self.pixel(i64::from(sx), i64::from(sy));
                    for (sum, c) in colour.iter_mut().zip([r, g, b]) {
                        *sum += crate::print::to_linear(c) * f32::from(a);
                    }
                    alpha += u32::from(a);
                }
                let [r, g, b] = colour.map(|c| crate::print::to_srgb(c / alpha.max(1) as f32));
                // Never quite transparent where there is a colour.
                rgba.extend([r, g, b, alpha.div_ceil(4) as u8]);
            }
        }
        Texture {
            width: w,
            height: h,
            rgba,
        }
    }

    /// Whether every pixel is opaque.
    fn opaque(&self) -> bool {
        self.rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255)
    }

    /// Ready to lie on a cloth: at most `max` pixels a side, and its
    /// transparent pixels given the colour of the opaque ones near them,
    /// taken from the coarser levels of its pyramid (Gortler et al. 1996,
    /// "The Lumigraph", push-pull), so that filtering its edge does not
    /// draw a dark line.
    pub fn for_placing(self, max: u32) -> Texture {
        if self.opaque() {
            return self.fitted(max);
        }
        let mut fine = self;
        while fine.width > max || fine.height > max {
            fine = fine.halved_by_alpha();
        }
        let mut coarser = Vec::new();
        let mut last = &fine;
        while last.width > 1 || last.height > 1 {
            coarser.push(last.halved_by_alpha());
            match coarser.last() {
                Some(t) => last = t,
                None => break,
            }
        }
        let mut from: Option<Texture> = None;
        for mut level in coarser.into_iter().rev() {
            if let Some(from) = &from {
                level.fill_transparent(from);
            }
            from = Some(level);
        }
        if let Some(from) = &from {
            fine.fill_transparent(from);
        }
        fine
    }

    /// The transparent pixels in the colours of `coarser`, half the size.
    fn fill_transparent(&mut self, coarser: &Texture) {
        let width = self.width.max(1) as usize;
        for (i, p) in self.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            if p[3] == 0 {
                let x = (i % width / 2) as i64;
                let y = (i / width / 2) as i64;
                let at = |v: i64, side: u32| v.min(i64::from(side) - 1);
                let [r, g, b, _] = coarser.pixel(at(x, coarser.width), at(y, coarser.height));
                *p = [r, g, b, 0];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn logo(at: DVec2, angle_deg: f64) -> PlacedImage {
        PlacedImage {
            panel: "panel:1".parse().unwrap(),
            file: "textures/logo.png".into(),
            at,
            width_mm: 80.0,
            height_mm: None,
            angle_deg,
        }
    }

    #[test]
    fn the_frame_runs_from_the_top_left_corner() {
        let i = logo(DVec2::new(100.0, 200.0), 0.0);
        let f = i.frame(0.5);
        let near = |p: DVec2, uv: (f64, f64)| {
            assert!(f.uv(p).distance(DVec2::new(uv.0, uv.1)) < 1e-9, "{p}");
        };
        near(DVec2::new(100.0, 200.0), (0.5, 0.5));
        near(DVec2::new(60.0, 220.0), (0.0, 0.0));
        near(DVec2::new(140.0, 180.0), (1.0, 1.0));
        // A quarter turn counter-clockwise: its top to the left.
        let f = logo(DVec2::ZERO, 90.0).frame(0.5);
        assert!(f.uv(DVec2::new(-20.0, 0.0)).distance(DVec2::new(0.5, 0.0)) < 1e-9);
    }

    #[test]
    fn an_image_touches_the_piece_it_overlaps() {
        let piece =
            [(0.0, 0.0), (300.0, 0.0), (300.0, 20.0), (0.0, 20.0)].map(|(x, y)| DVec2::new(x, y));
        assert!(logo(DVec2::new(150.0, 10.0), 0.0).touches(&piece));
        // Its middle outside, no corner of either in the other.
        assert!(logo(DVec2::new(150.0, 30.0), 0.0).touches(&piece));
        assert!(!logo(DVec2::new(150.0, 70.0), 0.0).touches(&piece));
    }

    #[test]
    fn transparent_pixels_take_their_neighbours_colour() {
        // A red pixel in the corner of a transparent black square.
        let mut rgba = vec![0u8; 8 * 8 * 4];
        rgba[..4].copy_from_slice(&[255, 0, 0, 255]);
        let t = Texture {
            width: 8,
            height: 8,
            rgba,
        }
        .for_placing(8);
        assert_eq!(t.pixel(0, 0), [255, 0, 0, 255]);
        for (x, y) in [(1, 0), (3, 3), (7, 7)] {
            assert_eq!(t.pixel(x, y), [255, 0, 0, 0], "{x} {y}");
        }
        // Halved, the colour stays and the opacity spreads.
        let t = t.for_placing(4);
        assert_eq!(t.pixel(0, 0)[..3], [255, 0, 0]);
        assert_eq!(t.pixel(0, 0)[3], 64);
    }
}
