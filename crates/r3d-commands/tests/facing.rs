#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code
//! Facings linked to the piece they were made from
//! (`docs/specs/78-facings-and-lapels.md`).

mod common;
#[path = "common/faced.rs"]
mod faced;

use common::{Piece, piece};
use r3d_commands::drape::{DEFAULT_SPACING_MM, Form, build};
use r3d_commands::{CommandError, Session, Step};
use r3d_core::measure::EdgeGeometry;
use r3d_core::{EdgeId, FacingPart, Localizable, PanelId, Project, SeamSide};
use r3d_geom::DVec2;
use r3d_sim::{CpuSolver, Solver};
use serde_json::{Value, json};

fn run(s: &mut Session, v: Value) -> Result<Value, CommandError> {
    s.run_step(&Step::from_value(v).unwrap())
}

fn ok(s: &mut Session, v: Value) -> Value {
    run(s, v.clone()).unwrap_or_else(|e| panic!("{v}: {e}"))
}

fn code(r: Result<Value, CommandError>) -> String {
    r.unwrap_err().message().code.to_string()
}

fn panel(v: &Value) -> PanelId {
    v.as_str().unwrap().parse().unwrap()
}

fn edge(v: &Value) -> EdgeId {
    v.as_str().unwrap().parse().unwrap()
}

/// A jacket's front, its edge curved, then its neckline: edges 0 hem,
/// 1 front edge, 2 neckline, 3 shoulder, 4 armhole, 5 side.
fn jacket() -> (Session, Piece) {
    let mut s = Session::new(Project::new("Jacket"));
    ok(
        &mut s,
        json!({"type": "panel.create_path", "name": "Front", "start": [0, 0], "segments": [
            {"kind": "line", "to": [270, 0]},
            {"kind": "cubic", "c1": [300, 150], "c2": [250, 330], "to": [260, 480]},
            {"kind": "cubic", "c1": [225, 485], "c2": [195, 530], "to": [190, 570]},
            {"kind": "line", "to": [60, 535]},
            {"kind": "cubic", "c1": [75, 450], "c2": [95, 380], "to": [90, 360]},
            {"kind": "line", "to": [0, 0]},
        ]}),
    );
    let front = piece(&s, "Front");
    (s, front)
}

/// The facing along the front edge and the neckline.
fn face(s: &mut Session, front: &Piece, more: Value) -> Result<Value, CommandError> {
    let mut step = json!({"type": "facing.add", "edges": [front.edges[2], front.edges[1]]});
    for (k, v) in more.as_object().unwrap() {
        step[k] = v.clone();
    }
    run(s, step)
}

/// Move a point by so much.
fn by(p: &Project, point: &Value, by: Value) -> Value {
    let at = p
        .point(point.as_str().unwrap().parse().unwrap())
        .unwrap()
        .pos;
    let by = |k: usize| by[k].as_f64().unwrap();
    json!({"type": "point.move", "point": point, "to": [at.x + by(0), at.y + by(1)]})
}

/// Points along an edge, in size `i` or as drawn.
fn along(p: &Project, e: EdgeId, i: Option<usize>) -> Vec<DVec2> {
    let g = match i {
        Some(i) => p.edge_geometry_in(e, i).unwrap(),
        None => p.edge_geometry(e).unwrap(),
    };
    (0..=200)
        .map(|k| f64::from(k) / 200.0)
        .map(|t| match g {
            EdgeGeometry::Line(a, b) => a.lerp(b, t),
            EdgeGeometry::Cubic(c) => c.eval(t),
        })
        .collect()
}

/// Check a facing against its piece, as drawn and in every size: sewn
/// edges as long, inner line `width` from them.
fn check(p: &Project, id: PanelId) {
    p.check_integrity().unwrap();
    let facing = p.panel(id).unwrap();
    let link = facing.facing.as_ref().expect("linked");
    let sizes = p.grading().map_or(0, |g| g.sizes.len());
    for i in std::iter::once(None).chain((0..sizes).map(Some)) {
        let of = |part| {
            facing
                .contour
                .iter()
                .zip(&link.edges)
                .filter(move |(_, m)| m.part == part)
        };
        let mut run = Vec::new();
        for (e, made) in of(FacingPart::Sewn) {
            let (mine, its) = (along(p, *e, i), along(p, made.of, i));
            let length = |q: &[DVec2]| -> f64 { q.windows(2).map(|w| w[0].distance(w[1])).sum() };
            assert!((length(&mine) - length(&its)).abs() < 0.1, "size {i:?}");
            run.extend(mine);
        }
        let mut far = 0.0_f64;
        for (e, _) in of(FacingPart::Inner) {
            for q in along(p, *e, i) {
                let d = run
                    .windows(2)
                    .map(|w| r3d_geom::fit::distance_to_segment(q, w[0], w[1]))
                    .fold(f64::MAX, f64::min);
                // Past the run's ends the line goes on straight.
                let ends = [run[0], run[run.len() - 1]];
                let past = ends.iter().any(|e| e.distance(q) < d + 1e-6);
                if !past || d < link.width_mm {
                    far = far.max((d - link.width_mm).abs());
                }
            }
        }
        assert!(far < 0.5, "the inner line is {far} mm off in size {i:?}");
    }
}

