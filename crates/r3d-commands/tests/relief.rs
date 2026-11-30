#![allow(clippy::unwrap_used)] // test code
//! Fabric reliefs (spec 40): the fabric's own weave by default, a
//! garment's own relief, checked values, texture coordinates along every
//! piece's grainline and the glTF export.

use glam::DVec2;
use r3d_commands::drape::Latest;
use r3d_commands::reliefs::{Reliefs, piece_uvs};
use r3d_commands::{Step, Workspace};
use serde_json::{Value, json};

fn run(ws: &mut Workspace, step: Value) -> Value {
    ws.run_step(&Step::from_value(step).unwrap()).unwrap()
}

fn shirt() -> (tempfile::TempDir, Workspace) {
    let dir = tempfile::tempdir().unwrap();
    let mut ws = Workspace::create(&dir.path().join("p.r3d"), "p").unwrap();
    run(
        &mut ws,
        json!({"type": "template.apply", "template": "shirt"}),
    );
    (dir, ws)
}

/// The glTF export's JSON.
fn gltf(ws: &mut Workspace) -> Value {
    let glb = run(ws, json!({"type": "export.gltf"}));
    let bytes = std::fs::read(ws.dir().join(glb["path"].as_str().unwrap())).unwrap();
    let json_len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    serde_json::from_slice(&bytes[20..20 + json_len]).unwrap()
}

#[test]
fn a_garment_shows_its_fabrics_weave_until_it_has_its_own() {
    let (_dir, mut ws) = shirt();
    let summary = run(&mut ws, json!({"type": "project.summary"}));
    let g = &summary["garments"][0];
    assert_eq!(g["relief"]["source"], json!({"weave": "plain"}));
    assert_eq!(g["own_relief"], false);
    // Denim: its twill.
    run(
        &mut ws,
        json!({"type": "garment.set_fabric", "fabric": "denim"}),
    );
    let summary = run(&mut ws, json!({"type": "project.summary"}));
    assert_eq!(
        summary["garments"][0]["relief"]["source"],
        json!({"weave": "twill"})
    );
    // Its own satin, at its usual repeat, half as strong.
    run(
        &mut ws,
        json!({"type": "garment.set_relief", "relief": {"weave": "satin"}, "strength": 0.5}),
    );
    let summary = run(&mut ws, json!({"type": "project.summary"}));
    let g = &summary["garments"][0];
    assert_eq!(g["own_relief"], true);
    assert_eq!(g["relief"]["width_mm"], 0.75);
    assert_eq!(g["relief"]["strength"], 0.5);
    // Smooth: nothing to draw.
    run(
        &mut ws,
        json!({"type": "garment.set_relief", "relief": {"weave": "satin"}, "strength": 0}),
    );
    let project = ws.session().project().clone();
    assert!(Reliefs::default().all(&project, Some(ws.dir())).is_empty());
    run(&mut ws, json!({"type": "garment.remove_relief"}));
    let summary = run(&mut ws, json!({"type": "project.summary"}));
    assert_eq!(summary["garments"][0]["own_relief"], false);
}

#[test]
fn reliefs_are_checked() {
    let (_dir, mut ws) = shirt();
    for (step, code) in [
        (json!({"relief": {"weave": "jacquard"}}), "malformed"),
        (
            json!({"relief": {"images": {}}, "width_mm": 10}),
            "invalid.empty",
        ),
        (
            json!({"relief": {"images": {"normal": "../n.png"}}, "width_mm": 10}),
            "invalid.format",
        ),
        (
            json!({"relief": {"images": {"normal": "textures/n.png"}}}),
            "invalid.empty",
        ),
        (
            json!({"relief": {"weave": "plain"}, "width_mm": 0.01}),
            "invalid.range",
        ),
        (
            json!({"relief": {"weave": "plain"}, "strength": 3}),
            "invalid.range",
        ),
    ] {
        let mut step = step;
        step["type"] = json!("garment.set_relief");
        let err = Step::from_value(step.clone())
            .map_err(|e| e.to_string())
            .and_then(|s| {
                ws.run_step(&s).map_err(|e| {
                    use r3d_core::Localizable;
                    e.message().code.to_string()
                })
            });
        let err = err.unwrap_err();
        assert!(err.contains(code) || code == "malformed", "{step}: {err}");
    }
}

