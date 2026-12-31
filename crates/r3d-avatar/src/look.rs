//! How the avatar looks (specs 51, 52 and 58): the dress form, or the
//! built-in body in a skin tone with its face, eyes, eyebrows, eyelashes,
//! hair, underwear and shoes; an imported body is the tone, plain.
//!
//! The images are MakeHuman's (CC0, `assets/avatars/skins`,
//! `assets/avatars/hair` and `assets/avatars/shoes`, written by `cargo xtask fetch-makehuman`),
//! recoloured to the skin tone and the hair's and the shoes' colours.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use glam::Vec3;
use r3d_core::{Hair, HairColour, Shoes, Skin, Texture};

use crate::hat::Covered;
use crate::model::{BodyModel, vertex_normals};
use crate::pack::{Look, Proxy};
use crate::underwear::Worn;

const AFRICAN_FEMALE: &[u8] = include_bytes!("../../../assets/avatars/skins/african-female.jpg");
const AFRICAN_MALE: &[u8] = include_bytes!("../../../assets/avatars/skins/african-male.jpg");
const ASIAN_FEMALE: &[u8] = include_bytes!("../../../assets/avatars/skins/asian-female.jpg");
const ASIAN_MALE: &[u8] = include_bytes!("../../../assets/avatars/skins/asian-male.jpg");
const CAUCASIAN_FEMALE: &[u8] =
    include_bytes!("../../../assets/avatars/skins/caucasian-female.jpg");
const CAUCASIAN_MALE: &[u8] = include_bytes!("../../../assets/avatars/skins/caucasian-male.jpg");
const EYE: &[u8] = include_bytes!("../../../assets/avatars/skins/eye.jpg");

