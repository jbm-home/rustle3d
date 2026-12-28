//! Buttons and zippers in the document (spec 26): validation, listing,
//! what follows their pieces, sizes.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code

use r3d_commands::{CommandError, Session, Step};
use r3d_core::{Localizable, Project};
use serde_json::{Value, json};

fn run(s: &mut Session, v: Value) -> Result<Value, CommandError> {
    Step::from_value(v).and_then(|step| s.run_step(&step))
}

/// Two overlapping fronts, 200 × 400 mm, the right one 30 mm left of
/// the left one's edge: ids of the panels and their edges.
fn fronts(s: &mut Session) -> (Value, Value, Vec<Value>, Vec<Value>) {
    let left = run(
        s,
        json!({"type": "panel.create_rect", "origin": [0, 0], "width": 200, "height": 400}),
    )
    .unwrap();
    let right = run(
        s,
        json!({"type": "panel.create_rect", "origin": [300, 0], "width": 200, "height": 400}),
    )
    .unwrap();
    let edges = |r: &Value| r["created"].as_array().unwrap()[5..9].to_vec();
    (
        left["created"][0].clone(),
        right["created"][0].clone(),
        edges(&left),
        edges(&right),
    )
}

#[test]
fn buttons_are_checked_listed_and_follow_their_pieces() {
    let mut s = Session::new(Project::new("t"));
    let (left, right, _, _) = fronts(&mut s);
    let outside = run(
        &mut s,
        json!({"type": "button.add", "panel": left, "at": [250, 100],
            "hole_panel": right, "hole_at": [310, 100]}),
    )
    .unwrap_err();
    assert_eq!(outside.message().code, "invalid.outside_piece");
    let big = run(
        &mut s,
        json!({"type": "button.add", "panel": left, "at": [190, 100], "diameter_mm": 200,
            "hole_panel": right, "hole_at": [310, 100]}),
    )
    .unwrap_err();
    assert_eq!(big.message().code, "invalid.range");
    let out = run(
        &mut s,
        json!({"type": "button.add", "panel": left, "at": [185, 100],
            "hole_panel": right, "hole_at": [315, 100]}),
    )
    .unwrap();
    let id = out["created"][0].clone();
    let list = run(&mut s, json!({"type": "trim.list"})).unwrap();
    let b = &list["buttons"][0];
    assert_eq!(b["id"], id);
    assert_eq!(b["diameter_mm"], json!(11.0));
    assert_eq!(b["closed"], json!(true));
    // The slit runs inward, towards the right front's middle: 11 + 3 mm.
    assert_eq!(b["slit"], json!([[315.0, 100.0], [329.0, 100.0]]));

    // Moving a piece moves what is on it.
    run(
        &mut s,
        json!({"type": "panel.translate", "panel": right, "delta": [100, 0]}),
    )
    .unwrap();
    let b = s.project().buttons().values().next().unwrap().clone();
    assert_eq!(b.hole.at.x, 415.0);
    assert_eq!(b.at.x, 185.0);

    run(
        &mut s,
        json!({"type": "button.set_closed", "buttons": [id], "closed": false}),
    )
    .unwrap();
    assert!(!s.project().buttons().values().next().unwrap().closed);

    // A piece deleted takes its buttons with it, in the same undo step.
    run(
        &mut s,
        json!({"type": "panel.delete", "panel": right, "confirm": true}),
    )
    .unwrap();
    assert!(s.project().buttons().is_empty());
    s.undo().unwrap();
    assert_eq!(s.project().buttons().len(), 1);
}

