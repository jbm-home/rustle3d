#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code
//! Ease added at one level (`docs/specs/77-add-ease.md`).

mod common;

use std::collections::BTreeMap;

use proptest::prelude::*;
use r3d_commands::{CommandError, Progress, Session, Step, drape};
use r3d_core::{EdgeId, Localizable, Project};
use r3d_geom::DVec2;
use serde_json::{Value, json};

fn run(s: &mut Session, v: Value) -> Result<Value, CommandError> {
    s.run_step(&Step::from_value(v).unwrap())
}

fn ok(s: &mut Session, v: Value) -> Value {
    run(s, v).unwrap()
}

fn drafted(template: &str) -> Session {
    let mut s = Session::new(Project::new("t"));
    common::women_m(&mut s);
    ok(
        &mut s,
        json!({"type": "template.apply", "template": template}),
    );
    s
}

fn garment(s: &Session) -> String {
    s.project().garments().keys().next().unwrap().to_string()
}

/// The ease at each level (mm).
fn ease(s: &mut Session) -> BTreeMap<String, f64> {
    let g = garment(s);
    let out = ok(s, json!({"type": "garment.ease", "garment": g}));
    let levels = out["levels"].as_array().unwrap().iter();
    levels
        .map(|l| {
            let at = l["at"].as_str().unwrap().to_owned();
            (at, l["ease_mm"].as_f64().unwrap())
        })
        .collect()
}

fn add(s: &mut Session, more: Value) -> Result<Value, CommandError> {
    let mut step = json!({"type": "garment.add_ease", "garment": garment(s)});
    for (k, v) in more.as_object().unwrap() {
        step[k] = v.clone();
    }
    run(s, step)
}

fn code(r: Result<Value, CommandError>) -> String {
    r.unwrap_err().message().code.to_string()
}

/// How much longer side `a` of each seam is than side `b`.
fn mismatches(p: &Project) -> Vec<f64> {
    let differ = |s: &r3d_core::Seam| p.side_length(&s.a).unwrap() - p.side_length(&s.b).unwrap();
    p.seams()
        .values()
        .filter(|s| !s.gathered)
        .map(differ)
        .collect()
}

/// A piece's outline points in the pattern, but those of `added`.
fn points(p: &Project, added: &[Value]) -> Vec<DVec2> {
    p.points()
        .iter()
        .filter(|(id, _)| !added.contains(&json!(id.to_string())))
        .map(|(_, q)| q.pos)
        .collect()
}

/// The lowest edge of each piece, added up: the hem.
fn hem(p: &Project) -> f64 {
    p.panels()
        .values()
        .map(|panel| {
            let y = |e: &EdgeId| p.edge_geometry(*e).unwrap().point_at_length(1.0).0.y;
            let low = panel.contour.iter().min_by(|a, b| y(a).total_cmp(&y(b)));
            p.edge_length(*low.unwrap()).unwrap()
        })
        .sum()
}

/// A dress in one piece from the bust to the hem, front and back, sewn at
/// the sides by one straight edge each.
fn straight_dress(width: f64) -> Session {
    let mut s = Session::new(Project::new("t"));
    common::women_m(&mut s);
    let mut sides = Vec::new();
    for (name, x, angle) in [("Front", 0.0, 0), ("Back", 700.0, 180)] {
        let out = ok(
            &mut s,
            json!({"type": "panel.create_rect", "name": name, "origin": [x, 0],
                "width": width, "height": 800}),
        );
        let id = out["created"][0].clone();
        ok(
            &mut s,
            json!({"type": "panel.place", "panel": id, "angle_deg": angle, "top_cm": 128}),
        );
        sides.push([out["created"][6].clone(), out["created"][8].clone()]);
    }
    for (a, b) in [(&sides[0][1], &sides[1][0]), (&sides[0][0], &sides[1][1])] {
        ok(
            &mut s,
            json!({"type": "seam.add", "a": {"edge": a}, "b": {"edge": b}}),
        );
    }
    s
}

