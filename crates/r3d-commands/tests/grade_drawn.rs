#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code
//! Garments drawn by hand graded in every size
//! (`docs/specs/72-grade-drawn-garments.md`).

mod common;

use r3d_commands::{CommandError, Session, Step};
use r3d_core::{Localizable, Project, file};
use serde_json::{Value, json};

fn run(s: &mut Session, v: Value) -> Result<Value, CommandError> {
    s.run_step(&Step::from_value(v).unwrap())
}

fn ok(s: &mut Session, v: Value) -> Value {
    run(s, v).unwrap()
}

fn ranged() -> Session {
    let mut s = Session::new(Project::new("Untitled"));
    common::women_m(&mut s);
    ok(
        &mut s,
        json!({"type": "grading.use_chart", "chart": "women", "from": "36", "to": "52", "base": "40"}),
    );
    s
}

/// `template` drafted in every size, and the same garment as if drawn by
/// hand: no grade, no link to the template.
fn drawn(template: &str) -> (Project, Session) {
    let mut s = ranged();
    ok(
        &mut s,
        json!({"type": "template.apply", "template": template}),
    );
    let reference = s.project().clone();
    let mut doc: Value = serde_json::from_str(&file::to_json(&reference).unwrap()).unwrap();
    let p = doc.get_mut("project").unwrap();
    for (list, field) in [
        ("points", "grade"),
        ("edges", "grade"),
        ("panels", "template_piece"),
        ("garments", "template"),
    ] {
        for item in p[list].as_object_mut().unwrap().values_mut() {
            item.as_object_mut().unwrap().remove(field);
        }
    }
    let bare = file::from_json(&doc.to_string()).unwrap().project;
    (reference, Session::new(bare))
}

fn garment(s: &Session) -> String {
    s.project().garments().keys().next().unwrap().to_string()
}

fn grade(s: &mut Session) -> Value {
    let id = garment(s);
    ok(s, json!({"type": "garment.grade", "garment": id}))
}

fn check(s: &mut Session) -> Value {
    ok(s, json!({"type": "grading.check"}))
}

fn code(r: Result<Value, CommandError>) -> String {
    r.unwrap_err().message().code.to_string()
}

/// Widths of every piece in size `i`, by the piece's rank.
fn widths(p: &Project, i: usize) -> Vec<(String, f64)> {
    let q = p.at_size(i);
    q.panels()
        .iter()
        .map(|(id, pn)| {
            let b = q.panel_bounding_box(*id).unwrap();
            (pn.name.clone(), b.max.x - b.min.x)
        })
        .collect()
}

/// A sleeveless dress in two halves with a strap: bodice pieces sewn at
/// the sides, a strap over the shoulder from one to the other.
fn strapped() -> Session {
    let mut s = ranged();
    for (name, x, angle) in [("Front", 0.0, 0.0), ("Back", 700.0, 180.0)] {
        ok(
            &mut s,
            json!({"type": "panel.create_rect", "name": name, "origin": [x, 0.0], "width": 480.0, "height": 300.0}),
        );
        let id = panel(&s, name);
        ok(
            &mut s,
            json!({"type": "panel.place", "panel": id, "around": "body", "angle_deg": angle, "top_cm": 125.0}),
        );
    }
    ok(
        &mut s,
        json!({"type": "panel.create_rect", "name": "Strap", "origin": [1400.0, 0.0], "width": 20.0, "height": 380.0}),
    );
    let strap = panel(&s, "Strap");
    ok(
        &mut s,
        json!({"type": "panel.place", "panel": strap, "around": "body", "angle_deg": 20.0, "top_cm": 145.0}),
    );
    s
}

fn panel(s: &Session, name: &str) -> String {
    let panels = s.project().panels();
    let (id, _) = panels.iter().find(|(_, pn)| pn.name == name).unwrap();
    id.to_string()
}

