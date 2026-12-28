#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)] // test code
//! Lapels folded along a roll line (docs/specs/78).

mod common;
#[path = "common/faced.rs"]
mod faced;

use common::piece;
use faced::{add_lapel, face_fronts, lapel_opening, layer_crossings, open_jacket, run, unbuttoned};
use r3d_commands::drape::{DEFAULT_SPACING_MM, Form, build, carry_over};
use r3d_commands::{Session, Step};
use r3d_core::PanelId;
use r3d_sim::{CpuSolver, Solver};
use serde_json::{Value, json};

fn refused(s: &mut Session, step: Value) -> String {
    let before = s.project().clone();
    let error = s.run_step(&Step::from_value(step).unwrap()).unwrap_err();
    assert_eq!(s.project(), &before);
    serde_json::to_string(&r3d_core::Localizable::message(&error)).unwrap()
}

fn id(s: &Session, name: &str) -> PanelId {
    piece(s, name).panel.as_str().unwrap().parse().unwrap()
}

#[test]
fn a_lapel_is_drawn_on_both_fronts_and_undone() {
    let mut s = open_jacket(true);
    let p = s.project();
    // The mirrored front has it too, across the mirror.
    let lines = ["Front left", "Front right"].map(|n| p.lapel_line(id(&s, n)).unwrap());
    let length = |[a, b]: [r3d_geom::DVec2; 2]| a.distance(b);
    assert!((length(lines[0]) - length(lines[1])).abs() < 1e-6);
    // The facings have a point at both ends, so they fold along it too.
    let panel = p.panel(id(&s, "Front left")).unwrap();
    let facing = p.panel(id(&s, "Front left facing")).unwrap();
    let offset = facing.facing.as_ref().unwrap().offset;
    let lapel = panel.lapel.unwrap();
    for end in [lapel.from, lapel.to] {
        let at = p.point(end).unwrap().pos + offset;
        let mut corners = facing.contour.iter().map(|e| {
            let start = p.edge(*e).unwrap().start;
            p.point(start).unwrap().pos
        });
        assert!(corners.any(|c| c.distance(at) < 1e-6));
    }
    let shown = run(
        &mut s,
        json!({"type": "panel.get", "panel": id(&open_jacket(true), "Front left")}),
    );
    assert_eq!(shown["lapel"]["folded"], true);
    let after = s.project().clone();
    s.undo().unwrap();
    let front = id(&s, "Front left");
    assert!(s.project().panel(front).unwrap().lapel.is_none());
    s.redo().unwrap();
    assert_eq!(s.project(), &after);
}

#[test]
fn laid_flat_from_either_front_then_taken_away() {
    let mut s = open_jacket(true);
    let fronts = ["Front left", "Front right"].map(|n| id(&s, n));
    let folded =
        |s: &Session| fronts.map(|f| s.project().panel(f).unwrap().lapel.map(|l| l.folded));
    run(
        &mut s,
        json!({"type": "lapel.set", "panel": fronts[1], "folded": false}),
    );
    assert_eq!(folded(&s), [Some(false); 2]);
    run(&mut s, json!({"type": "lapel.remove", "panel": fronts[0]}));
    assert_eq!(folded(&s), [None; 2]);
    let again = refused(&mut s, json!({"type": "lapel.remove", "panel": fronts[0]}));
    assert!(again.contains("no_lapel"), "{again}");
}

#[test]
fn refused_where_it_cannot_fold() {
    // A facing narrower than the lapel, at once or later.
    let mut s = open_jacket(true);
    let facing = id(&s, "Front left facing");
    let why = refused(
        &mut s,
        json!({"type": "facing.set", "facing": facing, "width_mm": 30}),
    );
    assert!(why.contains("lapel_partly_faced"), "{why}");
    // Along one edge, nothing folds.
    let front = piece(&s, "Front left");
    let end = |mm: f64| json!({"edge": front.edges[1], "at_mm": mm});
    let why = refused(
        &mut s,
        json!({"type": "lapel.add", "panel": front.panel, "from": end(20.0), "to": end(80.0)}),
    );
    assert!(why.contains("no_flap"), "{why}");
}

