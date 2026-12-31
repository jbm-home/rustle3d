#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)] // test code
//! Lapels folded along a roll line (docs/specs/78).

mod common;
#[path = "common/faced.rs"]
mod faced;

use common::piece;
use faced::{Lapels, buttoned_jacket, lapel_opening, layer_crossings, open_jacket, run};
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

/// A lapel folds above the top button closed, not through one.
#[test]
fn a_lapel_folds_above_the_buttons_closed() {
    let mut s = buttoned_jacket(Lapels::Flat, None);
    let front = id(&s, "Front left");
    let fold = json!({"type": "lapel.set", "panel": front, "folded": true});
    let why = refused(&mut s, fold.clone());
    assert!(why.contains("lapel_buttoned"), "{why}");
    let start = s.project().lapel_line(front).unwrap()[0];
    let above: Vec<String> = s
        .project()
        .buttons()
        .iter()
        .filter(|(_, b)| b.panel != b.hole.panel && b.at.y > start.y)
        .map(|(id, _)| id.to_string())
        .collect();
    assert!(!above.is_empty());
    let closed = |yes: bool| json!({"type": "button.set_closed", "buttons": above, "closed": yes});
    run(&mut s, closed(false));
    run(&mut s, fold);
    let why = refused(&mut s, closed(true));
    assert!(why.contains("lapel_buttoned"), "{why}");
}

/// The order of the layers, from the body out: facing, front, facing, front;
/// the back is one cloth with both fronts and lies over both facings.
#[test]
fn each_buttoned_front_has_its_layers() {
    let s = buttoned_jacket(Lapels::None, None);
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let drape = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    let order = r3d_sim::layers::Order::new(&drape.scene.pairs);
    let layer = |panel: PanelId| {
        let at = drape.pieces.iter().find(|p| p.panel == panel).unwrap();
        let in_piece =
            |t: &&r3d_sim::scene::Triangle| at.particles.contains(&(t.vertices[0] as usize));
        drape.scene.triangles.iter().find(in_piece).unwrap().garment
    };
    let mut buttons = s.project().buttons().values();
    let button = buttons.find(|b| b.panel != b.hole.panel).unwrap();
    let facing_of = |front: PanelId| {
        let on = drape.seats.iter().find(|(_, seat)| seat.host == front);
        *on.unwrap().0
    };
    let [under, over] = [button.panel, button.hole.panel];
    let stack = [facing_of(under), under, facing_of(over), over].map(layer);
    for (k, a) in stack.iter().enumerate() {
        for b in &stack[k + 1..] {
            assert_eq!(order.side(*a, *b), -1, "{a} under {b}");
            assert_eq!(order.side(*b, *a), 1, "{b} over {a}");
        }
    }
    let back = layer(id(&s, "Back"));
    assert_eq!(stack.map(|a| order.side(back, a)), [1, 0, 1, 0]);
    assert!(drape.scene.stacks.is_empty());
}

fn seconds(drape: &r3d_commands::drape::Drape, s: f32) -> CpuSolver {
    let mut solver = CpuSolver::new(drape.scene.clone());
    for _ in 0..(s * 60.0) as usize {
        solver.step(1.0 / 60.0).unwrap();
    }
    solver
}

/// Both fronts faced and buttoned, the lapels folded back: it drapes without
/// a tangle, the lapels stay folded.
#[test]
fn a_buttoned_jacket_drapes_with_its_lapels_folded() {
    let s = buttoned_jacket(Lapels::Folded, None);
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let drape = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    let solver = seconds(&drape, 3.0);
    let through = layer_crossings(&drape, solver.positions());
    let opened = lapel_opening(&s, &drape, solver.positions());
    eprintln!("{through} crossings, lapels {opened} degrees open");
    assert!(through <= 10, "{through} crossings");
    assert!(opened < 60.0, "{opened} degrees");
}

/// The facings made on a shirt already draped and buttoned come between its
/// fronts, not through them.
#[test]
fn facings_made_on_a_buttoned_drape_find_room() {
    let mut s = buttoned_jacket(Lapels::None, None);
    let faced = s.project().clone();
    s.undo().unwrap();
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let before = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    let solver = seconds(&before, 1.5);
    let mut after = build(&faced, Some(&form), DEFAULT_SPACING_MM).unwrap();
    carry_over(&before, solver.positions(), &mut after);
    let time = solver.time();
    let mut solver = CpuSolver::new(after.scene.clone());
    solver.continue_at(time);
    for _ in 0..90 {
        solver.step(1.0 / 60.0).unwrap();
    }
    let through = layer_crossings(&after, solver.positions());
    eprintln!("{through} crossings");
    assert!(through <= 10, "{through} crossings");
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