/// The hair, eyebrow and eyelash images: their brightness and coverage,
/// tinted here. By their name in the body pack.
const HAIR_IMAGES: [(&str, &[u8]); 45] = [
    (
        "hair-afro01",
        include_bytes!("../../../assets/avatars/hair/hair-afro01.png"),
    ),
    (
        "hair-bob01",
        include_bytes!("../../../assets/avatars/hair/hair-bob01.png"),
    ),
    (
        "hair-bob02",
        include_bytes!("../../../assets/avatars/hair/hair-bob02.png"),
    ),
    (
        "hair-braid01",
        include_bytes!("../../../assets/avatars/hair/hair-braid01.png"),
    ),
    (
        "hair-cortu_short_messy_hair",
        include_bytes!("../../../assets/avatars/hair/hair-cortu_short_messy_hair.png"),
    ),
    (
        "hair-culturalibre_hair_01",
        include_bytes!("../../../assets/avatars/hair/hair-culturalibre_hair_01.png"),
    ),
    (
        "hair-culturalibre_hair_02",
        include_bytes!("../../../assets/avatars/hair/hair-culturalibre_hair_02.png"),
    ),
    (
        "hair-culturalibre_hair_05",
        include_bytes!("../../../assets/avatars/hair/hair-culturalibre_hair_05.png"),
    ),
    (
        "hair-culturalibre_hair_18",
        include_bytes!("../../../assets/avatars/hair/hair-culturalibre_hair_18.png"),
    ),
    (
        "hair-elvs_50s_updo",
        include_bytes!("../../../assets/avatars/hair/hair-elvs_50s_updo.png"),
    ),
    (
        "hair-elvs_adrienne_hair",
        include_bytes!("../../../assets/avatars/hair/hair-elvs_adrienne_hair.png"),
    ),
    (
        "hair-elvs_ashley_may_hair",
        include_bytes!("../../../assets/avatars/hair/hair-elvs_ashley_may_hair.png"),
    ),
    (
        "hair-elvs_double_mh_braid",
        include_bytes!("../../../assets/avatars/hair/hair-elvs_double_mh_braid.png"),
    ),
    (
        "hair-elvs_french_braid_variation",
        include_bytes!("../../../assets/avatars/hair/hair-elvs_french_braid_variation.png"),
    ),
    (
        "hair-elvs_hazel_hair",
        include_bytes!("../../../assets/avatars/hair/hair-elvs_hazel_hair.png"),
    ),
    (
        "hair-elvs_island_princess_hair",
        include_bytes!("../../../assets/avatars/hair/hair-elvs_island_princess_hair.png"),
    ),
    (
        "hair-elvs_katherine_hair",
        include_bytes!("../../../assets/avatars/hair/hair-elvs_katherine_hair.png"),
    ),
    (
        "hair-elvs_keylth_hair",
        include_bytes!("../../../assets/avatars/hair/hair-elvs_keylth_hair.png"),
    ),
    (
        "hair-elvs_lady_hippy_hair",
        include_bytes!("../../../assets/avatars/hair/hair-elvs_lady_hippy_hair.png"),
    ),
    (
        "hair-elvs_maxwell_hair",
        include_bytes!("../../../assets/avatars/hair/hair-elvs_maxwell_hair.png"),
    ),
    (
        "hair-elvs_reverse_french_braid_bun",
        include_bytes!("../../../assets/avatars/hair/hair-elvs_reverse_french_braid_bun.png"),
    ),
    (
        "hair-elvs_short_daisy_hair",
        include_bytes!("../../../assets/avatars/hair/hair-elvs_short_daisy_hair.png"),
    ),
    (
        "hair-elvs_that_80s_babe_hair",
        include_bytes!("../../../assets/avatars/hair/hair-elvs_that_80s_babe_hair.png"),
    ),
    (
        "hair-elvs_unkempt_french_braid",
        include_bytes!("../../../assets/avatars/hair/hair-elvs_unkempt_french_braid.png"),
    ),
    (
        "hair-elvs_witchy_lil_bob",
        include_bytes!("../../../assets/avatars/hair/hair-elvs_witchy_lil_bob.png"),
    ),
    (
        "hair-faydaen_hair_1",
        include_bytes!("../../../assets/avatars/hair/hair-faydaen_hair_1.png"),
    ),
    (
        "hair-grinsegold_wig_bun_blonde_braids",
        include_bytes!("../../../assets/avatars/hair/hair-grinsegold_wig_bun_blonde_braids.png"),
    ),
    (
        "hair-littleright_bobcut_hair",
        include_bytes!("../../../assets/avatars/hair/hair-littleright_bobcut_hair.png"),
    ),
    (
        "hair-long01",
        include_bytes!("../../../assets/avatars/hair/hair-long01.png"),
    ),
    (
        "hair-ponytail01",
        include_bytes!("../../../assets/avatars/hair/hair-ponytail01.png"),
    ),
    (
        "hair-rehmanpolanski_hair_bun_brown",
        include_bytes!("../../../assets/avatars/hair/hair-rehmanpolanski_hair_bun_brown.png"),
    ),
    (
        "hair-short01",
        include_bytes!("../../../assets/avatars/hair/hair-short01.png"),
    ),
    (
        "hair-short02",
        include_bytes!("../../../assets/avatars/hair/hair-short02.png"),
    ),
    (
        "hair-short03",
        include_bytes!("../../../assets/avatars/hair/hair-short03.png"),
    ),
    (
        "hair-short04",
        include_bytes!("../../../assets/avatars/hair/hair-short04.png"),
    ),
    (
        "hair-sonntag78_blond_with_headband",
        include_bytes!("../../../assets/avatars/hair/hair-sonntag78_blond_with_headband.png"),
    ),
    (
        "hair-toigo_blunt_bob",
        include_bytes!("../../../assets/avatars/hair/hair-toigo_blunt_bob.png"),
    ),
    (
        "hair-toigo_blunt_bob_with_bangs",
        include_bytes!("../../../assets/avatars/hair/hair-toigo_blunt_bob_with_bangs.png"),
    ),
    (
        "hair-toigo_curled_under_bob",
        include_bytes!("../../../assets/avatars/hair/hair-toigo_curled_under_bob.png"),
    ),
    (
        "hair-toigo_curled_under_bob_with_bangs",
        include_bytes!("../../../assets/avatars/hair/hair-toigo_curled_under_bob_with_bangs.png"),
    ),
    (
        "hair-toigo_inverted_bob",
        include_bytes!("../../../assets/avatars/hair/hair-toigo_inverted_bob.png"),
    ),
    (
        "hair-toigo_inverted_bob_with_bangs",
        include_bytes!("../../../assets/avatars/hair/hair-toigo_inverted_bob_with_bangs.png"),
    ),
    (
        "eyebrows-feminine",
        include_bytes!("../../../assets/avatars/hair/eyebrows-feminine.png"),
    ),
    (
        "eyebrows-masculine",
        include_bytes!("../../../assets/avatars/hair/eyebrows-masculine.png"),
    ),
    (
        "eyelashes",
        include_bytes!("../../../assets/avatars/hair/eyelashes.png"),
    ),
];

