//! The shoes of the built-in body (spec 81), from MakeHuman's CC0 system
//! assets: three pairs placed on the base mesh by their proxy files, their
//! socks left out, their soles laid flat, and their images turned to
//! brightness, which the views tint.
//!
//! The files hold six pairs on three meshes. The trainers wear the leather
//! image: the two others are pictures of shoes on sale, their maker's marks
//! on them.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use glam::{Vec2, Vec3};
use r3d_avatar::pack::Shoe;

use crate::makehuman_head::{Body, parse_obj, proxy_points};
use crate::makehuman_look::{Archives, Image, Pack, cover, read};

/// Each pair's name in the body pack and MakeHuman's folder
/// (`clothes/<folder>/`).
const SHOES: [(&str, &str); 3] = [
    ("shoes-town", "shoes01"),
    ("shoes-plain", "shoes03"),
    ("shoes-trainers", "shoes02"),
];

/// A part reaching higher than this is a sock (m).
const SOCK_ABOVE: f32 = 0.15;
/// A part of the image all lower than this on the shoe is its sole, which
/// keeps its grey (m).
const SOLE_BELOW: f32 = 0.037;
/// The skin is left out from this far below the shoe's opening next to it
/// (m), the bottom of its lining: the cut is not seen.
const HIDDEN_BELOW: f32 = 0.004;
/// The grey the median of what is tinted, and of the sole, becomes.
const TINTED_GREY: f32 = 128.0;
const SOLE_GREY: f32 = 70.0;

/// Groups `n` things joined by `pairs`: each one's group.
fn groups(n: usize, pairs: impl Iterator<Item = (u32, u32)>) -> Vec<usize> {
    let mut parent: Vec<usize> = (0..n).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    for (a, b) in pairs {
        let (a, b) = (root(&mut parent, a as usize), root(&mut parent, b as usize));
        parent[a] = b;
    }
    (0..n).map(|i| root(&mut parent, i)).collect()
}

fn sides(t: &[u32; 3]) -> [(u32, u32); 3] {
    [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]
}

/// The edges only one of `triangles` has, chained into loops, each point
/// followed by the next along its triangle.
fn openings(triangles: &[[u32; 3]]) -> Vec<Vec<u32>> {
    let all: std::collections::HashSet<(u32, u32)> = triangles.iter().flat_map(sides).collect();
    let mut next: BTreeMap<u32, u32> = all
        .iter()
        .filter(|(a, b)| !all.contains(&(*b, *a)))
        .copied()
        .collect();
    let mut loops = Vec::new();
    while let Some((first, mut at)) = next.pop_first() {
        let mut points = vec![first];
        while at != first {
            points.push(at);
            match next.remove(&at) {
                Some(n) => at = n,
                None => break,
            }
        }
        loops.push(points);
    }
    loops
}

/// The plane `y = at + slope · (x, z)` a shoe rests on: fitted to the
/// points of `sole`, its triangles that face down, then again to those not
/// above it, until its arch and the edge of its toe are left out.
fn rest(points: &[Vec3], sole: &[[u32; 3]]) -> Option<(f32, Vec2)> {
    let mut on: Vec<Vec3> = sole
        .iter()
        .flatten()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|i| points[*i as usize])
        .collect();
    let mut plane = None;
    for _ in 0..12 {
        let n = on.len().max(1) as f32;
        let mid = on.iter().copied().sum::<Vec3>() / n;
        let (mut xx, mut xz, mut zz, mut xy, mut zy) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for p in &on {
            let d = *p - mid;
            xx += d.x * d.x;
            xz += d.x * d.z;
            zz += d.z * d.z;
            xy += d.x * d.y;
            zy += d.z * d.y;
        }
        let det = xx * zz - xz * xz;
        if on.len() < 8 || det <= 0.0 {
            break;
        }
        let slope = Vec2::new(xy * zz - zy * xz, zy * xx - xy * xz) / det;
        let at = mid.y - slope.dot(Vec2::new(mid.x, mid.z));
        plane = Some((at, slope));
        on.retain(|p| p.y - at - slope.dot(Vec2::new(p.x, p.z)) < 0.001);
    }
    plane
}

