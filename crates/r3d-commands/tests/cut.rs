#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code
//! Cutting a panel in two: the pieces, the seam along the cut, what moves
//! with them, and a drape that matches the uncut garment.

mod common;

use r3d_commands::drape::{DEFAULT_SPACING_MM, Form, build};
use r3d_commands::{Session, Step};
use r3d_core::{PanelId, Project};
use r3d_sim::{CpuSolver, Solver};
use serde_json::{Value, json};

fn run(s: &mut Session, v: Value) -> Value {
    s.run_step(&Step::from_value(v).unwrap()).unwrap()
}

fn fails(s: &mut Session, v: Value) -> String {
    let before = s.project().clone();
    let err = s.run_step(&Step::from_value(v).unwrap()).unwrap_err();
    assert_eq!(s.project(), &before, "a failed cut changed the project");
    err.to_string()
}

fn area(s: &Session, panel: &Value) -> f64 {
    let id: PanelId = serde_json::from_value(panel.clone()).unwrap();
    s.project().panel_area(id).unwrap()
}

fn seam_lengths(s: &mut Session) -> Vec<(f64, f64)> {
    run(s, json!({"type": "seam.list"}))
        .as_array()
        .unwrap()
        .iter()
        .map(|x| {
            (
                x["a"]["length_mm"].as_f64().unwrap(),
                x["b"]["length_mm"].as_f64().unwrap(),
            )
        })
        .collect()
}

#[test]
fn a_straight_cut_makes_two_pieces_sewn_together() {
    let mut s = Session::new(Project::new("t"));
    let out = run(
        &mut s,
        json!({"type": "panel.create_rect", "name": "Front", "width": 400, "height": 600}),
    );
    let panel = out["created"][0].clone();
    let cut = run(
        &mut s,
        json!({"type": "panel.cut", "panel": panel, "start": [150, -50],
            "segments": [{"kind": "line", "to": [150, 650]}]}),
    );
    let created = cut["created"].as_array().unwrap();
    assert_eq!(created.len(), 2, "the new panel and one seam: {cut}");
    let new = created[0].clone();
    // The larger piece keeps the panel.
    assert!((area(&s, &panel) - 250.0 * 600.0).abs() < 1e-6);
    // Without a panel, the one the line crosses (the other is beside it).
    run(
        &mut s,
        json!({"type": "panel.create_rect", "name": "Back", "origin": [600, 0], "width": 400, "height": 600}),
    );
    run(
        &mut s,
        json!({"type": "panel.cut", "start": [800, -50], "segments": [{"kind": "line", "to": [800, 650]}]}),
    );
    assert_eq!(s.project().panels().len(), 4);
    // A line across both pieces is ambiguous.
    fails(
        &mut s,
        json!({"type": "panel.cut", "start": [-50, 300], "segments": [{"kind": "line", "to": [1050, 300]}]}),
    );
    assert!((area(&s, &new) - 150.0 * 600.0).abs() < 1e-6);
    assert_eq!(common::piece(&s, "Front 2").panel, new);
    let seams = seam_lengths(&mut s);
    assert_eq!(seams.len(), 2);
    assert!((seams[0].0 - 600.0).abs() < 1e-6 && (seams[0].1 - 600.0).abs() < 1e-6);
    s.project().check_integrity().unwrap();
}

