//! PNG images of the pattern board or the 3D garment, drawn offscreen by
//! `r3d-render` (the same renderer as the app). Used by the `render_board`
//! and `render_3d` tools and by `r3d render`; `render_photo` path-traces
//! the garment in a studio (`r3d_render::photo`).

use glam::Vec3;
use r3d_commands::drape;
use r3d_commands::fit::FitMap;
use r3d_commands::prints::{Looks, PrintImage, aspect_of, piece_uvs};
use r3d_commands::reliefs::{self, ClothRelief};
use r3d_commands::techpack::{ExportTechPack, Image};
use r3d_commands::{CommandError, Invalid, Progress, Status, Workspace};
use r3d_core::photo::PITCH_DEG;
use r3d_core::{Fabric, PanelId};
use r3d_core::{Localizable, Message};
use r3d_io::video::VideoError;
use r3d_render::board::BoardView;
use r3d_render::fitmap;
use r3d_render::offscreen::{PNG_FORMAT, encode_png, render_pixels, render_png};
use r3d_render::photo::{
    self, Cloth, Lighting, PhotoRenderer, PhotoScene, Quality, Settings, Surface,
};
use r3d_render::{
    BoardRenderer, BoardScene, Draw, Gpu, Material, Mesh, OrbitCamera, Overlay, Printed, ReliefMap,
    Target, Theme, ViewRenderer3d,
};
use serde_json::{Map, Value, json};
use std::sync::Arc;

use crate::turntable::{self, Turntable};

/// What to draw.
#[derive(Clone, Debug, PartialEq)]
pub enum View {
    /// The 2D pattern.
    Board,
    /// The garment on the avatar (the cached drape if it is up to date),
    /// coloured by a fit map if one is given.
    Garment {
        fit_map: Option<FitMap>,
        camera: ViewFrom,
    },
    /// A path-traced photo of the garment on the avatar.
    Photo(PhotoOptions),
    /// One turn around it in photo quality, as a video (spec 89).
    Turntable { photo: PhotoOptions, seconds: u32 },
}

/// A side the camera looks from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraAngle {
    Front,
    #[default]
    ThreeQuarter,
    Side,
    Back,
    /// From above, on the front's side.
    Top,
}

impl CameraAngle {
    pub const ALL: [CameraAngle; 5] = [
        CameraAngle::Front,
        CameraAngle::ThreeQuarter,
        CameraAngle::Side,
        CameraAngle::Back,
        CameraAngle::Top,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            CameraAngle::Front => "front",
            CameraAngle::ThreeQuarter => "three_quarter",
            CameraAngle::Side => "side",
            CameraAngle::Back => "back",
            CameraAngle::Top => "top",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.name() == name)
    }

    /// Angle around the body (radians, 0 = from the front).
    fn yaw(self) -> f32 {
        match self {
            CameraAngle::Front | CameraAngle::Top => 0.0,
            CameraAngle::ThreeQuarter => 0.5,
            CameraAngle::Side => std::f32::consts::FRAC_PI_2,
            CameraAngle::Back => std::f32::consts::PI,
        }
    }
}

/// What fills the image, and what the camera turns about (spec 73).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frame {
    Garment,
    Body,
    Head,
    Piece(PanelId),
}

impl Frame {
    /// `garment`, `body`, `head` or a piece's id.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "garment" => Some(Self::Garment),
            "body" => Some(Self::Body),
            "head" => Some(Self::Head),
            id => id.parse().ok().map(Self::Piece),
        }
    }
}

/// How the scene is looked at (spec 73). What is left out comes from the
/// render's usual view, or from the photo scene's camera.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewFrom {
    pub side: Option<CameraAngle>,
    /// Instead of the side's angles: the turn around the body and the
    /// height angle (degrees), as in the photo scene.
    pub yaw_deg: Option<f32>,
    pub pitch_deg: Option<f32>,
    pub frame: Option<Frame>,
    /// How much larger than the framing.
    pub zoom: f32,
}

impl Default for ViewFrom {
    fn default() -> Self {
        Self {
            side: None,
            yaw_deg: None,
            pitch_deg: None,
            frame: None,
            zoom: 1.0,
        }
    }
}

/// The `zoom` argument's range.
pub const ZOOM: std::ops::RangeInclusive<f32> = 0.25..=8.0;

fn malformed(name: &str, detail: String) -> CommandError {
    CommandError::Malformed {
        name: name.into(),
        detail,
    }
}

fn one_of(name: &str, names: &[&str]) -> CommandError {
    malformed(name, format!("expected one of: {}", names.join(", ")))
}

/// A tool's text argument.
fn text<'a>(args: &'a Map<String, Value>, key: &str) -> Result<Option<&'a str>, CommandError> {
    args.get(key)
        .map(|v| {
            v.as_str()
                .ok_or_else(|| malformed(key, "expected a string".into()))
        })
        .transpose()
}

