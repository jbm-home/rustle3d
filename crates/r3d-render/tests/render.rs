#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code
//! Offscreen renders of the board and the 3D view. Set `R3D_RENDER_OUT` to a
//! folder to keep the PNGs for visual review.

use r3d_avatar::fit::{fit, fitted_positions};
use r3d_avatar::model::BodyModel;
use r3d_commands::drape;
use r3d_commands::{Script, Session};
use r3d_core::{Fabric, Project};
use r3d_render::board::BoardView;
use r3d_render::offscreen::{PNG_FORMAT, render_png};
use r3d_render::{
    BoardRenderer, BoardScene, Draw, Gpu, Material, Mesh, OrbitCamera, Target, Theme,
    ViewRenderer3d,
};

fn skirt_project() -> Project {
    let script = Script::parse(include_str!("fixtures/skirt.json")).unwrap();
    let mut s = Session::new(Project::new("t"));
    script.run(|step| s.run_step(step)).unwrap();
    s.project().clone()
}

/// Decode a PNG and count distinct colours (a blank render has one).
fn distinct_colours(png_bytes: &[u8]) -> usize {
    let decoder = png::Decoder::new(std::io::Cursor::new(png_bytes));
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    let mut set = std::collections::HashSet::new();
    for px in buf[..info.buffer_size()].chunks(4) {
        set.insert([px[0], px[1], px[2]]);
    }
    set.len()
}

fn keep(name: &str, bytes: &[u8]) {
    if let Some(dir) = std::env::var_os("R3D_RENDER_OUT") {
        std::fs::write(std::path::Path::new(&dir).join(name), bytes).unwrap();
    }
}

fn gpu() -> Option<Gpu> {
    // CI machines without any GPU adapter skip rendering tests.
    Gpu::headless().ok()
}

#[test]
fn board_renders_panels_in_both_themes() {
    let Some(gpu) = gpu() else { return };
    let project = skirt_project();
    let first = *project.panels().keys().next().unwrap();
    let scene = BoardScene::from_project(&project, &[first]);
    let (w, h) = (1200, 700);
    let view = BoardView::fit(scene.bounds(), w, h);
    let mut renderer = BoardRenderer::new(&gpu, PNG_FORMAT);
    for (name, theme) in [
        ("board-light.png", Theme::LIGHT),
        ("board-dark.png", Theme::DARK),
    ] {
        let png = render_png(&gpu, w, h, |view_tex| {
            let target = Target {
                view: view_tex,
                width: w,
                height: h,
            };
            renderer.render(&gpu, target, &scene, &view, &theme);
        })
        .unwrap();
        assert!(distinct_colours(&png) > 10, "{name} looks blank");
        keep(name, &png);
    }
    // Picking: the centre of the first panel's bounding box is inside it.
    let p = scene.panels[0]
        .outline
        .iter()
        .fold(r3d_geom::DVec2::ZERO, |a, b| a + *b)
        / scene.panels[0].outline.len() as f64;
    assert_eq!(scene.panel_at(p), Some(first));
}

