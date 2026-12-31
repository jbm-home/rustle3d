//! A graded pattern as a DXF and its grade rule table (`.rul`, spec 86),
//! out and back.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code

use std::path::Path;

use r3d_commands::{Step, Workspace};
use r3d_core::Project;
use r3d_geom::DVec2;
use serde_json::{Value, json};

fn run(ws: &mut Workspace, v: Value) -> Value {
    let step = Step::from_value(v.clone()).unwrap();
    ws.run_step(&step).unwrap_or_else(|e| panic!("{v}: {e}"))
}

/// `template` in the women's sizes 36 to 48, drawn in 40, 10 mm of
/// allowance and a notch on every piece.
fn graded(dir: &Path, template: &str) -> Workspace {
    let mut ws = Workspace::create(&dir.join("src.r3d"), "Été 1").unwrap();
    run(
        &mut ws,
        json!({"type": "template.apply", "template": template}),
    );
    run(
        &mut ws,
        json!({"type": "grading.use_chart", "chart": "women", "from": "36", "to": "48", "base": "40"}),
    );
    let p = ws.session().project().clone();
    for (id, panel) in p.panels() {
        if panel.mirror_of.is_some() {
            continue;
        }
        run(
            &mut ws,
            json!({"type": "panel.set_seam_allowance", "panel": id, "mm": 10}),
        );
        let edge = panel.contour[0];
        let at = p.edge_length(edge).unwrap() / 3.0;
        run(
            &mut ws,
            json!({"type": "notch.add", "edge": edge, "offset_mm": at}),
        );
    }
    ws
}

/// Export with the rule table, then import both in a new project.
fn there_and_back(dir: &Path, ws: &mut Workspace) -> (Workspace, Value) {
    let out = run(ws, json!({"type": "export.dxf", "grading": "rules"}));
    assert!(out["rules"].as_str().unwrap().ends_with(".rul"));
    let mut back = Workspace::create(&dir.join("back.r3d"), "Back").unwrap();
    let dxf = ws.dir().join(out["path"].as_str().unwrap());
    let adopted = back.adopt_pattern(&dxf).unwrap();
    assert!(adopted.rules.is_some());
    let said = run(
        &mut back,
        json!({"type": "import.pattern", "path": adopted.pattern, "rules": adopted.rules}),
    );
    (back, said)
}

/// Each piece's name and outline, its lower left corner at the origin in
/// the base size `drawn`.
fn outlines(drawn: &Project, p: &Project) -> Vec<(String, Vec<DVec2>)> {
    let mut all: Vec<(String, Vec<DVec2>)> = p
        .panels()
        .iter()
        .map(|(id, panel)| {
            let at = drawn.panel_bounding_box(*id).unwrap().min;
            let line = p.panel_outline(*id).unwrap();
            (panel.name.clone(), line.iter().map(|q| *q - at).collect())
        })
        .collect();
    all.sort_by(|a, b| a.0.cmp(&b.0));
    all
}

fn off(from: &[DVec2], line: &[DVec2]) -> f64 {
    let n = line.len();
    from.iter()
        .map(|p| {
            (0..n)
                .map(|i| r3d_geom::fit::distance_to_segment(*p, line[i], line[(i + 1) % n]))
                .fold(f64::INFINITY, f64::min)
        })
        .fold(0.0, f64::max)
}

#[test]
fn every_size_comes_back() {
    for template in ["shirt", "a_line_skirt", "trousers"] {
        let tmp = tempfile::tempdir().unwrap();
        let mut ws = graded(tmp.path(), template);
        let (back, said) = there_and_back(tmp.path(), &mut ws);
        assert_eq!(said.get("rules_left_out"), None, "{said}");
        assert_eq!(said["ungraded"], 0);
        let (from, to) = (ws.session().project(), back.session().project());
        let names = |p: &Project| -> Vec<String> {
            let g = p.grading().unwrap();
            g.sizes.iter().map(|s| s.name.clone()).collect()
        };
        assert_eq!(names(from), names(to));
        assert_eq!(from.grading().unwrap().base, to.grading().unwrap().base);
        for k in 0..names(from).len() {
            let sent = outlines(from, &from.at_size(k));
            let got = outlines(to, &to.at_size(k));
            assert_eq!(sent.len(), got.len());
            let mut worst = 0.0f64;
            for ((name, a), (other, b)) in sent.iter().zip(&got) {
                assert_eq!(name, other);
                // Pieces of one name (two cuffs) are alike.
                worst = worst.max(off(a, b)).max(off(b, a));
            }
            eprintln!("{template} size {k}: {worst:.3} mm");
            assert!(worst < 0.1, "{template} size {k}: {worst} mm");
        }
        let edges = |p: &Project| p.edges().len();
        eprintln!("{template}: {} edges, {} back", edges(from), edges(to));
        // Drawn as one curve, back as one.
        assert!(4 * edges(to) <= 6 * edges(from));
        // One undo step takes it all away.
        let mut back = back;
        run(&mut back, json!({"type": "history.undo"}));
        assert!(back.session().project().grading().is_none());
        assert!(back.session().project().panels().is_empty());
        run(&mut back, json!({"type": "history.redo"}));
        assert_eq!(back.session().project().grading().unwrap().sizes.len(), 7);
    }
}

fn data(name: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/data")
            .join(name),
    )
    .unwrap()
}