#[test]
fn every_template_grows_where_asked_and_nowhere_kept() {
    let mut tried = 0;
    for template in [
        "straight_skirt",
        "a_line_skirt",
        "circle_skirt",
        "t_shirt",
        "shirt",
        "trousers",
        "hoodie",
        "joggers",
        "leggings",
        "jeans",
        "shorts",
        "dress",
        "bodysuit",
    ] {
        let mut s = drafted(template);
        let before = ease(&mut s);
        let matched = mismatches(s.project());
        assert!(!before.is_empty(), "{template} is read nowhere");
        for (at, mm) in before.keys().flat_map(|at| [(at, 40.0), (at, -30.0)]) {
            let out = add(&mut s, json!({"at": at, "mm": mm}))
                .unwrap_or_else(|e| panic!("{template} {at}: {e}"));
            let after = ease(&mut s);
            let kept: &[&str] = match at.as_str() {
                "chest" => &["waist", "hips"],
                "waist" => &["chest", "hips", "upper_arm"],
                "hips" => &["waist", "chest", "upper_arm"],
                "thigh" => &["waist", "hips"],
                _ => &["chest", "waist", "hips"],
            };
            let grew = after[at] - before[at];
            assert!((grew - mm).abs() < 1.0, "{template} {at} {mm}: {grew}");
            for level in kept {
                let (Some(a), Some(b)) = (after.get(*level), before.get(*level)) else {
                    continue;
                };
                // A jeans' front pocket makes its side seam bend early.
                let most = if template == "jeans" { 2.0 } else { 1.0 };
                assert!(
                    (a - b).abs() < most,
                    "{template} {at} {mm}: {level} {b} to {a}"
                );
            }
            for d in out["report"]["differences"].as_array().unwrap() {
                let mm = d["mm"].as_f64().unwrap();
                assert!(mm.abs() < 0.5, "{template} {at}: {out}");
            }
            assert_eq!(out["report"]["template"], true);
            tried += 1;
            s.undo().unwrap();
            assert_eq!(mismatches(s.project()), matched);
        }
    }
    assert!(tried > 60, "{tried}");
}

#[test]
fn a_straight_dress_grows_at_the_hips_and_falls_straight() {
    let mut s = straight_dress(520.0);
    let (before, wide) = (ease(&mut s), hem(s.project()));
    let out = add(&mut s, json!({"at": "hips", "mm": 40})).unwrap();
    let after = ease(&mut s);
    assert!((after["hips"] - before["hips"] - 40.0).abs() < 1.0);
    assert!((after["waist"] - before["waist"]).abs() < 1.0);
    assert!((after["chest"] - before["chest"]).abs() < 1.0);
    assert!((hem(s.project()) - wide - 40.0).abs() < 0.1);
    assert!(mismatches(s.project()).iter().all(|d| d.abs() < 0.5));
    assert_eq!(out["report"]["each_side_mm"], 10.0);
    assert!(out["report"].get("template").is_none());
    // Two seams bend at the waist and at the hips, on both sides.
    assert_eq!(out["created"].as_array().unwrap().len(), 8);

    s.undo().unwrap();
    add(&mut s, json!({"at": "hips", "mm": 40, "hem": "keep"})).unwrap();
    assert!((hem(s.project()) - wide).abs() < 0.1);
    let after = ease(&mut s);
    assert!((after["hips"] - before["hips"] - 40.0).abs() < 1.0);

    // Kept at the chest alone, the waist grows on the way.
    s.undo().unwrap();
    add(&mut s, json!({"at": "hips", "mm": 40, "keep": ["chest"]})).unwrap();
    let after = ease(&mut s);
    assert!((after["chest"] - before["chest"]).abs() < 1.0);
    assert!(after["waist"] - before["waist"] > 5.0);
}

#[test]
fn taking_away_what_was_added_gives_the_pattern_back() {
    for (template, levels) in [
        ("dress", &["chest", "waist", "hips"][..]),
        ("shirt", &["chest", "hips", "upper_arm"][..]),
        ("trousers", &["waist", "hips", "thigh"][..]),
    ] {
        for at in levels {
            let mut s = drafted(template);
            let before = s.project().clone();
            let out = add(&mut s, json!({"at": at, "mm": 40})).unwrap();
            let added = out["created"].as_array().cloned().unwrap_or_default();
            let again = add(&mut s, json!({"at": at, "mm": -40})).unwrap();
            assert!(again.get("created").is_none(), "{template} {at}: {again}");
            // The copies' new points are not listed: compare those known.
            let all = points(&before, &added);
            let now: Vec<DVec2> = before
                .points()
                .keys()
                .map(|id| s.project().point(*id).unwrap().pos)
                .collect();
            // A wider sleeve's top finds a new shape, and nearly the same
            // way back.
            let most = if *at == "upper_arm" { 1.5 } else { 0.1 };
            for (a, b) in all.iter().zip(&now) {
                assert!(a.distance(*b) < most, "{template} {at}: {a} to {b}");
            }
        }
    }
}