#[test]
fn body_pieces_are_graded_as_their_template_grades_them() {
    for template in ["t_shirt", "a_line_skirt", "shirt"] {
        let (reference, mut s) = drawn(template);
        grade(&mut s);
        let got = check(&mut s);
        assert_eq!(got["ok"], true, "{template}: {got}");
        for i in 0..reference.grading().unwrap().sizes.len() {
            for ((name, want), (_, is)) in widths(&reference, i)
                .into_iter()
                .zip(widths(s.project(), i))
            {
                // Sleeves and cuffs grow with the arm, templates widen
                // them with the bust (spec 72, "Against the templates").
                if name.contains("leeve") || name.contains("uff") {
                    continue;
                }
                assert!(
                    (want - is).abs() < 15.0,
                    "{template} {name} in size {i}: {is:.1} mm, its template {want:.1}"
                );
            }
        }
    }
}

#[test]
fn grading_a_garment_undoes_and_redoes() {
    let (_, mut s) = drawn("t_shirt");
    let before = s.project().clone();
    grade(&mut s);
    let after = s.project().clone();
    assert_ne!(before, after);
    s.undo().unwrap();
    assert_eq!(*s.project(), before);
    s.redo().unwrap();
    assert_eq!(*s.project(), after);
    // The base size is as drawn.
    assert_eq!(widths(&before, 2), widths(&after, 2));
}

#[test]
fn a_strap_keeps_its_width_unless_told_otherwise() {
    let mut s = strapped();
    grade(&mut s);
    let strap = panel(&s, "Strap");
    let front = panel(&s, "Front");
    let last = s.project().grading().unwrap().sizes.len() - 1;
    let width = |s: &Session, k: usize| widths(s.project(), last)[k].1;
    assert!(width(&s, 0) > 500.0, "{}", width(&s, 0));
    assert!((width(&s, 2) - 20.0).abs() < 1e-6);
    assert_eq!(check(&mut s)["kept"], json!([strap]));

    let keeps = |s: &mut Session, id: &str| {
        ok(s, json!({"type": "panel.get", "panel": id}))["keeps_width"].clone()
    };
    assert_eq!(keeps(&mut s, &strap), true);
    assert_eq!(keeps(&mut s, &front), false);

    // One piece on its own, the others untouched.
    let id = garment(&s);
    let back = width(&s, 1);
    ok(
        &mut s,
        json!({"type": "garment.grade", "garment": id, "panels": [front], "keep": [front], "replace": true}),
    );
    assert!((width(&s, 0) - 480.0).abs() < 1e-6);
    assert_eq!(width(&s, 1), back);
    assert_eq!(keeps(&mut s, &front), true);
    ok(
        &mut s,
        json!({"type": "garment.grade", "garment": id, "panels": [strap], "keep": [], "replace": true}),
    );
    assert!(width(&s, 2) > 20.5);
    assert_eq!(keeps(&mut s, &strap), false);
}

#[test]
fn what_cannot_be_graded_is_refused() {
    // Without sizes.
    let mut s = Session::new(Project::new("Untitled"));
    common::women_m(&mut s);
    ok(
        &mut s,
        json!({"type": "panel.create_rect", "name": "Front", "origin": [0.0, 0.0], "width": 480.0, "height": 300.0}),
    );
    let id = garment(&s);
    let step = json!({"type": "garment.grade", "garment": id});
    run(&mut s, step.clone()).unwrap_err();
    // Not placed around the body.
    ok(
        &mut s,
        json!({"type": "grading.use_chart", "chart": "women", "from": "36", "to": "52", "base": "40"}),
    );
    let got = code(run(&mut s, step.clone()));
    assert_eq!(got, "invalid.nothing_placed");

    // Graded already: only when asked.
    let mut s = strapped();
    grade(&mut s);
    let id = garment(&s);
    let got = code(run(&mut s, json!({"type": "garment.grade", "garment": id})));
    assert_eq!(got, "invalid.already_graded");
    let once = s.project().clone();
    ok(
        &mut s,
        json!({"type": "garment.grade", "garment": id, "replace": true}),
    );
    assert_eq!(*s.project(), once);

    // A template's garment has a better grade.
    let mut s = ranged();
    ok(
        &mut s,
        json!({"type": "template.apply", "template": "t_shirt"}),
    );
    let id = garment(&s);
    let got = code(run(
        &mut s,
        json!({"type": "garment.grade", "garment": id, "replace": true}),
    ));
    assert_eq!(got, "invalid.graded_by_template");
}

