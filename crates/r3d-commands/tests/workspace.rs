#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code

use r3d_commands::{Session, Step, Workspace, workspace::WorkspaceError};
use r3d_core::{Localizable, Project};
use serde_json::{Value, json};

fn step(v: Value) -> Step {
    Step::from_value(v).unwrap()
}

#[test]
fn exports_write_inside_the_project() {
    let tmp = tempfile::tempdir().unwrap();
    let mut ws = Workspace::create(&tmp.path().join("Skirt.r3d"), "My skirt").unwrap();
    ws.run_step(&step(
        json!({"type": "panel.create_rect", "width": 400, "height": 600}),
    ))
    .unwrap();

    let out = ws.run_step(&step(json!({"type": "export.svg"}))).unwrap();
    assert_eq!(out["path"], "exports/My skirt.svg");
    assert!(ws.dir().join("exports/My skirt.svg").is_file());

    let out = ws
        .run_step(&step(
            json!({"type": "export.pdf", "path": "print/tiles.pdf", "paper": "a4"}),
        ))
        .unwrap();
    assert!(out["pages"].as_u64().unwrap() >= 4);
    assert!(ws.dir().join("print/tiles.pdf").is_file());

    let err = ws
        .run_step(&step(json!({"type": "export.svg", "path": "../evil.svg"})))
        .unwrap_err();
    assert_eq!(err.message().code, "outside_project");
    assert!(!tmp.path().join("evil.svg").exists());
}

#[test]
fn actions_need_a_project_folder() {
    let mut s = Session::new(Project::new("t"));
    let err = s
        .run_step(&step(json!({"type": "export.svg"})))
        .unwrap_err();
    assert_eq!(err.message().code, "needs_project");
}

#[test]
fn first_save_after_migration_keeps_a_backup() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("Old.r3d");
    std::fs::create_dir_all(&dir).unwrap();
    let v1 = include_str!("../../r3d-core/tests/golden/v1/sample.json");
    std::fs::write(dir.join("project.json"), v1).unwrap();

    let mut ws = Workspace::open(&dir).unwrap();
    ws.save().unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.join("project.v1.json.bak")).unwrap(),
        v1
    );
    let saved = std::fs::read_to_string(dir.join("project.json")).unwrap();
    let current = format!("\"schema_version\": {}", r3d_core::file::SCHEMA_VERSION);
    assert!(saved.contains(&current));
    // A second open is current: no new backup needed.
    assert!(Workspace::open(&dir).is_ok());
}

/// The avatar in a skin tone with hair exports as its parts, each with
/// its image; the hair's alpha cuts its strands out (spec 52).
#[test]
fn the_avatar_exports_with_its_skin_face_and_hair() {
    let tmp = tempfile::tempdir().unwrap();
    let mut ws = Workspace::create(&tmp.path().join("Skirt.r3d"), "Skirt").unwrap();
    for s in [
        json!({"type": "avatar.set",
            "body": {"masculinity": 0, "height_cm": 168, "bust_cm": 90, "waist_cm": 73, "hips_cm": 98}}),
        json!({"type": "avatar.set_skin", "skin": "medium"}),
        json!({"type": "avatar.set_hair", "style": "ponytail", "colour": "black"}),
        json!({"type": "template.apply", "template": "a_line_skirt"}),
    ] {
        ws.run_step(&step(s)).unwrap();
    }
    let out = ws
        .run_step(&step(json!({"type": "export.gltf", "avatar": true})))
        .unwrap();
    let glb = std::fs::read(ws.dir().join(out["path"].as_str().unwrap())).unwrap();
    let json_len = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    let doc: Value = serde_json::from_slice(&glb[20..20 + json_len]).unwrap();
    let nodes = doc["nodes"].as_array().unwrap();
    let avatar = nodes.iter().find(|n| n["name"] == "Avatar").unwrap();
    let parts: Vec<&str> = avatar["children"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            nodes[i.as_u64().unwrap() as usize]["name"]
                .as_str()
                .unwrap()
        })
        .collect();
    assert_eq!(
        parts,
        ["Avatar", "Eye", "Eye", "Hair", "Eyebrows", "Eyelashes"]
    );
    let materials = doc["materials"].as_array().unwrap();
    let hair = materials.iter().find(|m| m["name"] == "Hair").unwrap();
    assert_eq!(hair["alphaMode"], "MASK");
    assert!(hair["pbrMetallicRoughness"]["baseColorTexture"].is_object());
    let skin = materials.iter().find(|m| m["name"] == "Avatar").unwrap();
    assert!(skin["pbrMetallicRoughness"]["baseColorTexture"].is_object());
    // The two eyes share their material.
    assert_eq!(materials.iter().filter(|m| m["name"] == "Eye").count(), 1);
    if let Some(keep) = std::env::var_os("R3D_KEEP_GLB") {
        std::fs::write(keep, &glb).unwrap();
    }
}

