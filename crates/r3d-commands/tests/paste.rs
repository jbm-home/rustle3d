//! Semantic copy and paste: pieces come with their seams, notches,
//! internal lines, pins, grade rules and mirror links.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code

use r3d_commands::{CommandError, Session, Step};
use r3d_core::{Localizable, Project};
use serde_json::{Value, json};

fn run(s: &mut Session, step: Value) -> Result<Value, CommandError> {
    s.run_step(&Step::from_value(step)?)
}

/// A graded project with the T-shirt: front, back and sleeves, sewn.
fn t_shirt() -> Session {
    let mut s = Session::new(Project::new("t"));
    run(
        &mut s,
        json!({"type": "grading.use_chart", "chart": "women", "from": "36", "to": "44", "base": "40"}),
    )
    .unwrap();
    run(
        &mut s,
        json!({"type": "template.apply", "template": "t_shirt"}),
    )
    .unwrap();
    s
}

fn ids(v: &Value, prefix: &str) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .filter_map(|x| x.as_str())
        .filter(|x| x.starts_with(prefix))
        .map(str::to_owned)
        .collect()
}

#[test]
fn two_sewn_pieces_paste_with_their_seam() {
    let mut s = t_shirt();
    let seams = run(&mut s, json!({"type": "seam.list"})).unwrap();
    // Two pieces sewn together: the first seam's.
    let seam = &seams[0];
    let edge_panel = |s: &mut Session, edge: &Value| {
        let panels = run(s, json!({"type": "panel.list"})).unwrap();
        panels
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["id"].as_str().unwrap().to_owned())
            .find(|id| {
                let got = run(s, json!({"type": "panel.get", "panel": id})).unwrap();
                got["edges"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|e| &e["id"] == edge)
            })
            .unwrap()
    };
    let a = edge_panel(&mut s, &seam["a"]["edge"]);
    let b = edge_panel(&mut s, &seam["b"]["edge"]);
    assert_ne!(a, b);
    let clip = run(&mut s, json!({"type": "panel.copy", "panels": [a, b]})).unwrap();
    let before = s.project().clone();

    let out = run(&mut s, json!({"type": "panel.paste", "clip": clip})).unwrap();
    let created = &out["created"];
    let new_panels = ids(created, "panel:");
    assert_eq!(new_panels.len(), 2);
    // Every seam between the two came along; none to the other pieces.
    let between = before
        .seams()
        .values()
        .filter(|sm| {
            [sm.a.edges[0], sm.b.edges[0]].iter().all(|e| {
                let p = before.edge(*e).unwrap().panel.to_string();
                p == a || p == b
            })
        })
        .count();
    assert!(between >= 1);
    assert_eq!(ids(created, "seam:").len(), between);
    let p = s.project();
    assert_eq!(p.seams().len(), before.seams().len() + between);
    // Grade rules came along (same sizes), so every size is drawn.
    let new: r3d_core::PanelId = new_panels[0].parse().unwrap();
    assert!(
        p.points()
            .values()
            .any(|pt| pt.panel == new && !pt.grade.is_empty())
    );
    // Pasted beside the originals: they would start in the same place
    // around the body, so they are left unplaced.
    assert!(p.panel(new).unwrap().placement.is_none());
    // To the right of every other piece.
    let right = before
        .panels()
        .keys()
        .filter_map(|id| before.panel_bounding_box(*id))
        .map(|b| b.max.x)
        .fold(f64::MIN, f64::max);
    assert!(p.panel_bounding_box(new).unwrap().min.x > right);
    p.check_integrity().unwrap();
}