#[test]
fn a_cut_left_open_makes_the_same_pieces_without_a_seam() {
    let cut = |sew: Option<bool>| {
        let mut s = Session::new(Project::new("t"));
        let made = run(
            &mut s,
            json!({"type": "panel.create_rect", "name": "Front", "width": 400, "height": 600}),
        );
        run(
            &mut s,
            json!({"type": "panel.place", "panel": made["created"][0], "angle_deg": 0, "top_cm": 100}),
        );
        let mut step = json!({"type": "panel.cut", "start": [150, -50],
            "segments": [{"kind": "line", "to": [150, 650]}]});
        if let Some(sew) = sew {
            step["sew"] = json!(sew);
        }
        let before = s.project().clone();
        let out = run(&mut s, step);
        let after = s.project().clone();
        run(&mut s, json!({"type": "history.undo"}));
        assert_eq!(s.project(), &before);
        run(&mut s, json!({"type": "history.redo"}));
        assert_eq!(s.project(), &after);
        (s, out)
    };
    let (sewn, _) = cut(None);
    assert_eq!(sewn.project().seams().len(), 1);
    assert_eq!(cut(Some(true)).0.project(), sewn.project());
    let (open, out) = cut(Some(false));
    assert_eq!(out["created"].as_array().unwrap().len(), 1, "{out}");
    assert!(open.project().seams().is_empty());
    // The pieces are the same, and start in the same place.
    assert_eq!(open.project().panels(), sewn.project().panels());
    assert_eq!(open.project().points(), sewn.project().points());
}

#[test]
fn a_curved_cut_keeps_the_area_and_the_curve() {
    let mut s = Session::new(Project::new("t"));
    let out = run(
        &mut s,
        json!({"type": "panel.create_rect", "name": "Front", "width": 400, "height": 600}),
    );
    let panel = out["created"][0].clone();
    let whole = area(&s, &panel);
    // A princess line: from above the top, curving out, to below the hem.
    let cut = run(
        &mut s,
        json!({"type": "panel.cut", "panel": panel, "start": [120, 700], "name": "Side",
            "segments": [{"kind": "cubic", "c1": [120, 400], "c2": [220, 300], "to": [220, -100]}]}),
    );
    let new = cut["created"][0].clone();
    let total = area(&s, &panel) + area(&s, &new);
    assert!((total - whole).abs() < 1.0, "{total} vs {whole}");
    // One curved edge each side, sewn with equal lengths.
    let seams = seam_lengths(&mut s);
    assert_eq!(seams.len(), 1);
    assert!((seams[0].0 - seams[0].1).abs() < 1e-6);
    assert!(seams[0].0 > 600.0);
    let side = common::piece(&s, "Side");
    let kinds: Vec<String> = side
        .edges
        .iter()
        .map(|e| {
            let id = serde_json::from_value(e.clone()).unwrap();
            format!("{:?}", s.project().edge(id).unwrap().curve)
        })
        .collect();
    assert!(kinds.iter().any(|k| k.starts_with("Cubic")), "{kinds:?}");
    // Undo puts the whole panel back.
    s.undo().unwrap();
    assert_eq!(s.project().panels().len(), 1);
    assert!((area(&s, &panel) - whole).abs() < 1e-9);
}

#[test]
fn notches_lines_pins_and_seams_follow_their_piece() {
    let mut s = Session::new(Project::new("t"));
    let front = run(
        &mut s,
        json!({"type": "panel.create_rect", "name": "Front", "width": 400, "height": 600}),
    );
    let back = run(
        &mut s,
        json!({"type": "panel.create_rect", "name": "Back", "origin": [600, 0], "width": 400, "height": 600}),
    );
    let panel = front["created"][0].clone();
    // Edges: bottom, right, top, left. Sew the front's left side to the
    // back's right side; a notch on the front's bottom, near the left.
    let (bottom, left) = (front["created"][5].clone(), front["created"][8].clone());
    run(
        &mut s,
        json!({"type": "seam.add", "a": {"edge": left}, "b": {"edge": back["created"][6]}}),
    );
    run(
        &mut s,
        json!({"type": "notch.add", "edge": bottom, "offset_mm": 50}),
    );
    run(
        &mut s,
        json!({"type": "internal_line.add", "panel": panel, "start": [20, 500],
            "segments": [{"kind": "line", "to": [80, 500]}]}),
    );
    run(
        &mut s,
        json!({"type": "pin.add", "panel": panel, "at": [30, 30], "position": [0.0, 1.0, 0.1]}),
    );
    // A horizontal cut at 200 mm, across the sewn left side.
    let cut = run(
        &mut s,
        json!({"type": "panel.cut", "panel": panel, "start": [-50, 200],
            "segments": [{"kind": "line", "to": [450, 200]}]}),
    );
    let new = cut["created"][0].clone();
    let new_id: PanelId = serde_json::from_value(new.clone()).unwrap();
    let kept_id: PanelId = serde_json::from_value(panel.clone()).unwrap();
    let p = s.project();
    // The bottom strip is the smaller piece: it is the new one.
    assert!((p.panel_area(new_id).unwrap() - 400.0 * 200.0).abs() < 1e-6);
    let notch = p.notches().values().next().unwrap();
    assert_eq!(p.edge(notch.edge).unwrap().panel, new_id);
    assert_eq!(p.pins().values().next().unwrap().panel, new_id);
    assert_eq!(p.internal_lines().values().next().unwrap().panel, kept_id);
    // The side seam was split in two (200 + 400), plus the cut's seam.
    let mut seams = seam_lengths(&mut s);
    seams.sort_by(|a, b| a.0.total_cmp(&b.0));
    let lengths: Vec<_> = seams.iter().map(|(a, b)| (a.round(), b.round())).collect();
    assert_eq!(lengths, [(200.0, 200.0), (400.0, 400.0), (400.0, 400.0)]);
    s.project().check_integrity().unwrap();
}