#[test]
fn zippers_join_free_stretches_and_open_from_the_top() {
    let mut s = Session::new(Project::new("t"));
    let (_, _, le, re) = fronts(&mut s);
    // Edges: 0 bottom, 1 right side, 2 top, 3 left side (going down).
    let zip = run(
        &mut s,
        json!({"type": "zipper.add",
            "a": {"edge": le[1], "to_mm": 180},
            "b": {"edge": re[3], "from_mm": 220, "reversed": true}}),
    )
    .unwrap();
    let id = zip["created"][0].clone();
    // The zipped stretch cannot be sewn.
    let err = run(
        &mut s,
        json!({"type": "seam.add", "a": {"edge": le[1]}, "b": {"edge": re[3]}}),
    )
    .unwrap_err();
    assert_eq!(err.message().code, "sewn");
    // The rest of the edges can.
    run(
        &mut s,
        json!({"type": "seam.add", "a": {"edge": le[1], "from_mm": 180},
            "b": {"edge": re[3], "to_mm": 220, "reversed": true}}),
    )
    .unwrap();
    let list = run(&mut s, json!({"type": "trim.list"})).unwrap();
    assert_eq!(list["zippers"][0]["length_mm"], json!(180.0));
    assert_eq!(list["zippers"][0]["closed"], json!(1.0));
    run(
        &mut s,
        json!({"type": "zipper.set_open", "zipper": id, "open_mm": 45}),
    )
    .unwrap();
    let list = run(&mut s, json!({"type": "trim.list"})).unwrap();
    assert_eq!(list["zippers"][0]["closed"], json!(0.75));
    let err = run(
        &mut s,
        json!({"type": "zipper.set_open", "zipper": id, "open_mm": -1}),
    )
    .unwrap_err();
    assert_eq!(err.message().code, "invalid.negative");
}

#[test]
fn buttons_follow_the_grading() {
    let mut s = Session::new(Project::new("t"));
    let body =
        json!({"masculinity": 0, "height_cm": 168, "bust_cm": 90, "waist_cm": 73, "hips_cm": 98});
    run(&mut s, json!({"type": "avatar.set", "body": body})).unwrap();
    let (left, right, _, _) = fronts(&mut s);
    run(
        &mut s,
        json!({"type": "button.add", "panel": left, "at": [185, 200],
            "hole_panel": right, "hole_at": [315, 200]}),
    )
    .unwrap();
    run(
        &mut s,
        json!({"type": "grading.set_sizes", "sizes": [
            {"name": "S", "height_cm": 0, "bust_cm": -4, "waist_cm": -4, "hips_cm": -4},
            {"name": "M", "height_cm": 0, "bust_cm": 0, "waist_cm": 0, "hips_cm": 0}],
            "base": "M"}),
    )
    .unwrap();
    // Every point of the left front 10 mm further right in size S.
    let p = s.project().clone();
    let left_id = p.panels().keys().next().copied().unwrap();
    for (id, pt) in p.points() {
        if pt.panel == left_id {
            run(
                &mut s,
                json!({"type": "point.set_grade", "point": id.to_string(),
                    "offsets": {"S": [10, 0]}}),
            )
            .unwrap();
        }
    }
    let small = s.project().at_size(0);
    let b = small.buttons().values().next().unwrap();
    assert!((b.at.x - 195.0).abs() < 1e-9, "{}", b.at.x);
    assert!((b.hole.at.x - 315.0).abs() < 1e-9);
}

/// The outline edge whose middle is nearest to (`x`, `y`).
fn edge_near(s: &Session, x: f64, y: f64) -> Value {
    let p = s.project();
    let at = r3d_geom::DVec2::new(x, y);
    let middle = |e: &r3d_core::EdgeId| {
        let line = p.edge_polyline(*e).unwrap();
        (*line.first().unwrap() + *line.last().unwrap()) / 2.0
    };
    let nearest = p
        .edges()
        .keys()
        .min_by(|a, b| middle(a).distance(at).total_cmp(&middle(b).distance(at)))
        .unwrap();
    json!(nearest.to_string())
}

fn cut_at(s: &mut Session, panel: &Value, x: f64, y: f64, sew: bool) -> Value {
    run(
        s,
        json!({"type": "panel.cut", "panel": panel, "start": [x - 50.0, y],
            "segments": [{"kind": "line", "to": [x + 250.0, y]}], "sew": sew}),
    )
    .unwrap()
}

/// The two fronts, each cut and sewn again across: at 250 mm from the
/// hem on the left, `right` on the right.
fn waisted(right: f64) -> Session {
    let mut s = Session::new(Project::new("t"));
    let (l, r, _, _) = fronts(&mut s);
    cut_at(&mut s, &l, 0.0, 250.0, true);
    cut_at(&mut s, &r, 300.0, right, true);
    s
}

/// The edges facing each other, the lower ones first.
fn facing(s: &Session, right: f64) -> [Value; 4] {
    [
        edge_near(s, 200.0, 125.0),
        edge_near(s, 200.0, 325.0),
        edge_near(s, 300.0, right / 2.0),
        edge_near(s, 300.0, 200.0 + right / 2.0),
    ]
}