/// A tool's number argument, within `range`.
fn number(
    args: &Map<String, Value>,
    key: &str,
    range: std::ops::RangeInclusive<f32>,
) -> Result<Option<f32>, CommandError> {
    args.get(key)
        .map(|v| {
            v.as_f64()
                .map(|n| n as f32)
                .filter(|n| range.contains(n))
                .ok_or_else(|| {
                    let (lo, hi) = (range.start(), range.end());
                    malformed(key, format!("expected a number from {lo} to {hi}"))
                })
        })
        .transpose()
}

/// Turns accepted, of the camera and of the light (degrees).
const TURNS: std::ops::RangeInclusive<f32> = -360_000.0..=360_000.0;

impl ViewFrom {
    /// Keys [`Self::from_args`] reads.
    pub const KEYS: [&'static str; 5] = ["camera", "yaw_deg", "pitch_deg", "frame", "zoom"];

    /// The view a tool's arguments ask for.
    pub fn from_args(args: &Map<String, Value>) -> Result<Self, CommandError> {
        let side = text(args, "camera")?
            .map(|a| {
                CameraAngle::from_name(a)
                    .ok_or_else(|| one_of("camera", &CameraAngle::ALL.map(CameraAngle::name)))
            })
            .transpose()?;
        let frame = text(args, "frame")?
            .map(|f| {
                Frame::from_name(f)
                    .ok_or_else(|| one_of("frame", &["garment", "body", "head", "a piece's id"]))
            })
            .transpose()?;
        let (lowest, highest) = (*PITCH_DEG.start() as f32, *PITCH_DEG.end() as f32);
        Ok(Self {
            side,
            yaw_deg: number(args, "yaw_deg", TURNS)?,
            pitch_deg: number(args, "pitch_deg", lowest..=highest)?,
            frame,
            zoom: number(args, "zoom", ZOOM)?.unwrap_or(1.0),
        })
    }

    /// The camera: `scene`'s unless a side or a frame is asked for, else
    /// on `usual`.
    fn camera(
        &self,
        project: &r3d_core::Project,
        dressed: &Dressed,
        scene: Option<OrbitCamera>,
        usual: Frame,
    ) -> Result<OrbitCamera, CommandError> {
        let mut camera = match scene {
            Some(camera) if self.side.is_none() && self.frame.is_none() => camera,
            _ => {
                let yaw = self.side.unwrap_or_default().yaw();
                let mut camera = dressed.framed(project, self.frame.unwrap_or(usual), yaw)?;
                if self.side == Some(CameraAngle::Top) {
                    camera.pitch = OrbitCamera::TOP_PITCH;
                }
                camera
            }
        };
        if let Some(yaw) = self.yaw_deg {
            camera.yaw = yaw.to_radians();
        }
        if let Some(pitch) = self.pitch_deg {
            camera.pitch = pitch.to_radians();
        }
        Ok(if self.zoom == 1.0 {
            camera
        } else {
            camera.closer(self.zoom)
        })
    }
}

/// How to take a photo.
#[derive(Clone, Debug, PartialEq)]
pub struct PhotoOptions {
    /// Samples, bounces, the studio, the light's turn and brightness.
    pub settings: Settings,
    pub view: ViewFrom,
    /// Where the project's photo scene puts the camera, if it has one.
    pub scene: Option<OrbitCamera>,
    /// The environment that lights the photo instead of the studio (spec
    /// 35): a built-in name or a `.hdr` file in the project folder.
    pub environment: Option<String>,
}

impl Default for PhotoOptions {
    fn default() -> Self {
        Self {
            settings: Settings::new(Quality::Good, Lighting::Studio),
            view: ViewFrom::default(),
            scene: None,
            environment: None,
        }
    }
}

impl PhotoOptions {
    /// Options from a tool's arguments: `quality`, `lighting`, the view
    /// ([`ViewFrom`]), `environment`, `turn_deg` and `brightness`, and the
    /// advanced `samples`, `bounces`, `denoise`. What they leave out comes
    /// from the project's photo `scene` when it has one (spec 35): its
    /// light, turn, brightness and camera.
    /// Unknown keys are left to the caller.
    pub fn from_args(
        args: &Map<String, Value>,
        scene: Option<&r3d_core::PhotoSetup>,
    ) -> Result<Self, CommandError> {
        let quality = match text(args, "quality")? {
            None => Quality::Good,
            Some(q) => Quality::from_name(q)
                .ok_or_else(|| one_of("quality", &Quality::ALL.map(Quality::name)))?,
        };
        let lighting = match text(args, "lighting")? {
            None => None,
            Some(l) => Some(
                Lighting::from_name(l)
                    .ok_or_else(|| one_of("lighting", &Lighting::ALL.map(Lighting::name)))?,
            ),
        };
        // The scene's light, unless the arguments name one.
        let (lighting, environment) = match (text(args, "environment")?, lighting) {
            (Some(name), _) => (Lighting::Studio, Some(name.to_owned())),
            (None, Some(l)) => (l, None),
            (None, None) => match scene.map(|s| &s.light) {
                Some(r3d_core::PhotoLight::Soft) => (Lighting::Soft, None),
                Some(r3d_core::PhotoLight::Dramatic) => (Lighting::Dramatic, None),
                Some(r3d_core::PhotoLight::Environment { name }) => {
                    (Lighting::Studio, Some(name.clone()))
                }
                Some(r3d_core::PhotoLight::Studio) | None => (Lighting::Studio, None),
            },
        };
        let mut settings = Settings::new(quality, lighting);
        let count = |key: &str, max: u32| -> Result<Option<u32>, CommandError> {
            match args.get(key) {
                None => Ok(None),
                Some(v) => v
                    .as_u64()
                    .and_then(|n| u32::try_from(n).ok())
                    .filter(|n| (1..=max).contains(n) || (key == "bounces" && *n == 0))
                    .map(Some)
                    .ok_or_else(|| malformed(key, format!("expected a whole number up to {max}"))),
            }
        };
        if let Some(n) = count("samples", photo::MAX_SAMPLES)? {
            settings.samples = n;
        }
        if let Some(n) = count("bounces", photo::MAX_BOUNCES)? {
            settings.bounces = n;
        }
        if let Some(v) = args.get("denoise") {
            settings.denoise = v
                .as_bool()
                .ok_or_else(|| malformed("denoise", "expected true or false".into()))?;
        }
        settings.turn_deg = number(args, "turn_deg", TURNS)?
            .unwrap_or_else(|| scene.map_or(0.0, |s| s.turn_deg as f32));
        settings.brightness = number(args, "brightness", photo::BRIGHTNESS)?
            .unwrap_or_else(|| scene.map_or(1.0, |s| s.brightness as f32));
        settings.place_size_m = number(args, "place_size_m", photo::PLACE_SIZE)?
            .unwrap_or_else(|| scene.map_or(photo::PLACE_SIZE_DEFAULT, |s| s.place_size_m as f32));
        Ok(Self {
            settings,
            view: ViewFrom::from_args(args)?,
            scene: scene.map(|s| OrbitCamera::from_photo(&s.camera)),
            environment,
        })
    }

