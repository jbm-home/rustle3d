#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code
//! Bones and the bustier they hold up (docs/specs/82).

#[path = "common/strapless.rs"]
mod strapless;

use r3d_commands::drape::{DEFAULT_SPACING_MM, build};
use r3d_commands::{CommandError, Session, Step};
use r3d_core::{Localizable, Project};
use r3d_sim::CpuSolver;
use serde_json::{Value, json};
use strapless::{BODIES, bustier, run, walk};

fn refused(s: &mut Session, v: Value) -> String {
    let step = Step::from_value(v).unwrap();
    let err: CommandError = s.run_step(&step).unwrap_err();
    err.message().code.to_string()
}

fn close(a: &Value, b: f64) -> bool {
    (a.as_f64().unwrap() - b).abs() < 1e-3
}

#[test]
fn a_seam_has_one_bone_on_either_side() {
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
    let (right, left) = (a[6].clone(), b[8].clone());
    run(
        &mut s,
        json!({"type": "seam.add", "a": {"edge": right},
            "b": {"edge": left, "reversed": true}}),
    );
    let add = |edge: &Value| json!({"type": "bone.add", "side": {"edge": edge}});
    let id = run(&mut s, add(&right))["created"][0].clone();
    for edge in [&right, &left] {
        assert_eq!(refused(&mut s, add(edge)), "invalid.has_bone");
    }
    let mut part = add(&a[5]);
    part["side"]["to_mm"] = json!(25);
    assert_eq!(refused(&mut s, part), "invalid.too_short_for_bone");
    assert_eq!(
        refused(
            &mut s,
            json!({"type": "bone.set", "bone": id, "end_mm": 101})
        ),
        "invalid.range"
    );
    let bones = |s: &mut Session| run(s, json!({"type": "detail.list"}))["bones"].clone();
    let listed = bones(&mut s);
    assert_eq!(listed[0]["material"], json!("plastic"));
    assert!(close(&listed[0]["length_mm"], 180.0), "{listed}");
    run(
        &mut s,
        json!({"type": "bone.set", "bone": id, "material": "steel", "end_mm": 25}),
    );
    let listed = bones(&mut s);
    assert_eq!(listed[0]["material"], json!("steel"));
    assert!(close(&listed[0]["length_mm"], 150.0), "{listed}");
    // Drawn as a channel of two rows, and exported in its middle.
    let p = s.project();
    assert_eq!(
        p.sewn_rows()
            .map(|t| p.topstitch_rows(&t).len())
            .sum::<usize>(),
        2
    );
    let (_, bone) = p.bones().next().unwrap();
    let line = p.bone_line(bone);
    let x = |k: usize| line.get(k).unwrap().x;
    assert!(
        (x(0) - 94.0).abs() < 0.01 && (x(1) - 94.0).abs() < 0.01,
        "{line:?}"
    );
    // A bone's edge split, each half has one.
    let top = a[7].clone();
    run(&mut s, add(&top));
    run(
        &mut s,
        json!({"type": "edge.split", "edge": top, "at_mm": 50}),
    );
    assert_eq!(bones(&mut s).as_array().unwrap().len(), 3);
}

#[test]
fn both_necklines_are_drafted_closed_and_boned() {
    for shape in ["sweetheart", "straight"] {
        let mut s = Session::new(Project::new("t"));
        run(
            &mut s,
            json!({"type": "template.apply", "template": "bustier",
                "neckline": {"shape": shape}}),
        );
        let p = s.project();
        assert_eq!(p.panels().len(), 7);
        assert_eq!(
            (p.seams().len(), p.zippers().len(), p.bones().count()),
            (6, 1, 8)
        );
        for seam in p.seams().values() {
            let [a, b] = [&seam.a, &seam.b].map(|side| p.side_length(side).unwrap());
            assert!((a / b - 1.0).abs() < 0.02, "{shape}: {a} mm on {b}");
        }
        let drape = build(p, None, DEFAULT_SPACING_MM).unwrap();
        assert_eq!(drape.scene.bones.len(), 8);
    }
    let mut s = Session::new(Project::new("t"));
    for neckline in [
        json!({"shape": "round"}),
        json!({"shape": "straight", "depth_cm": 8}),
    ] {
        let step = json!({"type": "template.apply", "template": "bustier", "neckline": neckline});
        assert_eq!(refused(&mut s, step), "invalid.no_neckline");
    }
    let step = json!({"type": "template.apply", "template": "dress",
        "neckline": {"shape": "straight"}});
    assert_eq!(refused(&mut s, step), "invalid.no_neckline");
}