#[test]
fn cuts_that_do_not_cross_twice_are_refused() {
    let mut s = Session::new(Project::new("t"));
    let out = run(
        &mut s,
        json!({"type": "panel.create_rect", "name": "Front", "width": 400, "height": 600}),
    );
    let panel = out["created"][0].clone();
    // Ends inside the panel.
    let err = fails(
        &mut s,
        json!({"type": "panel.cut", "panel": panel, "start": [150, -50],
            "segments": [{"kind": "line", "to": [150, 300]}]}),
    );
    assert!(err.contains("exactly twice"), "{err}");
    // Misses it.
    fails(
        &mut s,
        json!({"type": "panel.cut", "panel": panel, "start": [500, -50],
            "segments": [{"kind": "line", "to": [500, 650]}]}),
    );
    // Crosses four times.
    fails(
        &mut s,
        json!({"type": "panel.cut", "panel": panel, "start": [100, -50],
            "segments": [{"kind": "line", "to": [100, 650]}, {"kind": "line", "to": [300, 650]},
                {"kind": "line", "to": [300, -50]}]}),
    );
    // A panel with a linked mirror copy.
    run(&mut s, json!({"type": "panel.mirror", "panel": panel}));
    let err = fails(
        &mut s,
        json!({"type": "panel.cut", "panel": panel, "start": [150, -50],
            "segments": [{"kind": "line", "to": [150, 650]}]}),
    );
    assert!(err.contains("mirror"), "{err}");
}

#[test]
fn a_cut_through_a_corner_uses_the_corner() {
    let mut s = Session::new(Project::new("t"));
    let out = run(
        &mut s,
        json!({"type": "panel.create_rect", "name": "Front", "width": 400, "height": 400}),
    );
    let panel = out["created"][0].clone();
    let points = s.project().points().len();
    // The diagonal, through two corners: no new outline point, only the
    // corners' copies on the new piece.
    run(
        &mut s,
        json!({"type": "panel.cut", "panel": panel, "start": [-50, -50],
            "segments": [{"kind": "line", "to": [450, 450]}]}),
    );
    assert_eq!(s.project().points().len(), points + 2);
    assert_eq!(s.project().panels().len(), 2);
    s.project().check_integrity().unwrap();
}

/// Waist height, hem height and widest reach of the draped skirt (m).
fn drape(s: &Session) -> (f32, f32, f32) {
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let drape = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    let collider = drape.scene.collider.clone().unwrap();
    let mut solver = CpuSolver::new(drape.scene);
    for _ in 0..240 {
        solver.step(1.0 / 60.0).unwrap();
    }
    let p = solver.positions();
    assert!(p.iter().all(|v| v.is_finite()));
    let stats = solver.stats();
    assert!(stats.max_seam_gap < 0.005, "seams open: {stats:?}");
    let inside = p
        .iter()
        .filter(|q| collider.sample(**q).is_some_and(|c| c.distance < 0.0))
        .count();
    assert_eq!(inside, 0, "cloth inside the body");
    let top = p.iter().map(|v| v.y).fold(f32::MIN, f32::max);
    let hem = p.iter().map(|v| v.y).fold(f32::MAX, f32::min);
    let reach = p
        .iter()
        .map(|v| (v.x * v.x + v.z * v.z).sqrt())
        .fold(0.0, f32::max);
    (top, hem, reach)
}

