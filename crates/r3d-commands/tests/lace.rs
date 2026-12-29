#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)] // test code
//! Lace (spec 84): its motif chosen and checked, matched across seams as a
//! print, and its openings in the exports.

use r3d_commands::prints::Prints;
use r3d_commands::{Step, Workspace};
use r3d_core::Texture;
use serde_json::{Value, json};

fn try_run(ws: &mut Workspace, step: Value) -> Result<Value, String> {
    use r3d_core::Localizable;
    ws.run_step(&Step::from_value(step).unwrap())
        .map_err(|e| e.message().code.to_string())
}

fn run(ws: &mut Workspace, step: Value) -> Value {
    try_run(ws, step.clone()).unwrap_or_else(|e| panic!("{step}: {e}"))
}

/// Two squares sewn side to side, in black lace.
fn squares() -> (tempfile::TempDir, Workspace) {
    let dir = tempfile::tempdir().unwrap();
    let mut ws = Workspace::create(&dir.path().join("p.r3d"), "p").unwrap();
    for x in [0, 330] {
        run(
            &mut ws,
            json!({"type": "panel.create_rect", "origin": [x, 0], "width": 230, "height": 200}),
        );
    }
    run(
        &mut ws,
        json!({"type": "garment.set_fabric", "fabric": "lace"}),
    );
    run(
        &mut ws,
        json!({"type": "garment.set_color", "color": "#101010"}),
    );
    (dir, ws)
}

fn lace(ws: &mut Workspace) -> Value {
    run(ws, json!({"type": "project.summary"}))["garments"][0]["lace"].clone()
}

#[test]
fn a_lace_shows_flowers_until_told_otherwise() {
    let (_dir, mut ws) = squares();
    assert_eq!(lace(&mut ws)["source"], json!({"builtin": "floral"}));
    let image = json!({"image": "textures/l.png"});
    run(
        &mut ws,
        json!({"type": "garment.set_lace", "motif": image, "width_mm": 80}),
    );
    assert_eq!(lace(&mut ws)["source"], image);
    for (step, code) in [
        (json!({"motif": {"image": "../l.png"}}), "invalid.format"),
        (
            json!({"motif": {"builtin": "floral"}, "width_mm": 0}),
            "invalid.range",
        ),
    ] {
        let mut step = step;
        step["type"] = json!("garment.set_lace");
        assert_eq!(try_run(&mut ws, step).unwrap_err(), code);
    }
    let stripes = json!({"type": "garment.set_print", "print": {"builtin": "stripes"}});
    assert_eq!(
        try_run(&mut ws, stripes.clone()).unwrap_err(),
        "invalid.is_lace"
    );
    // Another fabric: no motif to show or to choose, prints again.
    run(
        &mut ws,
        json!({"type": "garment.set_fabric", "fabric": "cotton"}),
    );
    assert_eq!(lace(&mut ws), Value::Null);
    let floral = json!({"type": "garment.set_lace", "motif": {"builtin": "floral"}});
    assert_eq!(try_run(&mut ws, floral).unwrap_err(), "invalid.not_lace");
    run(&mut ws, stripes);
}

#[test]
fn a_lace_runs_on_across_a_seam() {
    let (_dir, mut ws) = squares();
    let project = ws.session().project();
    let ids: Vec<_> = project.panels().keys().copied().collect();
    let side = |panel: usize, x: f64| {
        project
            .panel(ids[panel])
            .unwrap()
            .contour
            .iter()
            .copied()
            .find(|e| {
                let e = project.edges().get(e).unwrap();
                [e.start, e.end]
                    .iter()
                    .all(|p| (project.points().get(p).unwrap().pos.x - x).abs() < 1e-6)
            })
            .unwrap()
    };
    let (a, b) = (side(0, 230.0), side(1, 330.0));
    run(
        &mut ws,
        json!({"type": "seam.add", "a": {"edge": a}, "b": {"edge": b, "reversed": true}}),
    );
    let off = |ws: &mut Workspace| {
        let seams = run(ws, json!({"type": "print.check"}))["seams"].clone();
        seams[0]["across_mm"].as_f64().unwrap().abs()
    };
    // 100 mm apart on the board, for a motif of 48 mm.
    assert!((off(&mut ws) - 4.0).abs() < 0.1);
    run(&mut ws, json!({"type": "garment.match_prints"}));
    assert!(off(&mut ws) < 0.1);
}

