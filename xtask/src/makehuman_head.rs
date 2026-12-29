//! What the built-in body wears on its head (spec 52), from MakeHuman's
//! CC0 assets: its hairstyles, eyebrows and eyelashes (system assets),
//! and a relaxed face made from MakeHuman's face pose units (the
//! makehuman repository's `data/poseunits`), with our own weights.
//!
//! Each proxy point is tied to a body triangle and lifted by an offset in
//! the head's frame (see `r3d_avatar::pack::Proxy`): on the body vertices
//! MakeHuman's proxy file names when they are all body vertices, else on
//! the nearest head triangle (hair and eyelashes are fitted to helper
//! geometry our body does not keep), or below the chin the nearest body
//! triangle (long hair lies on the back and shoulders: tied to the head,
//! it would go through a body broader than MakeHuman's base).

use std::collections::{BTreeMap, HashMap};

use glam::{Quat, Vec3};
use r3d_avatar::bvh::Bvh;
use r3d_avatar::pack::{Influences, Proxy};
use serde_json::Value;

use crate::makehuman_look::{Archives, Image, Pack, cover, read};

/// MakeHuman units are decimetres.
const TO_METRES: f32 = 0.1;

/// The hairstyles: MakeHuman's folder (`hair/<folder>/`), its name in
/// the body pack (`hair-<folder>`), and the archive it comes from: the
/// system assets' ten, then the community's (spec 61; CC0 in hair01,
/// CC-BY in hair02 and hair03, their authors in assets/avatars/README.md).
pub const HAIRSTYLES: [(&str, Pack); 42] = [
    ("afro01", Pack::System),
    ("bob01", Pack::System),
    ("bob02", Pack::System),
    ("braid01", Pack::System),
    ("long01", Pack::System),
    ("ponytail01", Pack::System),
    ("short01", Pack::System),
    ("short02", Pack::System),
    ("short03", Pack::System),
    ("short04", Pack::System),
    ("cortu_short_messy_hair", Pack::Hair01),
    ("culturalibre_hair_01", Pack::Hair01),
    ("culturalibre_hair_02", Pack::Hair01),
    ("culturalibre_hair_05", Pack::Hair01),
    ("elvs_double_mh_braid", Pack::Hair01),
    ("elvs_french_braid_variation", Pack::Hair01),
    ("elvs_reverse_french_braid_bun", Pack::Hair01),
    ("elvs_unkempt_french_braid", Pack::Hair01),
    ("faydaen_hair_1", Pack::Hair01),
    ("littleright_bobcut_hair", Pack::Hair01),
    ("rehmanpolanski_hair_bun_brown", Pack::Hair01),
    ("sonntag78_blond_with_headband", Pack::Hair01),
    ("toigo_blunt_bob", Pack::Hair01),
    ("toigo_blunt_bob_with_bangs", Pack::Hair01),
    ("toigo_curled_under_bob", Pack::Hair01),
    ("toigo_curled_under_bob_with_bangs", Pack::Hair01),
    ("toigo_inverted_bob", Pack::Hair01),
    ("toigo_inverted_bob_with_bangs", Pack::Hair01),
    ("elvs_50s_updo", Pack::Hair02),
    ("elvs_adrienne_hair", Pack::Hair02),
    ("elvs_ashley_may_hair", Pack::Hair02),
    ("elvs_hazel_hair", Pack::Hair02),
    ("elvs_island_princess_hair", Pack::Hair02),
    ("elvs_katherine_hair", Pack::Hair02),
    ("elvs_keylth_hair", Pack::Hair02),
    ("elvs_lady_hippy_hair", Pack::Hair02),
    ("elvs_maxwell_hair", Pack::Hair02),
    ("elvs_short_daisy_hair", Pack::Hair02),
    ("elvs_that_80s_babe_hair", Pack::Hair02),
    ("elvs_witchy_lil_bob", Pack::Hair02),
    ("culturalibre_hair_18", Pack::Hair03),
    ("grinsegold_wig_bun_blonde_braids", Pack::Hair03),
];

/// The face's other proxies: our name, MakeHuman's file (without
/// extension).
pub const FACE: [(&str, &str); 3] = [
    ("eyebrows-feminine", "eyebrows/eyebrow006/eyebrow006"),
    ("eyebrows-masculine", "eyebrows/eyebrow001/eyebrow001"),
    ("eyelashes", "eyelashes/eyelashes01/eyelashes01"),
];

