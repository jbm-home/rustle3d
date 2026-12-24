#![allow(clippy::unwrap_used, clippy::indexing_slicing)] // test code
//! Images placed on a piece (spec 66): they follow it, never disturb its
//! drape, travel with it, and are painted into the exports.

use r3d_commands::drape::fingerprint;
use r3d_commands::{Step, Workspace, WorkspaceError};
use r3d_core::{Localizable, Texture};
use serde_json::{Value, json};

fn step(ws: &mut Workspace, step: Value) -> Result<Value, WorkspaceError> {
    ws.run_step(&Step::from_value(step).unwrap())
}

fn run(ws: &mut Workspace, v: Value) -> Value {
    step(ws, v).unwrap()
}

/// A red bar on a transparent ground, twice as wide as high.
fn logo() -> Vec<u8> {
    let rgba = (0..32 * 16)
        .flat_map(|i| match (i / 32) % 16 {
            4..12 => [220u8, 20, 20, 255],
            _ => [0, 0, 0, 0],
        })
        .collect();
    r3d_io::texture::encode_png(&Texture {
        width: 32,
        height: 16,
        rgba,
    })
}

/// A blue project with a 400 × 300 mm piece and the logo in its folder.
fn project(dir: &tempfile::TempDir, name: &str) -> (Workspace, Value) {
    let mut ws = Workspace::create(&dir.path().join(format!("{name}.r3d")), name).unwrap();
    ws.set_library(Some(dir.path().join("library")));
    std::fs::create_dir_all(ws.dir().join("textures")).unwrap();
    std::fs::write(ws.dir().join("textures/logo.png"), logo()).unwrap();
    let out = run(
        &mut ws,
        json!({"type": "panel.create_rect", "name": "Front", "origin": [0, 0],
            "width": 400, "height": 300}),
    );
    run(
        &mut ws,
        json!({"type": "garment.set_color", "color": "#2040C0"}),
    );
    (ws, out["created"][0].clone())
}

fn add(ws: &mut Workspace, panel: &Value, at: [f64; 2]) -> Value {
    let out = run(
        ws,
        json!({"type": "image.add", "panel": panel, "file": "textures/logo.png",
            "at": at, "width_mm": 80}),
    );
    out["created"][0].clone()
}

fn images(ws: &mut Workspace) -> Vec<Value> {
    let list = run(ws, json!({"type": "detail.list"}));
    list["images"].as_array().unwrap().clone()
}

fn near(v: &Value, to: [f64; 2]) {
    let at = [v["at"][0].as_f64().unwrap(), v["at"][1].as_f64().unwrap()];
    assert!(
        (at[0] - to[0]).abs() < 0.01 && (at[1] - to[1]).abs() < 0.01,
        "{at:?} {to:?}"
    );
}

#[test]
fn an_image_goes_to_the_middle_and_stays_on_its_piece() {
    let dir = tempfile::tempdir().unwrap();
    let (mut ws, panel) = project(&dir, "a");
    run(
        &mut ws,
        json!({"type": "image.add", "panel": panel, "file": "textures/logo.png"}),
    );
    let i = &images(&mut ws)[0];
    near(i, [200.0, 150.0]);
    assert_eq!(i["width_mm"], 100.0);
    assert_eq!(i["height_mm"], Value::Null);
    let id = i["id"].clone();
    // A whole drag is one undo step.
    for x in [210, 220, 230] {
        run(
            &mut ws,
            json!({"type": "image.set", "image": id, "at": [x, 150], "angle_deg": 190}),
        );
    }
    near(&images(&mut ws)[0], [230.0, 150.0]);
    assert_eq!(images(&mut ws)[0]["angle_deg"], -170.0);
    run(&mut ws, json!({"type": "history.undo"}));
    near(&images(&mut ws)[0], [200.0, 150.0]);
    // Its middle may leave the piece, not the whole of it.
    run(
        &mut ws,
        json!({"type": "image.set", "image": id, "at": [430, 150]}),
    );
    for (set, code) in [
        (json!({"at": [480, 150]}), "invalid.apart"),
        (json!({"width_mm": 0}), "invalid.range"),
        (json!({"file": "../logo.png"}), "invalid.format"),
    ] {
        let mut v = json!({"type": "image.set", "image": id});
        v.as_object_mut()
            .unwrap()
            .extend(set.as_object().unwrap().clone());
        assert_eq!(step(&mut ws, v).unwrap_err().message().code, code);
    }
    run(
        &mut ws,
        json!({"type": "panel.delete", "panel": panel, "confirm": true}),
    );
    assert!(images(&mut ws).is_empty());
}

