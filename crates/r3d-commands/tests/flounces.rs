#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code
//! Flounces made from their edge (docs/specs/69): cut, sewn and placed in
//! one step.

mod common;

use r3d_commands::drape::{DEFAULT_SPACING_MM, Form, build};
use r3d_commands::error::CommandError;
use r3d_commands::{Session, Step};
use r3d_core::{EdgeId, Localizable, PanelId, Project, SeamId};
use r3d_sim::StepStats;
use r3d_sim::{CpuSolver, Solver};
use serde_json::{Value, json};

fn run(s: &mut Session, v: Value) -> Result<Value, CommandError> {
    s.run_step(&Step::from_value(v).unwrap())
}

/// A rectangle's contour edges: bottom, right, top, left.
fn rect(s: &mut Session, name: &str, origin: [f64; 2], w: f64, h: f64) -> Vec<EdgeId> {
    run(
        s,
        json!({"type": "panel.create_rect", "name": name, "origin": origin, "width": w, "height": h}),
    )
    .unwrap();
    let (_, panel) = s
        .project()
        .panels()
        .iter()
        .find(|(_, p)| p.name == name)
        .unwrap();
    panel.contour.clone()
}

/// The pieces and seams a flounce.add made.
fn made(out: &Value) -> (Vec<PanelId>, Vec<SeamId>) {
    let ids: Vec<&str> = out["created"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    (
        ids.iter().filter_map(|i| i.parse().ok()).collect(),
        ids.iter().filter_map(|i| i.parse().ok()).collect(),
    )
}

fn size(s: &Session, id: PanelId) -> [f64; 2] {
    let b = s.project().panel_bounding_box(id).unwrap();
    [b.max.x - b.min.x, b.max.y - b.min.y]
}

/// The edge of `panel` lowest on the board, running level: its hem.
fn hem(s: &Session, panel: PanelId) -> EdgeId {
    let p = s.project();
    let low = p.panel_bounding_box(panel).unwrap().min.y;
    *p.panel(panel)
        .unwrap()
        .contour
        .iter()
        .find(|e| {
            let line = p.edge_polyline(**e).unwrap();
            line.iter().all(|q| (q.y - low).abs() < 0.5)
        })
        .unwrap()
}

fn panel_named(s: &Session, name: &str) -> PanelId {
    *s.project()
        .panels()
        .iter()
        .find(|(_, p)| p.name == name)
        .unwrap()
        .0
}

#[test]
fn a_straight_flounce_is_a_gathered_strip_beside_its_hem() {
    let mut s = Session::new(Project::new("t"));
    let edges = rect(&mut s, "Skirt", [0.0, 0.0], 400.0, 500.0);
    let before = s.project().clone();
    let out = run(
        &mut s,
        json!({"type": "flounce.add", "sides": [{"edge": edges[0]}]}),
    )
    .unwrap();
    let (pieces, seams) = made(&out);
    assert_eq!((pieces.len(), seams.len()), (1, 1));
    let p = s.project();
    let flounce = p.panel(pieces[0]).unwrap();
    assert_eq!(flounce.name, "Flounce");
    assert_eq!(
        flounce.garment,
        p.panel(panel_named(&s, "Skirt")).unwrap().garment
    );
    assert_eq!(flounce.tier, 0, "a hem's flounce hangs with the main cloth");
    assert!((flounce.grain_angle_deg - 90.0).abs() < 1e-9);
    let [w, h] = size(&s, pieces[0]);
    // 150 mm deep, at most a third of the hem.
    assert!(
        (w - 600.0).abs() < 1e-6 && (h - 400.0 / 3.0).abs() < 1e-6,
        "{w} × {h}"
    );
    // Below the hem on the board, clear of the skirt.
    let b = p.panel_bounding_box(pieces[0]).unwrap();
    assert!(b.max.y < 0.0, "{b:?}");
    // Gathered onto the whole hem, start to start.
    let seam = &p.seams()[&seams[0]];
    assert!(seam.gathered);
    assert_eq!(seam.a.edges, vec![edges[0]]);
    let list = run(&mut s, json!({"type": "seam.list"})).unwrap();
    let ratio = list[0]["gathering_ratio"].as_f64().unwrap();
    assert!((ratio - 1.5).abs() < 1e-6, "{ratio}");
    // One undo step.
    run(&mut s, json!({"type": "history.undo"})).unwrap();
    assert_eq!(s.project(), &before);
}

#[test]
fn a_flounce_of_fullness_one_is_sewn_plain() {
    let mut s = Session::new(Project::new("t"));
    let edges = rect(&mut s, "Skirt", [0.0, 0.0], 400.0, 500.0);
    let out = run(
        &mut s,
        json!({"type": "flounce.add", "sides": [{"edge": edges[0]}], "ratio": 1, "depth_mm": 80}),
    )
    .unwrap();
    let (pieces, seams) = made(&out);
    assert!(!s.project().seams()[&seams[0]].gathered);
    let [w, h] = size(&s, pieces[0]);
    assert!((w - 400.0).abs() < 1e-6 && (h - 80.0).abs() < 1e-6);
}

#[test]
fn a_full_circular_flounce_is_two_half_rings_sewn_end_to_end() {
    let mut s = Session::new(Project::new("t"));
    let edges = rect(&mut s, "Skirt", [0.0, 0.0], 400.0, 500.0);
    let out = run(
        &mut s,
        json!({"type": "flounce.add", "sides": [{"edge": edges[0]}], "kind": "circular"}),
    )
    .unwrap();
    let (pieces, seams) = made(&out);
    assert_eq!((pieces.len(), seams.len()), (2, 3));
    let p = s.project();
    let names: Vec<&str> = pieces
        .iter()
        .map(|id| p.panel(*id).unwrap().name.as_str())
        .collect();
    assert_eq!(names, ["Flounce", "Flounce 2"]);
    for seam in &seams[..2] {
        let seam = &p.seams()[seam];
        assert!(!seam.gathered);
        // Each half ring's inner arc is half the hem.
        let (a, b) = (
            p.side_length(&seam.a).unwrap(),
            p.side_length(&seam.b).unwrap(),
        );
        assert!((a - 200.0).abs() < 1e-6, "{a}");
        assert!((b - 200.0).abs() < 0.5, "{b}");
    }
    // The halves do not overlap on the board, nor the skirt.
    let boxes: Vec<_> = [panel_named(&s, "Skirt"), pieces[0], pieces[1]]
        .iter()
        .map(|id| p.panel_bounding_box(*id).unwrap())
        .collect();
    for (i, a) in boxes.iter().enumerate() {
        for b in &boxes[i + 1..] {
            let apart =
                a.max.x < b.min.x || b.max.x < a.min.x || a.max.y < b.min.y || b.max.y < a.min.y;
            assert!(apart, "{a:?} {b:?}");
        }
    }
}

#[test]
fn a_flounce_in_a_waist_seam_lies_over_the_skirt() {
    let mut s = Session::new(Project::new("t"));
    let bodice = rect(&mut s, "Bodice", [0.0, 600.0], 400.0, 300.0);
    let skirt = rect(&mut s, "Skirt", [0.0, 0.0], 400.0, 500.0);
    run(
        &mut s,
        json!({"type": "seam.add", "a": {"edge": bodice[0]}, "b": {"edge": skirt[2]}}),
    )
    .unwrap();
    // Given the bodice's waist, it goes on the skirt's, below.
    let out = run(
        &mut s,
        json!({"type": "flounce.add", "sides": [{"edge": bodice[0]}]}),
    )
    .unwrap();
    let (pieces, seams) = made(&out);
    let p = s.project();
    assert_eq!(p.panel(pieces[0]).unwrap().tier, 1, "over the skirt");
    assert_eq!(p.seams()[&seams[0]].a.edges, vec![skirt[2]]);
}

#[test]
fn flounces_on_a_skirts_hems_are_sewn_round_at_its_seams() {
    let mut s = Session::new(Project::new("t"));
    common::women_m(&mut s);
    run(
        &mut s,
        json!({"type": "template.apply", "template": "straight_skirt", "sizes": {"length_cm": 50}}),
    )
    .unwrap();
    // Picked in any order.
    let hems: Vec<Value> = ["Back right", "Front", "Back left"]
        .iter()
        .map(|n| json!({"edge": hem(&s, panel_named(&s, n))}))
        .collect();
    let out = run(&mut s, json!({"type": "flounce.add", "sides": hems})).unwrap();
    let (pieces, seams) = made(&out);
    // Three flounces, sewn to their hems, and to each other at the two
    // side seams and the centre back.
    assert_eq!((pieces.len(), seams.len()), (3, 6));
    // Read back as made together, from any of them.
    let got = run(&mut s, json!({"type": "flounce.get", "panel": pieces[1]})).unwrap();
    assert_eq!(got["panels"].as_array().unwrap().len(), 3, "{got}");
    assert_eq!(got["panels"][0], json!(pieces[1].to_string()));
    assert_eq!(
        (got["kind"].clone(), got["goes"].clone()),
        (json!("straight"), json!("hang"))
    );
    assert!((got["ratio"].as_f64().unwrap() - 1.5).abs() < 1e-3, "{got}");
    let skirt = panel_named(&s, "Front");
    assert_eq!(
        run(&mut s, json!({"type": "flounce.get", "panel": skirt})).unwrap(),
        Value::Null
    );
    let p = s.project();
    for id in &pieces {
        let place = p.panel(*id).unwrap().placement.unwrap();
        // Their tops at the hem: 50 cm under the waist, give or take its
        // curve.
        let front = p
            .panel(panel_named(&s, "Front"))
            .unwrap()
            .placement
            .unwrap();
        let drop = front.top_cm - place.top_cm;
        assert!((49.0..51.0).contains(&drop), "{drop}");
    }

    // It drapes closed, nothing flies.
    let drape = build(
        s.project(),
        Some(&Form::of_project(s.project()).unwrap().unwrap()),
        DEFAULT_SPACING_MM,
    )
    .unwrap();
    let (stats, fastest, highest) = drape_4s(&s, &drape);
    eprintln!("skirt with flounces: {stats:?}, {fastest} m/s, {highest} m over the waist");
    assert!(stats.max_seam_gap < 0.005, "seams open: {stats:?}");
    assert!(fastest < 1.0, "{fastest} m/s after the first second");
}

#[test]
fn a_circular_flounce_on_a_skirt_drapes_closed() {
    let mut s = Session::new(Project::new("t"));
    common::women_m(&mut s);
    run(
        &mut s,
        json!({"type": "template.apply", "template": "straight_skirt", "sizes": {"length_cm": 50}}),
    )
    .unwrap();
    let hems: Vec<Value> = ["Front", "Back left", "Back right"]
        .iter()
        .map(|n| json!({"edge": hem(&s, panel_named(&s, n))}))
        .collect();
    // 360° round: each hem's share, one piece each.
    let out = run(
        &mut s,
        json!({"type": "flounce.add", "sides": hems, "kind": "circular"}),
    )
    .unwrap();
    assert_eq!(made(&out).0.len(), 3);
    let drape = build(
        s.project(),
        Some(&Form::of_project(s.project()).unwrap().unwrap()),
        DEFAULT_SPACING_MM,
    )
    .unwrap();
    let (stats, fastest, highest) = drape_4s(&s, &drape);
    eprintln!("skirt with circular flounces: {stats:?}, {fastest} m/s, {highest} m over the waist");
    // It falls off its starting cone into its folds, not thrown up.
    assert!(stats.max_seam_gap < 0.005, "seams open: {stats:?}");
    assert!(highest < 0.0, "a flounce went {highest} m over the waist");
}

#[test]
fn refused_flounces_say_why() {
    let mut s = Session::new(Project::new("t"));
    let edges = rect(&mut s, "Skirt", [0.0, 0.0], 400.0, 500.0);
    for (bad, field) in [
        (json!({"sides": []}), "sides"),
        (json!({"sides": [{"edge": edges[0]}], "ratio": 4}), "ratio"),
        (
            json!({"sides": [{"edge": edges[0]}], "depth_mm": 5}),
            "depth_mm",
        ),
        (
            json!({"sides": [{"edge": edges[0]}], "kind": "circular", "sweep_deg": 30}),
            "sweep_deg",
        ),
    ] {
        let mut step = bad;
        step["type"] = json!("flounce.add");
        let err = run(&mut s, step).unwrap_err();
        assert!(err.to_string().contains(field), "{err}");
    }
}

/// The edge of `panel` between its two highest points: a neckline.
fn top(s: &Session, panel: PanelId) -> EdgeId {
    let p = s.project();
    let high = p.panel_bounding_box(panel).unwrap().max.y;
    *p.panel(panel)
        .unwrap()
        .contour
        .iter()
        .find(|e| {
            let line = p.edge_polyline(**e).unwrap();
            [line[0], *line.last().unwrap()]
                .iter()
                .all(|q| (q.y - high).abs() < 0.5)
        })
        .unwrap()
}

#[test]
fn a_neckline_flounce_starts_on_the_bodice() {
    let mut s = Session::new(Project::new("t"));
    common::women_m(&mut s);
    run(
        &mut s,
        json!({"type": "template.apply", "template": "dress"}),
    )
    .unwrap();
    let necks: Vec<Value> = ["Front", "Back"]
        .iter()
        .map(|n| json!({"edge": top(&s, panel_named(&s, n))}))
        .collect();
    let out = run(
        &mut s,
        json!({"type": "flounce.add", "sides": necks, "depth_mm": 70}),
    )
    .unwrap();
    let (pieces, _) = made(&out);
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let drape = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    for id in &pieces {
        assert!(
            drape.seats.contains_key(id),
            "{id} is not laid on the dress"
        );
    }
    // Lying on the dress: each of its points starts near the dress's
    // cloth (its ends go on straight past the shoulders, a little off
    // it), none standing up round the neck, 7 cm off.
    let x = |i: usize| drape.scene.particles[i].position;
    let dress: Vec<_> = ["Front", "Back"]
        .iter()
        .flat_map(|name| {
            let id = panel_named(&s, name);
            let piece = drape.pieces.iter().find(|p| p.panel == id).unwrap();
            piece.particles.clone().map(x)
        })
        .collect();
    for id in &pieces {
        let piece = drape.pieces.iter().find(|p| p.panel == *id).unwrap();
        let far = piece
            .particles
            .clone()
            .map(|i| {
                dress
                    .iter()
                    .map(|d| d.distance(x(i)))
                    .fold(f32::MAX, f32::min)
            })
            .fold(0.0, f32::max);
        assert!(far < 0.035, "a flounce point starts {far} m off the dress");
    }
}

/// Four seconds of draping on the CPU: the last step's stats, the fastest
/// point after the first second (m/s) and how far the highest flounce
/// point ever went over the garment's waist (m; negative, under it).
fn drape_4s(s: &Session, drape: &r3d_commands::drape::Drape) -> (StepStats, f32, f32) {
    let flounces: Vec<usize> = drape
        .pieces
        .iter()
        .filter(|p| {
            s.project()
                .panel(p.panel)
                .unwrap()
                .name
                .starts_with("Flounce")
        })
        .flat_map(|p| p.particles.clone())
        .collect();
    let waist = drape
        .pieces
        .iter()
        .filter(|p| !flounces.contains(&p.particles.start))
        .flat_map(|p| p.particles.clone())
        .map(|i| drape.scene.particles[i].position.y)
        .fold(f32::MIN, f32::max);
    let mut solver = CpuSolver::new(drape.scene.clone());
    let (mut fastest, mut highest) = (0.0f32, f32::MIN);
    for frame in 0..240 {
        solver.step(1.0 / 60.0).unwrap();
        let x = solver.positions();
        assert!(x.iter().all(|p| p.is_finite()));
        if frame >= 60 {
            fastest = fastest.max(solver.stats().max_speed);
        }
        for i in &flounces {
            highest = highest.max(x[*i].y - waist);
        }
    }
    (solver.stats(), fastest, highest)
}

#[test]
fn default_depths_suit_the_edge() {
    let mut s = Session::new(Project::new("t"));
    // A cuff: a third of its 330 mm.
    let cuff = rect(&mut s, "Sleeve", [0.0, 0.0], 330.0, 200.0);
    let out = run(
        &mut s,
        json!({"type": "flounce.add", "sides": [{"edge": cuff[0]}]}),
    )
    .unwrap();
    assert!((size(&s, made(&out).0[0])[1] - 110.0).abs() < 1e-6);
    // Over the cloth (its top edge, facing up): 50 mm.
    let out = run(
        &mut s,
        json!({"type": "flounce.add", "sides": [{"edge": cuff[2]}], "ratio": 1}),
    )
    .unwrap();
    let id = made(&out).0[0];
    assert_eq!(s.project().panel(id).unwrap().tier, 1);
    assert!((size(&s, id)[0] - 330.0).abs() < 1e-6);
}

#[test]
fn goes_forces_over_or_hanging() {
    let mut s = Session::new(Project::new("t"));
    let edges = rect(&mut s, "Skirt", [0.0, 0.0], 400.0, 500.0);
    let out = run(
        &mut s,
        json!({"type": "flounce.add", "sides": [{"edge": edges[0]}], "goes": "over"}),
    )
    .unwrap();
    assert_eq!(s.project().panel(made(&out).0[0]).unwrap().tier, 1);
    let out = run(
        &mut s,
        json!({"type": "flounce.add", "sides": [{"edge": edges[2]}], "goes": "hang"}),
    )
    .unwrap();
    assert_eq!(s.project().panel(made(&out).0[0]).unwrap().tier, 0);
}

#[test]
fn a_flounce_set_again_keeps_its_pieces_and_seams() {
    let mut s = Session::new(Project::new("t"));
    let edges = rect(&mut s, "Skirt", [0.0, 0.0], 400.0, 500.0);
    let out = run(
        &mut s,
        json!({"type": "flounce.add", "sides": [{"edge": edges[0]}]}),
    )
    .unwrap();
    let (pieces, seams) = made(&out);
    let id = pieces[0];
    // A tier under it.
    let bottom = s.project().panel(id).unwrap().contour[0];
    run(
        &mut s,
        json!({"type": "flounce.add", "sides": [{"edge": bottom}]}),
    )
    .unwrap();
    let contour = s.project().panel(id).unwrap().contour.clone();
    let before = s.project().clone();
    run(
        &mut s,
        json!({"type": "flounce.set", "panels": [id], "depth_mm": 100, "ratio": 2}),
    )
    .unwrap();
    let p = s.project();
    assert_eq!(p.panel(id).unwrap().contour, contour);
    let [w, h] = size(&s, id);
    assert!(
        (w - 800.0).abs() < 1e-6 && (h - 100.0).abs() < 1e-6,
        "{w} × {h}"
    );
    // It kept its middle and its seam, gathered twice now.
    let (b0, b1) = (
        before.panel_bounding_box(id).unwrap(),
        p.panel_bounding_box(id).unwrap(),
    );
    assert!(((b0.min.x + b0.max.x) - (b1.min.x + b1.max.x)).abs() < 1e-6);
    assert!(
        (b0.max.y - b1.max.y).abs() < 1e-6,
        "its sewn edge stays put"
    );
    let list = run(&mut s, json!({"type": "seam.list"})).unwrap();
    let seam = list
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == json!(seams[0].to_string()))
        .unwrap();
    assert!((seam["gathering_ratio"].as_f64().unwrap() - 2.0).abs() < 1e-6);
    // The tier is still sewn to it: what is sewn to it stays.
    assert_eq!(s.project().seams().len(), before.seams().len());
    run(&mut s, json!({"type": "history.undo"})).unwrap();
    assert_eq!(s.project(), &before);
}