/// Side of the hair images written (pixels).
const HAIR_SIDE: u32 = 1024;
/// The grey the hair images' median brightness is scaled to.
const MID_GREY: f32 = 128.0;
/// The images painted with their lighting: broad dark patches that the
/// views' own shading darkens again (spec 61). Their light is evened out
/// over this radius before they are graded ([`even_out`]).
const PAINTED_LIGHT: [&str; 5] = [
    "hair-braid01",
    "hair-elvs_double_mh_braid",
    "hair-elvs_french_braid_variation",
    "hair-elvs_reverse_french_braid_bun",
    "hair-elvs_unkempt_french_braid",
];
/// Radius of the light evened out on a 1024-pixel image (pixels): the
/// strands' detail is smaller and stays.
const EVEN_RADIUS_PX: f32 = 16.0;

/// The relaxed face: MakeHuman's face pose units and how much of each
/// (our own blend: the corners of the mouth a little up, the cheeks
/// with them, the upper lids a little lower than wide open).
const EXPRESSION: [(&str, f32); 6] = [
    ("MouthLeftPullUp", 0.3),
    ("MouthRightPullUp", 0.3),
    ("LeftCheekUp", 0.15),
    ("RightCheekUp", 0.15),
    ("LeftUpperLidClosed", 0.12),
    ("RightUpperLidClosed", 0.12),
];

/// Offsets below this (m) are left out of the expression.
const MIN_OFFSET: f32 = 1e-5;

/// How far above the scalp hair is kept, metres.
const CLEARANCE: f32 = 0.003;

/// How far around a hair point dipping under the scalp the hair is
/// lifted with it, metres.
const LIFT_REACH: f32 = 0.02;

/// The body as the pack holds it, and what the head's frame needs.
pub struct Body<'a> {
    /// Every OBJ vertex, helpers included (metres, before the floor shift).
    pub all: &'a [Vec3],
    pub floor: f32,
    /// OBJ vertex → body vertex.
    pub remap: &'a BTreeMap<u32, u32>,
    pub positions: &'a [Vec3],
    pub triangles: &'a [[u32; 3]],
    pub weights: &'a [Influences],
    /// The head's bone in `weights`.
    pub head_bone: u8,
    /// The left and the right foot's bones.
    pub feet: [u8; 2],
    /// The eyes' centres (m, pack coordinates).
    pub eyes: [Vec3; 2],
}

/// The head's frame vertices: the left and right temples (the head's
/// widest points at the eyes' height) and the crown.
pub fn head_vertices(body: &Body<'_>) -> Result<[u32; 3], String> {
    let head = |i: &usize| dominant(&body.weights[*i]) == body.head_bone;
    let eye_y = (body.eyes[0].y + body.eyes[1].y) * 0.5;
    let near_eyes: Vec<usize> = (0..body.positions.len())
        .filter(head)
        .filter(|i| (body.positions[*i].y - eye_y).abs() < 0.01)
        .collect();
    let x = |i: &usize| body.positions[*i].x;
    let left = near_eyes.iter().max_by(|a, b| x(a).total_cmp(&x(b)));
    let right = near_eyes.iter().min_by(|a, b| x(a).total_cmp(&x(b)));
    let crown = (0..body.positions.len())
        .filter(head)
        .max_by(|a, b| body.positions[*a].y.total_cmp(&body.positions[*b].y));
    match (left, right, crown) {
        (Some(l), Some(r), Some(c)) => Ok([*l as u32, *r as u32, c as u32]),
        _ => Err("head: no temples or crown".into()),
    }
}

fn dominant(w: &Influences) -> u8 {
    let mut best = 0;
    for k in 1..4 {
        if w.weights[k] > w.weights[best] {
            best = k;
        }
    }
    w.bones[best]
}

/// The head's frame on the pack's body (see `Look::head_frame`).
fn frame(body: &Body<'_>, head: [u32; 3]) -> Result<(f32, [Vec3; 3]), String> {
    let look = r3d_avatar::pack::Look {
        head,
        ..Default::default()
    };
    look.head_frame(body.positions)
        .ok_or("head: flat frame".into())
}

/// `v` (m) in the head's frame, in head widths.
fn to_head(v: Vec3, (width, [x, y, z]): (f32, [Vec3; 3])) -> Vec3 {
    Vec3::new(v.dot(x), v.dot(y), v.dot(z)) / width
}

