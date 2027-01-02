#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code
//! Hoops and the hoop skirt (docs/specs/88).

#[path = "common/hooped.rs"]
mod hooped;

use hooped::{hoops, run, walk, wearing, widths};
use r3d_commands::{CommandError, Session, Step};
use r3d_core::{Localizable, Project};
use r3d_sim::{CpuSolver, Solver};
use serde_json::{Value, json};

fn refused(s: &mut Session, v: Value) -> String {
    let step = Step::from_value(v).unwrap();
    let err: CommandError = s.run_step(&step).unwrap_err();
    err.message().code.to_string()
}

fn hoop_skirt() -> Value {
    json!({"template": "hoop_skirt"})
}

#[test]
fn a_hoop_closes_through_the_seams() {
    let mut s = Session::new(Project::new("t"));
    let rect = |s: &mut Session, x: f64| {
        run(
            s,
            json!({"type": "panel.create_rect", "origin": [x, 0], "width": 100, "height": 200}),
        )["created"]
            .clone()
    };
    let (a, b) = (rect(&mut s, 0.0), rect(&mut s, 300.0));
    // The bottom, right, top and left edges come after the four points.
    let sew = |s: &mut Session, a: &Value, b: &Value| {
        run(
            s,
            json!({"type": "seam.add", "a": {"edge": a}, "b": {"edge": b, "reversed": true}}),
        );
    };
    sew(&mut s, &a[6], &b[8]);
    let hems = json!({"type": "hoop.add", "sides": [{"edge": a[5]}, {"edge": b[5]}]});
    assert_eq!(refused(&mut s, hems.clone()), "invalid.not_a_ring");
    sew(&mut s, &b[6], &a[8]);
    let twice = json!({"type": "hoop.add",
        "sides": [{"edge": a[5]}, {"edge": b[5]}, {"edge": a[5]}, {"edge": b[5]}]});
    assert_eq!(refused(&mut s, twice), "invalid.has_hoop");
    let hoop = run(&mut s, hems.clone())["created"][0].clone();
    assert_eq!(refused(&mut s, hems), "invalid.has_hoop");
    let listed = run(&mut s, json!({"type": "detail.list"}))["hoops"].clone();
    assert_eq!(listed[0]["material"], json!("steel"));
    assert!((listed[0]["length_mm"].as_f64().unwrap() - 200.0).abs() < 1e-3);
    assert_eq!(listed[0]["closed"], json!(true));
    // A side seam undone, it holds nothing, and says so.
    let seam = *s.project().seams().keys().next().unwrap();
    run(&mut s, json!({"type": "seam.remove", "seam": seam}));
    let listed = run(&mut s, json!({"type": "detail.list"}))["hoops"].clone();
    assert_eq!(listed[0]["closed"], json!(false));
    run(&mut s, json!({"type": "hoop.remove", "hoop": hoop}));
    assert_eq!(s.project().hoops().count(), 0);
}

#[test]
fn its_hoops_are_evenly_wider_down_to_the_hem() {
    for count in 3..=6u32 {
        let s = wearing(&[json!({"template": "hoop_skirt", "sizes": {"hem_cm": 100},
            "hoops": {"count": count}})]);
        let p = s.project();
        p.check_integrity().unwrap();
        let mut around: Vec<f64> = p
            .hoops()
            .filter(|(_, h)| h.material == r3d_core::HoopMaterial::Steel)
            .map(|(_, h)| {
                assert!(p.ring_of(&h.sides).is_some());
                p.hoop_length(h)
            })
            .collect();
        around.sort_by(f64::total_cmp);
        assert_eq!(around.len(), count as usize);
        let hem = 1000.0 * std::f64::consts::PI;
        assert!(
            (around.last().unwrap() / hem - 1.0).abs() < 1e-3,
            "{around:?}"
        );
        let steps: Vec<f64> = around.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(
            steps.iter().all(|d| (d / steps[0] - 1.0).abs() < 1e-2),
            "{steps:?}"
        );
    }
    let mut s = wearing(&[]);
    for (wrong, code) in [
        (json!({"hoops": {"count": 2}}), "invalid.range"),
        (json!({"sizes": {"hem_cm": 290}}), "invalid.range"),
        (json!({"sizes": {"hem_cm": 15}}), "invalid.range"),
    ] {
        let mut step = wrong;
        step["type"] = json!("template.apply");
        step["template"] = json!("hoop_skirt");
        assert_eq!(refused(&mut s, step), code);
    }
    let other = json!({"type": "template.apply", "template": "circle_skirt", "hoops": {}});
    assert_eq!(refused(&mut s, other), "invalid.no_hoops");
}