/// Lays the sole of the shoe made of the points `shoe` and the triangles
/// `own` flat: MakeHuman's lean, the ball and the inner side lower. The
/// higher side comes down, the upper above it less and less up to the
/// opening, which stays (its lowest point is at `opening`).
fn level(points: &mut [Vec3], shoe: &[usize], own: &[[u32; 3]], opening: f32) -> Option<()> {
    let down: Vec<[u32; 3]> = own
        .iter()
        .filter(|t| {
            let [a, b, c] = t.map(|i| points[i as usize]);
            (b - a).cross(c - a).normalize_or_zero().y < -0.7
        })
        .copied()
        .collect();
    let (at, slope) = rest(points, &down)?;
    let under = |p: Vec3| at + slope.dot(Vec2::new(p.x, p.z));
    let floor = down
        .iter()
        .flatten()
        .map(|i| under(points[*i as usize]))
        .fold(f32::MAX, f32::min);
    for i in shoe {
        let p = &mut points[*i];
        let gap = under(*p) - floor;
        p.y -= gap * (1.0 - (p.y - under(*p)) / (opening - under(*p))).clamp(0.0, 1.0);
    }
    Some(())
}

/// The shoes, their images written to `out` as `<name>.png`; and the files
/// read.
pub fn shoes(
    archives: &mut Archives,
    body: &Body<'_>,
    out: &std::path::Path,
) -> Result<(Vec<Shoe>, Vec<String>), String> {
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let zip = archives.get(Pack::System)?;
    let mut made = Vec::new();
    let mut files = Vec::new();
    for (name, folder) in SHOES {
        let file = |end: &str| format!("clothes/{folder}/{folder}{end}");
        let mut text = |end: &str| -> Result<String, String> {
            Ok(String::from_utf8_lossy(&read(zip, &file(end))?).into_owned())
        };
        let (clo, obj) = (text(".mhclo")?, text(".obj")?);
        let image_name = file("_diffuse.png");
        let image = Image::png(&read(zip, &image_name)?, &image_name)?;
        let (shoe, sole) = shoe(name, body, &clo, &obj)?;
        let path = out.join(format!("{name}.png"));
        std::fs::write(&path, picture(&image, &shoe, &sole)?)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        eprintln!(
            "{name}: {} points, {} triangles, {} body vertices hidden",
            shoe.points.len(),
            shoe.triangles.len(),
            shoe.hidden.len()
        );
        made.push(shoe);
        files.extend([file(".mhclo"), file(".obj"), image_name]);
    }
    Ok((made, files))
}