#[test]
fn every_size_gets_the_same_ease() {
    let mut s = Session::new(Project::new("t"));
    common::women_m(&mut s);
    ok(
        &mut s,
        json!({"type": "grading.use_chart", "chart": "women", "from": "38", "to": "48", "base": "40"}),
    );
    ok(
        &mut s,
        json!({"type": "template.apply", "template": "straight_skirt"}),
    );
    let in_sizes = |p: &Project| -> Vec<f64> {
        let sizes = 0..p.grading().unwrap().sizes.len();
        sizes
            .map(|i| ease(&mut Session::new(p.at_size(i)))["hips"])
            .collect()
    };
    let before = in_sizes(s.project());
    add(&mut s, json!({"at": "hips", "mm": 40})).unwrap();
    for (a, b) in in_sizes(s.project()).iter().zip(&before) {
        assert!((a - b - 40.0).abs() < 1.0, "{b} to {a}");
    }
}

#[test]
fn openings_and_the_crotch_are_left_alone_unless_named() {
    // The shirt's front opening, the trousers' centre seams and fly.
    let mut s = drafted("trousers");
    let out = add(&mut s, json!({"at": "thigh", "mm": 40})).unwrap();
    let inside = out["report"]["inside_leg"].as_array().unwrap().clone();
    assert!(!inside.is_empty());
    s.undo().unwrap();
    let out = add(&mut s, json!({"at": "thigh", "mm": 20})).unwrap();
    assert!(out["report"].get("inside_leg").is_none());
    let used = out["report"]["seams"].as_array().unwrap().clone();
    assert!(inside.iter().all(|id| !used.contains(id)));
    s.undo().unwrap();
    // Named with the side seam, the inside leg takes half.
    let before = ease(&mut s);
    let seams: Vec<Value> = used.into_iter().chain(inside).collect();
    let out = add(&mut s, json!({"at": "thigh", "mm": 40, "seams": seams})).unwrap();
    assert_eq!(out["report"]["each_side_mm"], 10.0);
    let after = ease(&mut s);
    let grew = after["thigh"] - before["thigh"];
    assert!((grew - 40.0).abs() < 1.0, "{grew}: {out}");
    let hips = after["hips"] - before["hips"];
    assert!(hips.abs() < 1.0, "the hips moved by {hips}: {out}");
}

#[test]
fn what_cannot_be_done_says_why() {
    let mut s = straight_dress(520.0);
    let of = |s: &mut Session, v| code(add(s, v));
    assert_eq!(
        of(&mut s, json!({"at": "thigh", "mm": 20})),
        "invalid.not_around"
    );
    assert_eq!(of(&mut s, json!({"at": "hips", "mm": 0})), "invalid.range");
    assert_eq!(
        of(&mut s, json!({"at": "hips", "mm": 301})),
        "invalid.range"
    );
    assert_eq!(
        of(&mut s, json!({"at": "hips", "mm": 20, "keep": ["hips"]})),
        "invalid.kept_level"
    );
    // A side drawn upright by a constraint.
    let side = s.project().panels().values().next().unwrap().contour[1];
    let held = ok(
        &mut s,
        json!({"type": "constraint.add", "constraint": {"kind": "vertical", "edge": side}}),
    );
    let err = add(&mut s, json!({"at": "hips", "mm": 20})).unwrap_err();
    assert_eq!(err.message().code, "held_by_constraints");
    let named = held["created"][0].as_str().unwrap();
    assert!(err.to_string().contains(named), "{err}");

    // One piece around the body, closed by a zipper: nothing to share it.
    let mut s = Session::new(Project::new("t"));
    common::women_m(&mut s);
    let out = ok(
        &mut s,
        json!({"type": "panel.create_rect", "width": 1050, "height": 600}),
    );
    let (id, right, left) = (&out["created"][0], &out["created"][6], &out["created"][8]);
    ok(
        &mut s,
        json!({"type": "panel.place", "panel": id, "angle_deg": 0, "top_cm": 105}),
    );
    ok(
        &mut s,
        json!({"type": "zipper.add", "a": {"edge": right}, "b": {"edge": left}}),
    );
    assert!(ease(&mut s).contains_key("hips"));
    assert_eq!(
        of(&mut s, json!({"at": "hips", "mm": 20})),
        "invalid.no_upright_seam"
    );

    // Without a body there is no level.
    ok(&mut s, json!({"type": "avatar.remove"}));
    assert_eq!(
        of(&mut s, json!({"at": "hips", "mm": 20})),
        "invalid.no_body"
    );
}