/// How the lengths of the two sides of each seam differ at most.
fn mismatch(p: &Project) -> f64 {
    let differ = |s: &r3d_core::Seam| p.side_length(&s.a).unwrap() - p.side_length(&s.b).unwrap();
    p.seams()
        .values()
        .map(|s| differ(s).abs())
        .fold(0.0, f64::max)
}

#[test]
fn a_facing_is_cut_along_a_curved_front_edge() {
    let (mut s, front) = jacket();
    let made = face(&mut s, &front, json!({})).unwrap();
    // The piece, a seam for each edge, the interfacing.
    assert_eq!(made["created"].as_array().unwrap().len(), 4);
    let id = panel(&made["created"][0]);
    let p = s.project();
    check(p, id);
    let facing = p.panel(id).unwrap();
    assert_eq!((facing.name.as_str(), facing.tier), ("Front facing", -1));
    assert!(mismatch(p) < 1e-6);
    let parts: Vec<_> = facing
        .facing
        .as_ref()
        .unwrap()
        .edges
        .iter()
        .map(|e| e.part)
        .collect();
    assert!(parts.starts_with(&[FacingPart::Sewn, FacingPart::Sewn, FacingPart::End]));
    assert_eq!(parts.last(), Some(&FacingPart::Start));
    let weight = p.interfacings().next().unwrap().1.weight;
    assert_eq!(weight, r3d_core::InterfacingWeight::Medium);
    // Beside its front.
    let (a, b) = (
        p.panel_bounding_box(id).unwrap(),
        p.panel_bounding_box(panel(&front.panel)).unwrap(),
    );
    assert!(a.min.x > b.max.x + 30.0, "{a:?}");

    let got = ok(
        &mut s,
        json!({"type": "panel.get", "panel": id.to_string()}),
    );
    assert_eq!(got["facing_of"], front.panel);
    assert_eq!(got["facing_width_mm"], 60.0);
    assert_eq!(got["under"], json!([front.panel]));
    let listed = ok(&mut s, json!({"type": "panel.list"}));
    let of: Vec<_> = listed
        .as_array()
        .unwrap()
        .iter()
        .map(|p| &p["facing_of"])
        .collect();
    assert_eq!(of, [&Value::Null, &front.panel]);
}

#[test]
fn a_facing_follows_its_front() {
    let (mut s, front) = jacket();
    let id = panel(&face(&mut s, &front, json!({})).unwrap()["created"][0]);
    let sewn = s.project().panel(id).unwrap().contour.clone();
    let before = s.project().clone();
    for (point, shift) in [(1, [15, 5]), (2, [-12, 8]), (3, [5, 10]), (0, [0, 12])] {
        let step = by(s.project(), &front.points[point], json!(shift));
        ok(&mut s, step);
        let p = s.project();
        check(p, id);
        assert!(mismatch(p) < 1e-6);
        assert_eq!(
            p.panel(id).unwrap().contour[..2],
            sewn[..2],
            "the same edges"
        );
        assert_eq!(p.seams().len(), 2);
    }
    for _ in 0..4 {
        s.undo().unwrap();
    }
    assert_eq!(s.project(), &before);

    // Moved on the board, each stays where the other is.
    let at = |s: &Session, id| s.project().panel_bounding_box(id).unwrap().min;
    let source = panel(&front.panel);
    let (facing_at, front_at) = (at(&s, id), at(&s, source));
    ok(
        &mut s,
        json!({"type": "panel.translate", "panel": front.panel, "delta": [-300, 40]}),
    );
    assert!(at(&s, id).distance(facing_at) < 1e-6);
    ok(
        &mut s,
        json!({"type": "panel.translate", "panel": id.to_string(), "delta": [70, 0]}),
    );
    assert!(at(&s, id).distance(facing_at + DVec2::new(70.0, 0.0)) < 1e-6);
    assert!(at(&s, source).distance(front_at + DVec2::new(-300.0, 40.0)) < 1e-6);
    let step = by(s.project(), &front.points[2], json!([3, 3]));
    ok(&mut s, step);
    check(s.project(), id);
}

