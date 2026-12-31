//! The built-in body's look (spec 51): skin images and eyes from
//! MakeHuman's CC0 system assets (a separate download from the body's
//! files), at a pinned checksum.
//!
//! Skins: the young african, asian and caucasian ones of each sex,
//! the hair painted on the groin filled with the skin around (our body
//! is smooth there, as a dress form), halved to 1024 pixels and written
//! as JPEG to `assets/avatars/skins/`.
//! Eyes: the high-poly eyes placed on the base mesh by their proxy file,
//! without their corneas (the transparent part of the image), each then
//! carried by the body vertices nearest its centre (the socket around
//! it: the body mesh is closed, each eye sits in a hollow). Their image
//! is the light brown one with the iris darkened (the brown one reads
//! red).
//! The head's frame, the face's expression, the hair, eyebrows and
//! eyelashes: see [`crate::makehuman_head`].

use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

use glam::Vec3;
use r3d_avatar::pack::{Eye, Look};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::makehuman_head::{self as head, Body};

/// Side of the skin images written (pixels).
const SKIN_SIDE: u32 = 1024;
const EYE_SIDE: u32 = 512;
const JPEG_QUALITY: u8 = 90;
/// The iris: pixels this saturated, fully from the second; and what its
/// brightness is multiplied by (linear).
const IRIS_FROM: f32 = 0.2;
const IRIS_TO: f32 = 0.45;
const IRIS_DARKENING: f32 = 0.35;
/// Body vertices carrying each eye.
const CARRIERS: usize = 24;
/// The groin, cleared on the skin images: the front of the body within
/// this half width of the median plane (m), from this far below the
/// crotch to this far above it.
const GROIN_HALF_WIDTH: f32 = 0.085;
const GROIN_BELOW: f32 = 0.02;
const GROIN_ABOVE: f32 = 0.14;
/// Pixels the cleared area is widened by, and smoothing passes over it.
const GROIN_MARGIN: usize = 6;
const FILL_SMOOTHING: usize = 30;

/// The skins written, as `skins/<ethnicity>_<sex>` in the assets and
/// `<ethnicity>-<sex>.jpg` in ours.
pub const SKINS: [(&str, &str); 6] = [
    ("african", "female"),
    ("african", "male"),
    ("asian", "female"),
    ("asian", "male"),
    ("caucasian", "female"),
    ("caucasian", "male"),
];

pub type Archive = zip::ZipArchive<std::io::Cursor<Vec<u8>>>;

/// Our copy of the archives, should their site go away: a release of
/// our resources repository holding them as they are (their SHA-256 is
/// checked all the same).
const MIRROR: &str = "https://github.com/jbm-home/rustle3d-resources/releases/download/makehuman";

/// A MakeHuman asset archive: the body's files from MakeHuman's
/// repository (our copy only, read when the repository fails), the
/// system assets, or a community pack of hairstyles (spec 61) or shoes
/// (spec 81).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pack {
    Body,
    System,
    Hair01,
    Hair02,
    Hair03,
    Shoes01,
}

impl Pack {
    /// Its file name, its URL (none when only our copy has it) and its
    /// SHA-256.
    fn source(self) -> (&'static str, Option<&'static str>, &'static str) {
        match self {
            Pack::Body => (
                "makehuman-data-a8bc2d54-2.zip",
                None,
                "26cfed49a94c3d50a142c1befccf3d30ec266690f6754f6f06270143ade0c802",
            ),
            Pack::System => (
                "makehuman_system_assets_cc0.zip",
                Some(
                    "http://files.makehumancommunity.org/asset_packs/makehuman_system_assets/makehuman_system_assets_cc0.zip",
                ),
                "b542127a8e25547c7c29c19f2d1d2adb9a664c80396ecd694095dbc8028a0107",
            ),
            Pack::Hair01 => (
                "hair01_cc0.zip",
                Some("https://files.makehumancommunity.org/asset_packs/hair01/hair01_cc0.zip"),
                "49445d69848a313ec41a9970f6a0fe4bcf925c9f1c6ef40a76f119c2e07940c9",
            ),
            Pack::Hair02 => (
                "hair02_ccby.zip",
                Some("https://files.makehumancommunity.org/asset_packs/hair02/hair02_ccby.zip"),
                "c681e5efd37df4007a52253a8d071aedbfe3b614f199d8dae4ae76d5bd7d95c9",
            ),
            Pack::Hair03 => (
                "hair03_ccby.zip",
                Some("https://files.makehumancommunity.org/asset_packs/hair03/hair03_ccby.zip"),
                "776c277cb6bcebc32907e05fa94d119e48742cdc1c34183996fc3e65e17a2740",
            ),
            Pack::Shoes01 => (
                "shoes01_cc0.zip",
                Some("https://files.makehumancommunity.org/asset_packs/shoes01/shoes01_cc0.zip"),
                "ded3f70428505eabbf1f6d7b5f61196a7366ef20757103d276ad0ed336c35ada",
            ),
        }
    }

