#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code
//! Path-traced photos. Set `R3D_RENDER_OUT` to a folder to keep the PNGs
//! for visual review. Skipped on machines without any GPU adapter.

use r3d_avatar::fit::{fit, fitted_positions};
use r3d_avatar::model::BodyModel;
use r3d_commands::{Session, drape};
use r3d_core::{Fabric, Project, Texture};
use r3d_render::photo::{
    self, Cloth, Environment, Lighting, PhotoRenderer, PhotoScene, Quality, Settings, Surface,
};
use r3d_render::{Gpu, Mesh, OrbitCamera, Printed, ReliefMap, RenderError};

/// One device for every test, as the app shares one: thirteen devices
/// created at once sometimes hung the whole run on a Windows driver.
fn gpu() -> Option<Gpu> {
    static GPU: std::sync::OnceLock<Option<Gpu>> = std::sync::OnceLock::new();
    GPU.get_or_init(|| Gpu::headless().ok()).clone()
}

fn keep(name: &str, bytes: &[u8]) {
    if let Some(dir) = std::env::var_os("R3D_RENDER_OUT") {
        std::fs::write(std::path::Path::new(&dir).join(name), bytes).unwrap();
    }
}

/// RGBA pixels of a PNG.
fn pixels(png_bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    let decoder = png::Decoder::new(std::io::Cursor::new(png_bytes));
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    buf.truncate(info.buffer_size());
    (info.width, info.height, buf)
}

fn mean_luma(px: &[u8]) -> f64 {
    let sum: f64 = px
        .chunks(4)
        .map(|p| 0.2126 * f64::from(p[0]) + 0.7152 * f64::from(p[1]) + 0.0722 * f64::from(p[2]))
        .sum();
    sum / (px.len() / 4) as f64
}

/// Mean absolute difference between horizontal neighbours (noise).
fn roughness(w: u32, px: &[u8]) -> f64 {
    let mut sum = 0.0;
    let mut n = 0;
    for row in px.chunks(w as usize * 4) {
        for pair in row.chunks(4).collect::<Vec<_>>().windows(2) {
            sum += (f64::from(pair[0][1]) - f64::from(pair[1][1])).abs();
            n += 1;
        }
    }
    sum / f64::from(n)
}

/// The avatar in an A-line skirt where the simulation starts it.
fn skirt_scene(fabric: Fabric) -> PhotoScene {
    skirt_scene_printed(fabric, None)
}

/// The same, the skirt in `print` (2 cm repeats) if given.
fn skirt_scene_printed(fabric: Fabric, print: Option<&Texture>) -> PhotoScene {
    skirt_scene_with(fabric, print, None)
}

/// The same, with the fabric's `relief` map if given.
fn skirt_scene_with(
    fabric: Fabric,
    print: Option<&Texture>,
    relief: Option<&Texture>,
) -> PhotoScene {
    skirt_scene_in(Surface::fabric(fabric, None), fabric, print, relief)
}

/// The plain skirt with a surface of one's own.
fn skirt_scene_of(surface: Surface) -> PhotoScene {
    skirt_scene_in(surface, Fabric::Cotton, None, None)
}