#[test]
fn circular_flounces_set_again_share_their_flare() {
    let mut s = Session::new(Project::new("t"));
    let edges = rect(&mut s, "Skirt", [0.0, 0.0], 400.0, 500.0);
    let other = rect(&mut s, "Back", [600.0, 0.0], 400.0, 500.0);
    let out = run(
        &mut s,
        json!({"type": "flounce.add", "sides": [{"edge": edges[0]}, {"edge": other[0]}], "kind": "circular", "sweep_deg": 240}),
    )
    .unwrap();
    let (pieces, _) = made(&out);
    assert_eq!(pieces.len(), 2);
    run(
        &mut s,
        json!({"type": "flounce.set", "panels": pieces, "sweep_deg": 180, "depth_mm": 120}),
    )
    .unwrap();
    // Each ring 90° now, its inner arc still the hem's length, 120 mm wide.
    for id in &pieces {
        let p = s.project();
        let outline = p.panel_outline(*id).unwrap();
        assert!(polygon_ok(&outline));
        let seam = p
            .seams()
            .values()
            .find(|x| p.side_panel(&x.b) == Some(*id) && p.side_panel(&x.a) != Some(*id))
            .unwrap();
        assert!((p.side_length(&seam.b).unwrap() - 400.0).abs() < 0.5);
        let r = 400.0 / std::f64::consts::FRAC_PI_2;
        let [w, _] = size(&s, *id);
        let expect = 2.0 * (r + 120.0) * std::f64::consts::FRAC_PI_4.sin();
        assert!((w - expect).abs() < 1.0, "{w} against {expect}");
    }
}