#[test]
fn view3d_renders_the_avatar_and_the_cloth() {
    let Some(gpu) = gpu() else { return };
    let model = BodyModel::builtin().unwrap();
    let body = r3d_avatar::presets::builtin()[2].body; // Women M
    let fitted = fit(&model, &body);
    let positions = fitted_positions(&model, &fitted);
    let mut avatar = Mesh {
        positions,
        indices: model.triangles().iter().flatten().copied().collect(),
        ..Default::default()
    };
    avatar.recompute_normals();
    // The skirt template where the simulation starts it, around the body.
    let mut session = Session::new(Project::new("t"));
    let step = serde_json::json!({"type": "template.apply", "template": "a_line_skirt"});
    session
        .run_step(&r3d_commands::Step::from_value(step).unwrap())
        .unwrap();
    let step = serde_json::json!({"type": "garment.set_print",
        "print": {"builtin": "gingham"}, "width_mm": 30});
    session
        .run_step(&r3d_commands::Step::from_value(step).unwrap())
        .unwrap();
    let form = drape::Form::new(avatar.positions.clone(), model.triangles().to_vec());
    let built = drape::build(session.project(), Some(&form), 25.0).unwrap();
    let scene = &built.scene;
    let mut skirt = Mesh {
        positions: scene.particles.iter().map(|p| p.position).collect(),
        normals: Vec::new(),
        indices: scene.triangles.iter().flat_map(|t| t.vertices).collect(),
        colors: Vec::new(),
        uvs: built
            .pieces
            .iter()
            .flat_map(|p| r3d_commands::prints::piece_uvs(session.project(), &built, p, 1.0))
            .collect(),
        relief_uvs: Vec::new(),
    };
    skirt.recompute_normals();
    let gingham = r3d_core::print::builtin(r3d_core::BuiltinPrint::Gingham, 0xA03030);
    let camera = OrbitCamera::default();
    let (w, h) = (900, 900);
    let mut renderer = ViewRenderer3d::new(&gpu, PNG_FORMAT);
    for (name, theme) in [
        ("view3d-light.png", Theme::LIGHT),
        ("view3d-dark.png", Theme::DARK),
    ] {
        let draws = [
            Draw {
                mesh: &avatar,
                material: Material::avatar(&theme, r3d_core::Skin::Mannequin),
                print: None,
                relief: None,
                overlays: &[],
            },
            Draw {
                mesh: &skirt,
                material: Material::fabric(Fabric::Denim, None).printed(0xD09898),
                print: Some(r3d_render::Printed {
                    key: 7,
                    texture: &gingham,
                    openwork: false,
                }),
                relief: None,
                overlays: &[],
            },
        ];
        let png = render_png(&gpu, w, h, |view_tex| {
            let target = Target {
                view: view_tex,
                width: w,
                height: h,
            };
            renderer.render(&gpu, target, &camera, &draws, &theme);
        })
        .unwrap();
        assert!(distinct_colours(&png) > 100, "{name} looks blank");
        keep(name, &png);
    }
}

#[test]
fn board_pixels_and_points_round_trip() {
    let view = r3d_render::board::BoardView {
        center: r3d_geom::DVec2::new(120.0, -40.0),
        mm_per_px: 0.75,
    };
    let p = r3d_geom::DVec2::new(333.0, 81.5);
    let px = view.to_pixels(p, 800, 600);
    assert!(view.to_board(px.x, px.y, 800, 600).distance(p) < 1e-9);
}

/// Decode a PNG into its width and RGBA bytes.
fn rgba(png_bytes: &[u8]) -> (u32, Vec<u8>) {
    let decoder = png::Decoder::new(std::io::Cursor::new(png_bytes));
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    buf.truncate(info.buffer_size());
    (info.width, buf)
}

/// Mean absolute difference of green between horizontal neighbours.
fn busyness(w: u32, px: &[u8]) -> f64 {
    let mut sum = 0.0;
    let mut n = 0.0;
    for row in px.chunks(w as usize * 4) {
        for pair in row.chunks(4).collect::<Vec<_>>().windows(2) {
            sum += (f64::from(pair[0][1]) - f64::from(pair[1][1])).abs();
            n += 1.0;
        }
    }
    sum / n
}

/// The skirt template where the simulation starts it, with its relief's
/// texture coordinates, and the body it stands around.
fn skirt_mesh(fabric: Fabric) -> (Mesh, Mesh) {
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
    for step in [
        serde_json::json!({"type": "template.apply", "template": "a_line_skirt"}),
        serde_json::json!({"type": "garment.set_fabric", "fabric": fabric}),
    ] {
        session
            .run_step(&r3d_commands::Step::from_value(step).unwrap())
            .unwrap();
    }
    let form = drape::Form::new(avatar.positions.clone(), model.triangles().to_vec());
    let built = drape::build(session.project(), Some(&form), 25.0).unwrap();
    let mut skirt = Mesh {
        positions: built.scene.particles.iter().map(|p| p.position).collect(),
        indices: built
            .scene
            .triangles
            .iter()
            .flat_map(|t| t.vertices)
            .collect(),
        relief_uvs: built
            .pieces
            .iter()
            .flat_map(|p| r3d_commands::reliefs::piece_uvs(session.project(), &built, p, 1.0))
            .collect(),
        ..Default::default()
    };
    skirt.recompute_normals();
    (skirt, avatar)
}

