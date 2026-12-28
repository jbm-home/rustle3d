#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code
//! Trims in the drape (spec 26): a skirt with a centre-back zipper drapes
//! closed, opens and closes again while it hangs, without starting over.

mod common;
#[path = "common/zipped.rs"]
mod zipped;

use r3d_commands::drape::{DEFAULT_SPACING_MM, Drape, Form, build, carry_over};
use r3d_commands::{Session, Step};
use r3d_core::{EdgeId, Project};
use r3d_sim::{CpuSolver, Solver};
use serde_json::{Value, json};

fn run(s: &mut Session, v: Value) -> Value {
    s.run_step(&Step::from_value(v).unwrap()).unwrap()
}

/// The A-line skirt with its centre back zipped over the top 20 cm
/// instead of sewn.
fn zipped_skirt() -> (Session, Value) {
    let mut s = Session::new(Project::new("t"));
    common::women_m(&mut s);
    common::a_line_skirt(&mut s);
    let left = common::piece(&s, "Back left");
    let cb: EdgeId = left.edges[1].as_str().unwrap().parse().unwrap();
    let seam = s.project().seam_of(cb).unwrap();
    let twin = s.project().seams()[&seam].b.edges[0];
    let len = s.project().edge_length(cb).unwrap();
    let (cb, twin) = (json!(cb.to_string()), json!(twin.to_string()));
    run(
        &mut s,
        json!({"type": "seam.remove", "seam": seam.to_string()}),
    );
    // The left back's centre back runs up from the hem; its mirror image
    // runs down.
    run(
        &mut s,
        json!({"type": "seam.add",
            "a": {"edge": cb, "to_mm": len - 200.0},
            "b": {"edge": twin, "from_mm": 200.0, "reversed": true}}),
    );
    let zip = run(
        &mut s,
        json!({"type": "zipper.add",
            "a": {"edge": cb, "from_mm": len - 200.0},
            "b": {"edge": twin, "to_mm": 200.0, "reversed": true}}),
    );
    (s, zip["created"][0].clone())
}

/// Rebuild after an edit and carry on from `solver`'s state, as the app
/// does.
fn carry(s: &Session, form: &Form, old: &Drape, solver: &CpuSolver) -> (Drape, CpuSolver) {
    let mut new = build(s.project(), Some(form), DEFAULT_SPACING_MM).unwrap();
    carry_over(old, solver.positions(), &mut new);
    let mut next = CpuSolver::new(new.scene.clone());
    next.continue_at(solver.time());
    (new, next)
}

fn frames(solver: &mut CpuSolver, n: usize) {
    for _ in 0..n {
        solver.step(1.0 / 60.0).unwrap();
    }
    assert!(solver.positions().iter().all(|p| p.is_finite()));
}

#[test]
fn a_zipper_opens_and_closes_while_the_skirt_hangs() {
    let (mut s, zip) = zipped_skirt();
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let closed = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    let pairs = closed.scene.closures.len();
    assert!(pairs >= 8, "{pairs} zipper pairs");
    let mut solver = CpuSolver::new(closed.scene.clone());
    frames(&mut solver, 90);
    let st = solver.stats();
    assert!(st.max_closure_gap < 0.002, "zipper open: {st:?}");
    assert!(st.max_seam_gap < 0.005, "{st:?}");

    // Opened all the way: only the bottom stop holds.
    run(
        &mut s,
        json!({"type": "zipper.set_open", "zipper": zip, "open_mm": 200}),
    );
    let (open, mut solver) = carry(&s, &form, &closed, &solver);
    assert_eq!(open.scene.closures.len(), 1);
    frames(&mut solver, 60);
    // The top of the zipper, its last pair while closed, has come apart.
    let [a, b] = closed.scene.closures.last().unwrap().pair;
    let gap = solver.positions()[a as usize].distance(solver.positions()[b as usize]);
    assert!(gap > 0.005, "the opened zipper stayed shut: {gap} m");

    // Closed again: back within a millimetre or two in a second.
    run(
        &mut s,
        json!({"type": "zipper.set_open", "zipper": zip, "open_mm": 0}),
    );
    let (again, mut solver) = carry(&s, &form, &open, &solver);
    assert_eq!(again.scene.closures.len(), pairs);
    frames(&mut solver, 60);
    let st = solver.stats();
    assert!(st.max_closure_gap < 0.002, "did not close again: {st:?}");
    assert!(st.max_speed < 3.0, "{st:?}");
}