#[test]
fn a_skirt_cut_along_a_princess_line_drapes_like_the_whole() {
    let mut s = Session::new(Project::new("t"));
    common::women_m(&mut s);
    let front = common::a_line_skirt(&mut s);
    let (top, hem, reach) = drape(&s);

    let id: PanelId = serde_json::from_value(front.panel.clone()).unwrap();
    let bb = s.project().panel_bounding_box(id).unwrap();
    let x = bb.min.x + (bb.max.x - bb.min.x) * 0.3;
    run(
        &mut s,
        json!({"type": "panel.cut", "panel": front.panel, "start": [x, bb.max.y + 50.0],
            "segments": [{"kind": "cubic", "c1": [x, bb.max.y - 200.0],
                "c2": [x - 40.0, bb.min.y + 200.0], "to": [x - 40.0, bb.min.y - 50.0]}]}),
    );
    let (cut_top, cut_hem, cut_reach) = drape(&s);
    // Same place on the body, same flare. Where the waist comes to rest on
    // the hips varies by a couple of centimetres with how the garment
    // closed, so the hem is compared by the skirt's length, not its
    // height. The whole front stretches more under its own weight than the
    // two halves (the solver's known creep, docs/physics.md), so the cut
    // skirt may be shorter, not longer. The halves are meshed apart from
    // the whole and flare a little more: 1.9 cm wider before the mesh was
    // drawn in each piece's own frame, 3.0 cm after (the whole skirt's
    // reach moved by 2 mm).
    assert!((cut_top - top).abs() < 0.03, "waist {cut_top} vs {top}");
    assert!(
        (cut_reach - reach).abs() < 0.04,
        "reach {cut_reach} vs {reach}"
    );
    let (length, cut_length) = (top - hem, cut_top - cut_hem);
    assert!(
        cut_length < length + 0.01,
        "length {cut_length} vs {length}"
    );
}

#[test]
fn a_curved_piece_drawn_clockwise_keeps_its_shape() {
    let mut s = Session::new(Project::new("t"));
    // Clockwise: up the left side, a curved top, down the right side.
    let out = run(
        &mut s,
        json!({"type": "panel.create_path", "start": [0, 0], "segments": [
            {"kind": "line", "to": [0, 300]},
            {"kind": "cubic", "c1": [50, 400], "c2": [250, 400], "to": [300, 300]},
            {"kind": "line", "to": [300, 0]},
            {"kind": "line", "to": [0, 0]}
        ]}),
    );
    let id: PanelId = serde_json::from_value(out["created"][0].clone()).unwrap();
    let p = s.project();
    assert_eq!(p.panel(id).unwrap().contour.len(), 4);
    let area = p.panel_area(id).unwrap();
    // The rectangle plus the arch above it (3/4 of the control height
    // times the mean width, for this symmetric cubic: 300 × 75 × 0.8).
    assert!(
        area > 300.0 * 300.0 + 15_000.0 && area < 300.0 * 300.0 + 20_000.0,
        "{area}"
    );
    let bb = p.panel_bounding_box(id).unwrap();
    assert!((bb.max.y - 375.0).abs() < 0.1, "{bb:?}");
    // Two points only make a piece when an edge is curved.
    let err = s
        .run_step(
            &Step::from_value(json!({"type": "panel.create_path", "start": [0, 0],
                "segments": [{"kind": "line", "to": [100, 0]}]}))
            .unwrap(),
        )
        .unwrap_err();
    assert!(err.to_string().contains("at least 3"), "{err}");
    run(
        &mut s,
        json!({"type": "panel.create_path", "start": [0, 0], "segments": [
            {"kind": "cubic", "c1": [30, 80], "c2": [70, 80], "to": [100, 0]},
            {"kind": "cubic", "c1": [70, -80], "c2": [30, -80], "to": [0, 0]}
        ]}),
    );
}

