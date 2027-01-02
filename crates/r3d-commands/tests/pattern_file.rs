//! Pattern files (docs/specs/41): a library pattern exported as a `.r3dp`
//! carries a manifest a pattern shop reads and a picture of its pieces,
//! imports back, and anything else is refused without a trace.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code

use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use r3d_commands::{Step, Workspace, WorkspaceError};
use r3d_core::Localizable;
use serde_json::{Value, json};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

fn step(ws: &mut Workspace, v: Value) -> Result<Value, WorkspaceError> {
    ws.run_step(&Step::from_value(v).unwrap())
}

fn run(ws: &mut Workspace, v: Value) -> Value {
    step(ws, v).unwrap()
}

fn code(e: WorkspaceError) -> &'static str {
    e.message().code
}

/// A project with the jeans in women's 34–48, saved to the library as
/// "Jeans", and exported.
fn exported_jeans(dir: &Path) -> (Workspace, std::path::PathBuf) {
    let mut ws = Workspace::create(&dir.join("P.r3d"), "P").unwrap();
    ws.set_library(Some(dir.join("library")));
    run(
        &mut ws,
        json!({"type": "avatar.set", "body": {"masculinity": 0, "height_cm": 168,
            "bust_cm": 88, "waist_cm": 70, "hips_cm": 96}}),
    );
    run(
        &mut ws,
        json!({"type": "template.apply", "template": "jeans"}),
    );
    let id = *ws.session().project().garments().keys().next().unwrap();
    let garment = serde_json::to_value(id).unwrap();
    run(
        &mut ws,
        json!({"type": "grading.use_chart", "chart": "women", "from": "34", "to": "48",
            "base": "38"}),
    );
    run(
        &mut ws,
        json!({"type": "library.save", "garment": garment, "name": "Jeans", "kind": "bottoms"}),
    );
    let out = run(&mut ws, json!({"type": "library.export", "name": "Jeans"}));
    assert_eq!(out["path"], "exports/Jeans.r3dp");
    let file = ws.dir().join("exports/Jeans.r3dp");
    (ws, file)
}

fn entries(file: &Path) -> Vec<String> {
    let zip = ZipArchive::new(File::open(file).unwrap()).unwrap();
    zip.file_names().map(|n| n.unwrap().into_owned()).collect()
}

fn entry(file: &Path, name: &str) -> Vec<u8> {
    let mut zip = ZipArchive::new(File::open(file).unwrap()).unwrap();
    let mut bytes = Vec::new();
    zip.by_name(name).unwrap().read_to_end(&mut bytes).unwrap();
    bytes
}