#[test]
fn a_shirt_given_room_at_the_chest_still_closes() {
    let mut s = drafted("shirt");
    let before = mismatches(s.project());
    let seams = before.len();
    add(&mut s, json!({"at": "chest", "mm": 60})).unwrap();
    let after = mismatches(s.project());
    // The armholes and the sleeves' tops match as they did: the seams cut
    // in two come after those there were.
    let whole: f64 = before.iter().map(|d| d.abs()).sum();
    let now: f64 = after.iter().map(|d| d.abs()).sum();
    assert!(
        after.len() > seams && (now - whole).abs() < 1.0,
        "{whole} to {now}"
    );
    let out = drape::simulate(s.project(), 90, None, &Progress::default()).unwrap();
    assert!(out.positions.iter().all(|p| p.is_finite()));
    assert!(out.stats.max_seam_gap < 0.005, "{:?}", out.stats);
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    /// Whatever the slant of the side seams, both sides stay as long.
    #[test]
    fn sewn_sides_keep_equal_lengths(
        slant in proptest::collection::vec(-60.0f64..60.0, 2),
        mm in prop_oneof![-80.0f64..-5.0, 5.0f64..200.0],
        at in 0usize..3,
    ) {
        let mut s = straight_dress(520.0);
        // The right side of the front and the left of the back lean alike,
        // and so do the two others.
        let corners: Vec<Vec<r3d_core::PointId>> = s
            .project()
            .panels()
            .values()
            .map(|pn| pn.contour.iter().map(|e| s.project().edge(*e).unwrap().start).collect())
            .collect();
        for (piece, corner, d) in [
            (0, 2, slant[0]),
            (1, 3, -slant[0]),
            (0, 3, slant[1]),
            (1, 2, -slant[1]),
        ] {
            let id = corners[piece][corner];
            let q = s.project().point(id).unwrap().pos;
            ok(&mut s, json!({"type": "point.move", "point": id, "to": [q.x + d, q.y]}));
        }
        let level = ["chest", "waist", "hips"][at];
        let before = ease(&mut s)[level];
        add(&mut s, json!({"at": level, "mm": mm})).unwrap();
        prop_assert!(mismatches(s.project()).iter().all(|d| d.abs() < 0.5));
        let grew = ease(&mut s)[level] - before;
        prop_assert!((grew - mm).abs() < 1.0, "{} for {}", grew, mm);
    }
}

/// Two levels in one batch, as an agent writes it: the front that mirrors
/// the other keeps its seams, as with one command after the other.
#[test]
fn levels_changed_in_one_batch_keep_the_mirrored_front_sewn() {
    let mut s = Session::new(Project::new("Untitled"));
    common::women_m(&mut s);
    let mut run = |v: serde_json::Value| s.run_step(&Step::from_value(v).unwrap()).unwrap();
    run(json!({"type": "template.apply", "template": "shirt"}));
    let garment = s.project().garments().keys().next().unwrap().to_string();
    let drawn = s.project().clone();
    let at = |level: &str, mm: f64| json!({"type": "garment.add_ease", "garment": garment, "at": level, "mm": mm});
    let both = [at("chest", 15.0), at("hips", 20.0)];

    let sewn = |p: &Project| {
        let sides = p.seams().values().map(|x| p.side_length(&x.a).unwrap());
        sides.sum::<f64>()
    };
    let mut apart = Session::new(drawn.clone());
    for step in &both {
        apart
            .run_step(&Step::from_value(step.clone()).unwrap())
            .unwrap();
    }
    let mut together = Session::new(drawn);
    let batch = json!({"type": "batch", "label": "Ease", "commands": both});
    together
        .run_step(&Step::from_value(batch).unwrap())
        .unwrap();
    let (one, two) = (together.project(), apart.project());
    assert_eq!(one.seams().len(), two.seams().len());
    assert!(
        (sewn(one) - sewn(two)).abs() < 0.1,
        "{} {}",
        sewn(one),
        sewn(two)
    );
}