#[test]
fn a_piece_not_placed_is_left_out_and_named() {
    let mut s = strapped();
    ok(
        &mut s,
        json!({"type": "panel.create_rect", "name": "Pocket", "origin": [1600.0, 0.0], "width": 120.0, "height": 140.0}),
    );
    grade(&mut s);
    let pocket = panel(&s, "Pocket");
    assert_eq!(check(&mut s)["left_out"], json!([pocket]));
}

/// A button near a curved edge that bulges more in a larger size stays as
/// far from it.
#[test]
fn a_button_follows_the_curve_beside_it() {
    let mut s = ranged();
    ok(
        &mut s,
        json!({"type": "panel.create_rect", "name": "Front", "origin": [0.0, 0.0], "width": 600.0, "height": 300.0}),
    );
    let id = panel(&s, "Front");
    let front = s.project().panels().values().next().unwrap().clone();
    let bottom = *front
        .contour
        .iter()
        .find(|e| {
            let edge = s.project().edge(**e).unwrap();
            [edge.start, edge.end]
                .iter()
                .all(|q| s.project().point(*q).unwrap().pos.y == 0.0)
        })
        .unwrap();
    let edge = s.project().edge(bottom).unwrap().clone();
    let at = |q| s.project().point(q).unwrap().pos;
    let (a, b) = (at(edge.start), at(edge.end));
    let curve = [a.lerp(b, 0.3), a.lerp(b, 0.7)];
    ok(
        &mut s,
        json!({"type": "edge.set_curve", "edge": bottom, "curve": {"kind": "cubic",
            "c1": [curve[0].x, 60.0], "c2": [curve[1].x, 60.0]}}),
    );
    ok(
        &mut s,
        json!({"type": "button.add", "panel": id, "at": [264.0, 55.0], "hole_panel": id, "hole_at": [336.0, 55.0]}),
    );
    for (point, x) in [(edge.start, a.x), (edge.end, b.x)] {
        let step = if x < 300.0 { -10.0 } else { 10.0 };
        ok(
            &mut s,
            json!({"type": "point.set_grade", "point": point, "step": [step, 0.0]}),
        );
    }
    // How high the curve's top and the button are in size `i`.
    let heights = |i: usize| {
        let q = s.project().at_size(i);
        let line = q.edge_polyline(bottom).unwrap();
        let top = line.iter().map(|v| v.y).fold(f64::MIN, f64::max);
        (top, q.buttons().values().next().unwrap().at.y)
    };
    let last = s.project().grading().unwrap().sizes.len() - 1;
    let ((curve, button), (sized_curve, sized_button)) = (heights(2), heights(last));
    let (rise, followed) = (sized_curve - curve, sized_button - button);
    assert!(rise > 5.0, "the curve must bulge more: {rise}");
    assert!(
        (0.7..=1.0).contains(&(followed / rise)),
        "the edge rose {rise} mm, the button {followed} mm"
    );
}

/// Two points that nearly touch stay so when the seams are matched: an
/// edge of under a millimetre, as in files made by programs, neither
/// stretches nor turns round, which crossed the outline.
#[test]
fn points_that_nearly_touch_move_together() {
    for template in ["shirt", "dress"] {
        let (_, mut s) = drawn(template);
        let edges: Vec<_> = s.project().edges().keys().copied().collect();
        let mut short = Vec::new();
        for id in edges {
            let split = json!({"type": "edge.split", "edge": id.to_string(), "at_mm": 0.75});
            if run(&mut s, split).is_ok() {
                short.push(id);
            }
        }
        assert!(short.len() >= 5, "{template}: {} edges split", short.len());
        grade(&mut s);
        let along = |p: &Project, id| {
            let e = p.edge(id).unwrap();
            p.point(e.end).unwrap().pos - p.point(e.start).unwrap().pos
        };
        for i in 0..s.project().grading().unwrap().sizes.len() {
            let q = s.project().at_size(i);
            for id in &short {
                let (was, now) = (along(s.project(), *id), along(&q, *id));
                let moved = (now - was).length();
                assert!(
                    moved < 0.2,
                    "{template}, size {i}, {id}: {was} became {now}"
                );
            }
        }
    }
}
