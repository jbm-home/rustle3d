#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code
//! The necklines of the T-shirt and the dress (docs/specs/67).

mod common;

use glam::DVec2;
use r3d_commands::drape::{DEFAULT_SPACING_MM, Form, build};
use r3d_commands::{Session, Step};
use r3d_core::Project;
use r3d_sim::{CpuSolver, Solver};
use serde_json::{Value, json};

fn run(s: &mut Session, v: Value) -> Value {
    s.run_step(&Step::from_value(v).unwrap()).unwrap()
}

fn refused(s: &mut Session, v: Value) -> String {
    let step = Step::from_value(v).unwrap();
    s.run_step(&step).unwrap_err().to_string()
}

fn drafted(template: &str, neckline: Value) -> Session {
    let mut s = Session::new(Project::new("Untitled"));
    common::women_m(&mut s);
    run(
        &mut s,
        json!({"type": "template.apply", "template": template, "neckline": neckline}),
    );
    s
}

/// The front's outline in size `i` (its points, from its top).
fn front(s: &Session, i: Option<usize>) -> Vec<DVec2> {
    let p = s.project();
    let p = match i {
        Some(i) => p.at_size(i),
        None => p.clone(),
    };
    let panel = p.panels().values().find(|pn| pn.name == "Front").unwrap();
    let points: Vec<DVec2> = panel
        .contour
        .iter()
        .map(|e| p.point(p.edge(*e).unwrap().start).unwrap().pos)
        .collect();
    let top = points.iter().map(|q| q.y).fold(f64::MIN, f64::max);
    points.iter().map(|q| DVec2::new(q.x, q.y - top)).collect()
}

fn seams_match(s: &mut Session) {
    let seams = run(s, json!({"type": "seam.list"}));
    for seam in seams.as_array().unwrap() {
        assert!(seam["mismatch_mm"].as_f64().unwrap() < 1.0, "{seam}");
    }
}

/// A T-shirt and a dress with this neckline: sewn with matched seams, and
/// hanging from the shoulders.
fn hangs(shape: &str, depth_cm: f64) {
    for template in ["t_shirt", "dress"] {
        let mut s = drafted(template, json!({"shape": shape, "depth_cm": depth_cm}));
        seams_match(&mut s);
        let form = Form::of_project(s.project()).unwrap().unwrap();
        let drape = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
        let mut solver = CpuSolver::new(drape.scene);
        for _ in 0..180 {
            solver.step(1.0 / 60.0).unwrap();
        }
        let p = solver.positions();
        assert!(p.iter().all(|v| v.is_finite()));
        let stats = solver.stats();
        assert!(stats.max_seam_gap < 0.005, "seams open: {stats:?}");
        let high = p.iter().map(|v| v.y).fold(f32::MIN, f32::max);
        assert!(
            high > 1.35 && high < 1.50,
            "{template} {shape}: top at {high}"
        );
    }
}

#[test]
fn a_deep_round_neckline_hangs() {
    hangs("round", 18.0);
}

#[test]
fn a_v_neckline_hangs() {
    hangs("v", 20.0);
    // Its point is at the depth asked for, in the middle.
    let s = drafted("t_shirt", json!({"shape": "v", "depth_cm": 20.0}));
    let points = front(&s, None);
    let middle = (points[0].x + points[1].x) / 2.0;
    assert!(
        points
            .iter()
            .any(|q| (q.x - middle).abs() < 1e-6 && (q.y + 200.0).abs() < 1e-6),
        "{points:?}"
    );
}

#[test]
fn a_square_neckline_hangs() {
    hangs("square", 15.0);
}

#[test]
fn a_sweetheart_neckline_hangs() {
    hangs("sweetheart", 17.0);
}

#[test]
fn a_neckline_is_as_deep_in_every_size() {
    let mut s = drafted("t_shirt", json!({"shape": "square", "depth_cm": 14.0}));
    run(
        &mut s,
        json!({"type": "grading.use_chart", "chart": "women",
               "from": "36", "to": "52", "base": "40"}),
    );
    let n = s.project().grading().unwrap().sizes.len();
    for i in 0..n {
        // 14 cm from the neck point, 1.4 cm above the opened shoulder.
        let outline = front(&s, Some(i));
        let corners = outline.iter().filter(|q| (q.y + 126.0).abs() < 1e-6);
        assert_eq!(corners.count(), 2, "size {i}: {outline:?}");
        let mut sized = Session::new(s.project().at_size(i));
        seams_match(&mut sized);
    }
}

#[test]
fn the_list_gives_the_necklines_and_their_usual_depths() {
    let mut s = Session::new(Project::new("Untitled"));
    common::women_m(&mut s);
    let list = run(&mut s, json!({"type": "template.list"}));
    for t in list.as_array().unwrap() {
        let (known, depths): (&[&str], bool) = match t["template"].as_str().unwrap() {
            "t_shirt" | "dress" => (&["round", "v", "square", "sweetheart"], true),
            // Strapless: no shoulder to measure a depth from.
            "bustier" => (&["sweetheart", "straight"], false),
            _ => (&[], false),
        };
        let none = Vec::new();
        let necklines = t["necklines"].as_array().unwrap_or(&none);
        assert!(
            necklines
                .iter()
                .all(|n| n.get("depth_cm").is_some() == depths)
        );
        let shapes: Vec<&str> = necklines
            .iter()
            .map(|n| n["shape"].as_str().unwrap())
            .collect();
        assert_eq!(shapes, known, "{t}");
        // Each is accepted as given.
        for n in necklines {
            drafted(t["template"].as_str().unwrap(), n.clone());
        }
    }
}

#[test]
fn a_neckline_out_of_reach_is_refused() {
    let mut s = Session::new(Project::new("Untitled"));
    common::women_m(&mut s);
    let apply = |template: &str, depth: f64| {
        json!({"type": "template.apply", "template": template,
               "neckline": {"shape": "v", "depth_cm": depth}})
    };
    for depth in [2.0, 60.0, -5.0] {
        assert!(refused(&mut s, apply("dress", depth)).contains("between 5 and"));
    }
    assert!(
        refused(&mut s, apply("hoodie", 15.0)).contains("cannot be chosen so on this template")
    );
    assert!(s.project().panels().is_empty());
}