/// The shoes' normal maps; the two pairs of boots share theirs.
const TOWN_RELIEF: &[u8] = include_bytes!("../../../assets/avatars/shoes/shoes-town-relief.jpg");
const BOOTS_RELIEF: &[u8] = include_bytes!("../../../assets/avatars/shoes/shoes-boots-relief.jpg");

/// The shoes' images: their brightness, and where they take the shoes'
/// colour (the soles keep their grey).
const SHOE_IMAGES: [(&str, &[u8]); 7] = [
    (
        "shoes-town",
        include_bytes!("../../../assets/avatars/shoes/shoes-town.png"),
    ),
    (
        "shoes-plain",
        include_bytes!("../../../assets/avatars/shoes/shoes-plain.png"),
    ),
    (
        "shoes-trainers",
        include_bytes!("../../../assets/avatars/shoes/shoes-trainers.png"),
    ),
    (
        "shoes-flats",
        include_bytes!("../../../assets/avatars/shoes/shoes-flats.png"),
    ),
    (
        "shoes-bow-flats",
        include_bytes!("../../../assets/avatars/shoes/shoes-bow-flats.png"),
    ),
    (
        "shoes-ankle-boots",
        include_bytes!("../../../assets/avatars/shoes/shoes-ankle-boots.png"),
    ),
    (
        "shoes-long-toe-boots",
        include_bytes!("../../../assets/avatars/shoes/shoes-long-toe-boots.png"),
    ),
];

/// The grey the hair's and the shoes' images' median brightness is (the
/// colour it becomes).
const MID_GREY: u8 = 128;

/// The eyelashes' colour (sRGB), whatever the hair's.
const EYELASHES_RGB: u32 = 0x1A1412;

/// How the project's avatar looks: its skin, hair, underwear and shoes, and
/// whether it is a man's (an adult's, mostly masculine).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Appearance {
    pub skin: Skin,
    pub hair: Hair,
    pub masculine: bool,
    pub underwear: Worn,
    pub shoes: Shoes,
    /// A piece goes around the head: it presses the hair (spec 80).
    pub hatted: bool,
}

impl Appearance {
    pub fn of(project: &r3d_core::Project) -> Self {
        project.avatar().map_or_else(Self::default, |a| Self {
            skin: a.skin,
            hair: a.hair,
            masculine: a.body.age_years.is_none() && a.body.masculinity >= 0.5,
            underwear: Worn::of(a),
            shoes: a.shoes,
            hatted: project.panels().values().any(|p| {
                p.placement
                    .is_some_and(|at| at.around == r3d_core::Around::Head)
            }),
        })
    }
}

/// What a part of the avatar is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The dress form, or an imported body in a tone.
    Plain(Skin),
    /// The built-in body's skin.
    Skin,
    Eye,
    /// Hair, eyebrows and eyelashes: strands drawn on cards, the image's
    /// transparent texels cut out, seen from both sides.
    Hair,
    /// Shoes, seen from both sides: their opening shows their inside.
    Shoe,
}

/// A part of the avatar: its surface, and the image on it (a key that
/// changes with its pixels, and the pixels).
#[derive(Debug, Clone)]
pub struct Part {
    pub kind: Kind,
    /// Its name in exports.
    pub name: &'static str,
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    /// Coordinates on the image, one per position, or none.
    pub uvs: Vec<[f32; 2]>,
    pub triangles: Vec<[u32; 3]>,
    pub image: Option<Keyed>,
    /// Its bumps at the same coordinates: a normal map in RGB (glTF's
    /// convention), its alpha full.
    pub relief: Option<Keyed>,
    /// Whose skin weights its points take, for exports that skin it.
    pub follows: Follows,
}

/// Which body vertex's skin weights a part's points take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Follows {
    /// Each point its own body vertex.
    Body(Vec<u32>),
    /// Every point the head's (a vertex the head bone alone carries).
    Head(u32),
}