#[test]
fn the_jeans_file_says_what_it_is() {
    let dir = tempfile::tempdir().unwrap();
    let (_ws, file) = exported_jeans(dir.path());

    let names = entries(&file);
    assert_eq!(names[0], "manifest.json");
    assert_eq!(names[1], "preview/pieces.png");
    assert!(names.iter().any(|n| n == "pattern/project.json"));
    assert!(names.iter().any(|n| n == "pattern/library.json"));
    assert!(
        names.iter().all(|n| n == "manifest.json"
            || n == "preview/pieces.png"
            || n.starts_with("pattern/"))
    );

    let m: Value = serde_json::from_slice(&entry(&file, "manifest.json")).unwrap();
    assert_eq!(m["format"], "rustle3d.pattern");
    assert_eq!(m["version"], 2);
    assert_eq!(m["app_version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(m["name"], "Jeans");
    assert_eq!(m["kind"], "bottoms");
    assert_eq!(m["template"], "jeans");
    assert_eq!(m["object"], false);
    assert_eq!(m["to_measure"], true);
    assert_eq!(m["fabric"], "denim");
    assert!(m["color"].as_str().unwrap().starts_with('#'));
    assert_eq!(m["color"].as_str().unwrap().len(), 7);
    assert_eq!(m["print"], false);
    assert_eq!(m["chart"], "women");
    let sizes: Vec<&str> = m["sizes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap())
        .collect();
    assert_eq!(sizes, ["34", "36", "38", "40", "42", "44", "46", "48"]);
    assert_eq!(m["base_size"], "38");
    assert!(m["pieces"].as_u64().unwrap() > 10);

    // The yardage of each size is the marker of the pattern as saved (its
    // numbers come back from the file to the last digit, and a marker
    // can move with them).
    let yardage = &m["yardage"];
    let mut saved = Workspace::open(&dir.path().join("library/patterns/Jeans.r3d")).unwrap();
    for size in sizes {
        let marker = run(
            &mut saved,
            json!({"type": "marker.compute", "marker": {"sizes": [size]}}),
        );
        assert_eq!(yardage["by_size"][size], marker["yardage_m"], "size {size}");
        assert_eq!(yardage["width_mm"], marker["width_mm"]);
    }

    // The picture: a PNG of the pieces, within the limits.
    let png = entry(&file, "preview/pieces.png");
    assert_eq!(
        r3d_io::preview::png_size(png.as_slice()),
        Some((r3d_io::preview::PREVIEW_PX, r3d_io::preview::PREVIEW_PX))
    );
}

#[test]
fn a_pattern_file_imports_back() {
    let dir = tempfile::tempdir().unwrap();
    let (mut ws, _) = exported_jeans(dir.path());
    let out = run(
        &mut ws,
        json!({"type": "library.import", "path": "exports/Jeans.r3dp"}),
    );
    assert_eq!(out["name"], "Jeans 2");
    // One of version 1, from an app before the 3D view.
    let exports = ws.dir().join("exports");
    rewritten(
        &exports.join("Jeans.r3dp"),
        &exports.join("v1.r3dp"),
        |m| m["version"] = json!(1),
        None,
    );
    let old = run(
        &mut ws,
        json!({"type": "library.import", "path": "exports/v1.r3dp"}),
    );
    assert_eq!(old["name"], "Jeans 3");
    assert_eq!(out["kind"], "bottoms");
    assert_eq!(out["template"], "jeans");
    // Added to a project like the original.
    let added = run(&mut ws, json!({"type": "library.add", "name": "Jeans 2"}));
    assert!(
        added["created"][0]
            .as_str()
            .unwrap()
            .starts_with("garment:")
    );
}

#[test]
fn the_export_takes_a_pattern_file_name() {
    let dir = tempfile::tempdir().unwrap();
    let (mut ws, _) = exported_jeans(dir.path());
    let err = step(
        &mut ws,
        json!({"type": "library.export", "name": "Jeans", "path": "exports/Jeans.zip"}),
    );
    assert_eq!(code(err.unwrap_err()), "invalid.format");
}

/// The pattern file `from` rewritten as `to`: `edit` changes the manifest,
/// `extra` adds an entry.
fn rewritten(from: &Path, to: &Path, edit: impl Fn(&mut Value), extra: Option<(&str, &[u8])>) {
    let mut zip = ZipArchive::new(File::open(from).unwrap()).unwrap();
    let mut out = ZipWriter::new(File::create(to).unwrap());
    let options = SimpleFileOptions::default();
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).unwrap();
        let name = e.name().unwrap().into_owned();
        if e.is_dir() {
            out.add_directory(name, options).unwrap();
            continue;
        }
        let mut bytes = Vec::new();
        e.read_to_end(&mut bytes).unwrap();
        if name == "manifest.json" {
            let mut m: Value = serde_json::from_slice(&bytes).unwrap();
            edit(&mut m);
            bytes = serde_json::to_vec(&m).unwrap();
        }
        out.start_file(name, options).unwrap();
        out.write_all(&bytes).unwrap();
    }
    if let Some((name, bytes)) = extra {
        out.start_file(name, options).unwrap();
        out.write_all(bytes).unwrap();
    }
    out.finish().unwrap();
}

#[test]
fn anything_else_is_refused_and_nothing_added() {
    let dir = tempfile::tempdir().unwrap();
    let (mut ws, file) = exported_jeans(dir.path());
    let exports = ws.dir().join("exports");
    let import = |ws: &mut Workspace, name: &str| {
        code(
            step(
                ws,
                json!({"type": "library.import", "path": format!("exports/{name}")}),
            )
            .unwrap_err(),
        )
    };

    // A plain zip, even of the same bytes.
    std::fs::copy(&file, exports.join("Jeans.zip")).unwrap();
    assert_eq!(import(&mut ws, "Jeans.zip"), "pattern_file.invalid");

    // Another format; a newer version; an unknown one.
    rewritten(
        &file,
        &exports.join("other.r3dp"),
        |m| m["format"] = json!("x"),
        None,
    );
    assert_eq!(import(&mut ws, "other.r3dp"), "pattern_file.invalid");
    rewritten(
        &file,
        &exports.join("newer.r3dp"),
        |m| m["version"] = json!(3),
        None,
    );
    assert_eq!(import(&mut ws, "newer.r3dp"), "pattern_file.newer");
    rewritten(
        &file,
        &exports.join("v0.r3dp"),
        |m| m["version"] = json!(0),
        None,
    );
    assert_eq!(import(&mut ws, "v0.r3dp"), "pattern_file.invalid");

    // An entry outside the three allowed; one escaping the folder.
    rewritten(
        &file,
        &exports.join("extra.r3dp"),
        |_| {},
        Some(("run.sh", b"echo")),
    );
    assert_eq!(import(&mut ws, "extra.r3dp"), "pattern_file.invalid");
    rewritten(
        &file,
        &exports.join("escape.r3dp"),
        |_| {},
        Some(("pattern/../../evil.txt", b"x")),
    );
    assert_eq!(import(&mut ws, "escape.r3dp"), "pattern_file.invalid");

    // A picture that is not a PNG.
    let mut zip = ZipArchive::new(File::open(&file).unwrap()).unwrap();
    let mut out = ZipWriter::new(File::create(exports.join("picture.r3dp")).unwrap());
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).unwrap();
        let name = e.name().unwrap().into_owned();
        if e.is_dir() {
            out.add_directory(name, SimpleFileOptions::default())
                .unwrap();
            continue;
        }
        let mut bytes = Vec::new();
        e.read_to_end(&mut bytes).unwrap();
        if name == "preview/pieces.png" {
            bytes = b"<svg onload=alert(1)>".to_vec();
        }
        out.start_file(name, SimpleFileOptions::default()).unwrap();
        out.write_all(&bytes).unwrap();
    }
    out.finish().unwrap();
    assert_eq!(import(&mut ws, "picture.r3dp"), "pattern_file.invalid");

    // Nothing was added, and nothing left in the library folder.
    let list = run(&mut ws, json!({"type": "library.list"}));
    assert_eq!(list["patterns"].as_array().unwrap().len(), 1);
    let folders = std::fs::read_dir(dir.path().join("library/patterns"))
        .unwrap()
        .count();
    assert_eq!(folders, 1);
    assert!(!dir.path().join("evil.txt").exists());
}