    /// Its file name, as the provenance names it.
    pub fn file(self) -> &'static str {
        self.source().0
    }
}

/// The archives, each downloaded once into `target/`, checked, and
/// opened when first read.
pub struct Archives {
    root: std::path::PathBuf,
    open: Vec<(Pack, Archive)>,
}

impl Archives {
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            open: Vec::new(),
        }
    }

    pub fn get(&mut self, pack: Pack) -> Result<&mut Archive, String> {
        if !self.open.iter().any(|(p, _)| *p == pack) {
            let archive = fetch(&self.root, pack)?;
            self.open.push((pack, archive));
        }
        self.open
            .iter_mut()
            .find(|(p, _)| *p == pack)
            .map(|(_, a)| a)
            .ok_or_else(|| format!("{pack:?}: not open"))
    }
}

/// `pack`, from `target/` or downloaded there (from its site, else from
/// our copy), checked.
fn fetch(root: &Path, pack: Pack) -> Result<Archive, String> {
    let (file, url, sha256) = pack.source();
    let cache = root.join("target").join(file);
    let bytes = match std::fs::read(&cache) {
        Ok(b) => b,
        Err(_) => {
            let mirror = format!("{MIRROR}/{file}");
            let b = match url {
                Some(url) => download(url).or_else(|first| {
                    eprintln!("{first}; trying our copy");
                    download(&mirror)
                })?,
                None => download(&mirror)?,
            };
            std::fs::write(&cache, &b).map_err(|e| format!("{}: {e}", cache.display()))?;
            b
        }
    };
    let sum: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if sum != sha256 {
        return Err(format!(
            "{}: checksum {sum}, expected {sha256}",
            cache.display()
        ));
    }
    zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| format!("{file}: {e}"))
}

fn download(url: &str) -> Result<Vec<u8>, String> {
    eprintln!("fetch {url}");
    ureq::get(url)
        .call()
        .map_err(|e| format!("{url}: {e}"))?
        .body_mut()
        .with_config()
        .limit(512 << 20)
        .read_to_vec()
        .map_err(|e| format!("{url}: {e}"))
}

pub fn read(zip: &mut Archive, name: &str) -> Result<Vec<u8>, String> {
    let mut file = zip.by_name(name).map_err(|e| format!("{name}: {e}"))?;
    let mut out = Vec::new();
    file.read_to_end(&mut out)
        .map_err(|e| format!("{name}: {e}"))?;
    Ok(out)
}

/// A PNG file's width, height and pixels, RGBA (grey ones as grey).
fn decode_png(bytes: &[u8], name: &str) -> Result<(u32, u32, Vec<u8>), String> {
    let bad = |e: png::DecodingError| format!("{name}: {e}");
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(bad)?;
    let (w, h) = reader.info().size();
    let mut buf = vec![0; reader.output_buffer_size().ok_or("too large")?];
    let info = reader.next_frame(&mut buf).map_err(bad)?;
    let channels = match info.color_type {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        other => return Err(format!("{name}: {other:?} pixels")),
    };
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for row in buf.chunks(info.line_size).take(h as usize) {
        for px in row.chunks(channels).take(w as usize) {
            let (rgb, alpha) = match px {
                [g] => ([*g; 3], 255),
                [g, a] => ([*g; 3], *a),
                [r, g, b] => ([*r, *g, *b], 255),
                [r, g, b, a, ..] => ([*r, *g, *b], *a),
                _ => return Err(format!("{name}: short row")),
            };
            rgba.extend_from_slice(&rgb);
            rgba.push(alpha);
        }
    }
    Ok((w, h, rgba))
}

/// An image's pixels, RGBA.
pub struct Image {
    pub side: u32,
    pub rgba: Vec<u8>,
}