fn skirt_scene_in(
    surface: Surface,
    fabric: Fabric,
    print: Option<&Texture>,
    relief: Option<&Texture>,
) -> PhotoScene {
    let model = BodyModel::builtin().unwrap();
    let body = r3d_avatar::presets::builtin()[2].body; // Women M
    let fitted = fit(&model, &body);
    let mut avatar = Mesh {
        positions: fitted_positions(&model, &fitted),
        indices: model.triangles().iter().flatten().copied().collect(),
        ..Default::default()
    };
    avatar.recompute_normals();
    let mut session = Session::new(Project::new("t"));
    let step = serde_json::json!({"type": "template.apply", "template": "a_line_skirt"});
    session
        .run_step(&r3d_commands::Step::from_value(step).unwrap())
        .unwrap();
    let form = drape::Form::new(avatar.positions.clone(), model.triangles().to_vec());
    if print.is_some() {
        let step = serde_json::json!({"type": "garment.set_print",
            "print": {"builtin": "stripes"}, "width_mm": 20});
        session
            .run_step(&r3d_commands::Step::from_value(step).unwrap())
            .unwrap();
    }
    let built = drape::build(session.project(), Some(&form), 25.0).unwrap();
    let pieces: Vec<Mesh> = built
        .pieces
        .iter()
        .map(|p| {
            let mut m = Mesh {
                positions: built.scene.particles[p.particles.clone()]
                    .iter()
                    .map(|q| q.position)
                    .collect(),
                indices: p.indices.clone(),
                uvs: r3d_commands::prints::piece_uvs(session.project(), &built, p, 1.0),
                relief_uvs: r3d_commands::reliefs::piece_uvs(session.project(), &built, p, 1.0),
                ..Default::default()
            };
            m.recompute_normals();
            m
        })
        .collect();
    let cloth: Vec<Cloth<'_>> = pieces
        .iter()
        .map(|mesh| Cloth {
            mesh,
            surface,
            print: print.map(|texture| Printed {
                key: 1,
                texture,
                openwork: false,
            }),
            relief: relief.map(|texture| ReliefMap {
                key: 2,
                texture,
                strength: 1.0,
                roughness: fabric.look().roughness,
            }),
            overlays: &[],
        })
        .collect();
    PhotoScene::new(
        &cloth,
        &[],
        &r3d_render::avatar::parts(None, &avatar, Default::default()),
    )
}

#[test]
fn a_photo_of_the_garment_in_each_lighting() {
    let Some(gpu) = gpu() else { return };
    let scene = skirt_scene(Fabric::Denim);
    assert!(scene.triangle_count() > 10_000);
    let camera = OrbitCamera::default();
    for lighting in Lighting::ALL {
        let settings = Settings::new(Quality::Quick, lighting);
        let png = photo::render_png(&gpu, &scene, &camera, settings, 240, 180).unwrap();
        let (w, h, px) = pixels(&png);
        assert_eq!((w, h), (240, 180));
        let luma = mean_luma(&px);
        assert!(luma > 3.0 && luma < 250.0, "{lighting:?}: {luma}");
        keep(&format!("photo-{}.png", lighting.name()), &png);
    }
}

#[test]
fn a_striped_skirt_shows_its_stripes() {
    let Some(gpu) = gpu() else { return };
    let stripes = r3d_core::print::builtin(r3d_core::BuiltinPrint::Stripes, 0x1F3A70);
    let camera = OrbitCamera::facing(0.0);
    let settings = Settings::new(Quality::Quick, Lighting::Studio);
    let shoot = |print| {
        let scene = skirt_scene_printed(Fabric::Cotton, print);
        let png = photo::render_png(&gpu, &scene, &camera, settings, 320, 240).unwrap();
        keep(
            if print.is_some() {
                "photo-stripes.png"
            } else {
                "photo-plain.png"
            },
            &png,
        );
        pixels(&png)
    };
    let (w, _, plain) = shoot(None);
    let (_, _, striped) = shoot(Some(&stripes));
    // Blue and off-white stripes side by side: far more change across a row.
    assert!(
        roughness(w, &striped) > 2.0 * roughness(w, &plain),
        "{} vs {}",
        roughness(w, &striped),
        roughness(w, &plain)
    );
}

#[test]
fn the_same_photo_twice_is_the_same() {
    let Some(gpu) = gpu() else { return };
    let scene = skirt_scene(Fabric::Silk);
    let camera = OrbitCamera::facing(0.3);
    let settings = Settings {
        samples: 4,
        ..Settings::new(Quality::Quick, Lighting::Studio)
    };
    let a = photo::render_png(&gpu, &scene, &camera, settings, 96, 72).unwrap();
    let b = photo::render_png(&gpu, &scene, &camera, settings, 96, 72).unwrap();
    assert_eq!(a, b);
}