/// The garments' names, next to the body first.
fn layers(s: &Session) -> Vec<String> {
    let p = s.project();
    let named = |id| p.garments()[&id].template.as_ref().unwrap().name.clone();
    p.garments_by_layer().into_iter().map(named).collect()
}

#[test]
fn it_goes_under_the_first_skirt_wide_enough() {
    let circle = json!({"template": "circle_skirt", "sizes": {"length_cm": 90}});
    let s = wearing(&[json!({"template": "t_shirt"}), circle.clone(), hoop_skirt()]);
    assert_eq!(layers(&s), ["t_shirt", "hoop_skirt", "circle_skirt"]);
    // Over a narrow skirt, under the wide one on top of it.
    let straight = json!({"template": "straight_skirt", "sizes": {"length_cm": 80}});
    let s = wearing(&[straight.clone(), circle, hoop_skirt()]);
    assert_eq!(layers(&s), ["straight_skirt", "hoop_skirt", "circle_skirt"]);
    let s = wearing(&[straight, hoop_skirt()]);
    assert_eq!(layers(&s), ["straight_skirt", "hoop_skirt"]);
}

#[test]
fn it_stays_open_walking() {
    let s = wearing(&[hoop_skirt()]);
    let (drape, solver) = walk(&s, 1, 3.0, CpuSolver::new, |_, _, _| ());
    for hoop in hoops(&drape) {
        let [least, _] = widths(hoop, solver.positions());
        assert!(least > 0.85, "{least} of its width");
    }
}

/// How many of the steel hoops still go all around in `p`.
fn rings(p: &Project) -> usize {
    p.hoops()
        .filter(|(_, h)| h.material == r3d_core::HoopMaterial::Steel)
        .filter(|(_, h)| p.ring_of(&h.sides).is_some())
        .count()
}

#[test]
fn its_hoops_stay_closed_on_another_body_and_in_every_size() {
    for body in [
        json!({"masculinity": 0, "height_cm": 168, "bust_cm": 106, "waist_cm": 89, "hips_cm": 114}),
        json!({"masculinity": 0, "height_cm": 158, "bust_cm": 82, "waist_cm": 64, "hips_cm": 90}),
    ] {
        let mut s = wearing(&[hoop_skirt()]);
        let garment = *s.project().garments().keys().next().unwrap();
        run(
            &mut s,
            json!({"type": "garment.fit_to", "garment": garment,
                "avatar": {"body": body, "preset": null}}),
        );
        assert_eq!(rings(s.project()), 4, "{body}");
    }
    let mut s = wearing(&[hoop_skirt()]);
    run(
        &mut s,
        json!({"type": "grading.set_sizes", "base": "M", "sizes": [
            {"name": "S", "height_cm": 0, "bust_cm": -8, "waist_cm": -8, "hips_cm": -8},
            {"name": "M", "height_cm": 0, "bust_cm": 0, "waist_cm": 0, "hips_cm": 0},
            {"name": "L", "height_cm": 4, "bust_cm": 8, "waist_cm": 9, "hips_cm": 8}]}),
    );
    for size in 0..3 {
        assert_eq!(rings(&s.project().at_size(size)), 4, "size {size}");
    }
}