#[test]
fn the_pieces_of_a_placed_panel_start_where_it_was() {
    let mut s = Session::new(Project::new("t"));
    let out = run(
        &mut s,
        json!({"type": "panel.create_rect", "name": "Front", "width": 400, "height": 600}),
    );
    let panel = out["created"][0].clone();
    run(
        &mut s,
        json!({"type": "panel.place", "panel": panel, "angle_deg": 10, "top_cm": 100}),
    );
    // A slanted cut that leaves the right piece shorter at the top.
    let cut = run(
        &mut s,
        json!({"type": "panel.cut", "panel": panel, "start": [100, -50],
            "segments": [{"kind": "line", "to": [450, 500]}]}),
    );
    let new: PanelId = serde_json::from_value(cut["created"][0].clone()).unwrap();
    let kept: PanelId = serde_json::from_value(panel).unwrap();
    let p = s.project();
    let (pk, pn) = (
        p.panel(kept).unwrap().placement.unwrap(),
        p.panel(new).unwrap().placement.unwrap(),
    );
    assert_eq!((pk.angle_deg, pn.angle_deg), (10.0, 10.0));
    // The kept piece reaches the whole's top; the new one, moved 20 mm
    // away (down and right), keeps its abscissa and height on the body.
    assert_eq!(pk.centre_x_mm, Some(200.0));
    assert_eq!(pk.top_cm, 100.0);
    // The new piece is the triangle under the cut, its top 421.4 mm up
    // the right side: 178.6 mm below the whole's top.
    assert!(
        (pn.top_cm - (100.0 - (600.0 - 421.428_571) / 10.0)).abs() < 1e-3,
        "{pn:?}"
    );
    // It was moved away (right and down); its abscissa moved with it.
    let bb = p.panel_bounding_box(new).unwrap();
    let dx = bb.max.x - 400.0;
    assert!(dx > 5.0 && bb.min.y < -5.0, "{bb:?}");
    assert!(
        (pn.centre_x_mm.unwrap() - (200.0 + dx)).abs() < 1e-9,
        "{pn:?}"
    );
}

/// A template on the women's M body, its front cut down the middle (a
/// zipped jacket made from a top): the front's two pieces.
fn front_cut_open(template: &str) -> (Session, PanelId, PanelId) {
    let mut s = Session::new(Project::new("t"));
    common::women_m(&mut s);
    run(
        &mut s,
        json!({"type": "template.apply", "template": template}),
    );
    let front = *s
        .project()
        .panels()
        .iter()
        .find(|(_, p)| p.name == "Front")
        .unwrap()
        .0;
    let bb = s.project().panel_bounding_box(front).unwrap();
    let x = (bb.min.x + bb.max.x) / 2.0;
    let out = run(
        &mut s,
        json!({"type": "panel.cut", "panel": front.to_string(), "start": [x, bb.min.y - 50.0],
            "segments": [{"kind": "line", "to": [x, bb.max.y + 50.0]}]}),
    );
    let other: PanelId = serde_json::from_value(out["created"][0].clone()).unwrap();
    (s, front, other)
}