#[test]
fn what_is_on_a_facing_stays_when_its_front_gets_a_point() {
    let (mut s, front) = jacket();
    let id = panel(&face(&mut s, &front, json!({})).unwrap()["created"][0]);
    let line = {
        let bb = s.project().panel_bounding_box(id).unwrap();
        let x = bb.max.x - 40.0;
        ok(
            &mut s,
            json!({"type": "internal_line.add", "panel": id.to_string(), "start": [x, 100],
                   "segments": [{"kind": "line", "to": [x, 200]}]}),
        )
    };
    let made = ok(
        &mut s,
        json!({"type": "edge.split", "edge": front.edges[1], "at_mm": 200}),
    );
    let p = s.project();
    check(p, id);
    assert!(mismatch(p) < 1e-6);
    assert_eq!(p.internal_lines().len(), 1, "{line}");
    let whole: f64 = p
        .seams()
        .values()
        .map(|x| p.side_length(&x.a).unwrap())
        .sum();
    let faced: f64 = [&front.edges[1], &made["created"][1], &front.edges[2]]
        .map(|e| p.edge_length(edge(e)).unwrap())
        .iter()
        .sum();
    assert!((whole - faced).abs() < 1e-6, "{whole} sewn of {faced}");
    // And loses it: the edge is the curve it was before the point.
    let was = p.edge_length(edge(&front.edges[1])).unwrap()
        + p.edge_length(edge(&made["created"][1])).unwrap();
    ok(
        &mut s,
        json!({"type": "point.remove", "point": made["created"][0]}),
    );
    let p = s.project();
    check(p, id);
    assert!(mismatch(p) < 0.1);
    let now = p.edge_length(edge(&front.edges[1])).unwrap();
    assert!((now - was).abs() < 0.01, "{now} mm for {was}");
    let whole: f64 = p
        .seams()
        .values()
        .map(|x| p.side_length(&x.a).unwrap())
        .sum();
    let faced: f64 = [&front.edges[1], &front.edges[2]]
        .map(|e| p.edge_length(edge(e)).unwrap())
        .iter()
        .sum();
    assert!((whole - faced).abs() < 1e-6, "{whole} sewn of {faced}");
    // Not where the facing starts or ends.
    let end = json!({"type": "point.remove", "point": front.points[1]});
    assert_eq!(code(run(&mut s, end)), "sewn");
}

#[test]
fn only_an_unlinked_facing_is_edited() {
    let (mut s, front) = jacket();
    let id = panel(&face(&mut s, &front, json!({})).unwrap()["created"][0]);
    let own = piece(&s, "Front facing");
    let inner = own.points[own.points.len() - 2].clone();
    let shift = by(s.project(), &inner, json!([5, 5]));
    let split = json!({"type": "edge.split", "edge": own.edges[0], "at_mm": 100});
    for step in [&shift, &split] {
        let code = code(run(&mut s, step.clone()));
        assert!(
            ["linked_facing", "derived"].contains(&code.as_str()),
            "{code}"
        );
    }
    let before = s.project().panel_outline(id).unwrap();
    ok(
        &mut s,
        json!({"type": "facing.unlink", "facing": id.to_string()}),
    );
    assert_eq!(s.project().panel_outline(id).unwrap(), before);
    assert_eq!(s.project().seams().len(), 2);
    let step = by(s.project(), &front.points[2], json!([-6, 4]));
    ok(&mut s, step);
    assert_eq!(s.project().panel_outline(id).unwrap(), before);
    ok(&mut s, shift);
    let again = json!({"type": "facing.unlink", "facing": id.to_string()});
    assert_eq!(code(run(&mut s, again)), "invalid.not_a_facing");
}