    /// The same for a video, whose qualities take fewer samples
    /// ([`turntable::samples`]).
    pub fn for_video(
        args: &Map<String, Value>,
        scene: Option<&r3d_core::PhotoSetup>,
    ) -> Result<Self, CommandError> {
        let mut options = Self::from_args(args, scene)?;
        if !args.contains_key("samples") {
            let quality = text(args, "quality")?.and_then(Quality::from_name);
            options.settings.samples = turntable::samples(quality.unwrap_or_default());
        }
        Ok(options)
    }

    /// Keys [`Self::from_args`] reads, with [`ViewFrom::KEYS`].
    pub const KEYS: [&'static str; 9] = [
        "quality",
        "lighting",
        "samples",
        "bounces",
        "denoise",
        "environment",
        "turn_deg",
        "brightness",
        "place_size_m",
    ];
}

/// The size of a photo: the one asked for, else the project's photo
/// scene's, else `default`.
pub fn photo_size(ws: &Workspace, asked: Option<(u32, u32)>, default: (u32, u32)) -> (u32, u32) {
    asked
        .or_else(|| {
            ws.session()
                .project()
                .photo()
                .and_then(|s| s.size)
                .map(|[w, h]| (w, h))
        })
        .unwrap_or(default)
}

/// The environment called `name`, from the built-in set or the project
/// folder.
pub fn environment(ws: &Workspace, name: &str) -> Result<photo::Environment, RenderError> {
    let hdr = ws.environment(name)?;
    photo::Environment::new(hdr.width, hdr.height, |i| {
        hdr.rgbe
            .get(i)
            .map_or([0.0; 3], |t| r3d_commands::environments::texel_rgb(*t))
    })
    .ok_or_else(|| {
        CommandError::Malformed {
            name: "environment".into(),
            detail: "an empty picture".into(),
        }
        .into()
    })
}

// Width of style lines drawn on the garment, and their lift off the
/// cloth (m), as in the app.
const LINE_WIDTH_M: f32 = 0.003;
const LINE_LIFT_M: f32 = 0.0015;

/// Smallest and largest image side (pixels).
pub const SIZE_RANGE: std::ops::RangeInclusive<u32> = 16..=4096;

/// Why a render failed.
#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error(transparent)]
    Command(#[from] CommandError),
    #[error(transparent)]
    Workspace(#[from] r3d_commands::WorkspaceError),
    #[error("cannot render: {0}")]
    Gpu(String),
    #[error(transparent)]
    Video(#[from] VideoError),
}

impl Localizable for RenderError {
    fn message(&self) -> Message {
        match self {
            Self::Command(e) => e.message(),
            Self::Workspace(e) => e.message(),
            Self::Gpu(detail) => Message::new("gpu", self.to_string()).arg("detail", detail),
            Self::Video(VideoError::Size { width, height }) => {
                Message::new("video.size", self.to_string())
                    .arg("width", width)
                    .arg("height", height)
            }
            Self::Video(e) => Message::new("video.failed", e.to_string()).arg("detail", e),
        }
    }
}

pub(crate) fn gpu_failure(e: impl std::fmt::Display) -> RenderError {
    RenderError::Gpu(e.to_string())
}

/// A GPU for offscreen renders (no window).
pub fn headless_gpu() -> Result<Gpu, RenderError> {
    Gpu::headless().map_err(gpu_failure)
}

fn mesh(positions: Vec<Vec3>, indices: Vec<u32>) -> Mesh {
    let mut mesh = Mesh {
        positions,
        indices,
        ..Default::default()
    };
    mesh.recompute_normals();
    mesh
}

/// A piece of the garment as the 3D views show it.
struct DressedPiece {
    /// Its piece of the pattern (none for a binding).
    panel: Option<PanelId>,
    mesh: Mesh,
    fabric: Fabric,
    color: Option<String>,
    /// Its cloth's print, if it has one (the mesh then has texture
    /// coordinates on it).
    print: Option<Arc<PrintImage>>,
    /// Its cloth's relief, unless smooth (the mesh then has texture
    /// coordinates on it).
    relief: Option<ClothRelief>,
    /// The images on it.
    overlays: Vec<Overlay>,
}

/// The images on a piece as the renderers lay them over its mesh.
pub fn overlays(images: Vec<r3d_commands::prints::MeshImage>) -> Vec<Overlay> {
    images
        .into_iter()
        .map(|i| Overlay {
            key: i.image.key,
            texture: i.image.texture.clone(),
            map: i.map,
        })
        .collect()
}

/// A bias binding on a piece, in its own cloth.
fn band(project: &r3d_core::Project, looks: &Looks, b: drape::band::Band) -> DressedPiece {
    let (mesh, print, relief) = band_mesh(project, looks, &b);
    let cloth = project.cloth(b.cloth);
    DressedPiece {
        panel: None,
        mesh,
        fabric: cloth.map(|c| c.fabric).unwrap_or_default(),
        color: cloth.and_then(|c| c.color.clone()),
        print,
        relief,
        overlays: Vec::new(),
    }
}

/// The mesh of a binding's band as the renderers draw it, with its
/// cloth's print and relief.
pub fn band_mesh(
    project: &r3d_core::Project,
    looks: &Looks,
    b: &drape::band::Band,
) -> (Mesh, Option<Arc<PrintImage>>, Option<ClothRelief>) {
    let print = looks.prints.get(&b.cloth).cloned();
    let relief = looks.reliefs.get(&b.cloth).cloned();
    let uvs = |frame: Option<r3d_core::UvFrame>| frame.map(|f| b.uvs(&f)).unwrap_or_default();
    let mesh = Mesh {
        positions: b.positions.clone(),
        normals: b.normals.clone(),
        indices: b.indices.clone(),
        uvs: uvs(print
            .as_ref()
            .and_then(|p| project.strip_print_frame(b.cloth, p.aspect))),
        relief_uvs: uvs(relief
            .as_ref()
            .and_then(|r| project.strip_relief_frame(b.cloth, r.image.aspect))),
        ..Default::default()
    };
    (mesh, print, relief)
}

impl DressedPiece {
    fn printed(&self) -> Option<Printed<'_>> {
        self.print.as_ref().map(|p| Printed {
            key: p.key,
            texture: &p.texture,
            openwork: p.openwork,
        })
    }

    fn relief_map(&self) -> Option<ReliefMap<'_>> {
        self.relief.as_ref().map(|r| ReliefMap {
            key: r.image.key,
            texture: &r.image.texture,
            strength: r.strength,
            roughness: r.roughness_factor,
        })
    }

    /// The material of the 3D view, with the print over it.
    fn material(&self) -> Material {
        let material = Material::fabric(self.fabric, self.color.as_deref());
        match &self.print {
            Some(p) => material.printed(p.mean_rgb),
            None => material,
        }
    }

    /// The surface of photos, its colour the print's average.
    fn surface(&self) -> Surface {
        let hex = self.print.as_ref().map(|p| format!("#{:06X}", p.mean_rgb));
        Surface::fabric(self.fabric, hex.as_deref().or(self.color.as_deref()))
    }
}

/// The garments as the 3D views show them.
struct Dressed {
    avatar: Option<Mesh>,
    /// Where the avatar's vertices are at rest.
    rest: Option<Vec<Vec3>>,
    /// How the avatar looks.
    appearance: r3d_render::avatar::Appearance,
    /// Each piece with its garment's fabric, colour and print.
    pieces: Vec<DressedPiece>,
    /// Style lines on the cloth.
    lines: Vec<Mesh>,
    /// Buttons and zippers on the cloth, with their look.
    trims: Vec<(Mesh, Material)>,
    /// `simulated` (the cached drape) or `start`.
    state: &'static str,
    /// The facts of the fit map the pieces are coloured by, if any.
    fit: Option<Value>,
}

impl Dressed {
    /// The avatar as drawn: its parts (none without one).
    fn avatar_parts(&self) -> Vec<r3d_render::avatar::Part> {
        self.avatar
            .as_ref()
            .map(|a| r3d_render::avatar::parts(self.rest.as_deref(), a, self.appearance))
            .unwrap_or_default()
    }