fn polygon_ok(outline: &[r3d_geom::DVec2]) -> bool {
    r3d_geom::polygon::is_simple(outline) && r3d_geom::polygon::signed_area(outline) > 0.0
}

#[test]
fn a_piece_reshaped_by_hand_is_no_longer_a_flounce() {
    let mut s = Session::new(Project::new("t"));
    let edges = rect(&mut s, "Skirt", [0.0, 0.0], 400.0, 500.0);
    let refused = |s: &mut Session, id: PanelId| {
        run(
            s,
            json!({"type": "flounce.set", "panels": [id], "depth_mm": 90}),
        )
        .unwrap_err()
        .to_string()
    };
    // The skirt itself is not one: nothing shorter is sewn to it.
    let skirt = panel_named(&s, "Skirt");
    assert!(refused(&mut s, skirt).contains("no longer a flounce"));
    let out = run(
        &mut s,
        json!({"type": "flounce.add", "sides": [{"edge": edges[0]}]}),
    )
    .unwrap();
    let id = made(&out).0[0];
    let corner = s
        .project()
        .edge(s.project().panel(id).unwrap().contour[0])
        .unwrap()
        .start;
    run(
        &mut s,
        json!({"type": "point.move", "point": corner.to_string(), "to": [-300, -400]}),
    )
    .unwrap();
    assert!(refused(&mut s, id).contains("no longer a flounce"));
}