/// A pair, and whether each of its triangles is on a sole's part of the
/// image.
fn shoe(name: &str, body: &Body<'_>, clo: &str, obj: &str) -> Result<(Shoe, Vec<bool>), String> {
    let mut points: Vec<Vec3> = proxy_points(body.all, body.floor, clo)?
        .iter()
        .map(|p| p.at)
        .collect();
    let (texcoords, faces) = parse_obj(obj)?;
    // Triangles, by points and by texture coordinates.
    let (mut by_point, mut by_uv) = (Vec::new(), Vec::new());
    for f in &faces {
        for k in 1..f.len().saturating_sub(1) {
            let corners = [f[0], f[k], f[k + 1]];
            let known =
                |c: &(u32, u32)| (c.0 as usize) < points.len() && (c.1 as usize) < texcoords.len();
            if !corners.iter().all(known) {
                return Err(format!("{name}: index out of range"));
            }
            by_point.push(corners.map(|c| c.0));
            by_uv.push(corners.map(|c| c.1));
        }
    }
    let part = groups(points.len(), by_point.iter().flat_map(sides));
    let mut top: HashMap<usize, f32> = HashMap::new();
    for (p, g) in points.iter().zip(&part) {
        let t = top.entry(*g).or_insert(f32::MIN);
        *t = t.max(p.y);
    }
    let kept: Vec<bool> = by_point
        .iter()
        .map(|t| top[&part[t[0] as usize]] < SOCK_ABOVE)
        .collect();
    let keep = |all: Vec<[u32; 3]>| -> Vec<[u32; 3]> {
        all.into_iter()
            .zip(&kept)
            .filter_map(|(t, k)| k.then_some(t))
            .collect()
    };
    let (by_point, by_uv) = (keep(by_point), keep(by_uv));

    // The shoes proper: the largest part of each side, the laces besides.
    let mut solid: Vec<[u32; 3]> = Vec::new();
    let mut hidden = Vec::new();
    for left in [true, false] {
        let mut size: BTreeMap<usize, usize> = BTreeMap::new();
        for t in &by_point {
            if (points[t[0] as usize].x > 0.0) == left {
                *size.entry(part[t[0] as usize]).or_default() += 1;
            }
        }
        let main = *size
            .iter()
            .max_by_key(|(_, n)| **n)
            .ok_or(format!("{name}: no shoe"))?
            .0;
        let own: Vec<[u32; 3]> = by_point
            .iter()
            .filter(|t| part[t[0] as usize] == main)
            .copied()
            .collect();
        let holes = openings(&own);
        let [opening] = &holes[..] else {
            return Err(format!("{name}: {} openings", holes.len()));
        };
        let rim: Vec<Vec3> = opening.iter().map(|i| points[*i as usize]).collect();
        let shoe: Vec<usize> = (0..part.len())
            .filter(|i| (points[*i].x > 0.0) == left && top[&part[*i]] < SOCK_ABOVE)
            .collect();
        level(
            &mut points,
            &shoe,
            &own,
            rim.iter().map(|p| p.y).fold(f32::MAX, f32::min),
        )
        .ok_or(format!("{name}: no sole"))?;
        // Closed at its opening, so that it has an inside.
        points.push(rim.iter().sum::<Vec3>() / rim.len() as f32);
        let middle = points.len() as u32 - 1;
        solid.extend(own);
        solid.extend(
            opening
                .iter()
                .zip(opening.iter().cycle().skip(1))
                .map(|(a, b)| [*b, *a, middle]),
        );
        hidden.extend(
            body.positions
                .iter()
                .enumerate()
                .filter(|(_, p)| {
                    (p.x > 0.0) == left
                        && p.y < SOCK_ABOVE
                        && rim
                            .iter()
                            .min_by(|a, b| {
                                let far = |r: &Vec3| (*r - **p).with_y(0.0).length_squared();
                                far(a).total_cmp(&far(b))
                            })
                            .is_some_and(|r| p.y < r.y - HIDDEN_BELOW)
                })
                .map(|(i, _)| i as u32),
        );
    }

    hidden.sort_unstable();
    // One point per (point, texture coordinate).
    let mut out = Shoe {
        name: name.to_owned(),
        hidden,
        ..Shoe::default()
    };
    let mut index: HashMap<(u32, u32), u32> = HashMap::new();
    for (t, uv) in by_point.iter().zip(&by_uv) {
        out.triangles.push([0, 1, 2].map(|k| {
            *index.entry((t[k], uv[k])).or_insert_with(|| {
                out.points.push(points[t[k] as usize]);
                out.uvs.push(texcoords[uv[k] as usize]);
                out.points.len() as u32 - 1
            })
        }));
    }
    let mut index: HashMap<u32, u32> = HashMap::new();
    for t in &solid {
        out.solid_triangles.push(t.map(|i| {
            *index.entry(i).or_insert_with(|| {
                out.solid.push(points[i as usize]);
                out.solid.len() as u32 - 1
            })
        }));
    }
    // The soles, by the parts of the image.
    let island = groups(texcoords.len(), by_uv.iter().flat_map(sides));
    let mut top: HashMap<usize, f32> = HashMap::new();
    for (t, uv) in by_point.iter().zip(&by_uv) {
        let h = top.entry(island[uv[0] as usize]).or_insert(f32::MIN);
        for i in t {
            *h = h.max(points[*i as usize].y);
        }
    }
    let sole = by_uv
        .iter()
        .map(|uv| top[&island[uv[0] as usize]] < SOLE_BELOW)
        .collect();
    Ok((out, sole))
}

/// The image as we ship it: brightness, and how much of the shoe's colour
/// it takes (grey and alpha, PNG): all of it, but the soles, none. Each of
/// the two is scaled in linear light, its highlights compressed, so that
/// its median is a set grey.
fn picture(image: &Image, shoe: &Shoe, sole: &[bool]) -> Result<Vec<u8>, String> {
    let n = (image.side * image.side) as usize;
    let mut shown = [vec![false; n], vec![false; n]];
    for (t, sole) in shoe.triangles.iter().zip(sole) {
        let uv = t.map(|i| shoe.uvs[i as usize]);
        cover(&mut shown[usize::from(*sole)], image.side, uv);
    }
    let linear = |v: f32| (v.max(0.5) / 255.0).powf(2.2);
    let light: Vec<f32> = image
        .rgba
        .chunks(4)
        .map(|p| {
            linear(0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2]))
        })
        .collect();
    let gain = |shown: &[bool], grey: f32| {
        let mut lit: Vec<f32> = light
            .iter()
            .zip(shown)
            .filter_map(|(v, s)| s.then_some(*v))
            .collect();
        lit.sort_by(f32::total_cmp);
        let median = lit.get(lit.len() / 2).copied().unwrap_or(1.0);
        let mid = linear(grey);
        mid / (median * (1.0 - mid))
    };
    let gains = [gain(&shown[0], TINTED_GREY), gain(&shown[1], SOLE_GREY)];
    let la: Vec<u8> = light
        .iter()
        .zip(&shown[1])
        .flat_map(|(v, sole)| {
            let s = v * gains[usize::from(*sole)];
            let grey = (s / (1.0 + s)).powf(1.0 / 2.2) * 255.0;
            [grey.round() as u8, if *sole { 0 } else { 255 }]
        })
        .collect();
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, image.side, image.side);
    encoder.set_color(png::ColorType::GrayscaleAlpha);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(&la).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    Ok(out)
}
