#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code
//! Pieces under and over others (docs/specs/68).

mod common;
#[path = "common/faced.rs"]
mod faced;

use faced::{Drawn, crossings, faced_dress, faced_shirt, lined_neckline, run, wrong_side};
use r3d_commands::drape::{DEFAULT_SPACING_MM, Form, build, carry_over};
use r3d_commands::{Session, Step};
use r3d_core::{PanelId, Project};
use r3d_sim::{CpuSolver, Solver};
use serde_json::{Value, json};

fn refused(s: &mut Session, v: Value) -> String {
    let step = Step::from_value(v).unwrap();
    s.run_step(&step).unwrap_err().to_string()
}

fn drapes_inside(drawn: Drawn, lined: bool) {
    let s = faced_dress(drawn, lined);
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let drape = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    assert_eq!(drape.seats.len(), if lined { 4 } else { 2 });
    // Each piece starts on the dress: its seams are closed from the start.
    for [a, b] in &drape.scene.seams {
        let at = |i: u32| (&drape.scene.particles[i as usize], i as usize);
        let ((a, i), (b, j)) = (at(*a), at(*b));
        let under = |i: usize| {
            drape
                .pieces
                .iter()
                .any(|p| p.particles.contains(&i) && p.tier < 0)
        };
        if under(i) != under(j) {
            let gap = a.position.distance(b.position);
            assert!(gap < 0.006, "a facing starts {gap} m from its seam");
        }
    }
    let mut solver = CpuSolver::new(drape.scene.clone());
    for _ in 0..240 {
        solver.step(1.0 / 60.0).unwrap();
    }
    let x = solver.positions();
    let stats = solver.stats();
    assert!(x.iter().all(|p| p.is_finite()));
    assert!(stats.max_seam_gap < 0.005, "seams open: {stats:?}");
    let (through, wrong) = (crossings(&drape, x), wrong_side(&drape, x));
    eprintln!("{drawn:?} lined {lined}: {through} crossings, {wrong} on the wrong side");
    assert!(through <= 5, "{through} crossings between the layers");
    assert_eq!(wrong, 0, "points of a facing outside the dress");
}

#[test]
fn a_facing_drapes_inside_the_dress() {
    drapes_inside(Drawn::InPlace, false);
}

#[test]
fn a_facing_drawn_mirrored_and_elsewhere_drapes_inside_the_dress() {
    drapes_inside(Drawn::Elsewhere, false);
}

#[test]
fn a_lining_sewn_to_the_facing_drapes_inside_the_dress() {
    drapes_inside(Drawn::InPlace, true);
}

#[test]
fn a_lining_drawn_mirrored_and_elsewhere_drapes_inside_the_dress() {
    drapes_inside(Drawn::Elsewhere, true);
}

#[test]
fn a_band_over_the_neckline_drapes_outside_the_dress() {
    let mut s = faced_dress(Drawn::Elsewhere, false);
    let [front, a, b] =
        ["Front", "Facing Front", "Facing Back"].map(|n| common::piece(&s, n).panel);
    run(
        &mut s,
        json!({"type": "panel.set_layer", "panels": [a, b], "over": front}),
    );
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let drape = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    let mut solver = CpuSolver::new(drape.scene.clone());
    for _ in 0..180 {
        solver.step(1.0 / 60.0).unwrap();
    }
    let x = solver.positions();
    let (through, wrong) = (crossings(&drape, x), wrong_side(&drape, x));
    eprintln!("a band over: {through} crossings, {wrong} on the wrong side");
    assert!(through <= 5, "{through} crossings");
    assert_eq!(wrong, 0);
}

