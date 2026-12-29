#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code
//! Slash and spread (`docs/specs/83-freeze-slash-spread.md`).

mod common;

use proptest::prelude::*;
use r3d_commands::{CommandError, Session, Step};
use r3d_core::{EdgeId, Localizable, Project};
use r3d_geom::{DVec2, polygon};
use serde_json::{Value, json};

fn run(s: &mut Session, v: Value) -> Result<Value, CommandError> {
    s.run_step(&Step::from_value(v).unwrap())
}

fn ok(s: &mut Session, v: Value) -> Value {
    run(s, v).unwrap()
}

fn code(r: Result<Value, CommandError>) -> String {
    r.unwrap_err().message().code.to_string()
}

/// A piece `w` wide and `h` high; its id, and its edges from the bottom one
/// on, counter-clockwise.
fn piece(s: &mut Session, x: f64, w: f64, h: f64) -> (Value, Vec<Value>) {
    let out = ok(
        s,
        json!({"type": "panel.create_rect", "name": "Panel", "origin": [x, 0],
            "width": w, "height": h}),
    );
    let made = out["created"].as_array().unwrap();
    let id = made[0].clone();
    let panel = s
        .project()
        .panel(id.as_str().unwrap().parse().unwrap())
        .unwrap();
    let edges = panel.contour.iter().map(|e| json!(e)).collect();
    (id, edges)
}

fn edge(v: &Value) -> EdgeId {
    v.as_str().unwrap().parse().unwrap()
}

fn length(p: &Project, e: &Value) -> f64 {
    p.edge_length(edge(e)).unwrap()
}

fn sound(p: &Project, panel: &Value) -> bool {
    let line = p
        .panel_outline(panel.as_str().unwrap().parse().unwrap())
        .unwrap();
    polygon::is_simple(&line) && polygon::signed_area(&line) > 0.0
}

#[test]
fn three_slashes_flare_the_hem_and_keep_the_waist() {
    let mut s = Session::new(Project::new("t"));
    let (panel, e) = piece(&mut s, 0.0, 300.0, 600.0);
    let grain = ok(&mut s, json!({"type": "panel.get", "panel": panel}))["grain_angle_deg"].clone();
    let out = ok(
        &mut s,
        json!({"type": "panel.spread", "panel": panel, "open": {"edge": e[0]},
            "stay": {"edge": e[2]}, "mm": 50, "count": 3}),
    );
    let p = s.project();
    assert!((length(p, &e[0]) - 450.0).abs() < 1.0, "{out}");
    assert!((length(p, &e[2]) - 300.0).abs() < 0.1, "{out}");
    // The sides are as they were, evenly turned.
    for side in [&e[1], &e[3]] {
        assert!((length(p, side) - 600.0).abs() < 1e-6);
    }
    let at = |v: &Value| {
        let line = p.edge_polyline(edge(v)).unwrap();
        *line.last().unwrap() - line[0]
    };
    let (up, down) = (at(&e[1]), at(&e[3]));
    assert!((up.y + down.y).abs() < 1e-6 && (up.x - down.x).abs() < 1e-6);
    assert!(up.x < -40.0, "{up}");
    assert!(sound(p, &panel));
    let got = ok(&mut s, json!({"type": "panel.get", "panel": panel}));
    assert_eq!(got["grain_angle_deg"], grain);
    assert_eq!(out["report"]["slashes"].as_array().unwrap().len(), 3);
}

#[test]
fn a_parallel_slash_makes_both_edges_longer() {
    let mut s = Session::new(Project::new("t"));
    let (panel, e) = piece(&mut s, 0.0, 300.0, 600.0);
    let (_, other) = piece(&mut s, 600.0, 300.0, 600.0);
    ok(
        &mut s,
        json!({"type": "seam.add", "a": {"edge": e[2]}, "b": {"edge": other[0]}}),
    );
    let out = ok(
        &mut s,
        json!({"type": "panel.spread", "panel": panel, "open": {"edge": e[0]},
            "stay": {"edge": e[2]}, "mode": "parallel", "mm": 40, "count": 2}),
    );
    let p = s.project();
    for long in [&e[0], &e[2]] {
        assert!((length(p, long) - 380.0).abs() < 1e-6);
    }
    for side in [&e[1], &e[3]] {
        assert!((length(p, side) - 600.0).abs() < 1e-6);
    }
    // Straight edges stay straight, and the seam that differs is named.
    let straight = p.edge(edge(&e[0])).unwrap();
    assert_eq!(straight.curve, r3d_core::EdgeCurve::Line);
    let off = out["report"]["differences"].as_array().unwrap();
    assert_eq!(off.len(), 1, "{out}");
    assert!((off[0]["mm"].as_f64().unwrap().abs() - 80.0).abs() < 0.01);
}