    /// How tall the avatar stands (m); 0 without one.
    fn body_height(&self) -> f32 {
        self.avatar
            .as_ref()
            .map_or(0.0, |a| a.positions.iter().map(|p| p.y).fold(0.0, f32::max))
    }

    /// The latest drape, its pieces coloured by `fit_map` if given.
    fn of(ws: &Workspace, fit_map: Option<FitMap>) -> Result<Self, RenderError> {
        let project = ws.session().project();
        let latest = drape::Latest::load(ws.dir(), project)?;
        let positions = &latest.positions;
        // The avatar as it was at the drape's last frame, if it moved.
        let avatar = latest
            .form
            .as_ref()
            .zip(latest.body.clone())
            .map(|(f, surface)| mesh(surface, f.triangles.iter().flatten().copied().collect()));
        let body = latest
            .body
            .as_deref()
            .zip(latest.form.as_ref().map(|f| &f.triangles[..]));
        let values = fit_map.map(|m| (m, m.values(&latest.drape, positions, body)));
        let looks = Looks::read(project, Some(ws.dir()));
        let at = drape::ClothAt::new(&latest.drape, positions);
        let mut pieces: Vec<DressedPiece> = latest
            .drape
            .pieces
            .iter()
            .filter_map(|p| {
                let cloth = project.cloth_of(p.panel);
                let mut m = mesh(
                    at.positions.get(p.particles.clone())?.to_vec(),
                    p.indices.clone(),
                );
                if let Some((map, v)) = &values {
                    m.colors = v
                        .get(p.particles.clone())?
                        .iter()
                        .map(|x| fitmap::color(map.level(*x)))
                        .collect();
                }
                let print = project
                    .cloth_ref(p.panel)
                    .and_then(|at| looks.prints.get(&at))
                    .cloned();
                let aspect = aspect_of(project, &looks.prints, p);
                let overlays = overlays(looks.images_on(project, p.panel, aspect));
                if print.is_some() || !overlays.is_empty() {
                    m.uvs = piece_uvs(project, &latest.drape, p, aspect);
                }
                let relief = project
                    .cloth_ref(p.panel)
                    .and_then(|at| looks.reliefs.get(&at))
                    .cloned();
                if relief.is_some() {
                    let aspect = reliefs::aspect_of(project, &looks.reliefs, p);
                    m.relief_uvs = reliefs::piece_uvs(project, &latest.drape, p, aspect);
                }
                Some(DressedPiece {
                    panel: Some(p.panel),
                    mesh: m,
                    fabric: cloth.map(|c| c.fabric).unwrap_or_default(),
                    color: cloth.and_then(|c| c.color.clone()),
                    print,
                    relief,
                    overlays,
                })
            })
            .collect();
        let marks = drape::ClothMarks::new(&latest.drape, project);
        // Nothing over a fit map: the bindings would hide the edge's.
        if values.is_none() {
            pieces.extend(
                marks
                    .bands(&at)
                    .into_iter()
                    .map(|b| band(project, &looks, b)),
            );
        }
        let lines = marks
            .internal_lines(&at)
            .iter()
            .map(|l| Mesh::ribbon(l, LINE_WIDTH_M, LINE_LIFT_M))
            .collect();
        let trims = r3d_render::trims::meshes(
            &marks.buttons(&at),
            &marks.zippers(&at),
            &marks.stitches(&at),
        );
        let fit = values.map(|(map, v)| {
            // The tightest value on the garment, and its piece.
            let (loose, tight) = map.range();
            let tightest = v
                .iter()
                .enumerate()
                .max_by(|a, b| map.level(*a.1).total_cmp(&map.level(*b.1)))
                .map(|(i, x)| {
                    let piece = latest
                        .drape
                        .pieces
                        .iter()
                        .find(|p| p.particles.contains(&i))
                        .and_then(|p| project.panel(p.panel))
                        .map(|p| p.name.clone());
                    json!({ "value": (f64::from(*x) * 10.0).round() / 10.0, "piece": piece })
                });
            json!({
                "map": map.name(),
                "unit": map.unit(),
                "loose": loose,
                "tight": tight,
                "tightest": tightest,
                "legend": "bar at the right edge: tight (yellow) at the top, loose (dark) at the bottom",
            })
        });
        Ok(Self {
            avatar,
            rest: latest.form.as_ref().map(|f| f.positions.clone()),
            appearance: r3d_render::avatar::Appearance::of(project),
            pieces,
            lines,
            trims,
            state: latest.state(),
            fit,
        })
    }
}

/// The box around `points`, if there are any.
fn bounds<'a>(mut points: impl Iterator<Item = &'a Vec3>) -> Option<(Vec3, Vec3)> {
    let first = points.next()?;
    Some(points.fold((*first, *first), |(lo, hi), p| (lo.min(*p), hi.max(*p))))
}