/// Mean colour of the pixels in the middle of an image.
fn middle(w: u32, px: &[u8]) -> [f64; 3] {
    let (w, h) = (w as usize, px.len() / 4 / w as usize);
    let mut sum = [0.0; 3];
    let mut n = 0.0;
    for y in h * 2 / 5..h * 3 / 5 {
        for x in w * 2 / 5..w * 3 / 5 {
            let i = (y * w + x) * 4;
            for (s, c) in sum.iter_mut().zip(&px[i..i + 3]) {
                *s += f64::from(*c);
            }
            n += 1.0;
        }
    }
    sum.map(|s| s / n)
}

#[test]
fn view3d_sees_through_sheer_cloth_whatever_the_order() {
    let Some(gpu) = gpu() else { return };
    let theme = Theme::LIGHT;
    let (w, h) = (200, 200);
    let mut renderer = ViewRenderer3d::new(&gpu, PNG_FORMAT);
    // Upright squares facing the camera: a red wall, two layers before it.
    let square = |z: f32| {
        let mut m = Mesh {
            positions: vec![
                glam::Vec3::new(-0.5, 0.3, z),
                glam::Vec3::new(0.5, 0.3, z),
                glam::Vec3::new(0.5, 1.3, z),
                glam::Vec3::new(-0.5, 1.3, z),
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
            ..Default::default()
        };
        m.recompute_normals();
        m
    };
    let (wall, far, near) = (square(0.0), square(0.1), square(0.2));
    let camera = OrbitCamera {
        target: glam::Vec3::new(0.0, 0.8, 0.0),
        ..OrbitCamera::facing(0.0)
    };
    let draw = |mesh, material| Draw {
        mesh,
        material,
        print: None,
        relief: None,
        overlays: &[],
    };
    let red = Material::fabric(Fabric::Cotton, Some("#C02020"));
    let mut shoot = |draws: &[Draw<'_>]| {
        let png = render_png(&gpu, w, h, |view| {
            let target = Target {
                view,
                width: w,
                height: h,
            };
            renderer.render(&gpu, target, &camera, draws, &theme);
        })
        .unwrap();
        middle(w, &rgba(&png).1)
    };
    let white = Material::fabric(Fabric::Tulle, Some("#FFFFFF"));
    let blue = Material::fabric(Fabric::Organza, Some("#2020C0"));
    let bare = shoot(&[draw(&wall, red)]);
    let one = shoot(&[draw(&wall, red), draw(&far, white)]);
    let hidden = shoot(&[
        draw(&wall, red),
        draw(&far, Material::fabric(Fabric::Cotton, Some("#FFFFFF"))),
    ]);
    // The wall's red shows through the tulle, paler.
    assert!(
        bare[1] < one[1] && one[1] < hidden[1],
        "{bare:?} {one:?} {hidden:?}"
    );
    assert!(one[0] > one[1] + 40.0, "{one:?}");
    // Two layers: the same whichever is drawn first, and before the wall.
    let a = shoot(&[draw(&wall, red), draw(&far, white), draw(&near, blue)]);
    let b = shoot(&[draw(&near, blue), draw(&far, white), draw(&wall, red)]);
    assert_eq!(a, b);
    let swapped = shoot(&[draw(&wall, red), draw(&far, blue), draw(&near, white)]);
    assert!((a[2] - swapped[2]).abs() > 5.0 || (a[0] - swapped[0]).abs() > 5.0);
}

#[test]
fn view3d_velvet_is_dark_face_on_and_light_at_a_slant() {
    let Some(gpu) = gpu() else { return };
    let theme = Theme::LIGHT;
    let (w, h) = (200, 200);
    let mut renderer = ViewRenderer3d::new(&gpu, PNG_FORMAT);
    let mut square = Mesh {
        positions: vec![
            glam::Vec3::new(-0.5, 0.3, 0.0),
            glam::Vec3::new(0.5, 0.3, 0.0),
            glam::Vec3::new(0.5, 1.3, 0.0),
            glam::Vec3::new(-0.5, 1.3, 0.0),
        ],
        indices: vec![0, 1, 2, 0, 2, 3],
        ..Default::default()
    };
    square.recompute_normals();
    let mut shoot = |fabric: Fabric, yaw: f32| {
        let camera = OrbitCamera {
            target: glam::Vec3::new(0.0, 0.8, 0.0),
            distance: 0.5,
            ..OrbitCamera::facing(yaw)
        };
        let draws = [Draw {
            mesh: &square,
            material: Material::fabric(fabric, Some("#803060")),
            print: None,
            relief: None,
            overlays: &[],
        }];
        let png = render_png(&gpu, w, h, |view| {
            let target = Target {
                view,
                width: w,
                height: h,
            };
            renderer.render(&gpu, target, &camera, &draws, &theme);
        })
        .unwrap();
        middle(w, &rgba(&png).1)
    };
    // Seen from the right, the key light (from the left) is behind the
    // fibres' tips.
    let (front, slant) = (shoot(Fabric::Velvet, 0.0), shoot(Fabric::Velvet, 1.2));
    let cotton = shoot(Fabric::Cotton, 0.0);
    assert!(front[0] < 0.9 * cotton[0], "{front:?} vs {cotton:?}");
    assert!(slant[0] > 1.1 * front[0], "{slant:?} vs {front:?}");
    // In its own colour: no grey.
    assert!(slant[0] > 1.5 * slant[1], "{slant:?}");
}

#[test]
fn view3d_shows_the_weave_close_up_and_the_satin_shines() {
    let Some(gpu) = gpu() else { return };
    let theme = Theme::LIGHT;
    let (w, h) = (480, 360);
    let mut renderer = ViewRenderer3d::new(&gpu, PNG_FORMAT);
    let mut shoot = |fabric: Fabric, camera: &OrbitCamera, relief: bool, name: &str| {
        // A name ending in "-matte" draws no specular reflection.
        let specular = if name.ends_with("-matte.png") {
            0.0
        } else {
            fabric.look().specular
        };
        let (skirt, avatar) = skirt_mesh(fabric);
        let texture = match fabric.relief().source {
            r3d_core::ReliefSource::Weave(weave) => r3d_core::relief::weave(weave),
            r3d_core::ReliefSource::Images(_) => unreachable!(),
        };
        let draws = [
            Draw {
                mesh: &avatar,
                material: Material::avatar(&theme, r3d_core::Skin::Mannequin),
                print: None,
                relief: None,
                overlays: &[],
            },
            Draw {
                mesh: &skirt,
                material: Material {
                    specular,
                    ..Material::fabric(fabric, None)
                },
                print: None,
                relief: relief.then_some(r3d_render::ReliefMap {
                    key: 3,
                    texture: &texture,
                    strength: 1.0,
                    roughness: fabric.look().roughness,
                }),
                overlays: &[],
            },
        ];
        let png = render_png(&gpu, w, h, |view| {
            let target = Target {
                view,
                width: w,
                height: h,
            };
            renderer.render(&gpu, target, camera, &draws, &theme);
        })
        .unwrap();
        keep(name, &png);
        rgba(&png).1
    };
    // A few centimetres of the front, at the hips.
    let close = OrbitCamera {
        target: glam::Vec3::new(0.0, 0.85, 0.0),
        distance: 0.3,
        ..OrbitCamera::facing(0.0)
    };
    let smooth = shoot(Fabric::Denim, &close, false, "view3d-denim-smooth.png");
    let woven = shoot(Fabric::Denim, &close, true, "view3d-denim-twill.png");
    assert!(
        busyness(w, &woven) > 1.5 * busyness(w, &smooth),
        "{} vs {}",
        busyness(w, &woven),
        busyness(w, &smooth)
    );
    // From afar, silk catches highlights a matte silk does not, much
    // more than cotton does.
    let far = OrbitCamera::facing(0.0);
    let gain = |shiny: &[u8], matte: &[u8]| -> f64 {
        let sum = |px: &[u8]| px.iter().map(|&c| f64::from(c)).sum::<f64>();
        (sum(shiny) - sum(matte)) / (shiny.len() as f64 / 4.0)
    };
    let silk = shoot(Fabric::Silk, &far, true, "view3d-silk.png");
    let matte_silk = shoot(Fabric::Silk, &far, true, "view3d-silk-matte.png");
    let cotton = shoot(Fabric::Cotton, &far, true, "view3d-cotton.png");
    let matte_cotton = shoot(Fabric::Cotton, &far, true, "view3d-cotton-matte.png");
    let (s, c) = (gain(&silk, &matte_silk), gain(&cotton, &matte_cotton));
    assert!(s > 0.0 && s > 4.0 * c, "{s} vs {c}");
}

/// An upright square facing +Z, `half` metres each side of `centre`.
fn square(centre: glam::Vec3, half: f32) -> Mesh {
    let corner = |x: f32, y: f32| centre + glam::Vec3::new(x * half, y * half, 0.0);
    let mut m = Mesh {
        positions: vec![
            corner(-1.0, -1.0),
            corner(1.0, -1.0),
            corner(1.0, 1.0),
            corner(-1.0, 1.0),
        ],
        indices: vec![0, 1, 2, 0, 2, 3],
        uvs: vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
        ..Default::default()
    };
    m.recompute_normals();
    m
}

#[test]
fn view3d_casts_shadows_on_skin_and_leaves_cloth_as_it_was() {
    let Some(gpu) = gpu() else { return };
    let theme = Theme::LIGHT;
    let (w, h) = (200, 200);
    let mut renderer = ViewRenderer3d::new(&gpu, PNG_FORMAT);
    let centre = glam::Vec3::new(0.0, 0.8, 0.0);
    let wall = square(centre, 0.5);
    // Toward the key light, out of the middle of the picture.
    let screen = square(centre + glam::Vec3::new(-0.42, 0.49, 0.28), 0.12);
    let camera = OrbitCamera {
        target: centre,
        ..OrbitCamera::facing(0.0)
    };
    let cotton = Material::fabric(Fabric::Cotton, None);
    let mut shoot = |material: Material, screened: bool| {
        let mut draws = vec![Draw {
            mesh: &wall,
            material,
            print: None,
            relief: None,
            overlays: &[],
        }];
        if screened {
            draws.push(Draw {
                mesh: &screen,
                material: cotton,
                print: None,
                relief: None,
                overlays: &[],
            });
        }
        let png = render_png(&gpu, w, h, |view| {
            let target = Target {
                view,
                width: w,
                height: h,
            };
            renderer.render(&gpu, target, &camera, &draws, &theme);
        })
        .unwrap();
        middle(w, &rgba(&png).1)
    };
    let skin = Material::avatar(&theme, r3d_core::Skin::Medium);
    let (lit, shaded) = (shoot(skin, false), shoot(skin, true));
    assert!(shaded[1] < lit[1] - 5.0, "{lit:?} {shaded:?}");
    assert_eq!(shoot(cotton, false), shoot(cotton, true));
}

#[test]
fn view3d_cuts_hair_out_and_keeps_the_picture_opaque() {
    let Some(gpu) = gpu() else { return };
    let theme = Theme::LIGHT;
    let (w, h) = (200, 200);
    let mut renderer = ViewRenderer3d::new(&gpu, PNG_FORMAT);
    let centre = glam::Vec3::new(0.0, 0.8, 0.0);
    let card = square(centre, 0.5);
    // Upright black strands, as many gaps, soft edges between them.
    let (side, period) = (64u32, 16u32);
    let strands = r3d_core::Texture {
        width: side,
        height: side,
        rgba: (0..side * side)
            .flat_map(|i| {
                let x = (i % side % period) as i32 - period as i32 / 2;
                [0, 0, 0, (x.abs() * 32).min(255) as u8]
            })
            .collect(),
    };
    let hair = r3d_render::avatar::Part {
        kind: r3d_render::avatar::Kind::Hair,
        mesh: card,
        relief: None,
        image: None,
    };
    let draws = [Draw {
        mesh: &hair.mesh,
        material: hair.material(&theme),
        print: Some(r3d_render::Printed {
            key: 7,
            texture: &strands,
            openwork: false,
        }),
        relief: None,
        overlays: &[],
    }];
    let camera = OrbitCamera {
        target: centre,
        ..OrbitCamera::facing(0.0)
    };
    let png = render_png(&gpu, w, h, |view| {
        let target = Target {
            view,
            width: w,
            height: h,
        };
        renderer.render(&gpu, target, &camera, &draws, &theme);
    })
    .unwrap();
    let px = rgba(&png).1;
    assert!(px.chunks(4).all(|p| p[3] == 255));
    let row = &px[(h / 2 * w * 4) as usize..][..(w * 4) as usize];
    let count =
        |range: std::ops::Range<u8>| row.chunks(4).filter(|p| range.contains(&p[1])).count();
    let (strand, between, gap) = (count(0..90), count(90..200), count(200..255));
    // Cut texel by texel, no pixel would lie between the two.
    assert!(
        strand > 10 && gap > 100 && between > 0,
        "{strand} {between} {gap}"
    );
}

/// Red on its upper half, transparent below.
fn half_red() -> std::sync::Arc<r3d_core::Texture> {
    let rgba = (0..64 * 64)
        .flat_map(|i| [230, 10, 10, if i < 32 * 64 { 255 } else { 0 }])
        .collect();
    std::sync::Arc::new(r3d_core::Texture {
        width: 64,
        height: 64,
        rgba,
    })
}

/// The colour `x` across and `y` down a `w` px square picture (0 to 1).
fn colour_at(png: &[u8], x: f64, y: f64) -> [u8; 3] {
    let (w, px) = rgba(png);
    let at = |v: f64| (v * f64::from(w)) as usize;
    let i = (at(y) * w as usize + at(x)) * 4;
    [px[i], px[i + 1], px[i + 2]]
}

fn is_red(c: [u8; 3]) -> bool {
    c[0] > 150 && c[1] < 90 && c[2] < 90
}

#[test]
fn view3d_lays_an_image_over_the_outside_only() {
    let Some(gpu) = gpu() else { return };
    let theme = Theme::LIGHT;
    let (w, h) = (300, 300);
    let mut renderer = ViewRenderer3d::new(&gpu, PNG_FORMAT);
    let centre = glam::Vec3::new(0.0, 0.8, 0.0);
    let mut cloth = square(centre, 0.4);
    // Texture coordinates across and down the square, twice repeated.
    cloth.uvs = cloth
        .positions
        .iter()
        .map(|p| [(p.x + 0.4) / 0.4, (1.2 - p.y) / 0.4])
        .collect();
    // The image on the middle half of it.
    let overlays = [r3d_render::Overlay {
        key: 3,
        texture: half_red(),
        map: [[1.0, 0.0, -0.5], [0.0, 1.0, -0.5]],
    }];
    let mut shoot = |fabric, yaw: f32, name: &str| {
        let draws = [Draw {
            mesh: &cloth,
            material: Material::fabric(fabric, Some("#3050C0")),
            print: None,
            relief: None,
            overlays: &overlays,
        }];
        let camera = OrbitCamera {
            target: centre,
            ..OrbitCamera::facing(yaw)
        };
        let png = render_png(&gpu, w, h, |view| {
            let target = Target {
                view,
                width: w,
                height: h,
            };
            renderer.render(&gpu, target, &camera, &draws, &theme);
        })
        .unwrap();
        keep(name, &png);
        png
    };
    let front = shoot(Fabric::Cotton, 0.0, "overlay-front.png");
    // Above the middle: the image; under it, its transparent half.
    assert!(is_red(colour_at(&front, 0.5, 0.45)));
    let under = colour_at(&front, 0.5, 0.55);
    assert!(under[2] > under[0], "{under:?}");
    let back = shoot(Fabric::Cotton, std::f32::consts::PI, "overlay-back.png");
    assert!(!is_red(colour_at(&back, 0.5, 0.45)));
    let sheer = shoot(Fabric::Tulle, 0.0, "overlay-sheer.png");
    assert!(is_red(colour_at(&sheer, 0.5, 0.45)));
}

#[test]
fn the_board_shows_an_image_on_its_piece_only() {
    let Some(gpu) = gpu() else { return };
    let mut session = Session::new(Project::new("t"));
    let mut run = |step| {
        let step = r3d_commands::Step::from_value(step).unwrap();
        session.run_step(&step).unwrap()
    };
    let piece = run(
        serde_json::json!({"type": "panel.create_rect", "origin": [0, 0], "width": 200, "height": 200}),
    );
    // Its right half beyond the piece.
    run(
        serde_json::json!({"type": "image.add", "panel": piece["created"][0],
        "file": "textures/a.png", "at": [200, 100], "width_mm": 100}),
    );
    let project = session.project();
    let scene =
        BoardScene::from_project(project, &[]).with_images(project, |_| Some((1, half_red(), 1.0)));
    let view = r3d_render::board::BoardView {
        center: r3d_geom::DVec2::new(100.0, 100.0),
        mm_per_px: 1.0,
    };
    let mut renderer = BoardRenderer::new(&gpu, PNG_FORMAT);
    let png = render_png(&gpu, 400, 400, |v| {
        let target = Target {
            view: v,
            width: 400,
            height: 400,
        };
        renderer.render(&gpu, target, &scene, &view, &Theme::LIGHT);
    })
    .unwrap();
    keep("overlay-board.png", &png);
    let at = |x: f64, y: f64| colour_at(&png, (x + 100.0) / 400.0, (300.0 - y) / 400.0);
    assert!(is_red(at(175.0, 125.0)));
    assert!(!is_red(at(175.0, 75.0)));
    assert!(!is_red(at(225.0, 125.0)));
    assert!(!is_red(at(125.0, 125.0)));
}

/// A sheet of lace a metre wide over its motif's real size, facing +z.
fn lace_sheet() -> Mesh {
    let n = 1.0 / 0.048;
    let mut sheet = Mesh {
        positions: vec![
            glam::Vec3::new(-0.5, 0.3, 0.0),
            glam::Vec3::new(0.5, 0.3, 0.0),
            glam::Vec3::new(0.5, 1.3, 0.0),
            glam::Vec3::new(-0.5, 1.3, 0.0),
        ],
        indices: vec![0, 1, 2, 0, 2, 3],
        uvs: vec![[0.0, n], [n, n], [n, 0.0], [0.0, 0.0]],
        ..Default::default()
    };
    sheet.recompute_normals();
    sheet
}

#[test]
fn view3d_lace_shows_as_much_as_its_motif_is_open_and_does_not_flicker() {
    let Some(gpu) = gpu() else { return };
    let theme = Theme::LIGHT;
    let size = 256;
    let mut renderer = ViewRenderer3d::new(&gpu, PNG_FORMAT);
    let motif = r3d_core::lace::builtin(r3d_core::LaceMotif::Floral, 0x000000);
    let open = r3d_core::lace::mean_openness(&motif);
    let front = lace_sheet();
    let mut wall = front.clone();
    for p in &mut wall.positions {
        *p = glam::Vec3::new(p.x * 3.0, (p.y - 0.8) * 3.0 + 0.8, -0.05);
    }
    // The mean light in the middle of the picture, `cover` over the wall.
    let mut shoot = |cover: Option<bool>, distance: f32, yaw: f32, name: &str| {
        let camera = OrbitCamera {
            target: glam::Vec3::new(0.0, 0.8, 0.0),
            distance,
            ..OrbitCamera::facing(yaw)
        };
        let plain = |mesh, color| Draw {
            mesh,
            material: Material::matte(color, [0.0; 4], 0.0),
            print: None,
            relief: None,
            overlays: &[],
        };
        let mut draws = vec![plain(&wall, [0.6, 0.6, 0.6, 1.0])];
        match cover {
            Some(true) => draws.push(Draw {
                material: Material {
                    sheen_amount: 0.0,
                    specular: 0.0,
                    ..Material::fabric(Fabric::Lace, None).printed(0)
                },
                print: Some(r3d_render::Printed {
                    key: 1,
                    texture: &motif,
                    openwork: true,
                }),
                ..plain(&front, [0.0; 4])
            }),
            Some(false) => draws.push(plain(&front, [0.0, 0.0, 0.0, 1.0])),
            None => {}
        }
        let png = render_png(&gpu, size, size, |view| {
            let target = Target {
                view,
                width: size,
                height: size,
            };
            renderer.render(&gpu, target, &camera, &draws, &theme);
        })
        .unwrap();
        keep(name, &png);
        let px = rgba(&png).1;
        let mut sum = 0.0;
        for y in size / 4..3 * size / 4 {
            for x in size / 4..3 * size / 4 {
                sum += f64::from(px[((y * size + x) * 4) as usize]);
            }
        }
        sum / f64::from(size * size / 4)
    };
    for distance in [0.4, 1.2] {
        let bare = shoot(None, distance, 0.0, "lace-bare.png");
        let hidden = shoot(Some(false), distance, 0.0, "lace-hidden.png");
        let lace = shoot(Some(true), distance, 0.0, &format!("lace-{distance}.png"));
        let seen = (lace - hidden) / (bare - hidden);
        assert!((seen - open).abs() < 0.05, "{distance}: {seen} vs {open}");
    }
    // A slow turn: a sixth of a degree a frame.
    let turn: Vec<f64> = (0..12)
        .map(|k| {
            let yaw = 0.3 + k as f32 * 0.003;
            shoot(Some(true), 1.2, yaw, "lace-turn.png") / shoot(None, 1.2, yaw, "lace-wall.png")
        })
        .collect();
    for w in turn.windows(2) {
        assert!((w[1] / w[0] - 1.0).abs() < 0.03, "{turn:?}");
    }
}
