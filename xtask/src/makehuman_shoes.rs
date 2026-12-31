//! The shoes of the built-in body (spec 81), from MakeHuman's system assets
//! and its community's first shoe pack, both CC0: placed on the base mesh
//! by their proxy files, their socks left out, their soles laid flat, and
//! their images turned to brightness, which the views tint. A boot bends at
//! the ankle as the skin around it does.
//!
//! The system assets hold six pairs on three meshes. The trainers wear the leather
//! image: the two others are pictures of shoes on sale, their maker's marks
//! on them.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use glam::{DMat3, DVec3, Vec2, Vec3};
use r3d_avatar::pack::{Influences, Shoe};

use crate::makehuman_head::{Body, closest_on_triangle, parse_obj, proxy_points};
use crate::makehuman_look::{Archives, Image, Pack, cover, read};

/// A pair of MakeHuman's.
struct Source {
    /// Its name in the body pack.
    name: &'static str,
    pack: Pack,
    /// `clothes/<folder>/`, which holds `<folder>.mhclo`.
    folder: &'static str,
    /// Its mesh and its image there.
    mesh: &'static str,
    image: &'static str,
    /// It reaches over the ankle, and bends there.
    boot: bool,
    sole: Sole,
}

/// How the sole of a pair is told from the rest, and its grey.
#[derive(Clone, Copy)]
enum Sole {
    /// It has parts of the image to itself: those all low on the shoe.
    Apart,
    /// It shares its upper's: what is this low at the heel, and at the toe
    /// (m); this grey.
    Below { heel: f32, toe: f32, grey: f32 },
}