/// The pair written by hand, its table changed by `change`, imported.
fn by_hand(change: impl Fn(String) -> String) -> (Workspace, Value, tempfile::TempDir) {
    pair(|dxf| dxf, change)
}

fn pair(
    drawing: impl Fn(String) -> String,
    change: impl Fn(String) -> String,
) -> (Workspace, Value, tempfile::TempDir) {
    let tmp = tempfile::tempdir().unwrap();
    let mut ws = Workspace::create(&tmp.path().join("P.r3d"), "P").unwrap();
    let imports = ws.dir().join("imports");
    std::fs::create_dir_all(&imports).unwrap();
    let dxf = drawing(String::from_utf8(data("graded-panel.dxf")).unwrap());
    std::fs::write(imports.join("p.dxf"), dxf).unwrap();
    let table = change(String::from_utf8(data("graded-panel.rul")).unwrap());
    std::fs::write(imports.join("p.rul"), table).unwrap();
    let said = run(
        &mut ws,
        json!({"type": "import.pattern", "path": "imports/p.dxf"}),
    );
    (ws, said, tmp)
}

/// In inches, the rules' X up the piece, a point without a rule between two
/// that have one, an alternate rule given: read as the standard says.
#[test]
fn a_pair_written_by_hand_is_read() {
    let (ws, said, _tmp) = by_hand(|t| t);
    assert_eq!(said["sizes"], json!(["6", "8", "10"]), "{said}");
    let p = ws.session().project();
    assert_eq!(p.grading().unwrap().base, 1);
    let largest = p.at_size(2);
    let id = *p.panels().keys().next().unwrap();
    let bb = |p: &Project| p.panel_bounding_box(id).unwrap();
    let (was, is) = (bb(p), bb(&largest));
    let inch = |v: DVec2| v / 25.4;
    assert!(inch(was.max - was.min).distance(DVec2::new(10.0, 8.0)) < 1e-6);
    // Half an inch wider to the right, a quarter higher.
    assert!(inch(is.max - was.max).distance(DVec2::new(0.5, 0.25)) < 1e-6);
    assert!(is.min.distance(was.min) < 1e-6);
}

/// The same piece inserted turned over: it grows to the other side.
#[test]
fn a_piece_turned_over_grows_turned_over() {
    let insert = "INSERT\n8\n1\n2\nPANEL\n";
    let (ws, said, _tmp) = pair(
        |dxf| {
            assert!(dxf.contains(insert));
            dxf.replace(insert, &format!("{insert}41\n-1\n42\n1\n"))
        },
        |t| t,
    );
    assert!(said.get("rules_left_out").is_none(), "{said}");
    let p = ws.session().project();
    let id = *p.panels().keys().next().unwrap();
    let was = p.panel_bounding_box(id).unwrap();
    let is = p.at_size(2).panel_bounding_box(id).unwrap();
    assert!(((is.min - was.min) / 25.4).distance(DVec2::new(-0.5, 0.0)) < 1e-6);
    assert!(((is.max - was.max) / 25.4).distance(DVec2::new(0.0, 0.25)) < 1e-6);
}

#[test]
fn without_a_sound_table_the_pattern_comes_in_one_size() {
    for (from, to, code) in [
        ("SAMPLE SIZE: 8", "SAMPLE SIZE: 9", "rules.malformed"),
        ("RULE: DELTA 3", "RULE: DELTA 33", "rules.missing_rule"),
        ("TABLE: Missy", "TABLE: Junior", "rules.other_table"),
    ] {
        let (ws, said, _tmp) = by_hand(|t| {
            assert!(t.contains(from));
            t.replace(from, to)
        });
        assert_eq!(said["rules_left_out"]["code"], code, "{said}");
        assert_eq!(said["panels"].as_array().unwrap().len(), 1);
        assert!(ws.session().project().grading().is_none());
    }
    let half = |t: String| t[..t.len() / 2].to_owned();
    assert_eq!(by_hand(half).1["rules_left_out"]["code"], "rules.malformed");
}

/// A project keeps the size range it has.
#[test]
fn a_project_with_sizes_takes_one() {
    let (mut ws, _, _tmp) = by_hand(|t| t);
    let before = ws.session().project().grading().cloned();
    let said = run(
        &mut ws,
        json!({"type": "import.pattern", "path": "imports/p.dxf"}),
    );
    assert_eq!(said["rules_left_out"]["code"], "invalid.has_sizes");
    assert_eq!(ws.session().project().grading().cloned(), before);
    assert_eq!(ws.session().project().panels().len(), 2);
}

#[test]
fn rules_need_a_range_and_take_all_of_it() {
    let tmp = tempfile::tempdir().unwrap();
    let mut ws = Workspace::create(&tmp.path().join("P.r3d"), "P").unwrap();
    run(
        &mut ws,
        json!({"type": "template.apply", "template": "a_line_skirt"}),
    );
    let mut refused = |v: Value| {
        let e = ws.run_step(&Step::from_value(v).unwrap()).unwrap_err();
        r3d_core::Localizable::message(&e).code
    };
    let rules = json!({"type": "export.dxf", "grading": "rules"});
    assert_eq!(refused(rules), "invalid.no_sizes");
    let some = json!({"type": "export.dxf", "grading": "rules", "sizes": ["40"]});
    assert_eq!(refused(some), "invalid.every_size");
}