/// A proxy point as its file gives it: on three OBJ vertices with
/// weights, or on one, plus an offset; and where it lies on the base
/// mesh (m, floor at 0).
#[derive(Clone)]
pub struct ProxyPoint {
    refs: [u32; 3],
    weights: [f32; 3],
    pub at: Vec3,
}

/// The proxy's points on the base mesh: each a weighted sum of three base
/// vertices plus an offset scaled like the base, as the proxy file gives
/// them.
pub fn proxy_points(all: &[Vec3], floor: f32, clo: &str) -> Result<Vec<ProxyPoint>, String> {
    let get = |i: &str| -> Result<(u32, Vec3), String> {
        let i: u32 = i.parse().map_err(|_| format!("proxy: bad index {i}"))?;
        let p = all.get(i as usize).copied();
        Ok((i, p.ok_or(format!("proxy: no vertex {i}"))?))
    };
    let num = |s: &str| {
        s.parse::<f32>()
            .map_err(|_| format!("proxy: bad number {s}"))
    };
    let mut scale = Vec3::ONE;
    let mut out = Vec::new();
    // The vertex list starts after `verts` and ends at the next keyword
    // once it has started (`material` may come between).
    let mut in_verts = false;
    for line in clo.lines() {
        let t: Vec<&str> = line.split_whitespace().collect();
        match t[..] {
            [axis @ ("x_scale" | "y_scale" | "z_scale"), a, b, den] => {
                let k = match axis {
                    "x_scale" => 0,
                    "y_scale" => 1,
                    _ => 2,
                };
                scale[k] = (get(a)?.1[k] - get(b)?.1[k]).abs() / TO_METRES / num(den)?;
            }
            ["verts", ..] => in_verts = true,
            [i] if in_verts && i.bytes().all(|b| b.is_ascii_digit()) => {
                let (i, p) = get(i)?;
                out.push(ProxyPoint {
                    refs: [i; 3],
                    weights: [1.0, 0.0, 0.0],
                    at: p - Vec3::Y * floor,
                });
            }
            [a, b, c, wa, wb, wc, ox, oy, oz] if in_verts => {
                let ((a, pa), (b, pb), (c, pc)) = (get(a)?, get(b)?, get(c)?);
                let w = [num(wa)?, num(wb)?, num(wc)?];
                let offset = Vec3::new(num(ox)?, num(oy)?, num(oz)?) * scale * TO_METRES;
                out.push(ProxyPoint {
                    refs: [a, b, c],
                    weights: w,
                    at: pa * w[0] + pb * w[1] + pc * w[2] + offset - Vec3::Y * floor,
                });
            }
            [word, ..]
                if in_verts
                    && !out.is_empty()
                    && word.starts_with(|c: char| c.is_ascii_alphabetic()) =>
            {
                in_verts = false
            }
            _ => {}
        }
    }
    Ok(out)
}

/// An OBJ's texture coordinates (v down) and faces (vertex and texture
/// indices, from 0).
#[allow(clippy::type_complexity)]
pub fn parse_obj(obj: &str) -> Result<(Vec<[f32; 2]>, Vec<Vec<(u32, u32)>>), String> {
    let mut texcoords = Vec::new();
    let mut faces = Vec::new();
    for line in obj.lines() {
        let mut parts = line.split_whitespace();
        match parts.next() {
            Some("vt") => {
                let c: Vec<f32> = parts.take(2).filter_map(|v| v.parse().ok()).collect();
                if let [u, v] = c[..] {
                    texcoords.push([u, 1.0 - v]);
                }
            }
            Some("f") => {
                let face = parts
                    .map(|t| {
                        let mut ids = t.split('/').map(|i| i.parse::<u32>().ok());
                        match (ids.next().flatten(), ids.next().flatten()) {
                            (Some(v), Some(vt)) if v > 0 && vt > 0 => Ok((v - 1, vt - 1)),
                            _ => Err(format!("obj: bad face corner {t}")),
                        }
                    })
                    .collect::<Result<_, _>>()?;
                faces.push(face);
            }
            _ => {}
        }
    }
    Ok((texcoords, faces))
}

/// The closest point to `p` on triangle `abc`, as barycentric weights
/// (Ericson 2005, "Real-Time Collision Detection" §5.1.5).
pub fn closest_on_triangle(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> [f32; 3] {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return [1.0, 0.0, 0.0];
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return [0.0, 1.0, 0.0];
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return [1.0 - v, v, 0.0];
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return [0.0, 0.0, 1.0];
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return [1.0 - w, 0.0, w];
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return [0.0, 1.0 - w, w];
    }
    let denom = 1.0 / (va + vb + vc);
    let (v, w) = (vb * denom, vc * denom);
    [1.0 - v - w, v, w]
}