/// The avatar's parts: the body with vertices `body` and normals
/// `normals` (as it stands; `triangles`), looking as `appearance` says.
/// `rest` is where its vertices are at rest, when it moved from there: its
/// shoes are put on there.
pub fn parts(
    rest: Option<&[Vec3]>,
    body: &[Vec3],
    normals: &[Vec3],
    triangles: &[[u32; 3]],
    appearance: Appearance,
) -> Vec<Part> {
    let plain = || {
        vec![Part {
            kind: Kind::Plain(appearance.skin),
            name: "Avatar",
            positions: body.to_vec(),
            normals: normals.to_vec(),
            uvs: Vec::new(),
            triangles: triangles.to_vec(),
            image: None,
            relief: None,
            follows: Follows::Body((0..body.len() as u32).collect()),
        }]
    };
    let Ok(model) = BodyModel::shared() else {
        return plain();
    };
    let builtin = triangles == model.triangles();
    let skin = dressed_skin_image(appearance.skin, appearance.masculine, appearance.underwear);
    let (Some(image), true) = (skin, builtin) else {
        return plain();
    };
    let look = model.look();
    // The eyes sit in their sockets as the body stands; the face's
    // expression moves the lids around them.
    let crown = look.head[2];
    let eyes = eye_image().map(|eye| eyes(body, look, eye, crown));
    let mut face = body.to_vec();
    look.express(&mut face);
    let normals = vertex_normals(&face, triangles);
    let shoes = match rest {
        Some(rest) => shoes(rest, Some(body), appearance.shoes),
        None => shoes(body, None, appearance.shoes),
    };
    let hidden = shoes.as_ref().map_or(&[][..], |(_, hidden)| hidden);
    let mut out = vec![textured(&face, &normals, look, image, hidden)];
    out.extend(shoes.map(|(part, _)| part));
    out.extend(eyes.into_iter().flatten());
    let Some(frame) = look.head_frame(&face) else {
        return out;
    };
    let brows = if appearance.masculine {
        "eyebrows-masculine"
    } else {
        "eyebrows-feminine"
    };
    let hair = appearance.hair;
    let worn = [
        hair.style
            .asset()
            .map(|a| (format!("hair-{a}"), "Hair", hair.colour.rgb())),
        Some((brows.to_owned(), "Eyebrows", eyebrow_rgb(hair.colour))),
        Some(("eyelashes".to_owned(), "Eyelashes", EYELASHES_RGB)),
    ];
    for (name, label, rgb) in worn.into_iter().flatten() {
        let (Some(proxy), Some(image)) = (look.proxy(&name), hair_image(&name, rgb)) else {
            continue;
        };
        let hat = appearance.hatted && label == "Hair";
        if let Some(part) = worn_part(proxy, &face, frame, label, image, hat.then_some(look)) {
            out.push(part);
        }
    }
    out
}

/// `body`, the built-in one, as a hat meets it: swollen to its hair,
/// pressed; as it is on a bare head, on another body or without a skin
/// tone, where no hair is drawn.
pub fn under_hat(body: &[Vec3], appearance: Appearance) -> Vec<Vec3> {
    let covered = || {
        let model = BodyModel::shared().ok()?;
        if body.len() != model.weights().len() {
            return None;
        }
        let look = model.look();
        dressed_skin_image(appearance.skin, appearance.masculine, appearance.underwear)?;
        let proxy = look.proxy(&format!("hair-{}", appearance.hair.style.asset()?))?;
        let hair = proxy.place(body, look.head_frame(body)?)?;
        Covered::new(body, look, &hair)
    };
    match covered() {
        Some(covered) => body.iter().map(|p| covered.swell(*p)).collect(),
        None => body.to_vec(),
    }
}

/// The eyebrows' colour for a hair colour: a little darker than the hair
/// (they are thinner and shaded by the brow).
fn eyebrow_rgb(colour: HairColour) -> u32 {
    let rgb = colour.rgb();
    let scale = |shift: u32| ((((rgb >> shift) & 0xFF) as f32) * 0.8) as u32;
    (scale(16) << 16) | (scale(8) << 8) | scale(0)
}

/// The shoes on the body at `rest`, or gone from there to `posed`, and the
/// body's vertices they hide.
fn shoes(rest: &[Vec3], posed: Option<&[Vec3]>, shoes: Shoes) -> Option<(Part, &'static [u32])> {
    let worn = crate::shoes::drawn(rest, posed, shoes.style)?;
    let image = shoe_image(shoes)?;
    Some((
        Part {
            kind: Kind::Shoe,
            name: "Shoes",
            normals: vertex_normals(&worn.points, &worn.shoe.triangles),
            positions: worn.points,
            uvs: worn.shoe.uvs.clone(),
            triangles: worn.shoe.triangles.clone(),
            image: Some(image),
            relief: shoe_relief(shoes.style),
            follows: Follows::Body(worn.shoe.anchors.clone()),
        },
        &worn.shoe.hidden,
    ))
}