#[test]
fn a_tiered_skirt_is_flounces_under_a_shorter_top() {
    let mut s = Session::new(Project::new("t"));
    common::women_m(&mut s);
    run(
        &mut s,
        json!({"type": "template.apply", "template": "straight_skirt",
               "sizes": {"length_cm": 60}, "tiers": 3}),
    )
    .unwrap();
    let p = s.project();
    // Its three pieces, and three flounces under them twice.
    assert_eq!(p.panels().len(), 9);
    let front = panel_named(&s, "Front");
    let tier2: Vec<PanelId> = p
        .seams()
        .values()
        .flat_map(|seam| [(&seam.a, &seam.b), (&seam.b, &seam.a)])
        .filter(|(a, _)| p.side_panel(a) == Some(front))
        .filter_map(|(_, b)| p.side_panel(b))
        .filter(|id| p.panel(*id).unwrap().name.starts_with("Flounce"))
        .collect();
    assert_eq!(tier2.len(), 1);
    let got = run(&mut s, json!({"type": "flounce.get", "panel": tier2[0]})).unwrap();
    assert_eq!(got["panels"].as_array().unwrap().len(), 3, "{got}");
    assert!((got["ratio"].as_f64().unwrap() - 1.5).abs() < 1e-3, "{got}");
    let depth = got["depth_mm"].as_f64().unwrap();
    // The top reaches 5 cm under the hips, and the tiers share the rest.
    let top = size(&s, front)[1];
    let height = s.project().avatar().unwrap().body.height_cm;
    assert!(top >= 0.115 * height * 10.0 + 49.0, "top {top} mm");
    assert!(
        (top + 2.0 * depth - 600.0).abs() < 10.0,
        "{top} + 2 × {depth}"
    );
    // It remembers the top's length, as drafted.
    let g = s.project().garments().values().next().unwrap();
    let remembered = g.template.as_ref().unwrap().sizes["length_cm"];
    assert!((remembered * 10.0 - top).abs() < 10.0, "{remembered} cm");
    // Each tier 1.5 times as long as the one above.
    let hem_len = s.project().edge_length(hem(&s, front)).unwrap();
    let w2 = size(&s, tier2[0])[0];
    assert!((w2 / hem_len - 1.5).abs() < 0.01, "{w2} over {hem_len}");
    let p = s.project();
    let tier3: Vec<PanelId> = p
        .seams()
        .values()
        .flat_map(|seam| [(&seam.a, &seam.b), (&seam.b, &seam.a)])
        .filter(|(a, _)| p.side_panel(a) == Some(tier2[0]))
        .filter_map(|(_, b)| p.side_panel(b))
        .filter(|id| !tier2.contains(id) && size(&s, *id)[0] > w2)
        .collect();
    assert_eq!(tier3.len(), 1, "{tier3:?}");
    let w3 = size(&s, tier3[0])[0];
    assert!((w3 / w2 - 1.5).abs() < 0.01, "{w3} over {w2}");

    // It drapes closed, nothing flies.
    let drape = build(
        s.project(),
        Some(&Form::of_project(s.project()).unwrap().unwrap()),
        DEFAULT_SPACING_MM,
    )
    .unwrap();
    let (stats, fastest, _) = drape_4s(&s, &drape);
    eprintln!("tiered skirt: {stats:?}, {fastest} m/s");
    assert!(stats.max_seam_gap < 0.005, "seams open: {stats:?}");
    // Its tiers start in folds, as far round as the edge they hang from.
    assert!(stats.max_speed < 0.3, "still moving at 4 s: {stats:?}");

    // One step undone.
    s.undo().unwrap();
    assert!(s.project().panels().is_empty());
}