/// How far from the body's axis its head's points may be (m): the arms,
/// raised, are farther.
const HEAD_REACH_M: f32 = 0.15;
/// Room above the head, for its hair or a hat (m).
const ABOVE_HEAD_M: f32 = 0.05;

impl Dressed {
    /// A camera from `yaw` on `frame`. The garment without cloth is the
    /// body, and the body of an object (spec 36), which has none, the
    /// cloth.
    fn framed(
        &self,
        project: &r3d_core::Project,
        frame: Frame,
        yaw: f32,
    ) -> Result<OrbitCamera, CommandError> {
        let garment = || match bounds(self.pieces.iter().flat_map(|p| &p.mesh.positions)) {
            Some((lo, hi)) => OrbitCamera::framing(lo, hi, yaw),
            None => OrbitCamera::facing(yaw),
        };
        Ok(match frame {
            Frame::Garment => garment(),
            Frame::Body if self.avatar.is_none() => garment(),
            Frame::Body => OrbitCamera::facing(yaw).for_height(self.body_height()),
            Frame::Head => {
                let (lo, hi) = self
                    .head()
                    .ok_or_else(|| CommandError::invalid("frame", Invalid::NoBody))?;
                OrbitCamera::framing(lo, hi, yaw)
            }
            Frame::Piece(id) => {
                project
                    .panel(id)
                    .ok_or_else(|| CommandError::not_found(id))?;
                let piece = self.pieces.iter().filter(|p| p.panel == Some(id));
                let (lo, hi) = bounds(piece.flat_map(|p| &p.mesh.positions))
                    .ok_or_else(|| CommandError::invalid("frame", Invalid::NotInDrape))?;
                OrbitCamera::framing(lo, hi, yaw)
            }
        })
    }

