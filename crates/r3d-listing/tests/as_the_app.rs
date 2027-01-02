#![allow(clippy::unwrap_used, clippy::panic)] // test code
//! The marketplace reads a pattern file as the app does (spec 92): the
//! same PDF to the byte, the same refusals.

use std::io::{Cursor, Read, Write};
use std::path::Path;

use r3d_commands::{Step, Workspace, WorkspaceError};
use r3d_core::Localizable;
use r3d_listing::PatternFile;
use serde_json::{Value, json};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

fn step(ws: &mut Workspace, v: Value) -> Result<Value, WorkspaceError> {
    ws.run_step(&Step::from_value(v).unwrap())
}

fn run(ws: &mut Workspace, v: Value) -> Value {
    step(ws, v).unwrap()
}

/// The jeans in women's 34–48 in the library, and their pattern file.
fn jeans(dir: &Path) -> (Workspace, Vec<u8>) {
    let mut ws = Workspace::create(&dir.join("P.r3d"), "P").unwrap();
    ws.set_library(Some(dir.join("library")));
    for v in [
        json!({"type": "avatar.set", "body": {"masculinity": 0, "height_cm": 168,
            "bust_cm": 88, "waist_cm": 70, "hips_cm": 96}}),
        json!({"type": "template.apply", "template": "jeans"}),
        json!({"type": "grading.use_chart", "chart": "women", "from": "34", "to": "48",
            "base": "38"}),
    ] {
        run(&mut ws, v);
    }
    let garment = serde_json::to_value(ws.session().project().garments().keys().next()).unwrap();
    run(
        &mut ws,
        json!({"type": "library.save", "garment": garment, "name": "Jeans", "kind": "bottoms"}),
    );
    let out = run(&mut ws, json!({"type": "library.export", "name": "Jeans"}));
    let bytes = std::fs::read(ws.dir().join(out["path"].as_str().unwrap())).unwrap();
    (ws, bytes)
}

#[test]
fn the_pdf_is_the_apps_to_the_byte() {
    let dir = tempfile::tempdir().unwrap();
    let (_ws, bytes) = jeans(dir.path());
    let file = PatternFile::new(bytes).unwrap();
    let manifest: Value = serde_json::from_str(&file.manifest()).unwrap();
    let all: Vec<String> = serde_json::from_value(manifest["sizes"].clone()).unwrap();
    assert_eq!(all.len(), 8);
    assert!(file.picture().starts_with(b"\x89PNG") && file.view().is_none());

    let mut app = Workspace::open(&dir.path().join("library/patterns/Jeans.r3d")).unwrap();
    let mut wanted: Vec<(&str, Option<Vec<String>>)> = vec![
        ("a4", None),
        ("letter", Some(all.clone())),
        ("single", Some(all.clone())),
        ("a4", Some(all.clone())),
    ];
    wanted.extend(all.iter().map(|s| ("a4", Some(vec![s.clone()]))));
    for (paper, sizes) in wanted {
        let out = run(
            &mut app,
            json!({"type": "export.pdf", "paper": paper, "sizes": sizes}),
        );
        let theirs = std::fs::read(app.dir().join(out["path"].as_str().unwrap())).unwrap();
        let ours = file.pdf(paper, sizes.clone()).unwrap();
        assert!(ours == theirs, "{paper} {sizes:?}");
    }
    assert_eq!(file.pdf("a5", None).unwrap_err().code(), "invalid.format");
    assert!(file.pdf("a4", Some(vec!["XXL".into()])).is_err());
}

/// The pattern file `bytes` with its entries as `edit` leaves them, and
/// `extra` ones.
fn rewritten(
    bytes: &[u8],
    edit: impl Fn(&str, Vec<u8>) -> Option<Vec<u8>>,
    extra: &[(&str, &[u8])],
) -> Vec<u8> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    let mut add = |name: &str, bytes: &[u8]| {
        out.start_file(name, SimpleFileOptions::default()).unwrap();
        out.write_all(bytes).unwrap();
    };
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).unwrap();
        let name = e.name().unwrap().into_owned();
        let mut bytes = Vec::new();
        e.read_to_end(&mut bytes).unwrap();
        if let Some(bytes) = edit(&name, bytes) {
            add(&name, &bytes);
        }
    }
    for (name, bytes) in extra {
        add(name, bytes);
    }
    out.finish().unwrap().into_inner()
}

/// A GLB of the document `doc`.
fn glb(doc: &Value) -> Vec<u8> {
    let mut text = doc.to_string();
    while !text.len().is_multiple_of(4) {
        text.push(' ');
    }
    let word = |n: usize| (n as u32).to_le_bytes();
    let mut out = b"glTF".to_vec();
    out.extend(word(2));
    out.extend(word(20 + text.len()));
    out.extend(word(text.len()));
    out.extend(b"JSON");
    out.extend(text.as_bytes());
    out
}