/// A proxy from its OBJ and proxy file, tied to the body; corners whose
/// image is transparent are kept (the views cut them out).
fn proxy(
    name: &str,
    body: &Body<'_>,
    head: [u32; 3],
    obj: &str,
    clo: &str,
) -> Result<Proxy, String> {
    let points = proxy_points(body.all, body.floor, clo)?;
    let (texcoords, faces) = parse_obj(obj)?;
    let frame = frame(body, head)?;
    let head_triangles: Vec<[u32; 3]> = body
        .triangles
        .iter()
        .filter(|t| {
            t.iter()
                .all(|v| dominant(&body.weights[*v as usize]) == body.head_bone)
        })
        .copied()
        .collect();
    let at = |v: u32| body.positions[v as usize];
    // The chin: the head's lowest point.
    let chin = (0..body.positions.len())
        .filter(|i| dominant(&body.weights[*i]) == body.head_bone)
        .map(|i| body.positions[i].y)
        .fold(f32::MAX, f32::min);
    // The nearest head triangle to `q`, its weights and the point on it.
    let nearest = |q: Vec3, among: &[[u32; 3]]| {
        among
            .iter()
            .map(|t| {
                let w = closest_on_triangle(q, at(t[0]), at(t[1]), at(t[2]));
                let on = at(t[0]) * w[0] + at(t[1]) * w[1] + at(t[2]) * w[2];
                (*t, w, on)
            })
            .min_by(|a, b| a.2.distance_squared(q).total_cmp(&b.2.distance_squared(q)))
    };
    // Each point's anchor, weights and offset.
    let mut tied: Vec<([u32; 3], [f32; 3], Vec3)> = Vec::with_capacity(points.len());
    let mut fitted = 0;
    let lifts = if name.starts_with("hair-") {
        lifts(&points, &head_triangles, chin, &nearest, &at)
    } else {
        vec![Vec3::ZERO; points.len()]
    };
    let lifted = lifts.iter().filter(|l| **l != Vec3::ZERO).count();
    for (p, lift) in points.iter().zip(&lifts) {
        let mut p = p.clone();
        p.at += *lift;
        let on_body = p.refs.map(|r| body.remap.get(&r).copied());
        let (anchor, weights) = match on_body {
            [Some(a), Some(b), Some(c)] => ([a, b, c], p.weights),
            _ => {
                fitted += 1;
                let near = if p.at.y >= chin {
                    &head_triangles[..]
                } else {
                    body.triangles
                };
                nearest(p.at, near)
                    .map(|(t, w, _)| (t, w))
                    .ok_or("proxy: no head triangles")?
            }
        };
        let on = (0..3).map(|k| at(anchor[k]) * weights[k]).sum::<Vec3>();
        tied.push((anchor, weights, to_head(p.at - on, frame)));
    }
    // One point per (vertex, texture coordinate): split along the
    // image's seams.
    let mut index: HashMap<(u32, u32), u32> = HashMap::new();
    let mut out = Proxy {
        name: name.to_owned(),
        ..Proxy::default()
    };
    for face in &faces {
        let mut ids = Vec::with_capacity(face.len());
        for &(v, vt) in face {
            let id = match index.get(&(v, vt)) {
                Some(id) => *id,
                None => {
                    let (anchor, weights, offset) =
                        *tied.get(v as usize).ok_or("proxy: index out of range")?;
                    let uv = *texcoords
                        .get(vt as usize)
                        .ok_or("proxy: texture index out of range")?;
                    out.anchors.push(anchor);
                    out.weights.push(weights);
                    out.offsets.push(offset);
                    out.uvs.push(uv);
                    let id = out.anchors.len() as u32 - 1;
                    index.insert((v, vt), id);
                    id
                }
            };
            ids.push(id);
        }
        for k in 1..ids.len().saturating_sub(1) {
            out.triangles.push([ids[0], ids[k], ids[k + 1]]);
        }
    }
    eprintln!(
        "{name}: {} points ({fitted} of {} fitted to the nearest triangle, {lifted} lifted), {} triangles",
        out.anchors.len(),
        points.len(),
        out.triangles.len()
    );
    Ok(out)
}

/// A triangle, the weights of a point on it, and that point.
type OnTriangle = ([u32; 3], [f32; 3], Vec3);