#[test]
fn a_flare_leaves_the_waist_seam_matched_and_what_lies_there_in_place() {
    let mut s = Session::new(Project::new("t"));
    let (panel, e) = piece(&mut s, 0.0, 300.0, 600.0);
    let (_, other) = piece(&mut s, 600.0, 300.0, 100.0);
    ok(
        &mut s,
        json!({"type": "seam.add", "a": {"edge": e[2]}, "b": {"edge": other[0]}}),
    );
    // In the smaller part, on the right of the slash.
    let line = ok(
        &mut s,
        json!({"type": "internal_line.add", "panel": panel, "start": [250, 200],
            "segments": [{"kind": "line", "to": [250, 300]}]}),
    )["created"][0]
        .clone();
    let notch = ok(
        &mut s,
        json!({"type": "notch.add", "edge": e[0], "offset_mm": 250}),
    )["created"][0]
        .clone();
    let out = ok(
        &mut s,
        json!({"type": "panel.spread", "panel": panel, "open": {"edge": e[0], "at_mm": 200},
            "stay": {"edge": e[2], "at_mm": 100}, "mm": 60}),
    );
    assert_eq!(out["report"]["differences"], json!([]));
    let p = s.project();
    let drawn = p
        .internal_line(line.as_str().unwrap().parse().unwrap())
        .unwrap();
    let to = drawn.segments[0].end();
    assert!((drawn.start.distance(to) - 100.0).abs() < 1e-6);
    // It turned with its part, about (200, 600), by 60 mm at 600.
    let arm = drawn.start - DVec2::new(200.0, 600.0);
    let angle = 2.0 * (30.0f64 / 600.0).asin();
    let was = DVec2::new(50.0, -400.0);
    assert!((arm.angle_to(was).abs() - angle).abs() < 1e-6);
    // The notch is still 50 mm from the side seam.
    let n = p.notch(notch.as_str().unwrap().parse().unwrap()).unwrap();
    assert!((length(p, &e[0]) - n.offset_mm - 50.0).abs() < 0.01);
    // The larger part stayed.
    let corner = p.edge(edge(&e[0])).unwrap().start;
    assert_eq!(p.point(corner).unwrap().pos, DVec2::ZERO);
}

#[test]
fn a_slash_may_end_at_a_corner() {
    let mut s = Session::new(Project::new("t"));
    let (panel, e) = piece(&mut s, 0.0, 300.0, 600.0);
    ok(
        &mut s,
        json!({"type": "panel.spread", "panel": panel, "open": {"edge": e[0]},
            "stay": {"edge": e[2], "at_mm": 0}, "mm": 60}),
    );
    let p = s.project();
    // Nothing bends the edge that stays.
    assert_eq!(
        p.edge(edge(&e[2])).unwrap().curve,
        r3d_core::EdgeCurve::Line
    );
    assert!((length(p, &e[2]) - 300.0).abs() < 1e-9);
    assert!(sound(p, &panel));
}

#[test]
fn what_cannot_be_spread_is_refused() {
    let mut s = Session::new(Project::new("t"));
    let (panel, e) = piece(&mut s, 0.0, 300.0, 600.0);
    let (_, other) = piece(&mut s, 600.0, 300.0, 600.0);
    let mut ask = |more: Value| {
        let mut step = json!({"type": "panel.spread", "panel": panel, "open": {"edge": e[0]},
            "stay": {"edge": e[2]}, "mm": 50});
        for (k, v) in more.as_object().unwrap() {
            step[k] = v.clone();
        }
        code(run(&mut s, step))
    };
    assert_eq!(ask(json!({"stay": {"edge": e[0]}})), "invalid.same_edge");
    assert_eq!(
        ask(json!({"stay": {"edge": other[0]}})),
        "invalid.other_panel"
    );
    assert_eq!(ask(json!({"mm": 0})), "invalid.range");
    assert_eq!(ask(json!({"mm": 900})), "invalid.range");
    assert_eq!(ask(json!({"count": 0})), "invalid.range");
    assert_eq!(
        ask(json!({"open": {"edge": e[0], "at_mm": 0}})),
        "invalid.outside_edge"
    );
    assert_eq!(
        ask(json!({"open": {"edge": e[0], "at_mm": 100}, "count": 2})),
        "invalid.with_count"
    );
    assert_eq!(
        ask(json!({"stay": {"edge": e[2], "at_mm": 0}, "mode": "parallel"})),
        "invalid.outside_edge"
    );
}

/// The hem and the waist of the first piece of a drafted skirt.
fn hem_and_waist(p: &Project) -> (r3d_core::PanelId, EdgeId, EdgeId) {
    let (id, panel) = p
        .panels()
        .iter()
        .filter(|(_, pn)| pn.mirror_of.is_none())
        .max_by(|a, b| {
            let area = |id| polygon::signed_area(&p.panel_outline(id).unwrap());
            area(*a.0).total_cmp(&area(*b.0))
        })
        .unwrap();
    let y = |e: &EdgeId| {
        let g = p.edge_geometry(*e).unwrap();
        g.point_at_length(g.length() / 2.0).0.y
    };
    let edges = panel.contour.iter().copied();
    let low = edges.clone().min_by(|a, b| y(a).total_cmp(&y(b))).unwrap();
    let high = edges.max_by(|a, b| y(a).total_cmp(&y(b))).unwrap();
    (*id, low, high)
}

