#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code
//! Straps (docs/specs/69-flounces-straps-bindings.md).

mod common;

use glam::Vec3;
use r3d_commands::drape::{DEFAULT_SPACING_MM, Drape, Form, Locator, build};
use r3d_commands::{Session, Step};
use r3d_core::{EdgeId, Localizable, PanelId, SeamId};
use r3d_sim::{CpuSolver, Solver};
use serde_json::{Value, json};

fn run(s: &mut Session, v: Value) -> Value {
    s.run_step(&Step::from_value(v).unwrap()).unwrap()
}

fn code(s: &mut Session, v: Value) -> &'static str {
    s.run_step(&Step::from_value(v).unwrap())
        .unwrap_err()
        .message()
        .code
}

/// The panels and the seams a command made.
fn made(out: &Value) -> (Vec<PanelId>, Vec<SeamId>) {
    let ids = out["created"].as_array().unwrap();
    let ids = || ids.iter().filter_map(|v| v.as_str());
    (
        ids().filter_map(|i| i.parse().ok()).collect(),
        ids().filter_map(|i| i.parse().ok()).collect(),
    )
}

/// A pair 8 cm off the middle, `width` wide.
fn strapped(width: f64) -> (Session, Vec<PanelId>) {
    let (mut s, [front, back]) = common::tube();
    let out = run(
        &mut s,
        json!({"type": "strap.add", "front": {"edge": front, "at_mm": 180},
               "back": {"edge": back, "at_mm": 340}, "width_mm": width}),
    );
    let (panels, seams) = made(&out);
    assert_eq!((panels.len(), seams.len()), (2, 4), "{out}");
    (s, panels)
}

fn laid(s: &Session) -> Drape {
    let form = Form::of_project(s.project()).unwrap().unwrap();
    build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap()
}

/// How high the front's top edge is, 18 cm along it (where a strap goes).
fn front_top(s: &Session, drape: &Drape, x: &[Vec3]) -> f32 {
    let p = s.project();
    let (id, _) = p.panels().iter().find(|(_, p)| p.name == "Front").unwrap();
    let b = p.panel_bounding_box(*id).unwrap();
    let at = glam::DVec2::new(b.max.x - 180.0, b.max.y) / 1000.0;
    Locator::new(drape)
        .position(*id, at.as_vec2(), x)
        .unwrap()
        .y
}

/// The drop of the front's top edge over 4 s (m), the straps checked at
/// the start and at rest.
fn drop_over_4s(s: &Session, straps: &[PanelId]) -> f32 {
    let drape = laid(s);
    let body = drape.scene.collider.clone().unwrap();
    let start: Vec<Vec3> = drape.scene.particles.iter().map(|p| p.position).collect();
    // Each strap lies on the body, its right side out all along.
    let on_body = |x: &[Vec3], within: f32| {
        // Over the shoulder; the tape spans the hollow of the collarbone.
        let over = 1.39;
        for id in straps {
            let piece = drape.pieces.iter().find(|p| p.panel == *id).unwrap();
            assert!(piece.particles.len() > 20, "{:?}", piece.particles);
            for t in piece.indices.as_chunks::<3>().0 {
                let [a, b, c] = t.map(|i| x[piece.particles.start + i as usize]);
                let mid = (a + b + c) / 3.0;
                if mid.y < over {
                    continue;
                }
                let on = body.sample(mid).unwrap();
                assert!(on.distance < within, "{} m off at {mid}", on.distance);
                let n = (b - a).cross(c - a).normalize();
                assert!(n.dot(on.normal) > 0.0, "twisted at {mid}");
            }
        }
    };
    on_body(&start, 0.012);
    let mut solver = CpuSolver::new(drape.scene.clone());
    for _ in 0..240 {
        solver.step(1.0 / 60.0).unwrap();
    }
    let x = solver.positions();
    assert!(x.iter().all(|p| p.is_finite()));
    let stats = solver.stats();
    let drop = front_top(s, &drape, &start) - front_top(s, &drape, x);
    eprintln!("{} straps: drop {drop:.4} m, {stats:?}", straps.len());
    assert!(stats.max_seam_gap < 0.005, "seams open: {stats:?}");
    if !straps.is_empty() {
        on_body(x, 0.012);
    }
    drop
}

#[test]
fn a_pair_is_made_at_mirrored_points() {
    let (mut s, straps) = strapped(10.0);
    let got = run(&mut s, json!({"type": "strap.get", "panel": straps[1]}));
    assert_eq!(got["width_mm"], 10.0, "{got}");
    assert_eq!(got["panels"], json!([straps[1], straps[0]]));
    // Sewn at 180 mm from one end of the front's top, and of the other.
    let sides: Vec<[f64; 2]> = s
        .project()
        .seams()
        .values()
        .filter_map(|x| Some([x.a.from_mm?, x.a.to_mm?]))
        .collect();
    assert_eq!(
        sides,
        [
            [175.0, 185.0],
            [335.0, 345.0],
            [335.0, 345.0],
            [175.0, 185.0]
        ]
    );
    let length = got["length_mm"].as_f64().unwrap();
    eprintln!("strap {length} mm");
    assert!((200.0..500.0).contains(&length), "{length}");
}