#[test]
fn a_garment_exports_as_a_pattern_file_without_the_library() {
    let dir = tempfile::tempdir().unwrap();
    let mut ws = Workspace::create(&dir.path().join("P.r3d"), "P").unwrap();
    ws.set_library(Some(dir.path().join("library")));
    run(
        &mut ws,
        json!({"type": "template.apply", "template": "a_line_skirt"}),
    );
    let id = *ws.session().project().garments().keys().next().unwrap();
    let garment = serde_json::to_value(id).unwrap();
    let out = run(
        &mut ws,
        json!({"type": "export.pattern_file", "garment": garment, "kind": "dresses_and_skirts"}),
    );
    let path = out["path"].as_str().unwrap().to_owned();
    assert!(path.starts_with("exports/") && path.ends_with(".r3dp"));
    let file = ws.dir().join(&path);
    let manifest: Value = serde_json::from_slice(&entry(&file, "manifest.json")).unwrap();
    assert_eq!(manifest["kind"], "dresses_and_skirts");
    assert_eq!(manifest["template"], "a_line_skirt");
    // The library is not touched, and reads the file back.
    assert!(!dir.path().join("library/patterns").exists());
    let added = run(&mut ws, json!({"type": "library.import", "path": path}));
    assert_eq!(added["name"], manifest["name"]);
    // Only .r3dp.
    let e = step(
        &mut ws,
        json!({"type": "export.pattern_file", "garment": garment, "path": "exports/x.zip"}),
    )
    .unwrap_err();
    assert_eq!(code(e), "invalid.format");
}