/// Sewn to a dress already draped, the facing goes to its place on the
/// cloth as it hangs.
#[test]
fn a_facing_added_to_a_draped_dress_goes_under_it() {
    let s = faced_dress(Drawn::Elsewhere, false);
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let mut bare = Session::new(s.project().clone());
    for name in ["Facing Front", "Facing Back"] {
        let id = common::piece(&bare, name).panel;
        run(
            &mut bare,
            json!({"type": "panel.delete", "panel": id, "confirm": true}),
        );
    }
    let old = build(bare.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    let mut solver = CpuSolver::new(old.scene.clone());
    for _ in 0..120 {
        solver.step(1.0 / 60.0).unwrap();
    }
    let mut new = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    carry_over(&old, solver.positions(), &mut new);
    let mut next = CpuSolver::new(new.scene.clone());
    next.continue_at(solver.time());
    for _ in 0..120 {
        next.step(1.0 / 60.0).unwrap();
    }
    let x = next.positions();
    assert!(next.stats().max_seam_gap < 0.005, "{:?}", next.stats());
    assert_eq!((crossings(&new, x), wrong_side(&new, x)), (0, 0));
}

/// A strip half as long again as the hem it is gathered on starts along
/// it, not at the dress's top.
#[test]
fn a_gathered_strip_starts_along_its_seam() {
    let mut s = Session::new(Project::new("Strip"));
    common::women_m(&mut s);
    run(
        &mut s,
        json!({"type": "template.apply", "template": "dress"}),
    );
    let front = common::piece(&s, "Front");
    let hem = front.edges[0].as_str().unwrap().parse().unwrap();
    let hem_mm = s.project().edge_length(hem).unwrap();
    run(
        &mut s,
        json!({"type": "panel.create_rect", "name": "Strip", "origin": [3000, 0],
               "width": hem_mm * 1.5, "height": 150}),
    );
    let strip = common::piece(&s, "Strip");
    let seam = run(
        &mut s,
        json!({"type": "seam.add", "a": {"edge": front.edges[0]},
               "b": {"edge": strip.edges[0]}, "b_goes": "under"}),
    )["created"][0]
        .clone();
    run(
        &mut s,
        json!({"type": "seam.set_gathered", "seam": seam, "gathered": true}),
    );
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let drape = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    assert_eq!(drape.seats.len(), 1);
    let id: PanelId = strip.panel.as_str().unwrap().parse().unwrap();
    let of = drape.pieces.iter().find(|p| p.panel == id).unwrap();
    for [a, b] in &drape.scene.seams {
        let [a, b] = [*a as usize, *b as usize];
        if of.particles.contains(&a) != of.particles.contains(&b) {
            let at = |i: usize| drape.scene.particles[i].position;
            let gap = at(a).distance(at(b));
            assert!(gap < 0.006, "the strip starts {gap} m from its seam");
        }
    }
}

/// A facing and a lining in the dress's neckline seam: three layers, all
/// their points matched, and in order.
#[test]
fn a_facing_and_a_lining_share_the_neckline_seam() {
    let s = lined_neckline(Drawn::Elsewhere);
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let drape = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    for (id, pairs) in &drape.seams {
        let seam = &s.project().seams()[id];
        let n = drape.edges[&seam.a.edges[0]].len();
        assert_eq!(n, drape.edges[&seam.b.edges[0]].len());
        assert_eq!(pairs.len(), n, "{id}: points left out");
    }
    let mut solver = CpuSolver::new(drape.scene.clone());
    for _ in 0..240 {
        solver.step(1.0 / 60.0).unwrap();
    }
    let x = solver.positions();
    let (through, wrong) = (crossings(&drape, x), wrong_side(&drape, x));
    let stats = solver.stats();
    eprintln!("three layers: {through} crossings, {wrong} on the wrong side, {stats:?}");
    assert!(stats.max_seam_gap < 0.005, "seams open: {stats:?}");
    assert!(through <= 10 && wrong == 0, "{through} crossings, {wrong}");
}

/// A skirt, its lining gathered and its waistband meet in one seam.
#[test]
fn a_skirt_its_gathered_lining_and_its_waistband_share_a_seam() {
    let mut s = Session::new(Project::new("Skirt"));
    common::women_m(&mut s);
    let rect = |s: &mut Session, name: &str, x: f64, w: f64, h: f64| {
        run(
            s,
            json!({"type": "panel.create_rect", "name": name, "origin": [x, 0],
                   "width": w, "height": h}),
        );
        common::piece(s, name)
    };
    // Bottom, right, top, left.
    let p: Vec<[common::Piece; 3]> = [("Front", 0.0), ("Back", 3000.0)]
        .map(|(n, x)| {
            [
                rect(&mut s, n, x, 520.0, 500.0),
                rect(&mut s, &format!("Band {n}"), x + 1000.0, 520.0, 40.0),
                rect(&mut s, &format!("Lining {n}"), x + 2000.0, 700.0, 450.0),
            ]
        })
        .into();
    let sew = |s: &mut Session, a: &Value, b: &Value, goes: Option<&str>| {
        run(
            s,
            json!({"type": "seam.add", "a": {"edge": a}, "b": {"edge": b}, "b_goes": goes}),
        )["created"][0]
            .clone()
    };
    for [skirt, band, lining] in &p {
        sew(&mut s, &skirt.edges[2], &band.edges[0], None);
        let seam = sew(&mut s, &skirt.edges[2], &lining.edges[2], Some("under"));
        run(
            &mut s,
            json!({"type": "seam.set_gathered", "seam": seam, "gathered": true}),
        );
    }
    for k in 0..3 {
        sew(&mut s, &p[0][k].edges[1], &p[1][k].edges[3], None);
        sew(&mut s, &p[0][k].edges[3], &p[1][k].edges[1], None);
    }
    // The bands above the skirt; the linings where they are sewn.
    for ([skirt, band, _], angle) in p.iter().zip([0, 180]) {
        for (piece, top) in [(skirt, 105), (band, 109)] {
            run(
                &mut s,
                json!({"type": "panel.place", "panel": piece.panel, "angle_deg": angle,
                       "top_cm": top}),
            );
        }
    }
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let drape = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    assert_eq!(drape.seats.len(), 2);
    let mut solver = CpuSolver::new(drape.scene.clone());
    for _ in 0..240 {
        solver.step(1.0 / 60.0).unwrap();
    }
    let x = solver.positions();
    let (through, wrong) = (crossings(&drape, x), wrong_side(&drape, x));
    let stats = solver.stats();
    eprintln!("skirt: {through} crossings, {wrong} on the wrong side, {stats:?}");
    assert!(stats.max_seam_gap < 0.005, "seams open: {stats:?}");
    assert!(through <= 10 && wrong == 0, "{through} crossings, {wrong}");
}

/// Several pieces on one edge: only on several layers; the edge resized
/// or cut, they follow.
#[test]
fn the_pieces_on_one_edge_stay_matched() {
    let mut s = Session::new(Project::new("t"));
    let edges = ["Skirt", "Band", "Lining"].map(|name| {
        let x = 1000.0 * name.len() as f64;
        run(
            &mut s,
            json!({"type": "panel.create_rect", "name": name, "origin": [x, 0],
                   "width": 400, "height": 300}),
        );
        common::piece(&s, name).edges[2].clone()
    });
    let [skirt, band, lining] = &edges;
    let sew = |b: &Value, goes: Option<&str>| json!({"type": "seam.add", "a": {"edge": skirt}, "b": {"edge": b}, "b_goes": goes});
    run(&mut s, sew(band, None));
    assert!(refused(&mut s, sew(lining, None)).contains("under or over"));
    run(&mut s, sew(lining, Some("under")));
    let twice = refused(&mut s, sew(lining, Some("under")));
    assert!(twice.contains("remove the seam first"), "{twice}");
    // Back with the band, or set where it is already.
    let of = |s: &Session, n: &str| common::piece(s, n).panel;
    let (skirt_id, lining_id) = (of(&s, "Skirt"), of(&s, "Lining"));
    let level = json!({"type": "panel.set_layer", "panels": [lining_id]});
    assert!(refused(&mut s, level).contains("same edge"));
    let again = json!({"type": "panel.set_layer", "panels": [lining_id], "under": skirt_id});
    run(&mut s, again);
    let tier = |s: &Session, n: &str| {
        let id: PanelId = of(s, n).as_str().unwrap().parse().unwrap();
        s.project().panel(id).unwrap().tier
    };
    assert_eq!(tier(&s, "Lining"), -1);
    // A band put under too goes past the lining.
    let band_id = of(&s, "Band");
    let under = json!({"type": "panel.set_layer", "panels": [band_id], "under": skirt_id});
    run(&mut s, under);
    assert_eq!((tier(&s, "Band"), tier(&s, "Lining")), (-2, -1));
    run(
        &mut s,
        json!({"type": "panel.set_layer", "panels": [band_id]}),
    );
    // Part of the edge is another stretch.
    let mut part = sew(&common::piece(&s, "Band").edges[0], Some("over"));
    part["a"] = json!({"edge": skirt, "from_mm": 0, "to_mm": 200});
    let part = refused(&mut s, part);
    assert!(part.contains("remove the seam first"), "{part}");
    // The lining sewn the other way round.
    let last = run(&mut s, json!({"type": "seam.list"}))[1]["id"].clone();
    run(&mut s, json!({"type": "seam.flip", "seam": last}));

    run(
        &mut s,
        json!({"type": "edge.set_length", "edge": skirt, "length_mm": 500}),
    );
    let id = |e: &Value| e.as_str().unwrap().parse().unwrap();
    for e in &edges {
        assert!((s.project().edge_length(id(e)).unwrap() - 500.0).abs() < 1e-6);
    }
    // Cut at 30 %: every piece's edge in two, four seams of two like
    // halves.
    let piece = common::piece(&s, "Skirt");
    let pos = |s: &Session, e: &Value| {
        let l = s.project().edge_polyline(id(e)).unwrap();
        l[0].lerp(l[l.len() - 1], 0.3)
    };
    let top = pos(&s, &piece.edges[2]);
    let bottom = glam::DVec2::new(
        top.x,
        s.project().edge_polyline(id(&piece.edges[0])).unwrap()[0].y,
    );
    run(
        &mut s,
        json!({"type": "panel.cut", "panel": piece.panel, "start": [top.x, top.y + 50.0],
               "segments": [{"kind": "line", "to": [bottom.x, bottom.y - 50.0]}], "sew": false}),
    );
    assert_eq!(s.project().seams().len(), 4);
    let mut lengths: Vec<f64> = Vec::new();
    for seam in s.project().seams().values() {
        let [a, b] = [&seam.a, &seam.b].map(|x| s.project().side_length(x).unwrap());
        assert!((a - b).abs() < 1e-3, "halves {a} and {b} sewn together");
        lengths.push(a.round());
    }
    lengths.sort_by(f64::total_cmp);
    assert_eq!(lengths, [150.0, 150.0, 350.0, 350.0]);
}

/// Under or over pieces take no share of the turn around the body, and
/// follow the piece they are sewn to, placed after them or not.
#[test]
fn arranging_leaves_the_layers_on_their_pieces() {
    let mut s = Session::new(Project::new("t"));
    let rect = |s: &mut Session, name: &str, x: f64, h: f64| {
        run(
            s,
            json!({"type": "panel.create_rect", "name": name, "origin": [x, 0],
                   "width": 400, "height": h}),
        );
        common::piece(s, name)
    };
    let front = rect(&mut s, "Front", 0.0, 600.0);
    let back = rect(&mut s, "Back", 500.0, 600.0);
    let facing = rect(&mut s, "Facing", 1000.0, 60.0);
    for (a, b, goes) in [
        (&front.edges[1], &back.edges[3], None),
        (&front.edges[3], &back.edges[1], None),
        (&front.edges[2], &facing.edges[2], Some("under")),
    ] {
        run(
            &mut s,
            json!({"type": "seam.add", "a": {"edge": a}, "b": {"edge": b}, "b_goes": goes}),
        );
    }
    let angle = |s: &mut Session, id: &Value| {
        let got = run(s, json!({"type": "panel.get", "panel": id}));
        got["placement"]["angle_deg"].as_f64()
    };
    assert_eq!(angle(&mut s, &facing.panel), None);
    run(&mut s, json!({"type": "garment.arrange"}));
    assert_eq!(angle(&mut s, &front.panel), Some(0.0));
    assert_eq!(angle(&mut s, &back.panel), Some(180.0));
    assert_eq!(angle(&mut s, &facing.panel), Some(0.0));
}

#[test]
fn agents_read_what_lies_under_what() {
    let mut s = faced_dress(Drawn::InPlace, false);
    let [front, facing, back] =
        ["Front", "Facing Front", "Facing Back"].map(|n| common::piece(&s, n).panel);
    let got = run(&mut s, json!({"type": "panel.get", "panel": facing}));
    assert_eq!(got["under"], json!([front]));
    assert_eq!(got["from_main"], "under");
    let got = run(&mut s, json!({"type": "panel.get", "panel": front}));
    assert_eq!(got["over"], json!([facing]));
    assert!(got.get("from_main").is_none());
    let seams = run(&mut s, json!({"type": "seam.list"}));
    let under = seams
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x["b_goes"] == "under");
    assert_eq!(under.count(), 4);

    // Over, then back with the main cloth.
    run(
        &mut s,
        json!({"type": "panel.set_layer", "panels": [facing, back], "over": front}),
    );
    let got = run(&mut s, json!({"type": "panel.get", "panel": facing}));
    assert_eq!(got["over"], json!([front]));
    run(
        &mut s,
        json!({"type": "panel.set_layer", "panels": [facing, back]}),
    );
    let got = run(&mut s, json!({"type": "panel.get", "panel": facing}));
    assert!(got.get("from_main").is_none() && got.get("under").is_none());
}