#[test]
fn pieces_paste_into_another_project() {
    let mut src = t_shirt();
    let panels: Vec<String> = src
        .project()
        .panels()
        .keys()
        .map(ToString::to_string)
        .collect();
    let clip = run(&mut src, json!({"type": "panel.copy", "panels": panels})).unwrap();
    // Through text, as on the clipboard.
    let clip: Value = serde_json::from_str(&clip.to_string()).unwrap();

    let mut dst = Session::new(Project::new("other"));
    run(
        &mut dst,
        json!({"type": "panel.paste", "clip": clip, "offset": [0, 0]}),
    )
    .unwrap();
    let (a, b) = (src.project(), dst.project());
    assert_eq!(b.panels().len(), a.panels().len());
    assert_eq!(b.seams().len(), a.seams().len());
    assert_eq!(b.notches().len(), a.notches().len());
    // Placed around the body as in the source: ready to drape.
    assert!(b.panels().values().all(|p| p.placement.is_some()));
    // No size range here: the grade rules are dropped.
    assert!(b.points().values().all(|p| p.grade.is_empty()));
    // The same outlines, at the same place.
    let area = |p: &Project| -> f64 {
        p.panels()
            .keys()
            .filter_map(|id| p.panel_bounding_box(*id))
            .map(|b| (b.max - b.min).element_product())
            .sum()
    };
    assert!((area(a) - area(b)).abs() < 1e-6);
}

#[test]
fn a_bad_clip_changes_nothing() {
    let mut s = t_shirt();
    let before = s.project().clone();
    for (clip, code) in [
        (json!({"nope": 1}), "malformed"),
        (json!([1, 2]), "malformed"),
    ] {
        let err = run(&mut s, json!({"type": "panel.paste", "clip": clip})).unwrap_err();
        assert_eq!(err.message().code, code);
    }
    let panel = s.project().panels().keys().next().unwrap().to_string();
    let mut clip = run(&mut s, json!({"type": "panel.copy", "panels": [panel]})).unwrap();
    clip["version"] = json!(1);
    let err = run(&mut s, json!({"type": "panel.paste", "clip": clip})).unwrap_err();
    assert_eq!(err.message().code, "malformed");
    assert_eq!(s.project(), &before);
    let err = run(&mut s, json!({"type": "panel.copy", "panels": []})).unwrap_err();
    assert_eq!(err.message().code, "invalid.empty");
}

#[test]
fn a_mirror_link_pastes_when_its_source_comes_too() {
    let mut s = Session::new(Project::new("t"));
    let rect = run(
        &mut s,
        json!({"type": "panel.create_rect", "width": 100, "height": 200}),
    )
    .unwrap();
    let source = rect["created"][0].as_str().unwrap().to_owned();
    let copy = run(&mut s, json!({"type": "panel.mirror", "panel": source})).unwrap();
    let copy = copy["created"][0].as_str().unwrap().to_owned();

    let both = run(
        &mut s,
        json!({"type": "panel.copy", "panels": [source, copy]}),
    )
    .unwrap();
    run(&mut s, json!({"type": "panel.paste", "clip": both})).unwrap();
    let linked = |p: &Project| {
        p.panels()
            .values()
            .filter(|p| p.mirror_of.is_some())
            .count()
    };
    assert_eq!(linked(s.project()), 2);

    // The copy alone: it is no longer linked (its source stays behind).
    let alone = run(&mut s, json!({"type": "panel.copy", "panels": [copy]})).unwrap();
    run(&mut s, json!({"type": "panel.paste", "clip": alone})).unwrap();
    assert_eq!(linked(s.project()), 2);
    s.project().check_integrity().unwrap();
}

/// A front placed by a line of the pattern, with a pocket's button and its
/// hole on it, and another button closing on a second piece.
fn buttoned() -> (Session, String, String) {
    let mut s = Session::new(Project::new("t"));
    let mut rect = |name: &str, x: f64| {
        let out = run(
            &mut s,
            json!({"type": "panel.create_rect", "name": name, "origin": [x, 0], "width": 100, "height": 200}),
        )
        .unwrap();
        out["created"][0].as_str().unwrap().to_owned()
    };
    let (front, other) = (rect("Front", 0.0), rect("Other", 200.0));
    for step in [
        json!({"type": "panel.place", "panel": front, "angle_deg": 0, "top_cm": 100, "centre_x_mm": 90}),
        json!({"type": "button.add", "panel": front, "at": [20, 50], "hole_panel": front, "hole_at": [60, 50]}),
        json!({"type": "button.add", "panel": front, "at": [20, 90], "hole_panel": other, "hole_at": [220, 90]}),
    ] {
        run(&mut s, step).unwrap();
    }
    (s, front, other)
}