#[test]
fn a_front_with_no_room_left_unlinks_its_facing_and_says_so() {
    let (mut s, front) = jacket();
    let id = panel(&face(&mut s, &front, json!({"width_mm": 110})).unwrap()["created"][0]);
    let before = s.project().panel_outline(id).unwrap();
    let narrow = by(s.project(), &front.points[5], json!([90, 0]));
    let out = ok(&mut s, narrow);
    assert_eq!(out["unlinked"], json!([id.to_string()]));
    assert_eq!(s.project().panel_outline(id).unwrap(), before);
    s.undo().unwrap();
    assert!(s.project().panel(id).unwrap().facing.is_some());
    // A drag that goes too far, then comes back: linked still.
    s.seal_history();
    let too_far = by(s.project(), &front.points[5], json!([90, 0]));
    let back = by(s.project(), &front.points[5], json!([20, 0]));
    ok(&mut s, too_far.clone());
    let out = ok(&mut s, too_far.clone());
    assert_eq!(out["unlinked"], json!([id.to_string()]), "still too far");
    let out = ok(&mut s, back.clone());
    assert!(out.get("unlinked").is_none(), "{out}");
    check(s.project(), id);
    // Not once the drag is over.
    ok(&mut s, too_far);
    s.seal_history();
    ok(&mut s, back);
    assert!(s.project().panel(id).unwrap().facing.is_none());
    s.undo().unwrap();
    s.undo().unwrap();
    // A change it can follow says nothing.
    let step = by(s.project(), &front.points[5], json!([-5, 0]));
    let out = ok(&mut s, step);
    assert!(out.get("unlinked").is_none(), "{out}");
}

#[test]
fn a_facing_that_cannot_be_made_is_refused() {
    let (mut s, front) = jacket();
    let e = &front.edges;
    let add = |s: &mut Session, edges: Vec<&Value>, more: Value| {
        let mut step = json!({"type": "facing.add", "edges": edges});
        for (k, v) in more.as_object().unwrap() {
            step[k] = v.clone();
        }
        code(run(s, step))
    };
    assert_eq!(add(&mut s, vec![], json!({})), "invalid.empty");
    assert_eq!(
        add(&mut s, vec![&e[1], &e[3]], json!({})),
        "invalid.not_joined"
    );
    assert_eq!(
        add(&mut s, e.iter().collect(), json!({})),
        "invalid.not_joined"
    );
    assert_eq!(
        add(&mut s, vec![&e[1]], json!({"width_mm": 10})),
        "invalid.range"
    );
    assert_eq!(
        add(&mut s, vec![&e[1]], json!({"width_mm": 200})),
        "invalid.too_narrow"
    );
    assert_eq!(
        add(&mut s, vec![&e[1]], json!({"mirrored": true})),
        "invalid.no_pair"
    );
    assert!(face(&mut s, &front, json!({})).is_ok());
    assert_eq!(add(&mut s, vec![&e[1]], json!({})), "invalid.has_facing");
    // Another part of the outline may have its own.
    ok(
        &mut s,
        json!({"type": "facing.add", "edges": [e[3]], "width_mm": 40}),
    );
    let own = piece(&s, "Front facing");
    assert_eq!(add(&mut s, vec![&own.edges[0]], json!({})), "linked_facing");
}

#[test]
fn width_cloth_and_interfacing_change() {
    let (mut s, front) = jacket();
    let made = ok(
        &mut s,
        json!({"type": "facing.add", "edges": [front.edges[1]], "interfacing": "none"}),
    );
    let id = panel(&made["created"][0]);
    assert_eq!(s.project().interfacings().count(), 0);
    let garment = s.project().panel(id).unwrap().garment.to_string();
    let cloth = ok(
        &mut s,
        json!({"type": "garment.add_cloth", "garment": garment, "name": "Satin"}),
    );
    let cloth = &cloth["created"][0];
    ok(
        &mut s,
        json!({"type": "facing.set", "facing": id.to_string(), "width_mm": 85, "cloth": cloth,
               "interfacing": "heavy"}),
    );
    let p = s.project();
    check(p, id);
    let panel = p.panel(id).unwrap();
    assert_eq!(panel.facing.as_ref().unwrap().width_mm, 85.0);
    assert_eq!(json!(panel.cloth.unwrap().to_string()), *cloth);
    assert_eq!(p.interfacings().count(), 1);
    ok(
        &mut s,
        json!({"type": "facing.set", "facing": id.to_string(), "cloth": "main"}),
    );
    assert_eq!(s.project().panel(id).unwrap().cloth, None);
    let wide = json!({"type": "facing.set", "facing": id.to_string(), "width_mm": 200});
    assert_eq!(code(run(&mut s, wide)), "invalid.too_narrow");
    assert!(s.project().panel(id).unwrap().facing.is_some());
}