#[test]
fn darts_and_bands_are_drafted_and_graded() {
    let apply = |bodice: Value, shape: &str| {
        json!({"type": "template.apply", "template": "bustier", "bodice": bodice,
            "neckline": {"shape": shape}})
    };
    for (darts, banded, shape) in [
        (true, false, "sweetheart"),
        (true, true, "straight"),
        (true, true, "sweetheart"),
        (false, true, "sweetheart"),
    ] {
        let mut s = Session::new(Project::new("t"));
        let shaping = if darts { "darts" } else { "princess" };
        let bodice = json!({"shaping": shaping, "off_shoulder": banded});
        run(&mut s, apply(bodice, shape));
        run(
            &mut s,
            json!({"type": "grading.use_chart", "chart": "women",
                "from": "34", "to": "46", "base": "38"}),
        );
        let what = format!("{shaping} {banded} {shape}");
        let sizes = s.project().grading().unwrap().sizes.len();
        assert_eq!(sizes, 7);
        for size in 0..sizes {
            let p = s.project().at_size(size);
            let pieces = if darts { 5 } else { 7 } + if banded { 2 } else { 0 };
            assert_eq!(p.panels().len(), pieces, "{what}");
            // Two darts and the middle's bone for the two princess seams'.
            assert_eq!(p.bones().count(), if darts { 9 } else { 8 }, "{what}");
            for seam in p.seams().values() {
                let [a, b] = [&seam.a, &seam.b].map(|side| p.side_length(side).unwrap());
                assert!((a / b - 1.0).abs() < 0.03, "{what} {size}: {a} mm on {b}");
            }
            let bands: Vec<_> = p
                .panels()
                .keys()
                .filter_map(|id| {
                    let step = json!({"type": "strap.get", "panel": id});
                    let strap = run(&mut Session::new(p.clone()), step);
                    (!strap.is_null()).then_some(strap)
                })
                .collect();
            assert_eq!(bands.len(), if banded { 2 } else { 0 }, "{what}");
            for band in &bands {
                assert!((band["width_mm"].as_f64().unwrap() - 70.0).abs() < 0.5);
            }
            // The two bands are a pair, set as any straps.
            if let Some(band) = bands.first() {
                assert_eq!(band["panels"].as_array().unwrap().len(), 2, "{what}");
                let set = json!({"type": "strap.set", "panels": band["panels"],
                    "width_mm": 50, "back_width_mm": 50, "length_mm": 400});
                run(&mut Session::new(p.clone()), set);
            }
        }
        let drape = build(s.project(), None, DEFAULT_SPACING_MM).unwrap();
        assert_eq!(drape.scene.bones.len(), s.project().bones().count());
    }
    let mut s = Session::new(Project::new("t"));
    let step = json!({"type": "template.apply", "template": "dress",
        "bodice": {"shaping": "darts"}});
    assert_eq!(refused(&mut s, step), "invalid.no_bodice");
}

/// A bone holds its line wherever it is sewn: on an internal line nothing
/// else is on, and on a part of an edge.
#[test]
fn a_bone_on_a_line_or_a_part_of_an_edge_is_draped() {
    let mut s = Session::new(Project::new("t"));
    let made = run(
        &mut s,
        json!({"type": "panel.create_rect", "origin": [0, 0], "width": 200, "height": 300}),
    )["created"]
        .clone();
    run(
        &mut s,
        json!({"type": "panel.place", "panel": made[0], "around": "flat", "angle_deg": 0,
            "top_cm": 100, "offset_mm": 200}),
    );
    let line = run(
        &mut s,
        json!({"type": "internal_line.add", "panel": made[0], "start": [100, 50],
            "segments": [{"kind": "line", "to": [100, 250]}]}),
    )["created"][0]
        .clone();
    for side in [
        json!({"line": line}),
        json!({"edge": made[6], "from_mm": 70, "to_mm": 230}),
    ] {
        run(
            &mut s,
            json!({"type": "bone.add", "side": side, "end_mm": 0}),
        );
    }
    let drape = build(s.project(), None, DEFAULT_SPACING_MM).unwrap();
    let ends: Vec<_> = drape
        .scene
        .bones
        .iter()
        .map(|b| {
            let at = |i: Option<&u32>| drape.scene.particles[*i.unwrap() as usize].rest;
            at(b.particles.first()).distance(at(b.particles.last()))
        })
        .collect();
    assert_eq!(ends.len(), 2);
    assert!((ends[0] - 0.2).abs() < 1e-4, "{ends:?}");
    assert!((ends[1] - 0.16).abs() < 0.026, "{ends:?}");
}

/// The whole measure (four bodies, eight starts, 10 s) is in the spec.
#[test]
fn a_bustier_stays_up_walking() {
    let (slip, _, _) = walk(&bustier(BODIES[1], json!({})), 1, 3.0, CpuSolver::new);
    assert!(slip.after < 0.01 && slip.walking < 0.01, "{slip:?}");
}

#[test]
fn darts_hold_and_bands_stay_on_the_arms() {
    let bodice = json!({"shaping": "darts", "off_shoulder": true});
    let (slip, _, _) = walk(&bustier(BODIES[1], bodice), 1, 3.0, CpuSolver::new);
    // The arms pull on the cups through the bands.
    assert!(slip.after < 0.02 && slip.walking < 0.02, "{slip:?}");
    // Out over the arms (the torso is 17 cm to its side), and still there.
    assert!(slip.band_out > 0.24 && slip.band < 0.06, "{slip:?}");
}