#[test]
fn more_samples_and_the_denoiser_make_a_smoother_image_of_the_same_brightness() {
    let Some(gpu) = gpu() else { return };
    let scene = skirt_scene(Fabric::Cotton);
    let camera = OrbitCamera::default();
    let base = Settings::new(Quality::Quick, Lighting::Studio);
    let render = |samples, denoise| {
        let settings = Settings {
            samples,
            denoise,
            ..base
        };
        let png = photo::render_png(&gpu, &scene, &camera, settings, 160, 120).unwrap();
        pixels(&png)
    };
    let (w, _, few) = render(2, false);
    let (_, _, many) = render(32, false);
    let (_, _, filtered) = render(2, true);
    keep_rgba("photo-2spp.png", w, &few);
    keep_rgba("photo-2spp-denoised.png", w, &filtered);
    // Same light on average (within the noise of 2 samples).
    let (lf, lm) = (mean_luma(&few), mean_luma(&many));
    assert!((lf - lm).abs() < 0.05 * lm, "{lf} vs {lm}");
    assert!(roughness(w, &many) < roughness(w, &few));
    assert!(roughness(w, &filtered) < roughness(w, &few) * 0.6);
}

fn keep_rgba(name: &str, w: u32, px: &[u8]) {
    let h = (px.len() / 4) as u32 / w;
    keep(name, &r3d_render::offscreen::encode_png(w, h, px).unwrap());
}

#[test]
fn progressive_rendering_counts_its_samples() {
    let Some(gpu) = gpu() else { return };
    let scene = PhotoScene::default();
    let settings = Settings {
        samples: 5,
        ..Settings::new(Quality::Quick, Lighting::Soft)
    };
    let mut photo =
        PhotoRenderer::new(&gpu, &scene, &OrbitCamera::default(), settings, 32, 24).unwrap();
    assert_eq!(photo.samples_done(), 0);
    photo.sample(&gpu, 3);
    assert_eq!(photo.samples_done(), 3);
    assert!(!photo.is_done());
    photo.sample(&gpu, 10);
    assert!(photo.is_done() && photo.samples_done() == 5);
    photo.resolve(&gpu);
    let (w, h, _) = pixels(&photo.png(&gpu).unwrap());
    assert_eq!((w, h), (32, 24));
}

/// A built-in environment from the application's set.
fn builtin_environment(name: &str) -> Environment {
    let (_, bytes) = r3d_commands::environments::BUILTIN
        .iter()
        .find(|(n, _)| *n == name)
        .unwrap();
    let hdr = r3d_io::hdr::decode(bytes).unwrap();
    Environment::new(hdr.width, hdr.height, |i| {
        r3d_io::hdr::texel_rgb(hdr.rgbe[i])
    })
    .unwrap()
}

#[test]
fn a_photo_in_each_built_in_environment() {
    let Some(gpu) = gpu() else { return };
    let camera = OrbitCamera::default();
    let settings = Settings::new(Quality::Quick, Lighting::Studio);
    for name in r3d_commands::environments::builtin_names() {
        let scene = skirt_scene(Fabric::Denim).with_environment(builtin_environment(name));
        let png = photo::render_png(&gpu, &scene, &camera, settings, 160, 120).unwrap();
        let luma = mean_luma(&pixels(&png).2);
        assert!(luma > 3.0 && luma < 250.0, "{name}: {luma}");
        keep(&format!("photo-env-{name}.png"), &png);
    }
}

#[test]
fn environment_photos_are_deterministic_and_turn_by_whole_turns() {
    let Some(gpu) = gpu() else { return };
    let camera = OrbitCamera::facing(0.3);
    let settings = Settings {
        samples: 4,
        ..Settings::new(Quality::Quick, Lighting::Studio)
    };
    let scene = skirt_scene(Fabric::Silk).with_environment(builtin_environment("ferndale"));
    let shoot = |turn_deg| {
        let settings = Settings {
            turn_deg,
            ..settings
        };
        photo::render_png(&gpu, &scene, &camera, settings, 96, 72).unwrap()
    };
    let a = shoot(30.0);
    assert_eq!(a, shoot(30.0));
    // A whole turn more: the same picture, up to rounding.
    let (_, _, pa) = pixels(&a);
    let (_, _, pb) = pixels(&shoot(390.0));
    let diff: f64 = pa
        .iter()
        .zip(&pb)
        .map(|(x, y)| (f64::from(*x) - f64::from(*y)).abs())
        .sum::<f64>()
        / pa.len() as f64;
    assert!(diff < 1.0, "{diff}");
    // A half turn: another picture.
    let (_, _, pc) = pixels(&shoot(210.0));
    assert_ne!(pa, pc);
}