impl Image {
    pub fn png(bytes: &[u8], name: &str) -> Result<Self, String> {
        let (w, h, rgba) = decode_png(bytes, name)?;
        if w != h {
            return Err(format!("{name}: not square"));
        }
        Ok(Self { side: w, rgba })
    }

    /// A PNG image as RGBA, stretched to `side` pixels square when it is
    /// not square (its texture coordinates run over the whole image, so
    /// stretching it keeps them).
    pub fn any(bytes: &[u8], name: &str, side: u32) -> Result<Self, String> {
        let (w, h, rgba) = decode_png(bytes, name)?;
        if w == h {
            return Ok(Self { side: w, rgba });
        }
        let decoded = image::RgbaImage::from_raw(w, h, rgba)
            .ok_or_else(|| format!("{name}: short pixels"))?;
        let square =
            image::imageops::resize(&decoded, side, side, image::imageops::FilterType::Triangle);
        Ok(Self {
            side,
            rgba: square.into_raw(),
        })
    }

    /// The image, made smaller if it is over `side` pixels a side.
    pub fn at_most(self, side: u32) -> Result<Self, String> {
        if self.side <= side {
            return Ok(self);
        }
        let large =
            image::RgbaImage::from_raw(self.side, self.side, self.rgba).ok_or("short pixels")?;
        let small =
            image::imageops::resize(&large, side, side, image::imageops::FilterType::Triangle);
        Ok(Self {
            side,
            rgba: small.into_raw(),
        })
    }

    /// Fills the pixels of `mask` with the colours around them: layer by
    /// layer from its border, each pixel the mean of its known
    /// neighbours, then smoothed.
    fn fill(&mut self, mask: &[bool]) {
        let n = self.side as usize;
        let mut known: Vec<bool> = mask.iter().map(|m| !m).collect();
        let neighbours = |i: usize| {
            let (x, y) = ((i % n) as isize, (i / n) as isize);
            (-1..=1)
                .flat_map(move |dy| (-1..=1).map(move |dx| (x + dx, y + dy)))
                .filter(move |&(a, b)| {
                    (a, b) != (x, y) && a >= 0 && b >= 0 && (a as usize) < n && (b as usize) < n
                })
                .map(move |(a, b)| b as usize * n + a as usize)
        };
        let mut todo: Vec<usize> = (0..n * n).filter(|&i| !known[i]).collect();
        while !todo.is_empty() {
            let layer: Vec<usize> = todo
                .iter()
                .copied()
                .filter(|&i| neighbours(i).any(|j| known[j]))
                .collect();
            if layer.is_empty() {
                break;
            }
            for &i in &layer {
                let (mut sum, mut count) = ([0u32; 3], 0);
                for j in neighbours(i).filter(|&j| known[j]) {
                    for c in 0..3 {
                        sum[c] += u32::from(self.rgba[j * 4 + c]);
                    }
                    count += 1;
                }
                for c in 0..3 {
                    self.rgba[i * 4 + c] = (sum[c] / count.max(1)) as u8;
                }
            }
            for &i in &layer {
                known[i] = true;
            }
            todo.retain(|&i| !known[i]);
        }
        let inside: Vec<usize> = (0..n * n).filter(|&i| mask[i]).collect();
        for _ in 0..FILL_SMOOTHING {
            let before = self.rgba.clone();
            for &i in &inside {
                let (mut sum, mut count) = ([0u32; 3], 0);
                for j in neighbours(i).chain([i]) {
                    for c in 0..3 {
                        sum[c] += u32::from(before[j * 4 + c]);
                    }
                    count += 1;
                }
                for c in 0..3 {
                    self.rgba[i * 4 + c] = (sum[c] / count) as u8;
                }
            }
        }
    }