#[test]
fn the_relief_follows_every_pieces_grainline() {
    let (_dir, mut ws) = shirt();
    run(
        &mut ws,
        json!({"type": "garment.set_relief", "relief": {"weave": "twill"},
            "width_mm": 2, "height_mm": 3}),
    );
    let project = ws.session().project();
    let latest = Latest::load(ws.dir(), project).unwrap();
    assert!(!latest.drape.pieces.is_empty());
    for piece in &latest.drape.pieces {
        let panel = project.panel(piece.panel).unwrap();
        let up = DVec2::from_angle(panel.grain_angle_deg.to_radians());
        let uvs = piece_uvs(project, &latest.drape, piece, 1.0);
        let rest = &latest.drape.scene.particles[piece.particles.clone()];
        assert_eq!(uvs.len(), rest.len());
        for t in piece.indices.chunks(3) {
            let p = |i: u32| {
                let r = rest[i as usize].rest;
                DVec2::new(f64::from(r.x), f64::from(r.y)) * 1000.0
            };
            let uv = |i: u32| {
                let w = uvs[i as usize];
                DVec2::new(f64::from(w[0]), f64::from(w[1]))
            };
            let (e1, e2) = (p(t[1]) - p(t[0]), p(t[2]) - p(t[0]));
            let (d1, d2) = (uv(t[1]) - uv(t[0]), uv(t[2]) - uv(t[0]));
            let det = e1.perp_dot(e2);
            if det.abs() < 1.0 {
                continue;
            }
            let grad = |a: f64, b: f64| DVec2::new(a * e2.y - b * e1.y, b * e1.x - a * e2.x) / det;
            let (gu, gv) = (grad(d1.x, d2.x), grad(d1.y, d2.y));
            // u does not change along the grain; v falls one repeat per
            // 3 mm along it; u grows one per 2 mm across.
            assert!(gu.dot(up).abs() < 2e-3, "{}", panel.name);
            assert!((-gv.dot(up) * 3.0 - 1.0).abs() < 2e-3, "{}", panel.name);
            assert!((gu.length() * 2.0 - 1.0).abs() < 2e-3, "{}", panel.name);
        }
    }
}

#[test]
fn the_gltf_carries_the_relief_and_the_users_maps() {
    let (dir, mut ws) = shirt();
    // The fabric's weave: a normal and a roughness map on TEXCOORD_1.
    let doc = gltf(&mut ws);
    let material = &doc["materials"][0];
    assert_eq!(material["normalTexture"]["texCoord"], 1);
    let pbr = &material["pbrMetallicRoughness"];
    assert_eq!(pbr["metallicRoughnessTexture"]["texCoord"], 1);
    assert!((pbr["roughnessFactor"].as_f64().unwrap() - 0.85).abs() < 1e-6);
    assert!(doc["meshes"][0]["primitives"][0]["attributes"]["TEXCOORD_1"].is_number());

    // The user's roughness map alone: the roughness itself, no normal map.
    let grey = r3d_core::Texture {
        width: 2,
        height: 2,
        rgba: [90u8, 90, 90, 255].repeat(4),
    };
    std::fs::create_dir_all(ws.dir().join("textures")).unwrap();
    std::fs::write(
        ws.dir().join("textures/r.png"),
        r3d_io::texture::encode_png(&grey),
    )
    .unwrap();
    run(
        &mut ws,
        json!({"type": "garment.set_relief",
            "relief": {"images": {"roughness": "textures/r.png"}}, "width_mm": 50}),
    );
    let project = ws.session().project().clone();
    let reliefs = Reliefs::default().all(&project, Some(ws.dir()));
    let r = reliefs.values().next().unwrap();
    assert_eq!(r.roughness_factor, 1.0);
    assert_eq!(r.image.texture.pixel(0, 0), [128, 128, 255, 90]);
    let doc = gltf(&mut ws);
    let material = &doc["materials"][0];
    assert!(material["normalTexture"].is_null());
    assert_eq!(material["pbrMetallicRoughness"]["roughnessFactor"], 1.0);

    // Its file gone: no relief, no error.
    std::fs::remove_file(ws.dir().join("textures/r.png")).unwrap();
    assert!(Reliefs::default().all(&project, Some(ws.dir())).is_empty());
    run(&mut ws, json!({"type": "export.gltf"}));
    drop(dir);
}