/// The nearest of some triangles to a point.
type Nearest<'a> = dyn Fn(Vec3, &[[u32; 3]]) -> Option<OnTriangle> + 'a;

/// How far each hair point is lifted off the scalp: fitted to
/// MakeHuman's head, hair dips under ours here and there, and the skin
/// shows through it. Each point dipping (above the chin) needs a lift to
/// `CLEARANCE`; its neighbours within `LIFT_REACH` are lifted with it,
/// less as they are farther, so the hair's layers of strands move
/// together instead of parting. Each point goes along its own scalp's
/// normal.
fn lifts(
    points: &[ProxyPoint],
    head: &[[u32; 3]],
    chin: f32,
    nearest: &Nearest<'_>,
    at: &dyn Fn(u32) -> Vec3,
) -> Vec<Vec3> {
    let normal = |p: Vec3| {
        nearest(p, head).map(|(t, _, on)| {
            let n = (at(t[1]) - at(t[0]))
                .cross(at(t[2]) - at(t[0]))
                .normalize_or_zero();
            (n, (p - on).dot(n))
        })
    };
    let scalp: Vec<Option<(Vec3, f32)>> = points.iter().map(|p| normal(p.at)).collect();
    let needed: Vec<(Vec3, f32)> = points
        .iter()
        .zip(&scalp)
        .filter_map(|(p, s)| match s {
            Some((_, above)) if p.at.y >= chin && *above < CLEARANCE => {
                Some((p.at, CLEARANCE - above))
            }
            _ => None,
        })
        .collect();
    points
        .iter()
        .zip(&scalp)
        .map(|(p, s)| {
            let lift = needed
                .iter()
                .map(|(q, l)| l * (1.0 - p.at.distance(*q) / LIFT_REACH).max(0.0))
                .fold(0.0, f32::max);
            match s {
                Some((n, _)) if lift > 0.0 => *n * lift,
                _ => Vec3::ZERO,
            }
        })
        .collect()
}

/// The image of a proxy as we ship it: its brightness and its coverage
/// (grey and alpha, PNG), averaged down to at most `side` pixels, the
/// brightness scaled in linear light, its highlights compressed, so its
/// median is mid-grey (the
/// views tint mid-grey to the hair's colour): dark images keep their
/// strands' contrast in 8 bits. The median is taken over the opaque
/// texels the proxy's triangles cover: some images (the braid's) are
/// opaque all over, on a black ground the mesh never shows.
fn grey_alpha_png(
    image: &Image,
    side: u32,
    proxy: &Proxy,
    painted_light: bool,
) -> Result<Vec<u8>, String> {
    let k = (image.side / side).max(1);
    let out_side = image.side / k;
    let mut la: Vec<f32> = Vec::with_capacity((out_side * out_side * 2) as usize);
    for y in 0..out_side {
        for x in 0..out_side {
            let (mut grey, mut alpha) = (0.0f32, 0.0f32);
            for dy in 0..k {
                for dx in 0..k {
                    let i = (((y * k + dy) * image.side + x * k + dx) * 4) as usize;
                    let px = image.rgba.get(i..i + 4).ok_or("image: out of range")?;
                    let a = f32::from(px[3]) / 255.0;
                    let lum = 0.2126 * f32::from(px[0])
                        + 0.7152 * f32::from(px[1])
                        + 0.0722 * f32::from(px[2]);
                    grey += lum * a;
                    alpha += a;
                }
            }
            let n = (k * k) as f32;
            la.push(if alpha > 0.0 { grey / alpha } else { 0.0 });
            la.push(alpha / n * 255.0);
        }
    }
    let mut shown = vec![false; (out_side * out_side) as usize];
    for t in &proxy.triangles {
        let uv = t.map(|i| proxy.uvs.get(i as usize).copied().unwrap_or_default());
        cover(&mut shown, out_side, uv);
    }
    let linear = |v: f32| (v.max(1.0) / 255.0).powf(2.2);
    if painted_light {
        let radius = EVEN_RADIUS_PX * out_side as f32 / 1024.0;
        even_out(&mut la, &shown, out_side, radius);
    }
    let mut opaque: Vec<f32> = la
        .chunks(2)
        .zip(&shown)
        .filter(|(p, shown)| **shown && p[1] >= 128.0)
        .map(|(p, _)| p[0])
        .collect();
    opaque.sort_by(f32::total_cmp);
    // A black image (the feminine eyebrows) becomes mid-grey.
    let median = opaque.get(opaque.len() / 2).copied().unwrap_or(128.0);
    // Scaled then compressed (Reinhard's s / (1 + s)) rather than
    // clipped: a dark image's highlights (the braid's) would otherwise
    // turn into flat patches. The median lands on mid-grey.
    let mid = linear(MID_GREY);
    let gain = mid / (linear(median) * (1.0 - mid));
    let la: Vec<u8> = la
        .chunks(2)
        .flat_map(|p| {
            let s = linear(p[0]) * gain;
            let grey = (s / (1.0 + s)).powf(1.0 / 2.2) * 255.0;
            [grey.round() as u8, p[1].round() as u8]
        })
        .collect();
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, out_side, out_side);
    encoder.set_color(png::ColorType::GrayscaleAlpha);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(&la).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    Ok(out)
}