    /// The box around the avatar's head and what it wears.
    fn head(&self) -> Option<(Vec3, Vec3)> {
        let near = self
            .avatar
            .iter()
            .flat_map(|a| &a.positions)
            .filter(|p| p.x.hypot(p.z) < HEAD_REACH_M);
        let top = near.clone().map(|p| p.y).reduce(f32::max)?;
        // A child's head is larger for its height.
        let tall = 0.155 + 0.05 * top;
        let (lo, hi) = bounds(near.filter(|p| p.y > top - tall))?;
        Some((lo, hi + Vec3::Y * ABOVE_HEAD_M))
    }
}

/// The 3D view of the garment (as `render_3d` draws it) through `camera`.
fn garment_png(
    gpu: &Gpu,
    dressed: &Dressed,
    camera: &OrbitCamera,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, RenderError> {
    let theme = Theme::LIGHT;
    let avatar = dressed.avatar_parts();
    let mut draws: Vec<Draw<'_>> = Vec::with_capacity(dressed.pieces.len() + avatar.len());
    draws.extend(avatar.iter().map(|part| part.draw(&theme)));
    draws.extend(dressed.pieces.iter().map(|p| {
        match p.mesh.colors.is_empty() {
            true => Draw {
                mesh: &p.mesh,
                material: p.material(),
                print: p.printed(),
                relief: p.relief_map(),
                overlays: &p.overlays,
            },
            // A fit map: its colours, nothing over them.
            false => Draw {
                mesh: &p.mesh,
                material: Material {
                    sheen_amount: 0.0,
                    ..Material::fabric(p.fabric, p.color.as_deref())
                },
                print: None,
                relief: None,
                overlays: &[],
            },
        }
    }));
    draws.extend(dressed.lines.iter().map(|mesh| Draw {
        mesh,
        material: Material::matte(theme.panel_line, theme.panel_line, 0.0),
        print: None,
        relief: None,
        overlays: &[],
    }));
    draws.extend(dressed.trims.iter().map(|(mesh, material)| Draw {
        mesh,
        material: *material,
        print: None,
        relief: None,
        overlays: &[],
    }));
    let mut renderer = ViewRenderer3d::new(gpu, PNG_FORMAT);
    renderer.floor = r3d_render::avatar::floor(&avatar);
    let mut pixels = render_pixels(gpu, width, height, |view| {
        let target = Target {
            view,
            width,
            height,
        };
        renderer.render(gpu, target, camera, &draws, &theme);
    })
    .map_err(gpu_failure)?;
    if dressed.fit.is_some() {
        fitmap::paint_legend(&mut pixels, width, height);
    }
    encode_png(width, height, &pixels).map_err(gpu_failure)
}

/// Which pictures of the garment open a tech pack.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TechPackViews {
    /// The 3D view, front and back (fast).
    #[default]
    View3d,
    /// Quick photos, front and back (seconds to a minute).
    Photo,
    /// None.
    None,
}