#[test]
fn what_a_file_says_of_itself_is_made_again_from_its_pattern() {
    let dir = tempfile::tempdir().unwrap();
    let (_ws, good) = jeans(dir.path());
    let lying = rewritten(
        &good,
        |name, bytes| {
            if name != "manifest.json" {
                return Some(bytes);
            }
            let mut m: Value = serde_json::from_slice(&bytes).unwrap();
            m["name"] = json!("<img src=x onerror=alert(1)>");
            m["sizes"] = json!(["XXXL"]);
            m["pieces"] = json!(9999);
            Some(serde_json::to_vec(&m).unwrap())
        },
        &[],
    );
    assert_eq!(
        PatternFile::new(lying).unwrap().manifest(),
        PatternFile::new(good).unwrap().manifest()
    );
}

#[test]
fn what_an_import_refuses_is_refused_for_the_same_reason() {
    let dir = tempfile::tempdir().unwrap();
    let (mut ws, good) = jeans(dir.path());
    let manifest = |key: &'static str, value: Value| {
        rewritten(
            &good,
            |name, bytes| {
                if name != "manifest.json" {
                    return Some(bytes);
                }
                let mut m: Value = serde_json::from_slice(&bytes).unwrap();
                m[key] = value.clone();
                Some(serde_json::to_vec(&m).unwrap())
            },
            &[],
        )
    };
    let without =
        |gone: &'static str| rewritten(&good, |name, bytes| (name != gone).then_some(bytes), &[]);
    let with = |name: &str, bytes: &[u8]| rewritten(&good, |_, b| Some(b), &[(name, bytes)]);
    let project = |text: &'static str| {
        rewritten(
            &good,
            |name, bytes| {
                Some(if name == "pattern/project.json" {
                    text.into()
                } else {
                    bytes
                })
            },
            &[],
        )
    };
    let cases = [
        ("not a zip", b"hello".to_vec()),
        ("cut short", good[..good.len() / 2].to_vec()),
        ("another format", manifest("format", json!("x"))),
        ("newer", manifest("version", json!(99))),
        ("no version", manifest("version", json!(0))),
        ("no manifest", without("manifest.json")),
        ("no project", without("pattern/project.json")),
        ("a program", with("run.sh", b"echo")),
        ("outside", with("pattern/../../evil.txt", b"x")),
        (
            "a view that is not one",
            with("preview/garment.glb", b"<svg>"),
        ),
        (
            "a view that fetches",
            with(
                "preview/garment.glb",
                &glb(&json!({"images": [{"uri": "https://example.com/a.png"}]})),
            ),
        ),
        (
            "a view to decode otherwise",
            with(
                "preview/garment.glb",
                &glb(&json!({"extensionsUsed": ["KHR_draco_mesh_compression"]})),
            ),
        ),
        ("a picture too heavy", {
            let small = without("preview/pieces.png");
            let mut picture = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01".to_vec();
            picture.resize(20 << 20, 0);
            rewritten(&small, |_, b| Some(b), &[("preview/pieces.png", &picture)])
        }),
        ("no picture", without("preview/pieces.png")),
        ("a pattern too heavy", {
            let small = without("pattern/project.json");
            let spaces = vec![b' '; 40 << 20];
            rewritten(&small, |_, b| Some(b), &[("pattern/project.json", &spaces)])
        }),
        // One file here, another once unpacked.
        ("another case", with("pattern/PROJECT.JSON", b"{}")),
        ("a long s", with("pattern/project.j\u{17f}on", b"{}")),
        ("an end dropped", with("pattern/project.json.", b"{}")),
        ("a part of a file", with("pattern/project.json:x", b"{}")),
        ("a file as a folder", with("pattern/library.json/", b"")),
        ("a link", {
            let small = without("pattern/project.json");
            let mut zip = ZipWriter::new_append(Cursor::new(small)).unwrap();
            zip.add_symlink(
                "pattern/project.json",
                "library.json",
                SimpleFileOptions::default(),
            )
            .unwrap();
            zip.finish().unwrap().into_inner()
        }),
        ("a project that is not one", project("{}")),
        ("a project that is not JSON", project("nothing")),
    ];
    for (what, bytes) in cases {
        let name = "exports/case.r3dp";
        std::fs::write(ws.dir().join(name), &bytes).unwrap();
        let theirs = step(&mut ws, json!({"type": "library.import", "path": name}))
            .unwrap_err()
            .message()
            .code
            .to_string();
        let ours = PatternFile::new(bytes).unwrap_err().code();
        assert_eq!(ours, theirs, "{what}");
    }
}