/// The body on the look's vertices, with their texture coordinates, less
/// the triangles whose three vertices are `hidden` (sorted) in shoes.
fn textured(body: &[Vec3], normals: &[Vec3], look: &Look, image: Keyed, hidden: &[u32]) -> Part {
    let seen = |t: &&[u32; 3]| {
        !t.iter().all(|i| {
            look.vertices
                .get(*i as usize)
                .is_some_and(|v| hidden.binary_search(v).is_ok())
        })
    };
    let at = |v: &u32, of: &[Vec3]| of.get(*v as usize).copied().unwrap_or_default();
    Part {
        kind: Kind::Skin,
        name: "Avatar",
        positions: look.vertices.iter().map(|v| at(v, body)).collect(),
        normals: look.vertices.iter().map(|v| at(v, normals)).collect(),
        uvs: look.uvs.clone(),
        triangles: look.triangles.iter().filter(seen).copied().collect(),
        image: Some(image),
        relief: None,
        follows: Follows::Body(look.vertices.clone()),
    }
}

fn eyes(body: &[Vec3], look: &Look, image: Keyed, crown: u32) -> Vec<Part> {
    look.eyes
        .iter()
        .filter_map(|eye| {
            let positions = eye.place(body)?;
            // Smooth across the image's seams: the eyeball is round.
            let centre = positions.iter().copied().sum::<Vec3>() / positions.len().max(1) as f32;
            let normals = positions
                .iter()
                .map(|p| (*p - centre).normalize_or_zero())
                .collect();
            Some(Part {
                kind: Kind::Eye,
                name: "Eye",
                positions,
                normals,
                uvs: eye.uvs.clone(),
                triangles: eye.triangles.clone(),
                image: Some(image.clone()),
                relief: None,
                follows: Follows::Head(crown),
            })
        })
        .collect()
}

fn worn_part(
    proxy: &Proxy,
    face: &[Vec3],
    frame: (f32, [Vec3; 3]),
    name: &'static str,
    image: Keyed,
    hat: Option<&Look>,
) -> Option<Part> {
    let mut positions = proxy.place(face, frame)?;
    if let Some(covered) = hat.and_then(|look| Covered::new(face, look, &positions)) {
        for p in &mut positions {
            *p = covered.press(*p);
        }
    }
    let normals = vertex_normals(&positions, &proxy.triangles);
    Some(Part {
        kind: Kind::Hair,
        name,
        positions,
        normals,
        uvs: proxy.uvs.clone(),
        triangles: proxy.triangles.clone(),
        image: Some(image),
        relief: None,
        // Each point the body vertex it hangs from: hair on the back
        // follows the back.
        follows: Follows::Body(proxy.anchors.iter().map(|a| a[0]).collect()),
    })
}

/// A hair, eyebrow or eyelash image (by its name in the body pack)
/// tinted `rgb`: its mid-grey (the median of what its mesh shows, see
/// `cargo xtask fetch-makehuman`) becomes the colour, the strands keep
/// their contrast; decoded and tinted once.
pub fn hair_image(name: &str, rgb: u32) -> Option<Keyed> {
    static CACHE: OnceLock<Tinted> = OnceLock::new();
    let key = 0x4a12_0000_0000_0000
        ^ (u64::from(rgb) << 8)
        ^ HAIR_IMAGES.iter().position(|(n, _)| *n == name)? as u64;
    let cache = CACHE.get_or_init(Default::default);
    if let Some(t) = cache.lock().ok()?.get(&(name.to_owned(), rgb)) {
        return Some((key, t.clone()));
    }
    let bytes = HAIR_IMAGES.iter().find(|(n, _)| *n == name)?.1;
    let texture = Arc::new(tint(&decode_grey_alpha(bytes)?, rgb));
    cache
        .lock()
        .ok()?
        .insert((name.to_owned(), rgb), texture.clone());
    Some((key, texture))
}

/// The shoes' image in their colour, decoded and tinted once.
pub fn shoe_image(shoes: Shoes) -> Option<Keyed> {
    type Made = Mutex<HashMap<Shoes, Arc<Texture>>>;
    static CACHE: OnceLock<Made> = OnceLock::new();
    let name = shoes.style.asset()?;
    let i = SHOE_IMAGES.iter().position(|(n, _)| *n == name)?;
    let rgb = shoes.colour.rgb();
    let key = 0x54ee_0000_0000_0000 ^ (u64::from(rgb) << 8) ^ i as u64;
    let cache = CACHE.get_or_init(Default::default);
    if let Some(t) = cache.lock().ok()?.get(&shoes) {
        return Some((key, t.clone()));
    }
    let texture = Arc::new(dye(&decode_grey_alpha(SHOE_IMAGES.get(i)?.1)?, rgb));
    cache.lock().ok()?.insert(shoes, texture.clone());
    Some((key, texture))
}