    /// Darkens the iris (the saturated pixels) toward a dark brown, in
    /// linear light; the white of the eye stays.
    fn darken_iris(&mut self) {
        let to_linear = |c: u8| (f32::from(c) / 255.0).powf(2.2);
        let to_srgb = |c: f32| (c.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8;
        for px in self.rgba.as_chunks_mut::<4>().0 {
            let hi = px[..3].iter().copied().max().unwrap_or(0);
            let lo = px[..3].iter().copied().min().unwrap_or(0);
            let saturation = if hi == 0 {
                0.0
            } else {
                f32::from(hi - lo) / f32::from(hi)
            };
            let t = ((saturation - IRIS_FROM) / (IRIS_TO - IRIS_FROM)).clamp(0.0, 1.0);
            let t = t * t * (3.0 - 2.0 * t);
            for c in &mut px[..3] {
                *c = to_srgb(to_linear(*c) * (1.0 - t * (1.0 - IRIS_DARKENING)));
            }
        }
    }

    /// Alpha at `uv` (0..1, v down).
    fn alpha(&self, uv: [f32; 2]) -> u8 {
        let at = |c: f32| ((c.clamp(0.0, 1.0) * self.side as f32) as u32).min(self.side - 1);
        let i = (at(uv[1]) * self.side + at(uv[0])) as usize * 4 + 3;
        self.rgba.get(i).copied().unwrap_or(0)
    }

    /// The image averaged down to `side` pixels, as JPEG.
    pub fn jpeg(&self, side: u32) -> Result<Vec<u8>, String> {
        let k = (self.side / side).max(1);
        let mut rgb = Vec::with_capacity((side * side * 3) as usize);
        for y in 0..side {
            for x in 0..side {
                for c in 0..3 {
                    let mut sum = 0u32;
                    for dy in 0..k {
                        for dx in 0..k {
                            let i = (((y * k + dy) * self.side + x * k + dx) * 4 + c) as usize;
                            sum += u32::from(self.rgba.get(i).copied().unwrap_or(0));
                        }
                    }
                    rgb.push((sum / (k * k)) as u8);
                }
            }
        }
        let mut out = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY)
            .encode(&rgb, side, side, image::ExtendedColorType::Rgb8)
            .map_err(|e| e.to_string())?;
        Ok(out)
    }
}

/// MakeHuman's face pose units, from its repository.
pub struct FaceUnits {
    pub bvh: String,
    pub json: Value,
}

/// Writes the skin, eye and hair images, and returns the body's look:
/// its texture coordinates, its eyes, its head's frame and expression,
/// and what it can wear on its head.
pub fn run(
    root: &Path,
    archives: &mut Archives,
    body: &mut Body<'_>,
    corner_uvs: &[[[f32; 2]; 3]],
    rig: (&Value, &Value),
    units: &FaceUnits,
) -> Result<(Look, Vec<String>), String> {
    let (positions, triangles) = (body.positions, body.triangles);
    let zip = archives.get(Pack::System)?;
    let out = root.join("assets/avatars/skins");
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut files = Vec::new();
    let mut groin: Option<Vec<bool>> = None;
    for (ethnicity, sex) in SKINS {
        let dir = format!("skins/young_{ethnicity}_{sex}/");
        let name = zip
            .file_names()
            .filter_map(Result::ok)
            .find(|n| n.starts_with(&dir) && n.ends_with(".png"))
            .map(|n| n.into_owned())
            .ok_or(format!("no image in {dir}"))?;
        let mut image = Image::png(&read(zip, &name)?, &name)?;
        let mask =
            groin.get_or_insert_with(|| groin_mask(image.side, positions, triangles, corner_uvs));
        image.fill(mask);
        let path = out.join(format!("{ethnicity}-{sex}.jpg"));
        std::fs::write(&path, image.jpeg(SKIN_SIDE)?)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        files.push(name);
    }
    let eye_name = "eyes/materials/brownlight_eye.png";
    let mut eye_image = Image::png(&read(zip, eye_name)?, eye_name)?;
    eye_image.darken_iris();
    let path = out.join("eye.jpg");
    std::fs::write(&path, eye_image.jpeg(EYE_SIDE)?)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    files.push(eye_name.to_owned());

    let (vertices, uvs, look_triangles) = textured(triangles, corner_uvs);
    let obj = String::from_utf8_lossy(&read(zip, "eyes/high-poly/high-poly.obj")?).into_owned();
    let clo = String::from_utf8_lossy(&read(zip, "eyes/high-poly/high-poly.mhclo")?).into_owned();
    files.push("eyes/high-poly/high-poly.obj".into());
    files.push("eyes/high-poly/high-poly.mhclo".into());
    let eyes = eyes(body.all, body.floor, positions, &obj, &clo, &eye_image)?;
    body.eyes = [0, 1].map(|k| {
        eyes.get(k).map_or(Vec3::ZERO, |e: &Eye| {
            e.frame_of(positions).map_or(Vec3::ZERO, |f| f.0)
        })
    });

    let head_frame = head::head_vertices(body)?;
    let (skel, skin) = rig;
    let (expression_vertices, expression_offsets) =
        head::expression(body, head_frame, skel, skin, &units.bvh, &units.json)?;
    let hair_dir = root.join("assets/avatars/hair");
    std::fs::create_dir_all(&hair_dir).map_err(|e| format!("{}: {e}", hair_dir.display()))?;
    let (proxies, proxy_files) = head::proxies(archives, body, head_frame, &hair_dir)?;
    files.extend(proxy_files);
    let (shoes, shoe_files) =
        crate::makehuman_shoes::shoes(archives, body, &root.join("assets/avatars/shoes"))?;
    files.extend(shoe_files);
    Ok((
        Look {
            vertices,
            uvs,
            triangles: look_triangles,
            eyes,
            head: head_frame,
            expression_vertices,
            expression_offsets,
            proxies,
            shoes,
        },
        files,
    ))
}