/// Started as wide as they were cut, full tiers swung in and pulled the
/// waist down 11 cm.
#[test]
fn full_tiers_leave_the_waist_where_it_is() {
    let mut s = Session::new(Project::new("t"));
    common::women_m(&mut s);
    run(
        &mut s,
        json!({"type": "template.apply", "template": "straight_skirt",
               "sizes": {"length_cm": 60}, "tiers": 3, "tier_ratio": 2}),
    )
    .unwrap();
    let drape = build(
        s.project(),
        Some(&Form::of_project(s.project()).unwrap().unwrap()),
        DEFAULT_SPACING_MM,
    )
    .unwrap();
    let mut solver = CpuSolver::new(drape.scene.clone());
    let top = |x: &[glam::Vec3]| x.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    let start = top(solver.positions());
    for _ in 0..240 {
        solver.step(1.0 / 60.0).unwrap();
    }
    let x = solver.positions();
    let slid = start - top(x);
    let model = r3d_sim::Model::new(drape.scene.clone());
    let crossings = r3d_sim::untangle::crossings(&model, x);
    eprintln!(
        "slid {slid:.3} m, {crossings:?} crossings, {:?}",
        solver.stats()
    );
    assert!(slid < 0.03, "slid {slid} m");
    assert!(solver.stats().max_speed < 0.3, "{:?}", solver.stats());
}

