#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code
//! Pieces around the neck and the head (docs/specs/80).

mod common;
#[path = "common/worn.rs"]
mod worn;

use r3d_commands::Session;
use r3d_commands::actions::AvatarMotion;
use r3d_commands::drape::Animation;
use r3d_core::Around;
use r3d_sim::{CpuSolver, Solver};
use serde_json::json;
use worn::{BANDS, band, drape, run, start_gap, stays, worn};

/// Run each case on its own thread.
fn each<T: Sync + Send + Copy>(cases: &[T], check: impl Fn(T) + Sync) {
    std::thread::scope(|scope| {
        for case in cases {
            scope.spawn(|| check(*case));
        }
    });
}

fn drapes(what: &str, s: &Session, motion: Option<&Animation>) {
    let drape = drape(s, motion);
    let gap = start_gap(&drape);
    assert!(gap < 0.01, "{what}: starts {gap} m open");
    let mut solver = CpuSolver::new(drape.scene.clone());
    for _ in 0..300 {
        solver.step(1.0 / 60.0).unwrap();
    }
    stays(what, s, &drape, solver.positions(), motion);
    let open = solver.stats().max_seam_gap;
    assert!(open < 0.005, "{what}: {open} m open");
}

/// Placed around the body, such a band started 18 to 29 cm open and closed
/// without going round the neck: three of the ten ended on the floor.
#[test]
fn a_band_sewn_to_itself_stays_around_the_neck() {
    each(&BANDS, |(width, height, angle, top)| {
        let s = band(width, height, angle, top);
        drapes(&format!("{width} x {height} at {angle}, {top}"), &s, None);
    });
}

#[test]
fn hats_and_chokers_stay_on_without_a_pin() {
    let cases = [
        ("choker", "none"),
        ("beret", "none"),
        ("beret", "bob1"),
        ("beret", "long"),
        ("beret", "afro"),
        ("bucket_hat", "none"),
        ("bucket_hat", "bob1"),
        ("bucket_hat", "ponytail"),
    ];
    each(&cases, |(template, hair)| {
        let s = worn(template, hair);
        assert!(s.project().pins().is_empty());
        drapes(&format!("{template} on {hair}"), &s, None);
    });
}

#[test]
fn hats_and_chokers_stay_on_over_a_walk() {
    let walk = Animation::starting(AvatarMotion::Walk.into(), 0.0);
    let cases = [
        ("choker", "bob1"),
        ("beret", "none"),
        ("bucket_hat", "long"),
    ];
    each(&cases, |(template, hair)| {
        let what = format!("{template} on {hair}, walking");
        drapes(&what, &worn(template, hair), Some(&walk));
    });
}

/// Men, children and babies: the girth is each body's own.
#[test]
fn hats_fit_other_bodies() {
    let man = json!({"masculinity": 1, "height_cm": 182, "bust_cm": 104, "waist_cm": 90,
        "hips_cm": 102});
    let child = json!({"masculinity": 0, "height_cm": 104, "bust_cm": 56, "waist_cm": 53,
        "hips_cm": 58, "age_years": 4});
    let cases = [
        (&man, "beret"),
        (&man, "choker"),
        (&child, "beret"),
        (&child, "bucket_hat"),
    ];
    each(&cases, |(body, template)| {
        let mut s = Session::new(r3d_core::Project::new("t"));
        run(&mut s, json!({"type": "avatar.set", "body": body}));
        run(
            &mut s,
            json!({"type": "template.apply", "template": template}),
        );
        drapes(&format!("{template} on {body}"), &s, None);
    });
}

#[test]
fn a_hat_is_cut_to_the_hair() {
    let girth = |hair: &str| {
        let mut s = worn("beret", hair);
        let list = run(&mut s, json!({"type": "template.list"}));
        let beret = list
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["template"] == "beret");
        beret.unwrap()["sizes"]["girth_cm"].as_f64().unwrap()
    };
    let (bare, afro) = (girth("none"), girth("afro"));
    assert!((50.0..64.0).contains(&bare), "{bare}");
    assert!(afro > bare + 1.0 && afro < bare + 12.0, "{afro} for {bare}");
}

#[test]
fn a_placement_around_the_head_undoes_and_redoes() {
    let mut s = worn("beret", "long");
    let after = s.project().clone();
    let heads = |s: &Session| {
        let around = |p: &r3d_core::Panel| p.placement.is_some_and(|at| at.around == Around::Head);
        s.project().panels().values().filter(|p| around(p)).count()
    };
    assert_eq!(heads(&s), 9, "eight gores and a band");
    s.undo().unwrap();
    assert_eq!(heads(&s), 0);
    s.redo().unwrap();
    assert_eq!(s.project(), &after);
}