#[test]
fn the_draped_garment_exports_as_glb_and_obj() {
    let tmp = tempfile::tempdir().unwrap();
    let mut ws = Workspace::create(&tmp.path().join("Skirt.r3d"), "Skirt").unwrap();
    ws.run_step(&step(json!({"type": "avatar.set", "preset": "Women M",
        "body": {"masculinity": 0, "height_cm": 168, "bust_cm": 90, "waist_cm": 73, "hips_cm": 98}})))
        .unwrap();
    ws.run_step(&step(
        json!({"type": "template.apply", "template": "a_line_skirt"}),
    ))
    .unwrap();

    // Before any simulation, the starting positions are exported.
    let out = ws
        .run_step(&step(json!({"type": "export.gltf", "avatar": true})))
        .unwrap();
    assert_eq!(out["drape"], "start");
    assert_eq!(out["pieces"], 3);
    let glb = std::fs::read(ws.dir().join(out["path"].as_str().unwrap())).unwrap();
    assert_eq!(&glb[0..4], b"glTF");
    let json_len = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    let doc: Value = serde_json::from_slice(&glb[20..20 + json_len]).unwrap();
    let names: Vec<&str> = doc["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|n| n["name"].as_str())
        .collect();
    assert!(
        names.contains(&"Front") && names.contains(&"Avatar"),
        "{names:?}"
    );

    // After a simulation, the drape.
    ws.run_step(&step(json!({"type": "simulate", "frames": 10})))
        .unwrap();
    let out = ws
        .run_step(&step(json!({"type": "export.obj", "path": "skirt.obj"})))
        .unwrap();
    assert_eq!(out["drape"], "simulated");
    let obj = std::fs::read_to_string(ws.dir().join("skirt.obj")).unwrap();
    assert_eq!(obj.lines().filter(|l| l.starts_with("o ")).count(), 3);
    assert!(obj.lines().any(|l| l.starts_with("vt ")));

    // The same triangles in STL, and the body with them if asked.
    let mut stl = |avatar: bool| {
        let out = ws
            .run_step(&step(json!({"type": "export.stl", "avatar": avatar})))
            .unwrap();
        assert_eq!(out["drape"], "simulated");
        std::fs::read(ws.dir().join(out["path"].as_str().unwrap())).unwrap()
    };
    let faces = obj.lines().filter(|l| l.starts_with("f ")).count();
    assert_eq!(stl(false).len(), 84 + 50 * faces);
    assert!(stl(true).len() > 84 + 50 * faces);

    // USD in one file, or as text with its images beside it.
    let out = ws
        .run_step(&step(json!({"type": "export.usd", "avatar": true})))
        .unwrap();
    assert_eq!(out["images"], json!([]));
    let usdz = std::fs::read(ws.dir().join(out["path"].as_str().unwrap())).unwrap();
    assert_eq!(&usdz[..4], b"PK\x03\x04");
    let out = ws
        .run_step(&step(json!({"type": "export.usd", "path": "skirt.usda"})))
        .unwrap();
    assert_eq!(out["drape"], "simulated");
    let usda = std::fs::read_to_string(ws.dir().join("skirt.usda")).unwrap();
    assert_eq!(usda.matches("def Mesh ").count(), 3);
    for image in out["images"].as_array().unwrap() {
        let image = image.as_str().unwrap();
        assert!(ws.dir().join(image).is_file() && usda.contains(image));
    }

    // Moving: the cached drape stays as it was.
    let cache = ws.dir().join(r3d_commands::drape::CACHE_FILE);
    let before = std::fs::read(&cache).unwrap();
    let moving = json!({"type": "export.usd", "path": "move.usdc", "avatar": true,
        "motion": "walk", "seconds": 0.5, "fps": 25});
    let out = ws.run_step(&step(moving)).unwrap();
    // Half a second at 25 pictures a second, both ends: 0 to 13.
    assert_eq!((&out["frames"], &out["fps"]), (&json!(14), &json!(25)));
    let usdc = std::fs::read(ws.dir().join("move.usdc")).unwrap();
    assert_eq!(&usdc[..8], b"PXR-USDC");
    assert_eq!(std::fs::read(&cache).unwrap(), before);
    let both = json!({"type": "export.usd", "motion": "walk", "motion_file": "a.bvh"});
    assert!(ws.run_step(&step(both)).is_err());

    // FBX goes through the Blender installed here, if any.
    let out = ws.run_step(&step(json!({"type": "export.fbx", "path": "skirt.fbx"})));
    if r3d_commands::blender::find().is_some() {
        assert_eq!(out.unwrap()["pieces"], 3);
        let fbx = std::fs::read(ws.dir().join("skirt.fbx")).unwrap();
        assert!(!fbx.is_empty());
    } else {
        assert!(matches!(out, Err(WorkspaceError::NoBlender)));
    }
}