impl TechPackViews {
    pub const NAMES: [&'static str; 3] = ["3d", "photo", "none"];

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "3d" => Some(Self::View3d),
            "photo" => Some(Self::Photo),
            "none" => Some(Self::None),
            _ => None,
        }
    }
}

/// Size of each tech pack picture (pixels, portrait).
const TECHPACK_VIEW: (u32, u32) = (900, 1200);

/// The front and back pictures of the garment for a tech pack, captioned
/// with `request`'s labels: the cached drape if it is up to date,
/// otherwise where the simulation starts.
pub fn techpack_views(
    gpu: &Gpu,
    ws: &Workspace,
    views: TechPackViews,
    request: &ExportTechPack,
    progress: &Progress,
) -> Result<Vec<Image>, RenderError> {
    let (w, h) = TECHPACK_VIEW;
    let sides = [
        (CameraAngle::Front, request.label("front")),
        (CameraAngle::Back, request.label("back")),
    ];
    let pngs: Vec<(Vec<u8>, &str)> = match views {
        TechPackViews::None => Vec::new(),
        TechPackViews::View3d => {
            let dressed = Dressed::of(ws, None)?;
            let project = ws.session().project();
            sides
                .iter()
                .map(|(angle, caption)| {
                    let camera = dressed.framed(project, Frame::Garment, angle.yaw())?;
                    Ok((garment_png(gpu, &dressed, &camera, w, h)?, *caption))
                })
                .collect::<Result<_, RenderError>>()?
        }
        TechPackViews::Photo => sides
            .iter()
            .map(|(angle, caption)| {
                let options = PhotoOptions {
                    settings: Settings::new(Quality::Quick, Lighting::Studio),
                    view: ViewFrom {
                        side: Some(*angle),
                        ..ViewFrom::default()
                    },
                    scene: None,
                    environment: None,
                };
                let (png, _) = render(gpu, ws, View::Photo(options), w, h, progress)?;
                Ok((png, *caption))
            })
            .collect::<Result<_, RenderError>>()?,
    };
    pngs.into_iter()
        .map(|(png, caption)| Image::from_png(&png, caption).map_err(gpu_failure))
        .collect()
}

/// A photo's rays per pixel between two reports of its progress.
const PHOTO_BATCH: u32 = 8;

/// Render a photo as PNG bytes, reporting its samples to `progress` and
/// stopping when it asks.
fn photo_png(
    gpu: &Gpu,
    scene: &PhotoScene,
    camera: &OrbitCamera,
    settings: Settings,
    (width, height): (u32, u32),
    progress: &Progress,
) -> Result<Vec<u8>, RenderError> {
    let mut photo =
        PhotoRenderer::new(gpu, scene, camera, settings, width, height).map_err(|e| match e {
            r3d_render::RenderError::TooLarge { .. } => {
                let most = r3d_render::photo::MAX_PIXELS;
                CommandError::invalid("pixels", Invalid::Range(1.0, most as f64)).into()
            }
            other => gpu_failure(other),
        })?;
    while !photo.is_done() {
        progress.check()?;
        if let Some(work) = photo.sample(gpu, PHOTO_BATCH) {
            gpu.wait(work).map_err(gpu_failure)?;
        }
        progress.report(&Status {
            task: "photo.samples",
            done: photo.samples_done(),
            total: settings.samples,
            item: String::new(),
        });
    }
    photo.resolve(gpu);
    photo.png(gpu).map_err(gpu_failure)
}

/// Make the video of a turn of `seconds`, reporting its pictures to
/// `progress` and stopping when it asks.
fn turntable_mp4(
    gpu: &Gpu,
    scene: PhotoScene,
    camera: OrbitCamera,
    settings: Settings,
    size: (u32, u32),
    seconds: u32,
    progress: &Progress,
) -> Result<Vec<u8>, RenderError> {
    let mut turn = Turntable::new(gpu, scene, camera, settings, size, seconds)?;
    while !turn.is_done() {
        progress.check()?;
        let photo = turn.photo();
        if !photo.is_done() {
            if let Some(work) = photo.sample(gpu, PHOTO_BATCH) {
                gpu.wait(work).map_err(gpu_failure)?;
            }
            continue;
        }
        turn.keep(gpu)?;
        let (done, total) = turn.progress();
        progress.report(&Status {
            task: "turntable.frames",
            done,
            total,
            item: String::new(),
        });
    }
    turn.finish()
}