#[test]
fn a_buttoned_front_keeps_its_lapel_flat() {
    let mut s = unbuttoned();
    face_fronts(&mut s);
    add_lapel(&mut s, true);
    let [left, right] = ["Front left", "Front right"].map(|n| id(&s, n));
    let middle = |s: &Session, id| {
        let o = s.project().panel_outline(id).unwrap();
        let n = o.len() as f64;
        (o.iter().sum::<r3d_geom::DVec2>() / n).to_array()
    };
    let button = json!({"type": "button.add", "panel": left, "at": middle(&s, left),
        "hole_panel": right, "hole_at": middle(&s, right)});
    let step = Step::from_value(button.clone());
    // The command's own field names are checked by the schema.
    if step.is_ok() {
        let why = refused(&mut s, button.clone());
        assert!(why.contains("lapel_buttoned"), "{why}");
        run(
            &mut s,
            json!({"type": "lapel.set", "panel": left, "folded": false}),
        );
        run(&mut s, button);
        let why = refused(
            &mut s,
            json!({"type": "lapel.set", "panel": left, "folded": true}),
        );
        assert!(why.contains("lapel_buttoned"), "{why}");
    } else {
        panic!("{step:?}");
    }
}

#[test]
fn a_lapel_goes_with_its_points() {
    let mut s = open_jacket(true);
    let front = id(&s, "Front left");
    let lapel = s.project().panel(front).unwrap().lapel.unwrap();
    // The facing starts and ends elsewhere: the point can go.
    run(&mut s, json!({"type": "point.remove", "point": lapel.from}));
    assert!(s.project().panel(front).unwrap().lapel.is_none());
}

/// Worn open, both lapels stay folded, the facing outside, nothing through
/// anything; the figures of a walk are in docs/physics.md.
#[test]
fn lapels_drape_folded_back() {
    let s = open_jacket(true);
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let drape = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    assert_eq!(drape.folds.len(), 4);
    let mut solver = CpuSolver::new(drape.scene.clone());
    // Started a few millimetres apart, the layers are in order at once.
    solver.step(1.0 / 60.0).unwrap();
    assert_eq!(layer_crossings(&drape, solver.positions()), 0);
    for _ in 1..180 {
        solver.step(1.0 / 60.0).unwrap();
    }
    let x = solver.positions();
    let (open, through) = (lapel_opening(&s, &drape, x), layer_crossings(&drape, x));
    eprintln!("lapels {open:.0} degrees open, {through} crossings");
    assert!(open < 75.0, "{open}");
    assert!(through < 10, "{through}");
}

/// Folding a lapel while the jacket hangs, or laying it flat, takes the
/// flap to its place and leaves the rest where it is.
#[test]
fn a_lapel_folds_in_a_running_drape() {
    let mut s = open_jacket(false);
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let flat = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    assert!(flat.folds.is_empty());
    let at = |d: &r3d_commands::drape::Drape| -> Vec<_> {
        d.scene.particles.iter().map(|p| p.position).collect()
    };
    let front = id(&s, "Front left");
    run(
        &mut s,
        json!({"type": "lapel.set", "panel": front, "folded": true}),
    );
    let mut folded = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    carry_over(&flat, &at(&flat), &mut folded);
    let x = at(&folded);
    assert!(lapel_opening(&s, &folded, &x) < 30.0);
    // Back.
    let mut again = flat.clone();
    carry_over(&folded, &x, &mut again);
    let far = at(&again)
        .iter()
        .zip(at(&flat))
        .map(|(a, b)| a.distance(b))
        .fold(0.0, f32::max);
    assert!(far < 0.06, "{far}");
}