/// Where the facing's sewn edge starts.
fn sewn_at(s: &Session, step: &Value) -> [f64; 2] {
    let edge = step["b"]["edge"].as_str().unwrap().parse().unwrap();
    let start = s.project().edge(edge).unwrap().start;
    s.project().point(start).unwrap().pos.to_array()
}

/// Between a button and its buttonhole, a facing would have to lie over
/// the other front: refused. On the button's front it drapes.
#[test]
fn a_facing_between_buttoned_fronts_is_refused() {
    let (mut s, step) = faced_shirt(true);
    let seams = s.project().seams().len();
    assert!(refused(&mut s, step.clone()).contains("buttonhole"));
    assert_eq!(s.project().seams().len(), seams);

    // Nor by a narrow facing, drawn wider afterwards.
    let facing = common::piece(&s, "Facing");
    let scaled = |x: f64| {
        json!({"type": "panel.scale", "panel": facing.panel, "factor": [x, 1],
               "centre": sewn_at(&s, &step)})
    };
    let (narrow, wide) = (scaled(0.08), scaled(12.5));
    run(&mut s, narrow);
    run(&mut s, step);
    assert!(refused(&mut s, wide).contains("buttonhole"));

    let (mut s, step) = faced_shirt(false);
    run(&mut s, step);
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let drape = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    let mut solver = CpuSolver::new(drape.scene.clone());
    for _ in 0..180 {
        solver.step(1.0 / 60.0).unwrap();
    }
    let through = crossings(&drape, solver.positions());
    eprintln!("facing under the button's front: {through} crossings");
    assert!(through <= 5, "{through} crossings");
}