/// A photo of `scene` refined to the end, as PNG bytes.
fn finish(gpu: &Gpu, photo: &mut PhotoRenderer) -> Vec<u8> {
    while !photo.is_done() {
        photo.sample(gpu, 4);
    }
    photo.resolve(gpu);
    photo.png(gpu).unwrap()
}

#[test]
fn aiming_again_gives_the_photo_taken_from_there() {
    let Some(gpu) = gpu() else { return };
    let settings = Settings {
        samples: 4,
        ..Settings::new(Quality::Quick, Lighting::Studio)
    };
    let from = OrbitCamera::facing(0.3);
    let mut to = OrbitCamera::facing(1.2);
    to.fov_y = 20f32.to_radians();
    let turned = Settings {
        turn_deg: 40.0,
        brightness: 1.5,
        place_size_m: 12.0,
        ..settings
    };
    for scene in [
        skirt_scene(Fabric::Cotton),
        skirt_scene(Fabric::Cotton).with_environment(builtin_environment("pav")),
    ] {
        let direct = photo::render_png(&gpu, &scene, &to, turned, 96, 72).unwrap();
        let mut photo = PhotoRenderer::new(&gpu, &scene, &from, settings, 64, 64).unwrap();
        finish(&gpu, &mut photo);
        assert!(photo.aim(&to, 40.0, 1.5, 12.0));
        photo.resize(&gpu, 96, 72).unwrap();
        assert_eq!(photo.samples_done(), 0);
        assert_eq!(finish(&gpu, &mut photo), direct);
    }
}

#[test]
fn the_place_size_moves_the_walls() {
    let Some(gpu) = gpu() else { return };
    let settings = Settings {
        samples: 2,
        ..Settings::new(Quality::Quick, Lighting::Studio)
    };
    let scene = skirt_scene(Fabric::Cotton).with_environment(builtin_environment("pav"));
    let camera = OrbitCamera::facing(0.3);
    let shoot = |place_size_m| {
        let s = Settings {
            place_size_m,
            ..settings
        };
        photo::render_png(&gpu, &scene, &camera, s, 96, 72).unwrap()
    };
    let room = shoot(6.0);
    assert_eq!(room, shoot(6.0));
    assert_ne!(room, shoot(40.0));
}

#[test]
fn the_camera_stays_inside_the_studio() {
    let Some(gpu) = gpu() else { return };
    let settings = Settings::new(Quality::Quick, Lighting::Studio);
    let near = OrbitCamera::default();
    let far = OrbitCamera {
        distance: 15.0,
        ..near
    };
    let mut photo =
        PhotoRenderer::new(&gpu, &skirt_scene(Fabric::Cotton), &near, settings, 32, 32).unwrap();
    assert!(!photo.aim(&far, 0.0, 1.0, 6.0));
    // Under an environment there is no backdrop to leave.
    let scene = skirt_scene(Fabric::Cotton).with_environment(builtin_environment("pav"));
    let mut photo = PhotoRenderer::new(&gpu, &scene, &near, settings, 32, 32).unwrap();
    assert!(photo.aim(&far, 0.0, 1.0, 6.0));
}