#[test]
fn a_template_skirt_is_flared_in_every_size() {
    let mut s = Session::new(Project::new("t"));
    common::women_m(&mut s);
    ok(
        &mut s,
        json!({"type": "grading.use_chart", "chart": "women",
            "from": "38", "to": "48", "base": "40"}),
    );
    ok(
        &mut s,
        json!({"type": "template.apply", "template": "straight_skirt"}),
    );
    let before = s.project().clone();
    let (panel, hem, waist) = hem_and_waist(&before);
    let out = ok(
        &mut s,
        json!({"type": "panel.spread", "panel": panel, "open": {"edge": hem},
            "stay": {"edge": waist}, "mm": 20, "count": 3}),
    );
    assert_eq!(out["report"]["template"], true);
    let after = s.project();
    let n = before.grading().unwrap().sizes.len();
    assert!(n > 3);
    for i in 0..n {
        let (a, b) = (before.at_size(i), after.at_size(i));
        let longer = |e| b.edge_length(e).unwrap() - a.edge_length(e).unwrap();
        assert!(
            (longer(hem) - 60.0).abs() < 1.0,
            "size {i}: {}",
            longer(hem)
        );
        assert!(longer(waist).abs() < 0.1, "size {i}: {}", longer(waist));
        let line = b.panel_outline(panel).unwrap();
        assert!(polygon::is_simple(&line) && polygon::signed_area(&line) > 0.0);
    }
}

#[test]
fn both_halves_of_a_symmetric_piece_open() {
    let mut s = Session::new(Project::new("t"));
    let (panel, e) = piece(&mut s, 0.0, 200.0, 600.0);
    ok(
        &mut s,
        json!({"type": "panel.unfold", "panel": panel, "edge": e[1]}),
    );
    let pairs = {
        let pn = s.project().panel(panel.as_str().unwrap().parse().unwrap());
        pn.unwrap().symmetry.clone().unwrap().edges
    };
    // Asked on the reflected half, the drawn one is opened.
    let twin = |v: &Value| pairs.iter().find(|p| p[0] == edge(v)).unwrap()[1];
    let (hem, waist) = (twin(&e[0]), twin(&e[2]));
    ok(
        &mut s,
        json!({"type": "panel.spread", "panel": panel, "open": {"edge": hem, "at_mm": 80},
            "stay": {"edge": waist, "at_mm": 120}, "mm": 50}),
    );
    let p = s.project();
    for side in [edge(&e[0]), hem] {
        assert!((p.edge_length(side).unwrap() - 250.0).abs() < 1.0);
    }
    for side in [edge(&e[2]), waist] {
        assert!((p.edge_length(side).unwrap() - 200.0).abs() < 0.1);
    }
    assert!(sound(p, &panel));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]
    /// However many slashes and however wide, on a piece with a bent hem and
    /// waist: the hem as much longer, the waist as long, the outline sound.
    #[test]
    fn a_flare_opens_the_hem_only(
        w in 200.0..700.0f64,
        h in 400.0..900.0f64,
        dip in -30.0..30.0f64,
        count in 1u32..9,
        whole in 0.05..0.5f64,
    ) {
        let mut s = Session::new(Project::new("t"));
        let out = ok(&mut s, json!({"type": "panel.create_path", "name": "P", "start": [0, 0],
            "segments": [
                {"kind": "cubic", "c1": [w / 3.0, -dip], "c2": [w * 2.0 / 3.0, -dip], "to": [w, 0]},
                {"kind": "line", "to": [w, h]},
                {"kind": "cubic", "c1": [w * 2.0 / 3.0, h - dip], "c2": [w / 3.0, h - dip], "to": [0, h]},
                {"kind": "line", "to": [0, 0]}]}));
        let panel = out["created"][0].clone();
        let e: Vec<Value> = s.project()
            .panel(panel.as_str().unwrap().parse().unwrap()).unwrap()
            .contour.iter().map(|e| json!(e)).collect();
        let (hem, waist) = (length(s.project(), &e[0]), length(s.project(), &e[2]));
        let mm = whole * h / f64::from(count);
        ok(&mut s, json!({"type": "panel.spread", "panel": panel, "open": {"edge": e[0]},
            "stay": {"edge": e[2]}, "mm": mm, "count": count}));
        let p = s.project();
        let (open, stay) = (length(p, &e[0]) - hem, length(p, &e[2]) - waist);
        prop_assert!((open - whole * h).abs() < 0.02 * whole * h + 1.0, "{} for {}", open, whole * h);
        prop_assert!(stay.abs() < 0.1, "{}", stay);
        prop_assert!(sound(p, &panel));
    }
}
