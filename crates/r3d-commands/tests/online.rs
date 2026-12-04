//! The online pattern library (docs/specs/47): a catalogue built from
//! pattern files lists them, a download lands in My patterns and is shown
//! as added, an update replaces it under the user's name for it, and a
//! catalogue or file that is not what it says is refused without a trace.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use r3d_commands::online::{self, OnlineLibrary};
use r3d_commands::{Step, Workspace, WorkspaceError};
use r3d_core::Localizable;
use serde_json::{Value, json};

fn step(ws: &mut Workspace, v: Value) -> Result<Value, WorkspaceError> {
    ws.run_step(&Step::from_value(v).unwrap())
}

fn run(ws: &mut Workspace, v: Value) -> Value {
    step(ws, v).unwrap()
}

fn code(e: WorkspaceError) -> &'static str {
    e.message().code
}

/// A project whose skirt is saved as `name` in the library `lib` and
/// exported as `<name>.r3dp`; returns the file.
fn exported(dir: &Path, lib: &Path, name: &str, template: &str) -> PathBuf {
    static MADE: AtomicUsize = AtomicUsize::new(0);
    let n = MADE.fetch_add(1, Ordering::Relaxed);
    let mut ws = Workspace::create(&dir.join(format!("p{n}.r3d")), name).unwrap();
    ws.set_library(Some(lib.to_path_buf()));
    run(
        &mut ws,
        json!({"type": "template.apply", "template": template}),
    );
    let id = *ws.session().project().garments().keys().next().unwrap();
    let garment = serde_json::to_value(id).unwrap();
    run(
        &mut ws,
        json!({"type": "library.save", "garment": garment, "name": name,
            "kind": "dresses_and_skirts", "replace": true}),
    );
    let out = run(&mut ws, json!({"type": "library.export", "name": name}));
    ws.dir().join(out["path"].as_str().unwrap())
}

/// A catalogue folder of an A-line skirt ("Jupe Évasée") and a straight
/// one, built from the maintainer's library; and a user's project bound
/// to it with an empty library of their own.
fn catalogue(dir: &Path) -> (Workspace, PathBuf) {
    let maintainer = dir.join("maintainer");
    let files = [
        exported(dir, &maintainer, "Jupe Évasée", "a_line_skirt"),
        exported(dir, &maintainer, "Straight", "straight_skirt"),
    ];
    let site = dir.join("site");
    online::build(&files, &site).unwrap();
    let mut ws = Workspace::create(&dir.join("Mine.r3d"), "Mine").unwrap();
    ws.set_library(Some(dir.join("user")));
    ws.set_online(Some(site.to_string_lossy().into_owned()));
    (ws, site)
}

fn index(site: &Path) -> Value {
    serde_json::from_slice(&fs::read(site.join("index.json")).unwrap()).unwrap()
}

fn write_index(site: &Path, v: &Value) {
    fs::write(site.join("index.json"), serde_json::to_vec(v).unwrap()).unwrap();
}

#[test]
fn a_catalogue_is_listed_downloaded_and_added() {
    let dir = tempfile::tempdir().unwrap();
    let (mut ws, site) = catalogue(dir.path());

    let idx = index(&site);
    assert_eq!(idx["format"], "rustle3d.library");
    assert_eq!(idx["version"], 1);
    let first = &idx["patterns"][0];
    assert_eq!(first["id"], "jupe-evasee");
    assert_eq!(first["file"], "jupe-evasee.r3dp");
    assert_eq!(first["manifest"]["name"], "Jupe Évasée");
    assert!(site.join("jupe-evasee.png").is_file());

    let list = run(&mut ws, json!({"type": "library.online"}));
    let patterns = list["patterns"].as_array().unwrap();
    assert_eq!(patterns.len(), 2);
    assert_eq!(patterns[0]["name"], "Jupe Évasée");
    assert_eq!(patterns[0]["kind"], "dresses_and_skirts");
    assert_eq!(patterns[0]["newer_app"], false);
    assert_eq!(patterns[0]["added"], Value::Null);
    let picture = ws
        .online()
        .picture(patterns[0]["picture"].as_str().unwrap())
        .unwrap();
    assert_eq!(&picture[1..4], b"PNG");

    let added = run(
        &mut ws,
        json!({"type": "library.download", "id": "jupe-evasee"}),
    );
    assert_eq!(added["name"], "Jupe Évasée");
    assert_eq!(added["online"]["id"], "jupe-evasee");
    let list = run(&mut ws, json!({"type": "library.online"}));
    assert_eq!(list["patterns"][0]["added"], "Jupe Évasée");
    assert_eq!(list["patterns"][0]["update"], false);
    assert_eq!(list["patterns"][1]["added"], Value::Null);

    // It is one of My patterns: added to the project like the others.
    run(
        &mut ws,
        json!({"type": "library.add", "name": "Jupe Évasée"}),
    );
    assert!(!ws.session().project().panels().is_empty());
    // Nothing left of the download.
    let leftovers = fs::read_dir(dir.path().join("user/patterns"))
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with('.')
        })
        .count();
    assert_eq!(leftovers, 0);
}