#[test]
fn an_image_follows_its_piece_and_keeps_its_size() {
    let dir = tempfile::tempdir().unwrap();
    let (mut ws, panel) = project(&dir, "a");
    add(&mut ws, &panel, [100.0, 200.0]);
    run(
        &mut ws,
        json!({"type": "panel.translate", "panel": panel, "delta": [50, -20]}),
    );
    near(&images(&mut ws)[0], [150.0, 180.0]);
    assert_eq!(images(&mut ws)[0]["angle_deg"], 0.0);
    run(
        &mut ws,
        json!({"type": "panel.rotate", "panel": panel, "angle_deg": 90, "centre": [0, 0]}),
    );
    near(&images(&mut ws)[0], [-180.0, 150.0]);
    assert_eq!(images(&mut ws)[0]["angle_deg"], 90.0);
    run(
        &mut ws,
        json!({"type": "panel.scale", "panel": panel, "factor": [2, 3], "centre": [0, 0]}),
    );
    let i = &images(&mut ws)[0];
    near(i, [-360.0, 450.0]);
    assert_eq!(i["angle_deg"], 90.0);
    assert_eq!(i["width_mm"], 80.0);
    // A copy has it too, a linked mirror copy does not.
    let clip = run(&mut ws, json!({"type": "panel.copy", "panels": [panel]}));
    run(
        &mut ws,
        json!({"type": "panel.paste", "clip": clip, "offset": [1000, 0]}),
    );
    near(&images(&mut ws)[1], [640.0, 450.0]);
    run(&mut ws, json!({"type": "panel.mirror", "panel": panel}));
    assert_eq!(images(&mut ws).len(), 2);
}

#[test]
fn cut_pieces_share_their_images_and_joined_ones_keep_them() {
    let dir = tempfile::tempdir().unwrap();
    let (mut ws, panel) = project(&dir, "a");
    add(&mut ws, &panel, [60.0, 150.0]);
    add(&mut ws, &panel, [200.0, 150.0]);
    add(&mut ws, &panel, [340.0, 150.0]);
    run(
        &mut ws,
        json!({"type": "panel.cut", "panel": panel, "start": [200, -50],
            "segments": [{"kind": "line", "to": [200, 350]}]}),
    );
    // One on each side, the middle one on both.
    let all = images(&mut ws);
    assert_eq!(all.len(), 4);
    let on = |p: &Value| all.iter().filter(|i| i["panel"] == *p).count();
    assert_eq!(on(&panel), 2);

    let (mut ws, panel) = project(&dir, "b");
    let other = run(
        &mut ws,
        json!({"type": "panel.create_rect", "origin": [350, 0], "width": 200, "height": 300}),
    )["created"][0]
        .clone();
    add(&mut ws, &panel, [100.0, 150.0]);
    add(&mut ws, &other, [480.0, 150.0]);
    run(
        &mut ws,
        json!({"type": "panel.boolean", "panel": panel, "with": other, "op": "union"}),
    );
    let all = images(&mut ws);
    assert_eq!(all.len(), 2);
    assert!(all.iter().all(|i| i["panel"] == panel));
}

#[test]
fn the_drape_does_not_depend_on_images() {
    let dir = tempfile::tempdir().unwrap();
    let (mut ws, panel) = project(&dir, "a");
    let before = fingerprint(ws.session().project()).unwrap();
    add(&mut ws, &panel, [100.0, 200.0]);
    assert_eq!(fingerprint(ws.session().project()).unwrap(), before);
    run(
        &mut ws,
        json!({"type": "panel.set_grain", "panel": panel, "angle_deg": 45}),
    );
    assert_ne!(fingerprint(ws.session().project()).unwrap(), before);
}

#[test]
fn the_drape_does_not_depend_on_looks() {
    let dir = tempfile::tempdir().unwrap();
    let (mut ws, panel) = project(&dir, "a");
    run(
        &mut ws,
        json!({"type": "avatar.set", "body": {"masculinity": 0, "height_cm": 168,
            "bust_cm": 90, "waist_cm": 73, "hips_cm": 98}}),
    );
    let garment = ws
        .session()
        .project()
        .garments()
        .keys()
        .next()
        .unwrap()
        .to_string();
    let before = fingerprint(ws.session().project()).unwrap();
    for step in [
        json!({"type": "avatar.set_skin", "skin": "medium"}),
        json!({"type": "avatar.set_hair", "style": "bob1", "colour": "black"}),
        json!({"type": "garment.set_color", "garment": garment, "color": "#336699"}),
        json!({"type": "garment.rename", "garment": garment, "name": "Renamed"}),
        json!({"type": "panel.rename", "panel": panel, "name": "Renamed"}),
        json!({"type": "project.rename", "name": "Renamed"}),
    ] {
        run(&mut ws, step.clone());
        assert_eq!(
            fingerprint(ws.session().project()).unwrap(),
            before,
            "{step}"
        );
    }
    run(
        &mut ws,
        json!({"type": "garment.set_fabric", "garment": garment, "fabric": "denim"}),
    );
    assert_ne!(fingerprint(ws.session().project()).unwrap(), before);
}