#[test]
fn both_fronts_get_their_own() {
    let (mut s, front) = jacket();
    ok(
        &mut s,
        json!({"type": "panel.mirror", "panel": front.panel}),
    );
    let made = face(&mut s, &front, json!({})).unwrap();
    let ids: Vec<PanelId> = made["created"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v.as_str()?.parse().ok())
        .filter(|id| s.project().panel(*id).is_some())
        .collect();
    let [mine, other] = ids[..] else {
        panic!("{made}")
    };
    let areas = |p: &Project| [mine, other].map(|id| p.panel_area(id).unwrap());
    let same = |p: &Project| {
        let [a, b] = areas(p);
        assert!((a - b).abs() < 1.0, "{a} {b}");
        check(p, mine);
        check(p, other);
        assert!(mismatch(p) < 1e-6);
    };
    same(s.project());
    let mut last = areas(s.project())[1];
    // From the front, and from either facing, both change.
    for step in [
        by(s.project(), &front.points[2], json!([-10, 6])),
        json!({"type": "facing.set", "facing": mine.to_string(), "width_mm": 80}),
        json!({"type": "facing.set", "facing": other.to_string(), "width_mm": 50}),
    ] {
        ok(&mut s, step);
        same(s.project());
        let now = areas(s.project())[1];
        assert!((now - last).abs() > 1.0);
        last = now;
    }
    let (mut s, front) = jacket();
    ok(
        &mut s,
        json!({"type": "panel.mirror", "panel": front.panel}),
    );
    face(&mut s, &front, json!({"mirrored": false})).unwrap();
    assert_eq!(s.project().panels().len(), 3);
}

/// A shirt's front in every size, its collar in the neckline.
#[test]
fn a_facing_matches_in_every_size_without_rules() {
    let (mut s, step) = faced::faced_shirt(false);
    let drawn = piece(&s, "Facing").panel;
    ok(
        &mut s,
        json!({"type": "panel.delete", "panel": drawn, "confirm": true}),
    );
    ok(
        &mut s,
        json!({"type": "grading.use_chart", "chart": "women", "from": "38", "to": "48", "base": "40"}),
    );
    let garment = s.project().garments().keys().next().unwrap().to_string();
    if !s.project().ungraded_garments().is_empty() {
        ok(&mut s, json!({"type": "garment.grade", "garment": garment}));
    }
    let made = ok(
        &mut s,
        json!({"type": "facing.add", "edges": [step["a"]["edge"]], "mirrored": false}),
    );
    let id = panel(&made["created"][0]);
    let p = s.project();
    check(p, id);
    let seam = made["created"][1].as_str().unwrap().parse().unwrap();
    let seam = &p.seams()[&seam];
    let mut lengths = Vec::new();
    for i in 0..p.grading().unwrap().sizes.len() {
        let sized = p.at_size(i);
        let length = |side: &SeamSide| sized.side_length(side).unwrap();
        assert!((length(&seam.a) - length(&seam.b)).abs() < 0.1);
        lengths.push(length(&seam.a));
    }
    lengths.dedup_by(|a, b| (*a - *b).abs() < 0.1);
    assert!(lengths.len() > 1, "the sizes are all as long: {lengths:?}");
}

/// Copied together they stay linked; the facing alone does not.
#[test]
fn a_facing_pasted_with_its_front_follows_the_copy() {
    let (mut s, front) = jacket();
    let id = panel(&face(&mut s, &front, json!({})).unwrap()["created"][0]).to_string();
    let count = |s: &Session| {
        let linked = |p: &&r3d_core::Panel| p.facing.is_some();
        s.project().panels().values().filter(linked).count()
    };
    for (panels, linked) in [
        (vec![front.panel.clone(), json!(id)], 2),
        (vec![json!(id)], 2),
    ] {
        let clip = ok(&mut s, json!({"type": "panel.copy", "panels": panels}));
        ok(&mut s, json!({"type": "panel.paste", "clip": clip}));
        assert_eq!(count(&s), linked);
        s.project().check_integrity().unwrap();
    }
}

/// The dress's neckline faced front and back: inside, on the CPU.
#[test]
fn a_facing_drapes_inside() {
    let s = faced::made_facings();
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let drape = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    assert_eq!(drape.seats.len(), 2);
    let mut solver = CpuSolver::new(drape.scene.clone());
    for _ in 0..180 {
        solver.step(1.0 / 60.0).unwrap();
    }
    let x = solver.positions();
    let (through, wrong) = (faced::crossings(&drape, x), faced::wrong_side(&drape, x));
    eprintln!("made facings: {through} crossings, {wrong} on the wrong side");
    assert!(solver.stats().max_seam_gap < 0.005, "{:?}", solver.stats());
    assert!(through <= 5 && wrong == 0, "{through} crossings, {wrong}");
}