/// The shoes' relief, decoded once; none for the kinds whose image alone
/// shows their seams.
fn shoe_relief(style: r3d_core::ShoeStyle) -> Option<Keyed> {
    use r3d_core::ShoeStyle;
    static TOWN: OnceLock<Option<Arc<Texture>>> = OnceLock::new();
    static BOOTS: OnceLock<Option<Arc<Texture>>> = OnceLock::new();
    let (key, made, bytes) = match style {
        ShoeStyle::Town => (0, &TOWN, TOWN_RELIEF),
        ShoeStyle::AnkleBoots | ShoeStyle::LongToeBoots => (1, &BOOTS, BOOTS_RELIEF),
        _ => return None,
    };
    let texture = made.get_or_init(|| decode(bytes).map(Arc::new)).clone()?;
    Some((0x54ef_0000_0000_0000 ^ key, texture))
}

/// Grey and alpha pixels as opaque RGBA, `rgb` where the alpha is full:
/// mid-grey becomes it, and lighter and darker greys keep their contrast
/// without going past white, in linear light (a white shoe's highlights
/// would).
fn dye((width, height, la): &(u32, u32, Vec<u8>), rgb: u32) -> Texture {
    let target = [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8].map(to_linear);
    let mid = to_linear(MID_GREY);
    let rgba = la
        .as_chunks::<2>()
        .0
        .iter()
        .flat_map(|[grey, dyed]| {
            // The odds of the grey, over the median's: 1 there.
            let v = to_linear(*grey).min(0.999);
            let s = v / (1.0 - v) * (1.0 - mid) / mid;
            let share = f32::from(*dyed) / 255.0;
            let [r, g, b] = target.map(|t| {
                let dyed = s * t / (1.0 + t * (s - 1.0));
                to_srgb(v + (dyed - v) * share)
            });
            [r, g, b, 255]
        })
        .collect();
    Texture {
        width: *width,
        height: *height,
        rgba,
    }
}

/// One of our own grey and alpha PNG files, as (width, height, pixels).
fn decode_grey_alpha(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    if info.color_type != png::ColorType::GrayscaleAlpha {
        return None;
    }
    let (w, h) = (info.width, info.height);
    let mut la = Vec::with_capacity((w * h * 2) as usize);
    for row in buf.chunks(info.line_size).take(h as usize) {
        la.extend_from_slice(row.get(..(w * 2) as usize)?);
    }
    Some((w, h, la))
}