/// Even out the light painted in an image (grey and alpha, `side`
/// pixels square): each opaque texel the proxy shows is scaled in linear
/// light by the median over its neighbourhood's mean (a Gaussian of
/// `radius` pixels, three box blurs), so broad dark and light patches go
/// and the strands' finer contrast stays: the illumination and
/// reflectance split of homomorphic filtering (Oppenheim, Schafer and
/// Stockham, "Nonlinear filtering of multiplied and convolved signals",
/// Proc. IEEE 1968), as a ratio to a local mean.
fn even_out(la: &mut [f32], shown: &[bool], side: u32, radius: f32) {
    /// The most a texel is brightened or darkened.
    const MOST: f32 = 16.0;
    let linear = |v: f32| (v.max(1.0) / 255.0).powf(2.2);
    let mask: Vec<f32> = la
        .chunks(2)
        .zip(shown)
        .map(|(p, s)| if *s && p[1] >= 128.0 { 1.0 } else { 0.0 })
        .collect();
    let lit: Vec<f32> = la
        .chunks(2)
        .zip(&mask)
        .map(|(p, m)| linear(p[0]) * m)
        .collect();
    let mut kept: Vec<f32> = lit
        .iter()
        .zip(&mask)
        .filter(|(_, m)| **m > 0.0)
        .map(|(v, _)| *v)
        .collect();
    kept.sort_by(f32::total_cmp);
    let Some(median) = kept.get(kept.len() / 2).copied() else {
        return;
    };
    let near = gaussian(&lit, side, radius);
    let weight = gaussian(&mask, side, radius);
    for (i, p) in la.chunks_mut(2).enumerate() {
        let (Some(m), Some(n), Some(w)) = (mask.get(i), near.get(i), weight.get(i)) else {
            continue;
        };
        if *m == 0.0 || *w <= 1e-6 {
            continue;
        }
        let mean = (n / w).max(1e-6);
        let v = linear(p[0]) * (median / mean).clamp(1.0 / MOST, MOST);
        p[0] = v.min(1.0).powf(1.0 / 2.2) * 255.0;
    }
}

/// `values` (`side` pixels square) blurred by about a Gaussian of
/// standard deviation `sigma` pixels: three box blurs each way.
fn gaussian(values: &[f32], side: u32, sigma: f32) -> Vec<f32> {
    // Three boxes of half width r have a variance of r (r + 1).
    let r = ((sigma * sigma + 0.25).sqrt() - 0.5).round().max(1.0) as usize;
    let n = side as usize;
    let mut a = values.to_vec();
    let mut b = vec![0.0; a.len()];
    for _ in 0..3 {
        box_pass(&a, &mut b, n, r, 1, n);
        box_pass(&b, &mut a, n, r, n, 1);
    }
    a
}

/// One box blur of half width `r` along lines of `n` values `step` apart,
/// lines `stride` apart, edges clamped.
fn box_pass(from: &[f32], to: &mut [f32], n: usize, r: usize, step: usize, stride: usize) {
    let width = (2 * r + 1) as f32;
    for line in 0..n {
        let at = |k: isize| {
            let k = k.clamp(0, n as isize - 1) as usize;
            from.get(line * stride + k * step).copied().unwrap_or(0.0)
        };
        let mut sum: f32 = (-(r as isize)..=r as isize).map(at).sum();
        for k in 0..n {
            if let Some(out) = to.get_mut(line * stride + k * step) {
                *out = sum / width;
            }
            sum += at(k as isize + r as isize + 1) - at(k as isize - r as isize);
        }
    }
}