#[test]
fn the_library_carries_the_images() {
    let dir = tempfile::tempdir().unwrap();
    let (mut a, panel) = project(&dir, "a");
    add(&mut a, &panel, [100.0, 200.0]);
    run(
        &mut a,
        json!({"type": "library.save", "garment": "garment:1", "name": "Tee"}),
    );
    let mut b = Workspace::create(&dir.path().join("b.r3d"), "b").unwrap();
    b.set_library(Some(dir.path().join("library")));
    run(&mut b, json!({"type": "library.add", "name": "Tee"}));
    let i = &images(&mut b)[0];
    assert_eq!(i["file"], "textures/logo.png");
    assert_eq!(
        std::fs::read(b.dir().join("textures/logo.png")).unwrap(),
        logo()
    );
}

/// The JSON of a GLB file and its binary part.
fn glb(ws: &Workspace, path: &Value) -> (Value, Vec<u8>) {
    let bytes = std::fs::read(ws.dir().join(path.as_str().unwrap())).unwrap();
    let len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let doc = serde_json::from_slice(&bytes[20..20 + len]).unwrap();
    (doc, bytes[28 + len..].to_vec())
}

/// The base colour image of the material named `name`.
fn base_colour(doc: &Value, bin: &[u8], name: &str) -> Option<Texture> {
    let material = doc["materials"]
        .as_array()?
        .iter()
        .find(|m| m["name"] == name)?;
    let at = |v: &Value| v.as_u64().map(|v| v as usize);
    let texture = at(&material["pbrMetallicRoughness"]["baseColorTexture"]["index"])?;
    let image = at(&doc["textures"][texture]["source"])?;
    let view = &doc["bufferViews"][at(&doc["images"][image]["bufferView"])?];
    let from = at(&view["byteOffset"]).unwrap_or(0);
    r3d_io::texture::decode(&bin[from..from + at(&view["byteLength"])?]).ok()
}

#[test]
fn exports_paint_the_image_on_its_piece() {
    let dir = tempfile::tempdir().unwrap();
    let (mut ws, panel) = project(&dir, "a");
    run(
        &mut ws,
        json!({"type": "panel.create_rect", "name": "Back", "origin": [600, 0],
            "width": 400, "height": 300}),
    );
    add(&mut ws, &panel, [100.0, 200.0]);
    // Only pieces placed around the body are draped.
    let panels: Vec<_> = ws.session().project().panels().keys().copied().collect();
    for (panel, angle) in panels.iter().zip([0, 180]) {
        run(
            &mut ws,
            json!({"type": "panel.place", "panel": panel, "around": "body",
                "angle_deg": angle, "top_cm": 110}),
        );
    }
    let out = run(&mut ws, json!({"type": "export.gltf"}));
    let (doc, bin) = glb(&ws, &out["path"]);
    // The other piece keeps its cloth's material.
    let cloth = ws.session().project().garments().values().next().unwrap();
    let cloth = cloth.name.clone();
    assert!(base_colour(&doc, &bin, &cloth).is_none());
    let t = base_colour(&doc, &bin, &format!("{cloth} Front")).unwrap();
    let at = |x: f64, y: f64| {
        let px = |v: f64, size: u32, mm: f64| (v / mm * f64::from(size)) as i64;
        t.pixel(px(x, t.width, 400.0), px(300.0 - y, t.height, 300.0))
    };
    // The bar, the cloth under the transparent part, the cloth around.
    assert_eq!(at(100.0, 200.0), [220, 20, 20, 255]);
    assert_eq!(at(100.0, 217.0), [32, 64, 192, 255]);
    assert_eq!(at(300.0, 100.0), [32, 64, 192, 255]);

    // The game export's atlas: about the bar's share of the cloth.
    let out = run(
        &mut ws,
        json!({"type": "export.game", "normal_map": 0, "skin": false}),
    );
    let (doc, bin) = glb(&ws, &out["path"]);
    let name = doc["materials"][0]["name"].as_str().unwrap().to_owned();
    let t = base_colour(&doc, &bin, &name).unwrap();
    let count = |rgb: [u8; 3]| {
        let same = |p: &&[u8; 4]| p[..3].iter().zip(rgb).all(|(a, b)| a.abs_diff(b) < 12);
        t.rgba.as_chunks::<4>().0.iter().filter(same).count() as f64
    };
    let share = count([220, 20, 20]) / count([32, 64, 192]);
    let expected = 80.0 * 20.0 / (2.0 * 400.0 * 300.0);
    assert!((share / expected - 1.0).abs() < 0.2, "{share} {expected}");
}