const fn system(name: &'static str, folder: &'static str, files: [&'static str; 2]) -> Source {
    let [mesh, image] = files;
    Source {
        name,
        pack: Pack::System,
        folder,
        mesh,
        image,
        boot: false,
        sole: Sole::Apart,
    }
}

const fn community(
    name: &'static str,
    folder: &'static str,
    files: [&'static str; 2],
    boot: bool,
) -> Source {
    Source {
        pack: Pack::Shoes01,
        boot,
        ..system(name, folder, files)
    }
}

const SHOES: [Source; 7] = [
    Source {
        sole: Sole::Below {
            heel: 0.034,
            toe: 0.026,
            grey: SOLE_GREY,
        },
        ..system(
            "shoes-town",
            "shoes01",
            ["shoes01.obj", "shoes01_diffuse.png"],
        )
    },
    system(
        "shoes-plain",
        "shoes03",
        ["shoes03.obj", "shoes03_diffuse.png"],
    ),
    Source {
        sole: Sole::Below {
            heel: 0.034,
            toe: 0.028,
            grey: 215.0,
        },
        ..system(
            "shoes-trainers",
            "shoes02",
            ["shoes02.obj", "shoes02_diffuse.png"],
        )
    },
    community(
        "shoes-flats",
        "toigo_ballet_flats",
        ["flats_ballet.obj", "BalletFlats.png"],
        false,
    ),
    community(
        "shoes-bow-flats",
        "toigo_ballet_flats_with_bows",
        ["flats_ballet_bow.obj", "BalletFlatsBowUV.png"],
        false,
    ),
    community(
        "shoes-ankle-boots",
        "toigo_ankle_boots_female",
        ["boots_ankle.obj", "BootsAnkle.png"],
        true,
    ),
    community(
        "shoes-long-toe-boots",
        "toigo_ankle_boots_male",
        ["boots_ankle_male.obj", "BootsAnkleM.png"],
        true,
    ),
];

/// The normal maps shipped, `<name>.jpg`; the two pairs of boots have the
/// same. The ballet flats' only holds a weave too fine to be seen.
const RELIEFS: [(Pack, &str, &str); 2] = [
    (
        Pack::System,
        "clothes/shoes01/shoes01_normal.png",
        "shoes-town-relief",
    ),
    (
        Pack::Shoes01,
        "clothes/toigo_ankle_boots_female/BootsAnkle-norm.png",
        "shoes-boots-relief",
    ),
];

/// The images are at most this large (pixels a side).
const IMAGE_SIDE: u32 = 1024;
/// A boot's point goes with the skin's vertices nearest to it, this many.
const NEAR: usize = 8;

/// A part of a low shoe reaching higher than this is a sock (m).
const SOCK_ABOVE: f32 = 0.15;
/// A part of the image all lower than this on the shoe is its sole, which
/// keeps its grey (m).
const SOLE_BELOW: f32 = 0.037;
/// The boots' soles are a little warped once level: what is this close to
/// their floor goes on it (m), what is above up to `WARPED_BELOW` closer.
const WARPED: f32 = 0.004;
const WARPED_BELOW: f32 = 0.012;
/// The skin is left out from this far below the shoe's opening next to it
/// (m), the bottom of its lining: the cut is not seen.
const HIDDEN_BELOW: f32 = 0.004;
/// The shoes stay this far out of the skin that shows at their opening
/// (m), a boot further, the leg's skin being in larger triangles;
/// and look for it this far.
const CLEAR: f32 = 0.0025;
const BOOT_CLEAR: f32 = 0.005;
const CLEAR_WITHIN: f32 = 0.015;
/// It goes there in this many moves, each spread this far around (m).
const CLEAR_ROUNDS: usize = 30;
const CLEAR_SPREAD: f32 = 0.02;
/// The grey the median of what is tinted, and of the sole, becomes.
const TINTED_GREY: f32 = 128.0;
const SOLE_GREY: f32 = 70.0;
/// The upper's brightness, from its 5th to its 95th percentile, spans this
/// ratio at most: a black shoe's image, once light, would look stained.
const CONTRAST: f32 = 2.5;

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

/// An OBJ's vertices.
fn vertices(obj: &str) -> Result<Vec<Vec3>, String> {
    obj.lines()
        .filter_map(|l| l.strip_prefix("v "))
        .map(|l| {
            let c: Vec<f32> = l
                .split_whitespace()
                .filter_map(|c| c.parse().ok())
                .collect();
            match c[..] {
                [x, y, z, ..] => Ok(Vec3::new(x, y, z)),
                _ => Err(format!("obj: bad vertex {l}")),
            }
        })
        .collect()
}

/// The pair as its author drew it, each shoe laid by one affine map, the
/// nearest in least squares, where `hung` has it: hung from the skin point
/// by point, it would take the shape of the toes.
fn as_drawn(drawn: &[Vec3], hung: &[Vec3]) -> Option<Vec<Vec3>> {
    if drawn.len() != hung.len() {
        return None;
    }
    let map = |left: bool| -> Option<(DVec3, DMat3, DVec3)> {
        let own: Vec<(DVec3, DVec3)> = drawn
            .iter()
            .zip(hung)
            .filter(|(d, _)| (d.x > 0.0) == left)
            .map(|(d, h)| (d.as_dvec3(), h.as_dvec3()))
            .collect();
        let n = own.len() as f64;
        let from = own.iter().map(|p| p.0).sum::<DVec3>() / n;
        let to = own.iter().map(|p| p.1).sum::<DVec3>() / n;
        let (mut square, mut across) = (DMat3::ZERO, DMat3::ZERO);
        for (d, h) in &own {
            let (u, v) = (*d - from, *h - to);
            square += DMat3::from_cols(u * u.x, u * u.y, u * u.z);
            across += DMat3::from_cols(v * u.x, v * u.y, v * u.z);
        }
        let turn = across * square.inverse();
        turn.is_finite().then_some((from, turn, to))
    };
    let (left, right) = (map(true)?, map(false)?);
    let lay = |d: &Vec3| {
        let (from, turn, to) = if d.x > 0.0 { left } else { right };
        (to + turn * (d.as_dvec3() - from)).as_vec3()
    };
    Some(drawn.iter().map(lay).collect())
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
    let mut made = Vec::new();
    let mut files = Vec::new();
    for source in SHOES {
        let name = source.name;
        let zip = archives.get(source.pack)?;
        let folder = source.folder;
        let [clo_name, obj_name, image_name] =
            [&format!("{folder}.mhclo"), source.mesh, source.image]
                .map(|file| format!("clothes/{folder}/{file}"));
        let mut text = |file: &str| -> Result<String, String> {
            Ok(String::from_utf8_lossy(&read(zip, file)?).into_owned())
        };
        let (clo, obj) = (text(&clo_name)?, text(&obj_name)?);
        let image = Image::png(&read(zip, &image_name)?, &image_name)?.at_most(IMAGE_SIDE)?;
        let (shoe, cloth) = shoe(&source, body, &clo, &obj)?;
        let path = out.join(format!("{name}.png"));
        std::fs::write(&path, picture(&image, &shoe, &cloth, source.sole)?)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        eprintln!(
            "{name}: {} points, {} triangles, {} body vertices hidden",
            shoe.points.len(),
            shoe.triangles.len(),
            shoe.hidden.len()
        );
        made.push(shoe);
        files.extend([clo_name, obj_name, image_name]);
    }
    for (pack, file, name) in RELIEFS {
        let map = Image::png(&read(archives.get(pack)?, file)?, file)?;
        let path = out.join(format!("{name}.jpg"));
        std::fs::write(&path, map.jpeg(IMAGE_SIDE)?)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        files.push(file.to_owned());
    }
    Ok((made, files))
}

/// Moves the shoe made of the points `shoe`, its upper the triangles `own`,
/// `far` out of the skin that shows (the triangles `skin` of the body), and
/// what is sewn on it with the point under it.
fn clear(points: &mut [Vec3], shoe: &[usize], own: &[[u32; 3]], skin: &[[Vec3; 3]], far: f32) {
    let mut beside: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    for (a, b) in own.iter().flat_map(sides) {
        beside.entry(a).or_default().insert(b);
        beside.entry(b).or_default().insert(a);
    }
    let lack = |p: Vec3| -> Vec3 {
        let nearest = skin
            .iter()
            .map(|[a, b, c]| {
                let w = closest_on_triangle(p, *a, *b, *c);
                let on = *a * w[0] + *b * w[1] + *c * w[2];
                (on, (b - a).cross(c - a).normalize_or_zero())
            })
            .min_by(|a, b| a.0.distance_squared(p).total_cmp(&b.0.distance_squared(p)));
        match nearest {
            Some((on, out)) if on.distance(p) < CLEAR_WITHIN => {
                out * (far - (p - on).dot(out)).max(0.0)
            }
            _ => Vec3::ZERO,
        }
    };
    // Averaging with the points around spreads a move, each time, by half
    // the square of their distance.
    let (sum, count) = own.iter().flat_map(sides).fold((0.0, 0), |(s, n), (a, b)| {
        (s + points[a as usize].distance(points[b as usize]), n + 1)
    });
    let side = sum / count.max(1) as f32;
    let spread = (2.0 * (CLEAR_SPREAD / side).powi(2)).ceil() as usize;
    // Little by little, each move spread wide: the shoe stays smooth.
    let mut push: BTreeMap<u32, Vec3> = beside.keys().map(|i| (*i, Vec3::ZERO)).collect();
    for _ in 0..CLEAR_ROUNDS {
        let at = |i: &u32| points[*i as usize] + push[i];
        let mut lacks: BTreeMap<u32, Vec3> = beside.keys().map(|i| (*i, lack(at(i)))).collect();
        // The skin may bulge through the middle of a triangle.
        for t in own {
            let by = lack(t.iter().map(at).sum::<Vec3>() / 3.0);
            for i in t {
                let of = lacks.entry(*i).or_default();
                if by.length_squared() > of.length_squared() {
                    *of = by;
                }
            }
        }
        for _ in 0..spread {
            lacks = beside
                .iter()
                .map(|(i, around)| {
                    let mean = around.iter().map(|j| lacks[j]).sum::<Vec3>() / around.len() as f32;
                    (*i, (lacks[i] + mean) * 0.5)
                })
                .collect();
        }
        for (i, by) in lacks {
            *push.entry(i).or_default() += by;
        }
    }
    let moved: Vec<(usize, Vec3)> = shoe
        .iter()
        .filter_map(|i| {
            let by = push.get(&(*i as u32)).or_else(|| {
                let far = |j: &u32| points[*j as usize].distance_squared(points[*i]);
                push.iter()
                    .min_by(|a, b| far(a.0).total_cmp(&far(b.0)))
                    .map(|(_, by)| by)
            })?;
            Some((*i, *by))
        })
        .collect();
    for (i, by) in moved {
        points[i] += by;
    }
}

/// How much a point of a boot `top` high goes with the foot, the rest with
/// the lower leg, by the skin near it; and the vertex there that does so
/// the most alike.
fn bend(body: &Body<'_>, p: Vec3, top: f32) -> (f32, u32) {
    let foot = body.feet[usize::from(p.x <= 0.0)];
    let mut near: Vec<(f32, f32, u32)> = (0u32..)
        .zip(body.positions.iter().zip(body.weights))
        .filter(|(_, (q, _))| (q.x > 0.0) == (p.x > 0.0) && q.y < top + 0.05)
        .map(|(v, (q, w))| {
            let on: f32 = w
                .bones
                .iter()
                .zip(&w.weights)
                .filter_map(|(b, w)| (*b == foot).then_some(*w))
                .sum();
            (q.distance_squared(p), on, v)
        })
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(NEAR);
    let weight = |n: &(f32, f32, u32)| 1.0 / (n.0 + 1e-6);
    let total: f32 = near.iter().map(weight).sum();
    let share = near.iter().map(|n| weight(n) * n.1).sum::<f32>() / total;
    let alike = near
        .iter()
        .min_by(|a, b| (a.1 - share).abs().total_cmp(&(b.1 - share).abs()));
    (share.clamp(0.0, 1.0), alike.map_or(0, |n| n.2))
}

/// What a triangle of a shoe is of. The town shoes', the derbys' and the
/// trainers' laces are their upper's.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cloth {
    Upper,
    /// Its part of the image is all low on the shoe.
    Sole,
    /// Sewn on: a bow.
    Trim,
}

/// A pair, and what each of its triangles is of.
fn shoe(
    source: &Source,
    body: &Body<'_>,
    clo: &str,
    obj: &str,
) -> Result<(Shoe, Vec<Cloth>), String> {
    let name = source.name;
    let sock_above = if source.boot { f32::MAX } else { SOCK_ABOVE };
    let hung: Vec<Vec3> = proxy_points(body.all, body.floor, clo)?
        .iter()
        .map(|p| p.at)
        .collect();
    let mut points =
        as_drawn(&vertices(obj)?, &hung).ok_or(format!("{name}: does not fit its proxy"))?;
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
        .map(|t| top[&part[t[0] as usize]] < sock_above)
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
    let mut mains = BTreeSet::new();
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
            .filter(|i| (points[*i].x > 0.0) == left && top[&part[*i]] < sock_above)
            .collect();
        level(
            &mut points,
            &shoe,
            &own,
            rim.iter().map(|p| p.y).fold(f32::MAX, f32::min),
        )
        .ok_or(format!("{name}: no sole"))?;
        if source.boot {
            let floor = shoe.iter().map(|i| points[*i].y).fold(f32::MAX, f32::min);
            for i in &shoe {
                let up = points[*i].y - floor;
                if up < WARPED_BELOW {
                    let flat = (up - WARPED).max(0.0) / (WARPED_BELOW - WARPED) * WARPED_BELOW;
                    points[*i].y = floor + flat;
                }
            }
        }
        // Closed at its opening, so that it has an inside.
        points.push(rim.iter().sum::<Vec3>() / rim.len() as f32);
        let middle = points.len() as u32 - 1;
        solid.extend(&own);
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
        let left_out: BTreeSet<u32> = hidden.iter().copied().collect();
        let top = rim.iter().map(|p| p.y).fold(0.0, f32::max);
        let skin: Vec<[Vec3; 3]> = body
            .triangles
            .iter()
            .filter(|t| !t.iter().all(|i| left_out.contains(i)))
            .map(|t| t.map(|i| body.positions[i as usize]))
            .filter(|t| {
                t.iter()
                    .any(|p| (p.x > 0.0) == left && p.y < top + CLEAR_WITHIN)
            })
            .collect();
        let far = if source.boot { BOOT_CLEAR } else { CLEAR };
        clear(&mut points, &shoe, &own, &skin, far);
        mains.insert(main);
    }

    hidden.sort_unstable();
    let moves: Vec<(f32, u32)> = if source.boot {
        let top = points.iter().map(|p| p.y).fold(0.0, f32::max);
        points.iter().map(|p| bend(body, *p, top)).collect()
    } else {
        let rigid = body.feet.map(|foot| {
            let on = |w: &Influences| w.bones[0] == foot && w.weights[0] > 0.999;
            body.weights.iter().position(on).map(|v| (1.0, v as u32))
        });
        let [Some(left), Some(right)] = rigid else {
            return Err("no vertex on a foot alone".into());
        };
        let of = |p: &Vec3| if p.x > 0.0 { left } else { right };
        points.iter().map(of).collect()
    };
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
                let (foot, anchor) = moves[t[k] as usize];
                out.on_foot.push(foot);
                out.anchors.push(anchor);
                out.points.len() as u32 - 1
            })
        }));
    }
    let mut index: HashMap<u32, u32> = HashMap::new();
    for t in &solid {
        out.solid_triangles.push(t.map(|i| {
            *index.entry(i).or_insert_with(|| {
                out.solid.push(points[i as usize]);
                out.solid_on_foot.push(moves[i as usize].0);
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
    let cloth = by_uv
        .iter()
        .zip(&by_point)
        .map(|(uv, t)| {
            if top[&island[uv[0] as usize]] < SOLE_BELOW {
                Cloth::Sole
            } else if source.pack != Pack::System && !mains.contains(&part[t[0] as usize]) {
                Cloth::Trim
            } else {
                Cloth::Upper
            }
        })
        .collect();
    Ok((out, cloth))
}

fn bounds(points: &[Vec3]) -> (Vec3, Vec3) {
    points.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| {
        (lo.min(*p), hi.max(*p))
    })
}

/// The part of a triangle of the image where the value its corners carry is
/// below 0, as triangles.
fn below(corners: [([f32; 2], f32); 3]) -> Vec<[[f32; 2]; 3]> {
    let mut kept: Vec<[f32; 2]> = Vec::new();
    for k in 0..3 {
        let ((a, u), (b, v)) = (corners[k], corners[(k + 1) % 3]);
        if u < 0.0 {
            kept.push(a);
        }
        if (u < 0.0) != (v < 0.0) {
            let s = u / (u - v);
            kept.push([0, 1].map(|c| a[c] + (b[c] - a[c]) * s));
        }
    }
    (2..kept.len())
        .map(|k| [kept[0], kept[k - 1], kept[k]])
        .collect()
}

/// The image as we ship it: brightness, and how much of the shoe's colour
/// it takes (grey and alpha, PNG): all of it, but the soles, none. Each of
/// its cloths is scaled in linear light, its highlights compressed, so that
/// its median is a set grey.
fn picture(image: &Image, shoe: &Shoe, cloth: &[Cloth], how: Sole) -> Result<Vec<u8>, String> {
    let n = (image.side * image.side) as usize;
    let mut shown = [vec![false; n], vec![false; n], vec![false; n]];
    for (t, cloth) in shoe.triangles.iter().zip(cloth) {
        let uv = t.map(|i| shoe.uvs[i as usize]);
        cover(&mut shown[*cloth as usize], image.side, uv);
    }
    let mut sole_grey = SOLE_GREY;
    if let Sole::Below { heel, toe, grey } = how {
        sole_grey = grey;
        let (lo, hi) = bounds(&shoe.points);
        // How far over the sole's edge.
        let over = |i: u32| {
            let p = shoe.points[i as usize];
            let along = (p.z - lo.z) / (hi.z - lo.z);
            p.y - lo.y - (heel + (toe - heel) * along)
        };
        let [upper, sole, _] = &mut shown;
        for t in &shoe.triangles {
            for low in below(t.map(|i| (shoe.uvs[i as usize], over(i)))) {
                cover(sole, image.side, low);
            }
        }
        for (u, s) in upper.iter_mut().zip(sole.iter()) {
            *u &= !s;
        }
    }
    let linear = |v: f32| (v.max(0.5) / 255.0).powf(2.2);
    let light: Vec<f32> = image
        .rgba
        .chunks(4)
        .map(|p| {
            linear(0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2]))
        })
        .collect();
    // A cloth's median, the power that brings its contrast in bounds, and
    // what its median is then scaled by.
    let gain = |shown: &[bool], grey: f32| {
        let mut lit: Vec<f32> = light
            .iter()
            .zip(shown)
            .filter_map(|(v, s)| s.then_some(*v))
            .collect();
        lit.sort_by(f32::total_cmp);
        let at = |share: usize| lit.get(lit.len() * share / 100).copied().unwrap_or(1.0);
        let spread = (at(95) / at(5)).ln();
        let power = (CONTRAST.ln() / spread.max(1e-6)).min(1.0);
        let mid = linear(grey);
        (at(50), power, mid / (1.0 - mid))
    };
    let [upper, sole, trim] = &shown;
    let gains = [
        gain(upper, TINTED_GREY),
        gain(sole, sole_grey),
        gain(trim, TINTED_GREY),
    ];
    let la: Vec<u8> = light
        .iter()
        .zip(sole.iter().zip(trim))
        .flat_map(|(v, (sole, trim))| {
            let cloth = match (sole, trim) {
                (true, _) => Cloth::Sole,
                (_, true) => Cloth::Trim,
                _ => Cloth::Upper,
            };
            let (median, power, mid) = gains[cloth as usize];
            let s = (v / median).powf(power) * mid;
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