#[test]
fn the_users_image_opens_the_cloth_in_its_colour() {
    let (_dir, mut ws) = squares();
    // White threads on black: open on the right.
    let half = Texture {
        width: 2,
        height: 1,
        rgba: vec![255, 255, 255, 255, 0, 0, 0, 255],
    };
    std::fs::create_dir_all(ws.dir().join("textures")).unwrap();
    std::fs::write(
        ws.dir().join("textures/l.png"),
        r3d_io::texture::encode_png(&half),
    )
    .unwrap();
    run(
        &mut ws,
        json!({"type": "garment.set_lace", "motif": {"image": "textures/l.png"}}),
    );
    let mut prints = Prints::default();
    let dir = ws.dir().to_path_buf();
    let of = |prints: &mut Prints, ws: &Workspace| {
        let all = prints.all(ws.session().project(), Some(&dir));
        all.into_values().next().unwrap()
    };
    let black = of(&mut prints, &ws);
    assert!(black.openwork && (black.aspect - 0.5).abs() < 1e-9);
    assert_eq!(black.texture.rgba, [16, 16, 16, 255, 16, 16, 16, 0]);
    // The exports embed the openings, not the file.
    let file = r3d_io::texture::decode(&black.file().bytes).unwrap();
    assert_eq!(file.rgba, black.texture.rgba);
    run(
        &mut ws,
        json!({"type": "garment.set_color", "color": "#FF0000"}),
    );
    let red = of(&mut prints, &ws);
    assert_ne!(red.key, black.key);
    assert_eq!(red.texture.rgba, [255, 0, 0, 255, 255, 0, 0, 0]);
}

#[test]
fn the_exports_carry_the_openings() {
    let dir = tempfile::tempdir().unwrap();
    let mut ws = Workspace::create(&dir.path().join("p.r3d"), "p").unwrap();
    run(
        &mut ws,
        json!({"type": "avatar.set", "preset": "Women M", "body": {"masculinity": 0,
            "height_cm": 168, "bust_cm": 90, "waist_cm": 73, "hips_cm": 98}}),
    );
    run(
        &mut ws,
        json!({"type": "template.apply", "template": "a_line_skirt"}),
    );
    run(
        &mut ws,
        json!({"type": "garment.set_fabric", "fabric": "lace"}),
    );
    run(&mut ws, json!({"type": "simulate", "frames": 2}));
    let out = run(&mut ws, json!({"type": "export.gltf"}));
    let glb = std::fs::read(ws.dir().join(out["path"].as_str().unwrap())).unwrap();
    let len = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    let doc: Value = serde_json::from_slice(&glb[20..20 + len]).unwrap();
    let material = &doc["materials"][0];
    assert_eq!(material["alphaMode"], "BLEND");
    let pbr = &material["pbrMetallicRoughness"];
    assert_eq!(pbr["baseColorFactor"], json!([1.0, 1.0, 1.0, 1.0]));
    assert!(pbr["baseColorTexture"]["index"].is_number());
    run(&mut ws, json!({"type": "export.obj"}));
    let mtl = std::fs::read_dir(ws.dir().join("exports"))
        .unwrap()
        .filter_map(|e| Some(e.ok()?.path()))
        .find(|p| p.extension().is_some_and(|e| e == "mtl"))
        .unwrap();
    let mtl = std::fs::read_to_string(mtl).unwrap();
    assert!(mtl.contains("map_d ") && !mtl.contains("\nd "), "{mtl}");
}