/// The shirt's fronts, buttoned, are stacked point for point from the
/// collar down to the hem, and drape in order: the front with the
/// buttonholes over the other everywhere they overlap (its lower corner
/// came out under the other, docs/physics.md "Closures").
#[test]
fn a_shirt_drapes_with_its_fronts_in_order() {
    let mut s = Session::new(Project::new("t"));
    common::women_m(&mut s);
    run(
        &mut s,
        json!({"type": "template.apply", "template": "shirt"}),
    );
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let drape = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    let stacks = &drape.scene.stacks;
    assert!(stacks.len() > 60, "{} stacked points", stacks.len());
    // Down to the hem: the lowest stacked point lies on the fronts' bottom.
    let rest = |i: u32| drape.scene.particles[i as usize].rest;
    let lowest = stacks
        .iter()
        .map(|k| rest(k.particle).y)
        .fold(f32::MAX, f32::min);
    let bottom = drape
        .scene
        .particles
        .iter()
        .map(|p| p.rest.y)
        .fold(f32::MAX, f32::min);
    assert!(
        lowest - bottom < 0.005,
        "stacks stop {} m above the hem",
        lowest - bottom
    );
    let mut solver = CpuSolver::new(drape.scene.clone());
    frames(&mut solver, 300);
    let x = solver.positions();
    let through: Vec<f32> = stacks
        .iter()
        .filter_map(|k| {
            let [a, b, c] = k.triangle.map(|v| x[v as usize]);
            let n = (b - a).cross(c - a).normalize();
            let q = a * k.bary[0] + b * k.bary[1] + c * k.bary[2];
            let side = if k.outside { 1.0 } else { -1.0 };
            let depth = -side * (x[k.particle as usize] - q).dot(n);
            (depth > 0.001).then_some(depth)
        })
        .collect();
    assert!(
        through.is_empty(),
        "points through the other front: {through:?}"
    );
}

/// One zipper over the seams across both back halves (spec 76): closed all
/// along, the seams too; opened to 10 cm under them, the back opens there
/// and the seams hold.
#[test]
fn a_zipper_closes_over_the_seams_it_crosses() {
    let (mut s, zip) = zipped::skirt(0.0);
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let closed = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    // Where it crosses the seams, each piece meets the one facing it.
    let of = |i: u32| {
        let pieces = &closed.pieces;
        pieces
            .iter()
            .position(|p| p.particles.contains(&(i as usize)))
            .unwrap()
    };
    let rest = |i: u32| closed.scene.particles[i as usize].rest.y;
    let pairs: Vec<_> = closed.scene.closures.iter().map(|c| c.pair).collect();
    let mut facing: Vec<_> = pairs.iter().map(|[a, b]| (of(*a), of(*b))).collect();
    facing.dedup();
    assert_eq!(facing.len(), 2, "{facing:?}");
    assert!(
        pairs
            .iter()
            .all(|[a, b]| (rest(*a) - rest(*b)).abs() < 1e-3)
    );
    let mut solver = CpuSolver::new(closed.scene.clone());
    frames(&mut solver, 240);
    let st = solver.stats();
    assert!(st.max_closure_gap < 0.002, "zipper open: {st:?}");
    assert!(st.max_seam_gap < 0.002, "{st:?}");

    run(
        &mut s,
        json!({"type": "zipper.set_open", "zipper": zip, "open_mm": 350}),
    );
    let (_, mut solver) = carry(&s, &form, &closed, &solver);
    frames(&mut solver, 120);
    let st = solver.stats();
    assert!(
        st.max_closure_gap < 0.002 && st.max_seam_gap < 0.002,
        "{st:?}"
    );
    let [a, b] = *pairs.last().unwrap();
    let x = solver.positions();
    let gap = x[a as usize].distance(x[b as usize]);
    assert!(gap > 0.005, "the opened zipper stayed shut: {gap} m");
}