#[test]
fn a_copy_carries_its_buttons_and_leaves_the_original_alone() {
    let (mut s, front, other) = buttoned();
    let before = s.project().clone();
    let clip = run(&mut s, json!({"type": "panel.copy", "panels": [front]})).unwrap();
    let out = run(&mut s, json!({"type": "panel.paste", "clip": clip})).unwrap();
    let new: r3d_core::PanelId = ids(&out["created"], "panel:")[0].parse().unwrap();
    let p = s.project();
    let source: r3d_core::PanelId = front.parse().unwrap();
    let dx = p.panel_bounding_box(new).unwrap().min.x - p.panel_bounding_box(source).unwrap().min.x;
    assert!(dx > 100.0);
    // The button whose hole is on the piece too: both moved with the copy.
    // The one that closes on the other piece stays the original's alone.
    let copied: Vec<_> = p
        .buttons()
        .iter()
        .filter(|(id, _)| !before.buttons().contains_key(id))
        .map(|(_, b)| b.clone())
        .collect();
    assert_eq!(copied.len(), 1);
    assert_eq!((copied[0].panel, copied[0].hole.panel), (new, new));
    assert!((copied[0].at.x - (20.0 + dx)).abs() < 1e-9);
    assert!((copied[0].hole.at.x - (60.0 + dx)).abs() < 1e-9);
    for (id, b) in before.buttons() {
        assert_eq!(p.buttons().get(id), Some(b));
    }
    // Both pieces copied: both buttons come, each to its own copy.
    let clip = run(
        &mut s,
        json!({"type": "panel.copy", "panels": [front, other]}),
    )
    .unwrap();
    let count = s.project().buttons().len();
    run(&mut s, json!({"type": "panel.paste", "clip": clip})).unwrap();
    assert_eq!(s.project().buttons().len(), count + 2);
}

#[test]
fn a_pasted_piece_keeps_the_line_it_is_placed_by() {
    let (mut s, front, _) = buttoned();
    let clip = run(&mut s, json!({"type": "panel.copy", "panels": [front]})).unwrap();
    let mut dst = Session::new(Project::new("other"));
    let out = run(
        &mut dst,
        json!({"type": "panel.paste", "clip": clip, "offset": [500, 30]}),
    )
    .unwrap();
    let new: r3d_core::PanelId = ids(&out["created"], "panel:")[0].parse().unwrap();
    let place = dst.project().panel(new).unwrap().placement.unwrap();
    assert_eq!(place.centre_x_mm, Some(590.0));
    // The original moved on the board still starts at the same place: a
    // copy beside it is left unplaced.
    run(
        &mut s,
        json!({"type": "panel.translate", "panel": front, "delta": [-300, 0]}),
    )
    .unwrap();
    let out = run(&mut s, json!({"type": "panel.paste", "clip": clip})).unwrap();
    let new: r3d_core::PanelId = ids(&out["created"], "panel:")[0].parse().unwrap();
    assert!(s.project().panel(new).unwrap().placement.is_none());
}

#[test]
fn a_copied_template_piece_is_one_of_its_own() {
    let mut s = t_shirt();
    let front = *s.project().panels().keys().next().unwrap();
    assert!(s.project().panel(front).unwrap().template_piece.is_some());
    let clip = run(
        &mut s,
        json!({"type": "panel.copy", "panels": [front.to_string()]}),
    )
    .unwrap();
    let out = run(&mut s, json!({"type": "panel.paste", "clip": clip})).unwrap();
    let new: r3d_core::PanelId = ids(&out["created"], "panel:")[0].parse().unwrap();
    assert_eq!(s.project().panel(new).unwrap().template_piece, None);
}