/// The groin's pixels on a skin image of `side` pixels: the triangles
/// in front of the crotch, widened by a margin.
fn groin_mask(
    side: u32,
    positions: &[Vec3],
    triangles: &[[u32; 3]],
    corner_uvs: &[[[f32; 2]; 3]],
) -> Vec<bool> {
    let n = side as usize;
    let height = positions.iter().map(|p| p.y).fold(0.0, f32::max);
    // The crotch: the lowest point of the median plane above the knees.
    let crotch = positions
        .iter()
        .filter(|p| p.x.abs() < 0.004 && p.y > 0.4 * height)
        .map(|p| p.y)
        .fold(f32::MAX, f32::min);
    let mut mask = vec![false; n * n];
    for (t, uv) in triangles.iter().zip(corner_uvs) {
        let c = t.iter().map(|i| positions[*i as usize]).sum::<Vec3>() / 3.0;
        let inside = c.x.abs() < GROIN_HALF_WIDTH
            && c.z > 0.0
            && c.y > crotch - GROIN_BELOW
            && c.y < crotch + GROIN_ABOVE;
        if inside {
            cover(&mut mask, side, *uv);
        }
    }
    for _ in 0..GROIN_MARGIN {
        let before = mask.clone();
        for y in 1..n - 1 {
            for x in 1..n - 1 {
                let i = y * n + x;
                mask[i] =
                    before[i] || before[i - 1] || before[i + 1] || before[i - n] || before[i + n];
            }
        }
    }
    mask
}

/// Marks the pixels of a `side`-pixel square image inside the triangle
/// `uv` (0..1, v down).
pub fn cover(mask: &mut [bool], side: u32, uv: [[f32; 2]; 3]) {
    let n = side as usize;
    let p = uv.map(|[u, v]| (u * side as f32, v * side as f32));
    let lo = |k: fn(&(f32, f32)) -> f32| p.iter().map(k).fold(f32::MAX, f32::min).max(0.0) as usize;
    let hi = |k: fn(&(f32, f32)) -> f32| {
        (p.iter().map(k).fold(0.0, f32::max).max(0.0) as usize + 1).min(n)
    };
    let edge = |a: (f32, f32), b: (f32, f32), q: (f32, f32)| {
        (b.0 - a.0) * (q.1 - a.1) - (b.1 - a.1) * (q.0 - a.0)
    };
    for y in lo(|q| q.1)..hi(|q| q.1) {
        for x in lo(|q| q.0)..hi(|q| q.0) {
            let q = (x as f32 + 0.5, y as f32 + 0.5);
            let e = [
                edge(p[0], p[1], q),
                edge(p[1], p[2], q),
                edge(p[2], p[0], q),
            ];
            if (e.iter().all(|v| *v >= 0.0) || e.iter().all(|v| *v <= 0.0))
                && let Some(m) = mask.get_mut(y * n + x)
            {
                *m = true;
            }
        }
    }
}