fn zippers(s: &mut Session) -> Value {
    run(s, json!({"type": "trim.list"})).unwrap()["zippers"].clone()
}

#[test]
fn a_zipper_runs_over_the_seams_it_crosses() {
    let mut s = waisted(244.0);
    let [a0, a1, b0, b1] = facing(&s, 244.0);
    let seams = s.project().seams().clone();
    run(
        &mut s,
        json!({"type": "zipper.add", "a": [{"edge": a0}, {"edge": a1}],
            "b": [{"edge": b0}, {"edge": b1}], "open_mm": 50}),
    )
    .unwrap();
    assert_eq!(*s.project().seams(), seams);
    let z = zippers(&mut s)[0].clone();
    assert_eq!(z["length_mm"], json!(400.0));
    assert_eq!(z["panels"].as_array().unwrap().len(), 4);
    assert_eq!(
        z["crosses"],
        json!([{"a_mm": 250.0, "b_mm": 244.0, "apart_mm": 6.0}])
    );
    // Each side is walked up from the bottom.
    let zip = s.project().zippers().values().next().unwrap().clone();
    for run in [&zip.a, &zip.b] {
        let line: Vec<_> = run
            .iter()
            .flat_map(|side| s.project().side_polyline(side).unwrap())
            .collect();
        assert!(line.windows(2).all(|w| w[0].y <= w[1].y + 1e-9), "{line:?}");
    }
    // One zipper, which the tech pack buys by its whole length.
    assert_eq!(s.project().zippers().len(), 1);
    // Its edges are taken, the upper ones as well.
    let err = run(
        &mut s,
        json!({"type": "seam.add", "a": {"edge": a1}, "b": {"edge": b1}}),
    )
    .unwrap_err();
    assert_eq!(err.message().code, "sewn");
}

#[test]
fn what_cannot_be_one_zipper_is_refused() {
    let mut s = Session::new(Project::new("t"));
    let (l, r, _, _) = fronts(&mut s);
    cut_at(&mut s, &l, 0.0, 250.0, false);
    cut_at(&mut s, &r, 300.0, 250.0, true);
    let [a0, a1, b0, b1] = facing(&s, 250.0);
    let mut refused = |a: Value, b: Value| {
        let err = run(&mut s, json!({"type": "zipper.add", "a": a, "b": b})).unwrap_err();
        err.message()
    };
    // The left halves are not sewn together.
    let m = refused(
        json!([{"edge": a0}, {"edge": a1}]),
        json!([{"edge": b0}, {"edge": b1}]),
    );
    assert_eq!(m.code, "not_following");
    assert_eq!(
        (&m.args["from"], &m.args["to"]),
        (
            &a0.as_str().unwrap().to_owned(),
            &a1.as_str().unwrap().to_owned()
        )
    );
    let m = refused(json!({"edge": a0}), json!([{"edge": b0}, {"edge": b0}]));
    assert_eq!(m.code, "invalid.twice");
    assert_eq!(
        refused(json!([]), json!({"edge": b0})).code,
        "invalid.empty"
    );
    // What is wrong in a side is still said.
    let m = refused(json!({"edgee": a0}), json!({"edge": b0}));
    assert!(m.text.contains("edgee"), "{}", m.text);
    // All around a piece.
    let left = s.project().panels().keys().next().copied().unwrap();
    let around: Vec<Value> = s
        .project()
        .panel(left)
        .unwrap()
        .contour
        .iter()
        .map(|e| json!({"edge": e}))
        .collect();
    let err = run(
        &mut s,
        json!({"type": "zipper.add", "a": around, "b": {"edge": b1}}),
    )
    .unwrap_err();
    assert_eq!(err.message().code, "invalid.closes");
}