#[test]
fn refused_tiers_say_why() {
    let mut s = Session::new(Project::new("t"));
    common::women_m(&mut s);
    let code = |s: &mut Session, v: Value| run(s, v).unwrap_err().message().code;
    assert_eq!(
        code(
            &mut s,
            json!({"type": "template.apply", "template": "straight_skirt", "tiers": 5})
        ),
        "invalid.range"
    );
    assert_eq!(
        code(
            &mut s,
            json!({"type": "template.apply", "template": "t_shirt", "tiers": 2})
        ),
        "invalid.no_tiers"
    );
    assert_eq!(
        code(
            &mut s,
            json!({"type": "template.apply", "template": "a_line_skirt",
                   "sizes": {"length_cm": 28}, "tiers": 4})
        ),
        "invalid.tiers_too_short"
    );
    assert!(s.project().panels().is_empty());
}

#[test]
fn over_a_seam_a_flounce_takes_its_whole_stretch() {
    let mut s = Session::new(Project::new("t"));
    let skirt = rect(&mut s, "Skirt", [0.0, 0.0], 400.0, 500.0);
    let bodice = rect(&mut s, "Bodice", [0.0, 600.0], 400.0, 400.0);
    run(
        &mut s,
        json!({"type": "seam.add", "a": {"edge": skirt[2]}, "b": {"edge": bodice[0], "reversed": true}}),
    )
    .unwrap();
    let over = |side: Value| json!({"type": "flounce.add", "sides": [side], "goes": "over"});
    // Part of it: said why, and nothing changes.
    let part = json!({"edge": skirt[2], "from_mm": 100, "to_mm": 300});
    let before = s.project().clone();
    let e = run(&mut s, over(part)).unwrap_err();
    assert_eq!(e.message().code, "sewn_along_another");
    assert_eq!(*s.project(), before);
    let out = run(&mut s, over(json!({"edge": skirt[2]}))).unwrap();
    assert_eq!(s.project().panel(made(&out).0[0]).unwrap().tier, 1);
}