/// The hairstyles, eyebrows and eyelashes: their proxies, with their
/// images written to `out` as `<name>.png`; and the files read.
pub fn proxies(
    archives: &mut Archives,
    body: &Body<'_>,
    head: [u32; 3],
    out: &std::path::Path,
) -> Result<(Vec<Proxy>, Vec<String>), String> {
    let mut sources: Vec<(String, Pack, String)> = HAIRSTYLES
        .iter()
        .map(|(h, pack)| (format!("hair-{h}"), *pack, format!("hair/{h}/{h}")))
        .collect();
    sources.extend(
        FACE.iter()
            .map(|(n, f)| ((*n).to_owned(), Pack::System, (*f).to_owned())),
    );
    let mut proxies = Vec::new();
    let mut files = Vec::new();
    for (name, pack, file) in sources {
        let zip = archives.get(pack)?;
        let dir = file.rsplit_once('/').map_or("", |(d, _)| d);
        let clo_name = format!("{file}.mhclo");
        let clo = String::from_utf8_lossy(&read(zip, &clo_name)?).into_owned();
        // The proxy names its mesh and its material; by default they
        // share its name.
        let named = |key: &str, ext: &str| {
            clo.lines()
                .find_map(|l| l.strip_prefix(key))
                .map(|f| format!("{dir}/{}", f.trim()))
                .unwrap_or_else(|| format!("{file}.{ext}"))
        };
        let (obj_name, mat_name) = (named("obj_file ", "obj"), named("material ", "mhmat"));
        let obj = String::from_utf8_lossy(&read(zip, &obj_name)?).into_owned();
        let made = proxy(&name, body, head, &obj, &clo)?;
        // The material names the image.
        let mat = String::from_utf8_lossy(&read(zip, &mat_name)?).into_owned();
        let texture = mat
            .lines()
            .find_map(|l| l.strip_prefix("diffuseTexture "))
            .map(str::trim)
            .ok_or(format!("{file}: no diffuse texture"))?;
        let image_name = format!("{dir}/{texture}");
        let image = Image::any(&read(zip, &image_name)?, &image_name, HAIR_SIDE)?;
        let path = out.join(format!("{name}.png"));
        let painted_light = PAINTED_LIGHT.contains(&name.as_str());
        let png = grey_alpha_png(&image, HAIR_SIDE, &made, painted_light)?;
        std::fs::write(&path, png).map_err(|e| format!("{}: {e}", path.display()))?;
        proxies.push(made);
        let from = pack.file();
        files.extend([clo_name, obj_name, mat_name, image_name].map(|f| format!("{from}:{f}")));
    }
    Ok((proxies, files))
}

/// From the BVH's axes (Z up) to ours (Y up).
fn from_bvh() -> Quat {
    Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)
}