/// Render `view` as PNG bytes of `width × height` (MP4 bytes for a turn),
/// plus facts about what was drawn. A photo or a turn reports to `progress` and stops when it asks.
pub fn render(
    gpu: &Gpu,
    ws: &Workspace,
    view: View,
    width: u32,
    height: u32,
    progress: &Progress,
) -> Result<(Vec<u8>, Value), RenderError> {
    if !SIZE_RANGE.contains(&width) || !SIZE_RANGE.contains(&height) {
        let (lo, hi) = (*SIZE_RANGE.start(), *SIZE_RANGE.end());
        let range = Invalid::Range(lo.into(), hi.into());
        return Err(CommandError::invalid("size", range).into());
    }
    let theme = Theme::LIGHT;
    match view {
        View::Board => {
            let project = ws.session().project();
            let looks = Looks::read(project, Some(ws.dir()));
            let prints = looks
                .prints
                .iter()
                .map(|(cloth, p)| r3d_render::board::BoardPrint {
                    cloth: *cloth,
                    key: p.key,
                    texture: p.texture.clone(),
                    aspect: p.aspect,
                    openwork: p.openwork,
                })
                .collect();
            let scene = BoardScene::from_project(project, &[])
                .with_sizes(project)
                .with_prints(project, prints)
                .with_images(project, |id| {
                    let i = looks.images.get(&id)?;
                    Some((i.key, i.texture.clone(), i.aspect))
                });
            let board_view = BoardView::fit(scene.bounds(), width, height);
            let mut renderer = BoardRenderer::new(gpu, PNG_FORMAT);
            let png = render_png(gpu, width, height, |view| {
                let target = Target {
                    view,
                    width,
                    height,
                };
                renderer.render(gpu, target, &scene, &board_view, &theme);
            })
            .map_err(gpu_failure)?;
            Ok((
                png,
                json!({ "view": "board", "panels": scene.panels.len() }),
            ))
        }
        View::Garment { fit_map, camera } => {
            let dressed = Dressed::of(ws, fit_map)?;
            let camera = camera.camera(ws.session().project(), &dressed, None, Frame::Body)?;
            let png = garment_png(gpu, &dressed, &camera, width, height)?;
            let mut facts = json!({ "view": "3d", "drape": dressed.state, "pieces": dressed.pieces.len(), "avatar": dressed.avatar.is_some(), "photo_camera": camera.to_photo() });
            if let Some(fit) = &dressed.fit {
                facts["fit_map"] = fit.clone();
            }
            Ok((png, facts))
        }
        View::Photo(options) => photo(gpu, ws, &options, None, (width, height), progress),
        View::Turntable { photo: p, seconds } => {
            photo(gpu, ws, &p, Some(seconds), (width, height), progress)
        }
    }
}

/// The photo `options` ask for, or the video of a `turn` of so many
/// seconds from there on.
fn photo(
    gpu: &Gpu,
    ws: &Workspace,
    options: &PhotoOptions,
    turn: Option<u32>,
    size: (u32, u32),
    progress: &Progress,
) -> Result<(Vec<u8>, Value), RenderError> {
    let start = std::time::Instant::now();
    let dressed = Dressed::of(ws, None)?;
    let cloth: Vec<Cloth<'_>> = dressed
        .pieces
        .iter()
        .map(|p| Cloth {
            mesh: &p.mesh,
            surface: p.surface(),
            print: p.printed(),
            relief: p.relief_map(),
            overlays: &p.overlays,
        })
        .collect();
    let extras: Vec<(&Mesh, Surface)> = dressed
        .trims
        .iter()
        .map(|(mesh, material)| (mesh, Surface::plain(material.base)))
        .collect();
    let avatar = dressed.avatar_parts();
    let mut scene = PhotoScene::new(&cloth, &extras, &avatar);
    if let Some(name) = &options.environment {
        scene = scene.with_environment(environment(ws, name)?);
    }
    let camera = options.view.camera(
        ws.session().project(),
        &dressed,
        options.scene,
        Frame::Garment,
    )?;
    let s = options.settings;
    let bytes = match turn {
        None => photo_png(gpu, &scene, &camera, s, size, progress)?,
        Some(seconds) => turntable_mp4(gpu, scene, camera, s, size, seconds, progress)?,
    };
    let mut facts = json!({
        "view": if turn.is_some() { "turntable" } else { "photo" },
        "drape": dressed.state,
        "pieces": dressed.pieces.len(),
        "avatar": dressed.avatar.is_some(),
        "samples": s.samples,
        "bounces": s.bounces,
        "denoised": s.denoise,
        "seconds": (start.elapsed().as_secs_f64() * 10.0).round() / 10.0,
    });
    match &options.environment {
        Some(name) => facts["environment"] = json!(name),
        None => facts["lighting"] = json!(s.lighting.name()),
    }
    facts["size"] = json!([size.0, size.1]);
    facts["turn_deg"] = json!(s.turn_deg);
    facts["brightness"] = json!(s.brightness);
    if options.environment.is_some() {
        facts["place_size_m"] = json!(s.place_size_m);
    }
    let v = options.view;
    facts["camera"] = match options.scene {
        Some(_) if v.side.is_none() && v.frame.is_none() => json!("scene"),
        _ => json!(v.side.unwrap_or_default().name()),
    };
    facts["photo_camera"] = json!(camera.to_photo());
    if let Some(seconds) = turn {
        facts["length_s"] = json!(seconds);
        facts["fps"] = json!(turntable::FPS);
    }
    Ok((bytes, facts))
}