#[test]
fn a_hooded_front_cut_down_the_middle_keeps_each_hood_half_sewn() {
    // The hood's halves are sewn to each half of the neckline (two seams
    // on part of one edge): the cut between them was refused.
    let (s, a, b) = front_cut_open("hoodie");
    let p = s.project();
    let hood_to = |piece: PanelId| {
        p.seams()
            .values()
            .filter(|seam| {
                let on = |side: &r3d_core::SeamSide| {
                    side.edges
                        .iter()
                        .any(|e| p.edge(*e).is_some_and(|e| e.panel == piece))
                };
                let hood = |side: &r3d_core::SeamSide| {
                    side.edges.iter().any(|e| {
                        p.edge(*e)
                            .and_then(|e| p.panel(e.panel))
                            .is_some_and(|pn| pn.name.starts_with("Hood"))
                    })
                };
                (on(&seam.a) && hood(&seam.b)) || (on(&seam.b) && hood(&seam.a))
            })
            .count()
    };
    assert_eq!((hood_to(a), hood_to(b)), (1, 1));
    // Every seam still pairs lengths that match.
    for seam in p.seams().values() {
        let len = |side: &r3d_core::SeamSide| p.side_length(side).unwrap();
        assert!((len(&seam.a) - len(&seam.b)).abs() < 1.0 + seam.ease_mm.abs());
    }
}

#[test]
fn an_elastic_hem_cut_in_two_keeps_its_elastic_on_both_halves() {
    let mut whole = Session::new(Project::new("t"));
    common::women_m(&mut whole);
    run(
        &mut whole,
        json!({"type": "template.apply", "template": "sweatshirt"}),
    );
    let relaxed = |p: &Project, pieces: &[PanelId]| -> f64 {
        p.elastics()
            .filter(|(_, e)| p.side_panel(&e.side).is_some_and(|k| pieces.contains(&k)))
            .map(|(_, e)| e.ratio * p.side_length(&e.side).unwrap())
            .sum()
    };
    let front = |p: &Project| {
        *p.panels()
            .iter()
            .find(|(_, pn)| pn.name == "Front")
            .unwrap()
            .0
    };
    let before = relaxed(whole.project(), &[front(whole.project())]);
    let (s, a, b) = front_cut_open("sweatshirt");
    let p = s.project();
    let on = |k: PanelId| {
        p.elastics()
            .filter(|(_, e)| p.side_panel(&e.side) == Some(k))
            .count()
    };
    assert_eq!((on(a), on(b)), (1, 1));
    assert!(
        (relaxed(p, &[a, b]) - before).abs() < 1.0,
        "{} vs {before}",
        relaxed(p, &[a, b])
    );
}

#[test]
fn a_bone_across_a_cut_is_kept_on_both_halves() {
    let mut s = Session::new(Project::new("t"));
    run(
        &mut s,
        json!({"type": "panel.create_rect", "name": "Front", "width": 200, "height": 300}),
    );
    let bones = |s: &Session| -> Vec<f64> {
        let p = s.project();
        let long = |side| p.side_length(side).unwrap();
        p.bones().map(|(_, b)| long(&b.side)).collect()
    };
    let p = s.project();
    let upright = |e: &&r3d_core::EdgeId| (p.edge_length(**e).unwrap() - 300.0).abs() < 1e-6;
    let edge = *p.edges().keys().find(upright).unwrap();
    run(&mut s, json!({"type": "bone.add", "side": {"edge": edge}}));
    assert_eq!(bones(&s).len(), 1);
    cut_across(&mut s, "Front", [100.0, 100.0]);
    let mut halves = bones(&s);
    halves.sort_by(f64::total_cmp);
    assert_eq!(halves.len(), 2);
    assert!((halves[0] - 100.0).abs() < 1e-6 && (halves[1] - 200.0).abs() < 1e-6);
}

/// The shirt on the women's M body, and its pieces' ids.
fn shirt() -> Session {
    let mut s = Session::new(Project::new("t"));
    common::women_m(&mut s);
    run(
        &mut s,
        json!({"type": "template.apply", "template": "shirt"}),
    );
    s
}

fn cut_across(s: &mut Session, name: &str, y: [f64; 2]) -> PanelId {
    let panel = common::piece(s, name).panel;
    let id: PanelId = serde_json::from_value(panel.clone()).unwrap();
    let bb = s.project().panel_bounding_box(id).unwrap();
    let out = run(
        s,
        json!({"type": "panel.cut", "panel": panel, "start": [bb.min.x - 20.0, y[0]],
            "segments": [{"kind": "line", "to": [bb.max.x + 20.0, y[1]]}]}),
    );
    serde_json::from_value(out["created"][0].clone()).unwrap()
}