#[test]
fn an_update_replaces_the_download_under_the_users_name() {
    let dir = tempfile::tempdir().unwrap();
    let (mut ws, site) = catalogue(dir.path());
    run(
        &mut ws,
        json!({"type": "library.download", "id": "straight"}),
    );
    run(
        &mut ws,
        json!({"type": "library.rename", "name": "Straight", "to": "My skirt"}),
    );

    // The maintainer publishes a new straight skirt under the same id.
    let file = exported(
        dir.path(),
        &dir.path().join("maintainer"),
        "Straight",
        "a_line_skirt",
    );
    let other = exported(
        dir.path(),
        &dir.path().join("maintainer"),
        "Jupe Évasée",
        "a_line_skirt",
    );
    online::build(&[other, file], &site).unwrap();
    let list = run(&mut ws, json!({"type": "library.online"}));
    assert_eq!(list["patterns"][1]["added"], "My skirt");
    assert_eq!(list["patterns"][1]["update"], true);

    let updated = run(
        &mut ws,
        json!({"type": "library.download", "id": "straight"}),
    );
    assert_eq!(updated["name"], "My skirt");
    let mine = run(&mut ws, json!({"type": "library.list"}));
    assert_eq!(mine["patterns"].as_array().unwrap().len(), 1);
    let list = run(&mut ws, json!({"type": "library.online"}));
    assert_eq!(list["patterns"][1]["update"], false);
}

#[test]
fn what_is_not_as_described_is_refused_without_a_trace() {
    let dir = tempfile::tempdir().unwrap();
    let (mut ws, site) = catalogue(dir.path());
    let good = index(&site);
    let user = dir.path().join("user");
    let nothing_added = |ws: &mut Workspace| {
        let mine = run(ws, json!({"type": "library.list"}));
        assert!(mine["patterns"].as_array().unwrap().is_empty());
        let stray = fs::read_dir(user.join("patterns"))
            .map(|d| d.count())
            .unwrap_or(0);
        assert_eq!(stray, 0);
    };

    // A file that is not the one the index describes.
    let mut tampered = good.clone();
    tampered["patterns"][0]["sha256"] = json!("0".repeat(64));
    write_index(&site, &tampered);
    let e = step(
        &mut ws,
        json!({"type": "library.download", "id": "jupe-evasee"}),
    )
    .unwrap_err();
    assert_eq!(code(e), "online.invalid");
    let mut tampered = good.clone();
    tampered["patterns"][0]["bytes"] = json!(10);
    write_index(&site, &tampered);
    let e = step(
        &mut ws,
        json!({"type": "library.download", "id": "jupe-evasee"}),
    )
    .unwrap_err();
    assert_eq!(code(e), "online.invalid");
    nothing_added(&mut ws);

    // Ids and files that would leave the catalogue are left out.
    let mut tampered = good.clone();
    tampered["patterns"][0]["id"] = json!("../evil");
    tampered["patterns"][1]["file"] = json!("../straight.r3dp");
    write_index(&site, &tampered);
    let list = run(&mut ws, json!({"type": "library.online"}));
    assert!(list["patterns"].as_array().unwrap().is_empty());
    let e = step(
        &mut ws,
        json!({"type": "library.download", "id": "../evil"}),
    )
    .unwrap_err();
    assert_eq!(code(e), "online.missing");

    // Another format, a newer version.
    let mut tampered = good.clone();
    tampered["format"] = json!("someone.else");
    write_index(&site, &tampered);
    let e = step(&mut ws, json!({"type": "library.online"})).unwrap_err();
    assert_eq!(code(e), "online.invalid");
    let mut tampered = good.clone();
    tampered["version"] = json!(2);
    write_index(&site, &tampered);
    let e = step(&mut ws, json!({"type": "library.online"})).unwrap_err();
    assert_eq!(code(e), "online.newer");

    // A pattern written by a newer app is listed, not downloaded.
    let mut tampered = good.clone();
    tampered["patterns"][0]["manifest"]["app_version"] = json!("99.1.1");
    write_index(&site, &tampered);
    let list = run(&mut ws, json!({"type": "library.online"}));
    assert_eq!(list["patterns"][0]["newer_app"], true);
    let e = step(
        &mut ws,
        json!({"type": "library.download", "id": "jupe-evasee"}),
    )
    .unwrap_err();
    assert_eq!(code(e), "online.pattern_newer");
    nothing_added(&mut ws);

    // No catalogue there at all.
    ws.set_online(Some(
        dir.path().join("nowhere").to_string_lossy().into_owned(),
    ));
    let e = step(&mut ws, json!({"type": "library.online"})).unwrap_err();
    assert_eq!(code(e), "read_failed");
}

#[test]
fn sources_versions_and_ids() {
    assert!(online::is_newer("26.12.10", "26.12.9"));
    assert!(online::is_newer("27.1.1", "26.12.31"));
    assert!(!online::is_newer("26.12.2", "26.12.2"));
    assert!(!online::is_newer("x", "26.12.2"));
    assert_eq!(online::catalogue_id("Robe Asym"), "robe-asym");
    assert_eq!(online::catalogue_id("  Jupe  Été!"), "jupe-ete");
    // An unreachable site is said so.
    let e = OnlineLibrary::new("http://127.0.0.1:9/library/v1/index.json")
        .entries()
        .unwrap_err();
    assert_eq!(code(e), "online.unreachable");
}