/// Commands that change several pieces at once, on faced ones.
#[test]
fn a_faced_front_is_sized_and_cut_as_any_piece() {
    // Its hem set longer, and its edge as long as asked.
    let (mut s, front) = jacket();
    let id = panel(&face(&mut s, &front, json!({})).unwrap()["created"][0]);
    ok(
        &mut s,
        json!({"type": "edge.set_length", "edge": front.edges[1], "length_mm": 500}),
    );
    check(s.project(), id);
    assert!(mismatch(s.project()) < 1e-6);
    // From its sewn side too, but not its inner line.
    let own = piece(&s, "Front facing");
    let set = |edge: &Value| json!({"type": "edge.set_length", "edge": edge, "length_mm": 480});
    ok(&mut s, set(&own.edges[0]));
    check(s.project(), id);
    let front_edge = s.project().edge_length(edge(&front.edges[1])).unwrap();
    assert!((front_edge - 480.0).abs() < 0.1, "{front_edge}");
    let inner = set(&own.edges[own.edges.len() - 2]);
    assert_eq!(code(run(&mut s, inner)), "linked_facing");

    // Cut across its edge: the two halves are sewn to the facing, now an
    // ordinary piece, and the result says so.
    let out = ok(
        &mut s,
        json!({"type": "panel.cut", "panel": front.panel, "start": [-20, 200],
               "segments": [{"kind": "line", "to": [400, 200]}]}),
    );
    assert_eq!(out["unlinked"], json!([id.to_string()]));
    s.project().check_integrity().unwrap();
    s.undo().unwrap();

    // Deleted, its facing is left as it is.
    let out = ok(
        &mut s,
        json!({"type": "panel.delete", "panel": front.panel, "confirm": true}),
    );
    assert_eq!(out["unlinked"], json!([id.to_string()]));
    s.project().check_integrity().unwrap();
    s.undo().unwrap();

    // To another garment together, the facing still under.
    ok(&mut s, json!({"type": "garment.add", "name": "Other"}));
    let other = s.project().garments().keys().last().unwrap().to_string();
    ok(
        &mut s,
        json!({"type": "panel.set_garment", "panel": front.panel, "garment": other}),
    );
    let facing = s.project().panel(id).unwrap();
    assert_eq!((facing.garment.to_string(), facing.tier), (other, -1));
}

/// Ease, a piece longer, sides taken in: the facings of a dress follow.
#[test]
fn a_faced_dress_grows_with_its_facings() {
    let steps = [
        json!({"type": "garment.add_ease", "garment": "", "at": "chest", "mm": 60}),
        json!({"type": "garment.add_ease", "garment": "", "at": "hips", "mm": 40}),
    ];
    let mut s = faced::made_facings();
    let garment = s.project().garments().keys().next().unwrap().to_string();
    let ids = ["Front facing", "Back facing"].map(|n| panel(&piece(&s, n).panel));
    for mut step in steps {
        step["garment"] = json!(garment);
        let before = mismatch(s.project());
        ok(&mut s, step);
        for id in ids {
            check(s.project(), id);
        }
        assert!(mismatch(s.project()) <= before + 0.5);
    }
}

/// A collar sewn along part of the neckline: the facing takes the same
/// stretches.
#[test]
fn a_facing_shares_a_sewn_neckline() {
    let (mut s, front) = jacket();
    ok(
        &mut s,
        json!({"type": "panel.create_rect", "name": "Collar", "origin": [900, 0],
               "width": 70, "height": 60}),
    );
    let collar = piece(&s, "Collar");
    ok(
        &mut s,
        json!({"type": "seam.add", "a": {"edge": front.edges[2], "from_mm": 30, "to_mm": 100},
               "b": {"edge": collar.edges[0]}}),
    );
    let made = face(&mut s, &front, json!({})).unwrap();
    // The front edge, then the neckline in three.
    let seams = made["created"].as_array().unwrap().iter();
    let seams = seams
        .filter(|v| v.as_str().unwrap().starts_with("seam"))
        .count();
    assert_eq!(seams, 4);
    check(s.project(), panel(&made["created"][0]));
    s.project().check_integrity().unwrap();
}