/// Every seam's sides, but gathered ones, as long as each other (mm).
fn seams_match(s: &mut Session) {
    for (a, b) in seam_lengths(s) {
        assert!((a - b).abs() < 0.6, "a seam of {a} mm with {b} mm");
    }
}

/// Where the seams of `name` lie, on which pieces.
fn seams_between(s: &Session, a: PanelId, b: PanelId) -> usize {
    let p = s.project();
    let on = |side| p.side_panel(side).unwrap();
    p.seams()
        .values()
        .filter(|x| [(a, b), (b, a)].contains(&(on(&x.a), on(&x.b))))
        .count()
}

#[test]
fn a_sleeve_is_cut_across_its_underarm_seam() {
    for y in [[190.0, 190.0], [170.0, 230.0]] {
        let mut s = shirt();
        let sleeve = common::piece(&s, "Sleeve left").panel;
        let upper: PanelId = serde_json::from_value(sleeve.clone()).unwrap();
        let right = common::piece(&s, "Sleeve right").panel;
        run(&mut s, json!({"type": "panel.unlink", "panel": right}));
        let lower = cut_across(&mut s, "Sleeve left", y);
        seams_match(&mut s);
        // Each half closes on itself, and they are sewn along the cut; cut
        // aslant, the upper half's low side meets the lower's high one too.
        assert_eq!(seams_between(&s, upper, upper), 1);
        assert_eq!(seams_between(&s, lower, lower), 1);
        assert_eq!(
            seams_between(&s, upper, lower),
            if y[0] == y[1] { 1 } else { 2 }
        );
        run(&mut s, json!({"type": "history.undo"}));
        assert_eq!(s.project().panel_area(lower), None);
        run(&mut s, json!({"type": "history.redo"}));
        assert!(s.project().panel_area(lower).is_some());
    }
}

#[test]
fn the_forearm_cut_from_a_sleeve_starts_where_it_was() {
    let heights = |s: &Session, id: PanelId| {
        let form = Form::of_project(s.project()).unwrap().unwrap();
        let drape = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
        let piece = drape.pieces.iter().find(|p| p.panel == id).unwrap();
        let ys = piece.particles.clone();
        ys.map(|i| drape.scene.particles[i].position.y)
            .fold((f32::MAX, f32::MIN), |(lo, hi), y| (lo.min(y), hi.max(y)))
    };
    let mut s = shirt();
    let id = |s: &Session, name: &str| -> PanelId {
        serde_json::from_value(common::piece(s, name).panel).unwrap()
    };
    let (sleeve, cuff) = (id(&s, "Sleeve left"), id(&s, "Cuff left"));
    let right = common::piece(&s, "Sleeve right").panel;
    let (whole, cuff_was) = (heights(&s, sleeve), heights(&s, cuff));
    run(&mut s, json!({"type": "panel.unlink", "panel": right}));
    let lower = cut_across(&mut s, "Sleeve left", [190.0, 190.0]);
    // Its hem where the sleeve's was, and the cuff not moved.
    let (forearm, cuff_is) = (heights(&s, lower), heights(&s, cuff));
    assert!((forearm.0 - whole.0).abs() < 0.005, "{forearm:?} {whole:?}");
    assert!((cuff_is.0 - cuff_was.0).abs() < 0.005, "{cuff_is:?}");
    assert!((cuff_is.1 - cuff_was.1).abs() < 0.005, "{cuff_is:?}");
}