#[test]
fn the_floor_catches_shadows_and_shows_the_environment() {
    let Some(gpu) = gpu() else { return };
    // A 2 m square plate 30 cm above the floor, under an even orange sky.
    let plate = Mesh {
        positions: [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(x, z)| glam::Vec3::new(x, 0.3, z))
            .to_vec(),
        indices: vec![0, 2, 1, 0, 3, 2],
        ..Default::default()
    };
    let surface = Surface::fabric(Fabric::Cotton, Some("#808080"));
    let colour = [1.0, 0.5, 0.25];
    let env = Environment::new(64, 32, |_| colour).unwrap();
    let scene = PhotoScene::new(&[], &[(&plate, surface)], &[]).with_environment(env);
    // From the side, low: the floor under the plate shows below it.
    let camera = OrbitCamera {
        target: glam::Vec3::new(0.0, 0.15, 0.0),
        yaw: 0.0,
        pitch: 0.0,
        distance: 3.0,
        fov_y: 35f32.to_radians(),
        ..OrbitCamera::default()
    };
    let settings = Settings {
        samples: 64,
        ..Settings::new(Quality::Quick, Lighting::Studio)
    };
    let (w, h) = (160, 160);
    let png = photo::render_png(&gpu, &scene, &camera, settings, w, h).unwrap();
    keep("photo-env-floor.png", &png);
    let (_, _, px) = pixels(&png);
    let at = |p: glam::Vec3| {
        let (xy, _) = camera.project(p, w, h).unwrap();
        let i = (xy.y as usize * w as usize + xy.x as usize) * 4;
        [px[i], px[i + 1], px[i + 2]].map(f64::from)
    };
    let luma = |c: [f64; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let under = at(glam::Vec3::new(0.0, 0.0, 0.0));
    let open = at(glam::Vec3::new(0.0, 0.0, 2.0));
    let sky = at(glam::Vec3::new(0.0, 1.2, 0.0));
    assert!(luma(under) < 0.5 * luma(open), "{under:?} vs {open:?}");
    // In the open the floor is the sky's colour (it shows the
    // environment, lit as it is).
    for k in 0..3 {
        assert!(
            (open[k] - sky[k]).abs() < 0.15 * sky[0],
            "{open:?} vs {sky:?}"
        );
    }
    assert!(sky[0] > sky[1] && sky[1] > sky[2], "{sky:?}");
}

/// White hair under an even white sky gives back no more light than it
/// gets, and most of it, face on and at a slant, along the strands and
/// across them.
#[test]
fn hair_adds_no_light() {
    let Some(gpu) = gpu() else { return };
    let mut card = Mesh {
        positions: [(-0.3, 1.2), (0.3, 1.2), (0.3, 1.8), (-0.3, 1.8)]
            .map(|(x, y)| glam::Vec3::new(x, y, 0.0))
            .to_vec(),
        indices: vec![0, 1, 2, 0, 2, 3],
        uvs: vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
        ..Default::default()
    };
    card.recompute_normals();
    let white = Texture {
        width: 1,
        height: 1,
        rgba: vec![255; 4],
    };
    let cloth = Cloth {
        mesh: &card,
        surface: Surface {
            specular: 1.0,
            cutout: true,
            ..Surface::plain([1.0; 4])
        },
        print: Some(Printed {
            key: 1,
            texture: &white,
            openwork: false,
        }),
        relief: None,
        overlays: &[],
    };
    let env = Environment::new(64, 32, |_| [1.0; 3]).unwrap();
    let scene = PhotoScene::new(&[cloth], &[], &[]).with_environment(env);
    let settings = Settings {
        samples: 256,
        denoise: false,
        ..Settings::new(Quality::Quick, Lighting::Studio)
    };
    for (yaw, pitch) in [(0.0, 0.0), (1.2, 0.0), (0.0, 1.2), (0.9, 0.7)] {
        let camera = OrbitCamera {
            target: glam::Vec3::new(0.0, 1.5, 0.0),
            pitch,
            distance: 1.5,
            ..OrbitCamera::facing(yaw)
        };
        let (w, h) = (120, 120);
        let png = photo::render_png(&gpu, &scene, &camera, settings, w, h).unwrap();
        let (_, _, px) = pixels(&png);
        // Mean over a few pixels around the middle, and in a corner.
        let mean = |x0: usize, y0: usize| {
            let at = |i: usize| f64::from(px[((y0 + i / 8) * w as usize + x0 + i % 8) * 4 + 1]);
            (0..64).map(at).sum::<f64>() / 64.0
        };
        let (hair, sky) = (mean(56, 56), mean(2, 2));
        assert!(
            hair <= sky + 1.0 && hair > 0.7 * sky,
            "{yaw} {pitch}: {hair} under {sky}"
        );
    }
}

#[test]
fn oversized_photos_are_refused() {
    let Some(gpu) = gpu() else { return };
    let settings = Settings::new(Quality::Quick, Lighting::Studio);
    let scene = PhotoScene::default();
    for (w, h) in [(0, 10), (4097, 10), (4096, 4096)] {
        let r = PhotoRenderer::new(&gpu, &scene, &OrbitCamera::default(), settings, w, h);
        assert!(matches!(r, Err(RenderError::TooLarge { .. })), "{w}x{h}");
    }
    assert!(
        PhotoRenderer::new(&gpu, &scene, &OrbitCamera::default(), settings, 3840, 2160).is_ok()
    );
}

#[test]
fn a_close_up_shows_the_denim_weave() {
    let Some(gpu) = gpu() else { return };
    let twill = r3d_core::relief::weave(r3d_core::Weave::Twill);
    // A few centimetres of the skirt's front, at the hips.
    let camera = OrbitCamera {
        target: glam::Vec3::new(0.0, 0.85, 0.0),
        distance: 0.3,
        ..OrbitCamera::facing(0.0)
    };
    let settings = Settings::new(Quality::Quick, Lighting::Studio);
    let shoot = |relief: Option<&Texture>, name: &str| {
        let scene = skirt_scene_with(Fabric::Denim, None, relief);
        let png = photo::render_png(&gpu, &scene, &camera, settings, 320, 240).unwrap();
        keep(name, &png);
        pixels(&png)
    };
    let (w, _, smooth) = shoot(None, "photo-denim-smooth.png");
    let (_, _, woven) = shoot(Some(&twill), "photo-denim-twill.png");
    // The ribs shade the cloth pixel to pixel; the brightness stays.
    assert!(
        roughness(w, &woven) > 1.5 * roughness(w, &smooth),
        "{} vs {}",
        roughness(w, &woven),
        roughness(w, &smooth)
    );
    let (a, b) = (mean_luma(&woven), mean_luma(&smooth));
    assert!((a - b).abs() < 0.25 * b, "{a} vs {b}");
}

#[test]
fn a_photo_sees_through_tulle() {
    let Some(gpu) = gpu() else { return };
    // The skirt's front, over the hips: skin behind it, or the cloth.
    let camera = OrbitCamera {
        target: glam::Vec3::new(0.0, 0.85, 0.0),
        distance: 0.3,
        ..OrbitCamera::facing(0.0)
    };
    let settings = Settings {
        samples: 32,
        ..Settings::new(Quality::Quick, Lighting::Studio)
    };
    let shoot = |fabric: Fabric, openness: Option<f32>, name: &str| {
        let mut scene_fabric = Surface::fabric(fabric, Some("#101010"));
        if let Some(o) = openness {
            scene_fabric.openness = o;
        }
        let scene = skirt_scene_of(scene_fabric);
        let png = photo::render_png(&gpu, &scene, &camera, settings, 160, 120).unwrap();
        keep(name, &png);
        mean_luma(&pixels(&png).2)
    };
    // Black cloth over a light dress form: the more open, the lighter.
    let closed = shoot(Fabric::Tulle, Some(0.0), "photo-tulle-closed.png");
    let organza = shoot(Fabric::Organza, None, "photo-organza.png");
    let tulle = shoot(Fabric::Tulle, None, "photo-tulle.png");
    assert!(
        closed + 10.0 < organza && organza + 10.0 < tulle,
        "{closed} {organza} {tulle}"
    );
}

#[test]
fn a_photo_shows_an_image_on_the_outside_only() {
    let Some(gpu) = gpu() else { return };
    // A sheet of tulle around x and y, facing +z, and an image over its
    // middle half: red above, transparent below.
    let mut sheet = Mesh {
        positions: vec![
            [-0.5, 0.3, 0.0].into(),
            [0.5, 0.3, 0.0].into(),
            [0.5, 1.3, 0.0].into(),
            [-0.5, 1.3, 0.0].into(),
        ],
        indices: vec![0, 1, 2, 0, 2, 3],
        uvs: vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
        ..Default::default()
    };
    sheet.recompute_normals();
    let rgba = [[220u8, 10, 10, 255], [220, 10, 10, 0]]
        .into_iter()
        .flat_map(|c| c.repeat(8 * 4))
        .collect();
    let overlays = [r3d_render::Overlay {
        key: 1,
        texture: std::sync::Arc::new(Texture {
            width: 8,
            height: 8,
            rgba,
        }),
        map: [[2.0, 0.0, -0.5], [0.0, 2.0, -0.5]],
    }];
    let settings = Settings::new(Quality::Quick, Lighting::Studio);
    let shoot = |fabric, yaw: f32, name: &str| {
        let scene = PhotoScene::new(
            &[Cloth {
                mesh: &sheet,
                surface: Surface::fabric(fabric, Some("#E8E8E8")),
                print: None,
                relief: None,
                overlays: &overlays,
            }],
            &[],
            &[],
        );
        let camera = OrbitCamera {
            target: [0.0, 0.8, 0.0].into(),
            ..OrbitCamera::facing(yaw)
        };
        let png = photo::render_png(&gpu, &scene, &camera, settings, 200, 200).unwrap();
        keep(name, &png);
        let (w, _, px) = pixels(&png);
        // How red it is in the middle, above and under the image's half.
        [0.45, 0.55].map(|y| {
            let i = ((y * 200.0) as usize * w as usize + 100) * 4;
            f64::from(px[i]) / f64::from(px[i + 1]).max(1.0)
        })
    };
    let [above, below] = shoot(Fabric::Cotton, 0.0, "photo-overlay.png");
    assert!(above > 2.0 && below < 1.3, "{above} {below}");
    let [above, _] = shoot(
        Fabric::Cotton,
        std::f32::consts::PI,
        "photo-overlay-back.png",
    );
    assert!(above < 1.4, "{above}");
    let [above, _] = shoot(Fabric::Tulle, 0.0, "photo-overlay-sheer.png");
    assert!(above > 2.0, "{above}");
}

#[test]
fn a_photo_sees_through_a_lace_as_much_as_its_motif_is_open() {
    let Some(gpu) = gpu() else { return };
    let motif = r3d_core::lace::builtin(r3d_core::LaceMotif::Floral, 0x000000);
    let open = r3d_core::lace::mean_openness(&motif);
    let n = 1.0 / 0.048;
    let sheet = |half: f32, z: f32| {
        let mut m = Mesh {
            positions: vec![
                [-half, 0.8 - half, z].into(),
                [half, 0.8 - half, z].into(),
                [half, 0.8 + half, z].into(),
                [-half, 0.8 + half, z].into(),
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
            uvs: vec![[0.0, n], [n, n], [n, 0.0], [0.0, 0.0]],
            ..Default::default()
        };
        m.recompute_normals();
        m
    };
    // A wall behind; near enough to tell every thread.
    let (front, wall) = (sheet(0.5, 0.0), sheet(3.0, -2.0));
    let camera = OrbitCamera {
        target: [0.0, 0.8, 0.0].into(),
        distance: 0.2,
        ..OrbitCamera::facing(0.0)
    };
    let settings = Settings {
        samples: 32,
        denoise: false,
        ..Settings::new(Quality::Quick, Lighting::Soft)
    };
    let black = Surface {
        sheen: [0.0; 3],
        specular: 0.0,
        ..Surface::fabric(Fabric::Lace, Some("#000000"))
    };
    let printed = Printed {
        key: 1,
        texture: &motif,
        openwork: true,
    };
    let sheets = [
        Cloth {
            mesh: &wall,
            surface: Surface::plain([0.5, 0.5, 0.5, 1.0]),
            print: None,
            relief: None,
            overlays: &[],
        },
        Cloth {
            mesh: &front,
            surface: black,
            print: Some(printed),
            relief: None,
            overlays: &[],
        },
    ];
    let scene = PhotoScene::new(&sheets, &[], &[]);
    let png = photo::render_png(&gpu, &scene, &camera, settings, 400, 400).unwrap();
    keep("photo-lace.png", &png);
    // The share of the picture where the wall shows: brighter than halfway
    // up to it (the threads are black; the wall's own light and the tone
    // curve do not count).
    let mut greens: Vec<u8> = pixels(&png).2.chunks(4).map(|p| p[1]).collect();
    greens.sort_unstable();
    let half = greens[greens.len() * 9 / 10] / 2;
    let seen = greens.iter().filter(|g| **g > half).count() as f64 / greens.len() as f64;
    assert!((seen - open).abs() < 0.05, "{seen} vs {open}");
}