#[test]
fn straps_hold_the_dress_up() {
    let (loose, _) = common::tube();
    let fell = drop_over_4s(&loose, &[]);
    assert!(fell > 0.05, "it stays up without straps: {fell} m");
    let (s, straps) = strapped(10.0);
    let kept = drop_over_4s(&s, &straps);
    assert!(kept < 0.01, "it drops {kept} m");
}

#[test]
fn spaghetti_straps_hold_the_dress_up() {
    let (s, straps) = strapped(6.0);
    let kept = drop_over_4s(&s, &straps);
    // Narrower, they stretch a little more.
    assert!(kept < 0.012, "it drops {kept} m");
}

#[test]
fn a_strap_set_again_keeps_its_pieces_and_seams() {
    let (mut s, straps) = strapped(10.0);
    let before = s.project().clone();
    run(
        &mut s,
        json!({"type": "strap.set", "panels": straps, "width_mm": 30, "length_mm": 420}),
    );
    let got = run(&mut s, json!({"type": "strap.get", "panel": straps[0]}));
    assert_eq!(got["width_mm"], 30.0);
    assert_eq!(got["back_width_mm"], 10.0);
    assert_eq!(got["length_mm"], 420.0);
    assert_eq!(got["panels"].as_array().unwrap().len(), 2, "{got}");
    let p = s.project();
    assert!(p.seams().keys().eq(before.seams().keys()));
    assert!(p.edges().keys().eq(before.edges().keys()));
    let front = &p.seams().values().nth(2).unwrap().a;
    assert_eq!((front.from_mm, front.to_mm), (Some(165.0), Some(195.0)));
    let after = p.clone();
    s.undo().unwrap();
    assert_eq!(*s.project(), before);
    s.redo().unwrap();
    assert_eq!(*s.project(), after);
}

#[test]
fn a_strap_is_measured_again_on_the_body() {
    let (mut s, straps) = strapped(10.0);
    let length = |s: &mut Session, id: PanelId| {
        run(s, json!({"type": "strap.get", "panel": id}))["length_mm"].clone()
    };
    let cut = length(&mut s, straps[0]);
    run(
        &mut s,
        json!({"type": "strap.set", "panels": straps, "length_mm": 600}),
    );
    let before = s.project().clone();
    run(
        &mut s,
        json!({"type": "strap.set", "panels": straps, "on_body": true}),
    );
    for id in &straps {
        let again = length(&mut s, *id).as_f64().unwrap();
        assert!(
            (again - cut.as_f64().unwrap()).abs() <= 2.0,
            "{again}, {cut}"
        );
    }
    let after = s.project().clone();
    s.undo().unwrap();
    assert_eq!(*s.project(), before);
    s.redo().unwrap();
    assert_eq!(*s.project(), after);
    assert_eq!(
        code(
            &mut s,
            json!({"type": "strap.set", "panels": straps, "on_body": true, "length_mm": 300})
        ),
        "invalid.format"
    );
}

#[test]
fn a_strap_at_an_edges_end_slides_back() {
    let (mut s, [front, back]) = common::tube();
    run(
        &mut s,
        json!({"type": "strap.add", "front": {"edge": front, "at_mm": 0},
               "back": {"edge": back, "at_mm": 520}, "width_mm": 40,
               "length_mm": 400, "mirrored": false}),
    );
    let seam = s.project().seams().values().nth(2).unwrap().clone();
    assert_eq!((seam.a.from_mm, seam.a.to_mm), (None, Some(40.0)));
}

#[test]
fn refused_straps_say_why() {
    let (mut s, [front, back]) = common::tube();
    let add = |f: Value, b: Value, more: Value| {
        let mut v = json!({"type": "strap.add", "front": f, "back": b});
        v.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        v
    };
    let at = |e: EdgeId, mm: f64| json!({"edge": e, "at_mm": mm});
    for (v, why) in [
        (
            add(at(front, 100.0), at(front, 300.0), json!({})),
            "invalid.one_piece",
        ),
        (
            add(at(front, 100.0), at(back, 900.0), json!({})),
            "invalid.range",
        ),
        (
            add(at(front, 100.0), at(back, 400.0), json!({"width_mm": 200})),
            "invalid.range",
        ),
        (
            add(
                at(front, 260.0),
                at(back, 260.0),
                json!({"mirrored": true, "length_mm": 300}),
            ),
            "invalid.no_pair",
        ),
        (
            add(at(front, 260.0), at(back, 260.0), json!({})),
            "invalid.no_tape",
        ),
    ] {
        assert_eq!(code(&mut s, v.clone()), why, "{v}");
    }
    let panel = *s.project().panels().keys().next().unwrap();
    assert_eq!(
        code(
            &mut s,
            json!({"type": "strap.set", "panels": [panel], "width_mm": 20})
        ),
        "invalid.not_a_strap"
    );
    assert_eq!(s.project().panels().len(), 2);
}