#[test]
fn what_makes_no_sense_is_refused() {
    let mut s = Session::new(Project::new("t"));
    let rect = |s: &mut Session, x: f64| {
        run(
            s,
            json!({"type": "panel.create_rect", "origin": [x, 0], "width": 100, "height": 100}),
        )["created"][0]
            .clone()
    };
    let (a, b) = (rect(&mut s, 0.0), rect(&mut s, 200.0));
    let own = json!({"type": "panel.set_layer", "panels": [a], "under": a});
    assert!(refused(&mut s, own).contains("under or over itself"));
    let both = json!({"type": "panel.set_layer", "panels": [a], "under": b, "over": b});
    refused(&mut s, both);
    // A copy follows the piece it mirrors.
    let copy = run(&mut s, json!({"type": "panel.mirror", "panel": a}))["created"][0].clone();
    run(
        &mut s,
        json!({"type": "panel.set_layer", "panels": [a], "under": b}),
    );
    let got = run(&mut s, json!({"type": "panel.get", "panel": copy}));
    assert_eq!(got["from_main"], "under");
    let onto_copy = json!({"type": "panel.set_layer", "panels": [a], "over": copy});
    refused(&mut s, onto_copy);
    // Another garment's piece: the garments' order says it.
    let other = run(&mut s, json!({"type": "garment.add", "name": "Coat"}))["created"][0].clone();
    run(
        &mut s,
        json!({"type": "panel.set_garment", "panel": b, "garment": other}),
    );
    let across = json!({"type": "panel.set_layer", "panels": [a], "under": b});
    assert!(refused(&mut s, across).contains("one garment"));
}