#[test]
fn a_seam_along_several_edges_is_cut_in_two() {
    // One 600 mm side sewn to two edges of 200 and 400 mm.
    for (y, from_end) in [(300.0, false), (200.0, false), (300.0, true)] {
        let mut s = Session::new(Project::new("t"));
        let mut rect = |name: &str, x: i32| {
            run(
                &mut s,
                json!({"type": "panel.create_rect", "name": name, "origin": [x, 0],
                    "width": 200, "height": 600}),
            )["created"][0]
                .clone()
        };
        let (one, many) = (rect("One", 0), rect("Many", 400));
        let edge = common::piece(&s, "Many").edges[3].clone();
        run(
            &mut s,
            json!({"type": "edge.split", "edge": edge, "at_mm": 400}),
        );
        let (a, b) = (common::piece(&s, "One"), common::piece(&s, "Many"));
        run(
            &mut s,
            json!({"type": "seam.add", "a": {"edge": a.edges[1]},
                "b": {"edges": [b.edges[3], b.edges[4]], "reversed": true}}),
        );
        let name = if from_end { "One" } else { "Many" };
        let new = cut_across(&mut s, name, [y, y]);
        let lengths = seam_lengths(&mut s);
        assert_eq!(lengths.len(), 3, "two along the side, one along the cut");
        seams_match(&mut s);
        // Each half of the piece cut is sewn to the other piece.
        let (cut, other) = if from_end { (one, many) } else { (many, one) };
        let ids = [cut, other].map(|v| serde_json::from_value::<PanelId>(v).unwrap());
        assert_eq!(seams_between(&s, ids[0], ids[1]), 1);
        assert_eq!(seams_between(&s, new, ids[1]), 1);
    }
}

#[test]
fn a_notch_cut_out_of_one_edge_is_where_it_was_drawn() {
    let mut s = Session::new(Project::new("t"));
    let out = run(
        &mut s,
        json!({"type": "panel.create_rect", "name": "Front", "width": 400, "height": 600}),
    );
    let cut = run(
        &mut s,
        json!({"type": "panel.cut", "panel": out["created"][0], "start": [100, -50],
            "segments": [{"kind": "line", "to": [100, 200]}, {"kind": "line", "to": [300, 200]},
                {"kind": "line", "to": [300, -50]}]}),
    );
    assert!((area(&s, &cut["created"][0]) - 200.0 * 200.0).abs() < 1e-6);
}

#[test]
fn a_cut_across_an_armhole_keeps_the_linked_sleeve_sewn() {
    let mut s = shirt();
    let front = common::piece(&s, "Front right").panel;
    run(&mut s, json!({"type": "panel.unlink", "panel": front}));
    let before = s.project().seams().len();
    let id = |s: &Session, name: &str| -> PanelId {
        serde_json::from_value(common::piece(s, name).panel).unwrap()
    };
    // The left front's armhole is split, so is the left sleeve's head, and
    // the right sleeve's, which mirrors it.
    let left = cut_across(&mut s, "Front left", [560.0, 560.0]);
    seams_match(&mut s);
    let sleeve = id(&s, "Sleeve right");
    assert_eq!(seams_between(&s, sleeve, id(&s, "Front right")), 1);
    assert_eq!(seams_between(&s, id(&s, "Sleeve left"), left), 1);
    assert_eq!(s.project().seams().len(), before + 2);
    // Then the right front, sewn to the linked sleeve.
    let right = cut_across(&mut s, "Front right", [560.0, 560.0]);
    seams_match(&mut s);
    assert_eq!(seams_between(&s, sleeve, id(&s, "Front right")), 1);
    assert_eq!(seams_between(&s, sleeve, right), 1);
}

#[test]
fn an_elastic_along_two_edges_is_cut_at_their_corner() {
    let mut s = Session::new(Project::new("t"));
    run(
        &mut s,
        json!({"type": "panel.create_rect", "name": "Front", "width": 400, "height": 600}),
    );
    let hem = common::piece(&s, "Front").edges[0].clone();
    run(
        &mut s,
        json!({"type": "edge.split", "edge": hem, "at_mm": 150}),
    );
    let p = common::piece(&s, "Front");
    run(
        &mut s,
        json!({"type": "elastic.add", "side": {"edges": [p.edges[0], p.edges[1]]}, "ratio": 0.8}),
    );
    run(
        &mut s,
        json!({"type": "panel.cut", "panel": p.panel, "start": [150, -50],
            "segments": [{"kind": "line", "to": [150, 650]}]}),
    );
    assert_eq!(s.project().elastics().count(), 2);
}