pub(crate) fn to_linear(c: u8) -> f32 {
    let c = f32::from(c) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

pub(crate) fn to_srgb(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round() as u8
}

/// Grey and alpha pixels as RGBA, mid-grey becoming `rgb` (each
/// channel scaled in linear light).
fn tint((width, height, la): &(u32, u32, Vec<u8>), rgb: u32) -> Texture {
    let median = MID_GREY;
    let target = [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8];
    let mut lut = [[0u8; 256]; 3];
    for (c, lut) in lut.iter_mut().enumerate() {
        let scale = to_linear(target[c]) / to_linear(median).max(1e-4);
        for (v, out) in lut.iter_mut().enumerate() {
            *out = to_srgb(to_linear(v as u8) * scale);
        }
    }
    let mut rgba = Vec::with_capacity(la.len() * 2);
    for px in la.as_chunks::<2>().0 {
        rgba.extend_from_slice(&[
            lut[0][px[0] as usize],
            lut[1][px[0] as usize],
            lut[2][px[0] as usize],
            px[1],
        ]);
    }
    Texture {
        width: *width,
        height: *height,
        rgba,
    }
}

/// An image with a key that changes with its pixels.
pub type Keyed = (u64, Arc<Texture>);

/// The tinted hair images made so far, by name and colour.
type Tinted = Mutex<HashMap<(String, u32), Arc<Texture>>>;

/// The recoloured skin images made so far, by tone and sex.
type Made = Mutex<HashMap<(Skin, bool), Arc<Texture>>>;

/// The skin image for a tone (none for the dress form), decoded and
/// recoloured once: the image nearest the tone (a man's for a
/// `masculine` adult), each pixel scaled in linear light by the tone
/// over the image's median colour, so lips, blush and shading keep
/// their contrast.
pub fn skin_image(skin: Skin, masculine: bool) -> Option<Keyed> {
    static CACHE: OnceLock<Made> = OnceLock::new();
    let rgb = skin.rgb()?;
    let key = 0x5c1d_0000_0000_0000 ^ (u64::from(rgb) << 1) ^ u64::from(masculine);
    let cache = CACHE.get_or_init(Default::default);
    if let Some(t) = cache.lock().ok()?.get(&(skin, masculine)) {
        return Some((key, t.clone()));
    }
    let bytes = match (skin, masculine) {
        (Skin::Light, false) => CAUCASIAN_FEMALE,
        (Skin::Light, true) => CAUCASIAN_MALE,
        (Skin::Medium | Skin::Tan, false) => ASIAN_FEMALE,
        (Skin::Medium | Skin::Tan, true) => ASIAN_MALE,
        (_, false) => AFRICAN_FEMALE,
        (_, true) => AFRICAN_MALE,
    };
    let mut texture = decode(bytes)?;
    recolour(&mut texture, rgb);
    let texture = Arc::new(texture);
    cache
        .lock()
        .ok()?
        .insert((skin, masculine), texture.clone());
    Some((key, texture))
}

/// The skin image for a tone with the underwear `worn` painted on it
/// (spec 58), made once for each.
pub fn dressed_skin_image(skin: Skin, masculine: bool, worn: Worn) -> Option<Keyed> {
    type Dressed = Mutex<HashMap<(Skin, bool, Worn), Arc<Texture>>>;
    static CACHE: OnceLock<Dressed> = OnceLock::new();
    let (key, bare) = skin_image(skin, masculine)?;
    if worn.is_bare() {
        return Some((key, bare));
    }
    let key = key ^ (worn.key() << 40);
    let cache = CACHE.get_or_init(Default::default);
    if let Some(t) = cache.lock().ok()?.get(&(skin, masculine, worn)) {
        return Some((key, t.clone()));
    }
    let texture = Arc::new(crate::underwear::dress(&bare, worn));
    cache
        .lock()
        .ok()?
        .insert((skin, masculine, worn), texture.clone());
    Some((key, texture))
}

/// The eyes' image (brown irises).
pub fn eye_image() -> Option<Keyed> {
    static IMAGE: OnceLock<Option<Arc<Texture>>> = OnceLock::new();
    IMAGE
        .get_or_init(|| decode(EYE).map(Arc::new))
        .clone()
        .map(|t| (0xe7e0_0000_0000_0001, t))
}

/// One of our own JPEG files, as RGBA.
fn decode(bytes: &[u8]) -> Option<Texture> {
    use zune_jpeg::zune_core::colorspace::ColorSpace;
    use zune_jpeg::zune_core::options::DecoderOptions;
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(bytes, options);
    let rgba = decoder.decode().ok()?;
    let info = decoder.info()?;
    let (width, height) = (u32::from(info.width), u32::from(info.height));
    (rgba.len() == width as usize * height as usize * 4).then_some(Texture {
        width,
        height,
        rgba,
    })
}

/// Scales every pixel so the image's median colour becomes `rgb`.
fn recolour(texture: &mut Texture, rgb: u32) {
    let target = [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8];
    let mut lut = [[0u8; 256]; 3];
    for (c, lut) in lut.iter_mut().enumerate() {
        let mut histogram = [0usize; 256];
        for px in texture.rgba.as_chunks::<4>().0 {
            histogram[px[c] as usize] += 1;
        }
        let half = texture.rgba.len() / 8;
        let mut seen = 0;
        let median = histogram
            .iter()
            .position(|n| {
                seen += n;
                seen > half
            })
            .unwrap_or(128) as u8;
        let scale = to_linear(target[c]) / to_linear(median).max(1e-4);
        for (v, out) in lut.iter_mut().enumerate() {
            *out = to_srgb(to_linear(v as u8) * scale);
        }
    }
    for px in texture.rgba.as_chunks_mut::<4>().0 {
        for c in 0..3 {
            px[c] = lut[c][px[c] as usize];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use r3d_core::Hairstyle;

    #[test]
    fn every_tone_has_an_image_of_its_colour() {
        assert!(skin_image(Skin::Mannequin, false).is_none());
        for skin in Skin::ALL.into_iter().skip(1) {
            for masculine in [false, true] {
                let (_, t) = skin_image(skin, masculine).unwrap();
                assert_eq!((t.width, t.height), (1024, 1024));
                // The median pixel is the tone, within rounding.
                let rgb = skin.rgb().unwrap();
                let mut reds: Vec<u8> = t.rgba.as_chunks::<4>().0.iter().map(|p| p[0]).collect();
                reds.sort_unstable();
                let red = i32::from(reds[reds.len() / 2]);
                assert!((red - (rgb >> 16) as i32).abs() <= 3, "{skin:?}: red {red}");
            }
        }
        assert!(eye_image().is_some());
    }

    #[test]
    fn hair_takes_its_colour_and_keeps_its_cut_out() {
        // Modelled as solid shapes, their images opaque.
        const SOLID: [&str; 8] = [
            "braid01",
            "culturalibre_hair_05",
            "culturalibre_hair_18",
            "elvs_double_mh_braid",
            "elvs_french_braid_variation",
            "elvs_reverse_french_braid_bun",
            "elvs_unkempt_french_braid",
            "faydaen_hair_1",
        ];
        for style in Hairstyle::ALL.iter().filter_map(|h| h.asset()) {
            let (_, t) = hair_image(&format!("hair-{style}"), 0x6B4A33).unwrap();
            let opaque: Vec<&[u8; 4]> = t
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] >= 128)
                .collect();
            // Braids are solid meshes; most others' strands are cut out.
            let transparent = t.rgba.len() / 4 - opaque.len();
            assert!(transparent > 0 || SOLID.contains(&style), "{style}");
            assert!(!opaque.is_empty(), "{style}");
        }
        // Mid-grey becomes the colour.
        let tinted = tint(&(1, 1, vec![MID_GREY, 255]), 0x6B4A33);
        assert_eq!(tinted.rgba, [0x6B, 0x4A, 0x33, 255]);
    }

    /// Mid-grey takes the shoes' colour, white stays white and the soles
    /// keep their grey.
    #[test]
    fn shoes_take_their_colour_but_their_soles() {
        let dyed = dye(&(3, 1, vec![MID_GREY, 255, 255, 255, 90, 0]), 0x5E3A24);
        let [colour, white, sole] = dyed.rgba.as_chunks::<4>().0 else {
            panic!("three pixels");
        };
        assert_eq!(*colour, [0x5E, 0x3A, 0x24, 255]);
        assert!(white[2] > 230, "{white:?}");
        assert_eq!(*sole, [90, 90, 90, 255]);
        for style in &r3d_core::ShoeStyle::ALL[1..] {
            let shoes = Shoes {
                style: *style,
                ..Shoes::default()
            };
            assert!(shoe_image(shoes).is_some(), "{style:?}");
        }
    }

    /// The built-in body in a tone wears its eyes, eyebrows, eyelashes
    /// and the hair chosen, on its head; the dress form only itself.
    #[test]
    fn the_face_and_hair_sit_on_the_head() {
        let model = BodyModel::shared().unwrap();
        let shape = crate::model::BodyShape::default();
        let body = model.positions(&shape);
        let normals = vertex_normals(&body, model.triangles());
        let mannequin = parts(
            None,
            &body,
            &normals,
            model.triangles(),
            Appearance::default(),
        );
        assert_eq!(mannequin.len(), 1);
        let appearance = Appearance {
            skin: Skin::Medium,
            hair: Hair {
                style: Hairstyle::Bob2,
                colour: HairColour::Blonde,
            },
            masculine: false,
            ..Appearance::default()
        };
        let dressed = parts(None, &body, &normals, model.triangles(), appearance);
        let names: Vec<&str> = dressed.iter().map(|p| p.name).collect();
        assert_eq!(
            names,
            ["Avatar", "Eye", "Eye", "Hair", "Eyebrows", "Eyelashes"]
        );
        let top = body.iter().map(|p| p.y).fold(0.0, f32::max);
        for part in &dressed[3..] {
            let low = part.positions.iter().map(|p| p.y).fold(f32::MAX, f32::min);
            // A bob ends above the shoulders.
            assert!(low > top - 0.35, "{}: {low} below {top}", part.name);
            assert!(part.positions.iter().all(|p| p.is_finite()));
        }
        // The face smiles: some vertices moved, none far.
        let face = &dressed[0];
        let look = model.look();
        let moved = look
            .vertices
            .iter()
            .zip(&face.positions)
            .map(|(v, p)| p.distance(body[*v as usize]))
            .fold(0.0, f32::max);
        assert!(moved > 0.001 && moved < 0.01, "{moved}");
    }
}