/// The relaxed face: each body vertex the face pose units move, and its
/// offset in the head's frame. The units' rotations (face-poseunits.bvh,
/// one frame per unit named in its .json) are blended per bone by
/// [`EXPRESSION`], applied to MakeHuman's full default skeleton on our
/// base mesh (the BVH's own joints are another body's) and skinned with
/// its full weights.
pub fn expression(
    body: &Body<'_>,
    head: [u32; 3],
    skel: &Value,
    skin: &Value,
    units_bvh: &str,
    units_json: &Value,
) -> Result<(Vec<u32>, Vec<Vec3>), String> {
    let bvh = Bvh::parse(units_bvh).map_err(|e| format!("face-poseunits.bvh: {e:?}"))?;
    let names: Vec<&str> = units_json["framemapping"]
        .as_array()
        .ok_or("face-poseunits.json: no framemapping")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let c = from_bvh();
    // Each joint's local rotation in a unit's frame, in our axes.
    let local = |frame: usize| -> Vec<Quat> {
        let world = bvh.world_rotations(frame);
        bvh.joints
            .iter()
            .enumerate()
            .map(|(j, joint)| {
                let parent = joint.parent.map_or(Quat::IDENTITY, |p| world[p]);
                c * (parent.inverse() * world[j]) * c.inverse()
            })
            .collect()
    };
    let mut blended = vec![Quat::IDENTITY; bvh.joints.len()];
    for (unit, amount) in EXPRESSION {
        let frame = names
            .iter()
            .position(|n| *n == unit)
            .ok_or(format!("face pose unit {unit} missing"))?;
        for (b, q) in blended.iter_mut().zip(local(frame)) {
            *b = (*b * Quat::IDENTITY.slerp(q, amount)).normalize();
        }
    }
    // The skeleton on our base mesh: each bone's head joint, the mean of
    // its vertices.
    let bones = skel["bones"].as_object().ok_or("mhskel: no bones")?;
    let joints = skel["joints"].as_object().ok_or("mhskel: no joints")?;
    let rest_of = |bone: &str| -> Result<Vec3, String> {
        let joint = bones
            .get(bone)
            .and_then(|b| b["head"].as_str())
            .ok_or(format!("mhskel: no bone {bone}"))?;
        let verts = joints[joint].as_array().ok_or("mhskel: bad joint")?;
        let sum: Vec3 = verts
            .iter()
            .filter_map(|v| body.all.get(v.as_u64()? as usize))
            .sum();
        Ok(sum / verts.len().max(1) as f32 - Vec3::Y * body.floor)
    };
    // Forward kinematics, parents first (the BVH's order).
    let n = bvh.joints.len();
    let mut rest = vec![Vec3::ZERO; n];
    let mut world = vec![Quat::IDENTITY; n];
    let mut posed = vec![Vec3::ZERO; n];
    for (j, joint) in bvh.joints.iter().enumerate() {
        rest[j] = rest_of(&joint.name)?;
        match joint.parent {
            Some(p) => {
                world[j] = world[p] * blended[j];
                posed[j] = posed[p] + world[p] * (rest[j] - rest[p]);
            }
            None => {
                world[j] = blended[j];
                posed[j] = rest[j];
            }
        }
    }
    // Linear blend skinning with MakeHuman's weights, on OBJ vertices.
    let per_bone = skin["weights"].as_object().ok_or("mhw: no weights")?;
    let mut moved: BTreeMap<u32, (Vec3, f32)> = BTreeMap::new();
    for (bone, list) in per_bone {
        let Some(j) = bvh.find(bone) else {
            continue;
        };
        for pair in list.as_array().ok_or("mhw: bad list")? {
            let (Some(v), Some(w)) = (pair[0].as_u64(), pair[1].as_f64()) else {
                return Err(format!("mhw: bad weight in {bone}"));
            };
            let Some(i) = body.remap.get(&(v as u32)) else {
                continue;
            };
            let p = body.positions[*i as usize];
            let e = moved.entry(*i).or_default();
            e.0 += (world[j] * (p - rest[j]) + posed[j]) * w as f32;
            e.1 += w as f32;
        }
    }
    let frame = frame(body, head)?;
    let mut vertices = Vec::new();
    let mut offsets = Vec::new();
    for (i, (sum, total)) in moved {
        if total <= 0.0 {
            continue;
        }
        let d = sum / total - body.positions[i as usize];
        if d.length() > MIN_OFFSET {
            vertices.push(i);
            offsets.push(to_head(d, frame));
        }
    }
    let largest = offsets.iter().map(|o| o.length()).fold(0.0, f32::max) * frame.0;
    eprintln!(
        "expression: {} vertices moved, at most {:.1} mm",
        vertices.len(),
        largest * 1000.0
    );
    Ok((vertices, offsets))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn closest_points_on_a_triangle() {
        let (a, b, c) = (Vec3::ZERO, Vec3::X, Vec3::Y);
        let inside = closest_on_triangle(Vec3::new(0.25, 0.25, 1.0), a, b, c);
        assert!((inside[1] - 0.25).abs() < 1e-6 && (inside[2] - 0.25).abs() < 1e-6);
        assert_eq!(
            closest_on_triangle(Vec3::new(-1.0, -1.0, 0.0), a, b, c),
            [1.0, 0.0, 0.0]
        );
        let edge = closest_on_triangle(Vec3::new(0.5, -1.0, 0.0), a, b, c);
        assert!((edge[1] - 0.5).abs() < 1e-6 && edge[2] == 0.0);
    }

    #[test]
    fn proxy_files_with_their_material_between_header_and_points() {
        let all = [Vec3::ZERO, Vec3::X, Vec3::Y];
        let clo =
            "name x\nverts 0\nmaterial x.mhmat\n0 1 2 0.5 0.5 0.0 0 0 0\n2\ndelete_verts\n1\n";
        let points = proxy_points(&all, 0.0, clo).unwrap();
        assert_eq!(points.len(), 2);
        assert_eq!(points[0].at, Vec3::new(0.5, 0.0, 0.0));
        assert_eq!(points[1].refs, [2; 3]);
    }
}