#[test]
fn unpicking_a_seam_it_crosses_shortens_a_zipper() {
    let mut s = waisted(250.0);
    let [a0, a1, b0, b1] = facing(&s, 250.0);
    run(
        &mut s,
        json!({"type": "zipper.add", "a": [{"edge": a0}, {"edge": a1}],
            "b": [{"edge": b0}, {"edge": b1}], "open_mm": 170}),
    )
    .unwrap();
    let whole = s.project().clone();
    // The left waist alone: the right side stops there too.
    let waist = whole.seams().keys().next().unwrap().to_string();
    run(&mut s, json!({"type": "seam.remove", "seam": waist})).unwrap();
    let z = zippers(&mut s)[0].clone();
    assert_eq!(
        (&z["length_mm"], &z["open_mm"]),
        (&json!(250.0), &json!(20.0))
    );
    assert_eq!(z["panels"].as_array().unwrap().len(), 2);
    s.undo().unwrap();
    assert_eq!(*s.project(), whole);
    // An upper piece removed: the same.
    let upper = zippers(&mut s)[0]["a"][1]["edges"][0]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let upper = s.project().edge(upper).unwrap().panel.to_string();
    run(
        &mut s,
        json!({"type": "panel.delete", "panel": upper, "confirm": true}),
    )
    .unwrap();
    assert_eq!(zippers(&mut s)[0]["length_mm"], json!(250.0));
    s.undo().unwrap();
    // The bottom one: nothing is left of it.
    let lower = zippers(&mut s)[0]["a"][0]["edges"][0]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let lower = s.project().edge(lower).unwrap().panel.to_string();
    run(
        &mut s,
        json!({"type": "panel.delete", "panel": lower, "confirm": true}),
    )
    .unwrap();
    assert!(s.project().zippers().is_empty());
}

#[test]
fn a_piece_cut_across_its_zipper_keeps_it_as_far_as_it_is_sewn() {
    for (sew, length) in [(true, 400.0), (false, 250.0)] {
        for reversed in [false, true] {
            let mut s = Session::new(Project::new("t"));
            let (l, _, le, re) = fronts(&mut s);
            run(
                &mut s,
                json!({"type": "zipper.add", "a": {"edge": le[1], "reversed": reversed},
                    "b": {"edge": re[3], "reversed": !reversed}}),
            )
            .unwrap();
            // From the top down, the bottom stop is on the upper half.
            let y = if reversed { 150.0 } else { 250.0 };
            cut_at(&mut s, &l, 0.0, y, sew);
            let z = zippers(&mut s)[0].clone();
            assert_eq!(z["length_mm"], json!(length), "{z}");
            let zip = s.project().zippers().values().next().unwrap().clone();
            let other = s.project().run_length(&zip.b).unwrap();
            assert!((other - length).abs() < 1e-6, "{other}");
        }
    }
}

#[test]
fn zippers_end_to_end_become_one() {
    let mut s = waisted(250.0);
    let [a0, a1, b0, b1] = facing(&s, 250.0);
    let mut at_once = waisted(250.0);
    run(
        &mut at_once,
        json!({"type": "zipper.add", "a": [{"edge": a0}, {"edge": a1}],
            "b": [{"edge": b0}, {"edge": b1}], "open_mm": 30}),
    )
    .unwrap();
    let mut add = |a: &Value, b: &Value, open: f64| {
        let reversed = |s: &Session, e: &Value| {
            let line = s
                .project()
                .edge_polyline(e.as_str().unwrap().parse().unwrap())
                .unwrap();
            line.first().unwrap().y > line.last().unwrap().y
        };
        let (ra, rb) = (reversed(&s, a), reversed(&s, b));
        let z = run(
            &mut s,
            json!({"type": "zipper.add", "a": {"edge": a, "reversed": ra},
                "b": {"edge": b, "reversed": rb}, "open_mm": open}),
        )
        .unwrap();
        z["created"][0].clone()
    };
    let low = add(&a0, &b0, 0.0);
    // The upper one with its sides the other way round.
    let high = add(&b1, &a1, 30.0);
    let list = zippers(&mut s);
    assert_eq!(list[0]["above"], high);
    assert_eq!(list[1]["above"], Value::Null);
    let err = run(&mut s, json!({"type": "zipper.join", "zippers": [low]})).unwrap_err();
    assert_eq!(err.message().code, "invalid.not_end_to_end");
    run(
        &mut s,
        json!({"type": "zipper.join", "zippers": [high, low]}),
    )
    .unwrap();
    let one = |s: &Session| s.project().zippers().values().cloned().collect::<Vec<_>>();
    assert_eq!(one(&s), one(&at_once));
}