/// The body's triangles on vertices with one texture coordinate each: a
/// vertex on a seam of the image is split.
#[allow(clippy::type_complexity)]
fn textured(
    triangles: &[[u32; 3]],
    corner_uvs: &[[[f32; 2]; 3]],
) -> (Vec<u32>, Vec<[f32; 2]>, Vec<[u32; 3]>) {
    let mut index: HashMap<(u32, [u32; 2]), u32> = HashMap::new();
    let (mut vertices, mut uvs, mut out) = (Vec::new(), Vec::new(), Vec::new());
    for (t, c) in triangles.iter().zip(corner_uvs) {
        let mut tri = [0; 3];
        for k in 0..3 {
            let key = (t[k], c[k].map(f32::to_bits));
            tri[k] = *index.entry(key).or_insert_with(|| {
                vertices.push(t[k]);
                uvs.push(c[k]);
                vertices.len() as u32 - 1
            });
        }
        out.push(tri);
    }
    (vertices, uvs, out)
}

/// Both eyes, left (+x) first, each on its socket's rim.
fn eyes(
    all: &[Vec3],
    floor: f32,
    positions: &[Vec3],
    obj: &str,
    clo: &str,
    image: &Image,
) -> Result<Vec<Eye>, String> {
    let points: Vec<Vec3> = head::proxy_points(all, floor, clo)?
        .iter()
        .map(|p| p.at)
        .collect();
    let (texcoords, faces) = head::parse_obj(obj)?;
    let mut eyes = Vec::new();
    for left in [true, false] {
        let mut index: HashMap<(u32, u32), u32> = HashMap::new();
        let mut eye = Eye::default();
        let mut world = Vec::new();
        for face in &faces {
            let corners: Vec<(Vec3, [f32; 2])> = face
                .iter()
                .map(|(v, vt)| Some((*points.get(*v as usize)?, *texcoords.get(*vt as usize)?)))
                .collect::<Option<_>>()
                .ok_or("eyes: index out of range")?;
            let centre = corners.iter().map(|c| c.0).sum::<Vec3>() / corners.len() as f32;
            let uv = corners
                .iter()
                .fold([0.0, 0.0], |a, c| [a[0] + c.1[0], a[1] + c.1[1]])
                .map(|x| x / corners.len() as f32);
            // The other eye, or the cornea (transparent on the image).
            if (centre.x > 0.0) != left || image.alpha(uv) < 128 {
                continue;
            }
            let ids: Vec<u32> = face
                .iter()
                .zip(&corners)
                .map(|(key, (p, uv))| {
                    *index.entry(*key).or_insert_with(|| {
                        world.push(*p);
                        eye.uvs.push(*uv);
                        world.len() as u32 - 1
                    })
                })
                .collect();
            for k in 1..ids.len().saturating_sub(1) {
                eye.triangles.push([ids[0], ids[k], ids[k + 1]]);
            }
        }
        if world.is_empty() {
            return Err("eyes: no eyeball faces".into());
        }
        let centre = world.iter().copied().sum::<Vec3>() / world.len() as f32;
        // The socket: the body vertices nearest the eye's centre; its
        // frame from the nearest, the one farthest from it, and the one
        // farthest from the line through both.
        let mut near: Vec<u32> = (0..positions.len() as u32).collect();
        near.sort_by(|a, b| {
            let d = |i: &u32| positions[*i as usize].distance(centre);
            d(a).total_cmp(&d(b))
        });
        near.truncate(CARRIERS);
        let at = |k: usize| positions[near[k] as usize];
        let far = (0..near.len())
            .max_by(|a, b| at(*a).distance(at(0)).total_cmp(&at(*b).distance(at(0))))
            .ok_or("eyes: no socket")?;
        let axis = (at(far) - at(0)).normalize_or_zero();
        let off = |k: usize| (at(k) - at(0)).reject_from_normalized(axis).length();
        let side = (0..near.len())
            .max_by(|a, b| off(*a).total_cmp(&off(*b)))
            .ok_or("eyes: no socket")?;
        eye.frame = [0, far as u32, side as u32];
        eye.ring = near;
        let n = eye.ring.len();
        let (c, radius, [x, y, z]) = eye.frame_of(positions).ok_or("eyes: flat socket")?;
        eye.points = world
            .iter()
            .map(|p| {
                let d = (*p - c) / radius;
                Vec3::new(d.dot(x), d.dot(y), d.dot(z))
            })
            .collect();
        eprintln!(
            "eye: {} points, {} triangles, on {n} vertices, {:.1} mm from their centre",
            eye.points.len(),
            eye.triangles.len(),
            centre.distance(c) * 1000.0
        );
        eyes.push(eye);
    }
    Ok(eyes)
}
