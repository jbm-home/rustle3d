#![allow(clippy::unwrap_used, clippy::panic)] // test code
//! Prints matched across seams (spec 79).

use r3d_commands::{Step, Workspace};
use r3d_core::{PanelId, PrintMatch, Project};
use serde_json::{Value, json};

fn try_run(ws: &mut Workspace, step: Value) -> Result<Value, String> {
    use r3d_core::Localizable;
    ws.run_step(&Step::from_value(step).unwrap())
        .map_err(|e| e.message().code.to_string())
}

fn run(ws: &mut Workspace, step: Value) -> Value {
    try_run(ws, step.clone()).unwrap_or_else(|e| panic!("{step}: {e}"))
}

/// A woman's shirt in 20 mm checks.
fn shirt() -> (tempfile::TempDir, Workspace) {
    let dir = tempfile::tempdir().unwrap();
    let mut ws = Workspace::create(&dir.path().join("p.r3d"), "p").unwrap();
    run(
        &mut ws,
        json!({"type": "avatar.set", "preset": "Women M", "body": {"masculinity": 0,
            "height_cm": 168, "bust_cm": 90, "waist_cm": 73, "hips_cm": 98}}),
    );
    run(
        &mut ws,
        json!({"type": "template.apply", "template": "shirt"}),
    );
    run(
        &mut ws,
        json!({"type": "garment.set_print", "print": {"builtin": "gingham"}, "width_mm": 20}),
    );
    (dir, ws)
}

fn project(ws: &Workspace) -> &Project {
    ws.session().project()
}

fn piece(p: &Project, name: &str) -> PanelId {
    *p.panels().iter().find(|(_, x)| x.name == name).unwrap().0
}

fn check(ws: &mut Workspace) -> Vec<Value> {
    run(ws, json!({"type": "print.check"}))["seams"]
        .as_array()
        .unwrap()
        .clone()
}

fn off(seam: &Value) -> f64 {
    let mm = |k: &str| seam[k].as_f64().unwrap();
    mm("across_mm").hypot(mm("along_mm"))
}

/// The places between two pieces, by name.
fn between(seams: &[Value], a: &str, b: &str) -> Vec<Value> {
    let is = |s: &Value| {
        let names = [&s["names"][0], &s["names"][1]];
        names.contains(&&json!(a)) && names.contains(&&json!(b))
    };
    seams.iter().filter(|s| is(s)).cloned().collect()
}

/// Every matched place runs on, as the texture coordinates say.
fn assert_matched(p: &Project, aspect: f64) -> usize {
    let mut n = 0;
    for id in p.panels().keys() {
        let Some(f) = p.print_followed(*id) else {
            continue;
        };
        let here = p.print_frame(*id, aspect).unwrap().uv(f.here);
        let there = p.print_frame(f.to, aspect).unwrap().uv(f.there);
        let d = here - there;
        // Within 0.1 mm of cloth for repeats of a few centimetres.
        assert!((d - d.round()).length() < 1e-6, "{id}: {d}");
        n += 1;
    }
    n
}

/// A patch pocket on the front with the buttonholes, sewn on by its sides
/// and its bottom.
fn add_pocket(ws: &mut Workspace) -> PanelId {
    let p = project(ws);
    let front = p.buttons().values().find(|b| b.panel != b.hole.panel);
    let mut front = front.unwrap().hole.panel;
    // Lines are drawn on the piece a copy follows.
    if let Some(link) = &p.panel(front).unwrap().mirror_of {
        front = link.source;
    }
    let b = p.panel_bounding_box(front).unwrap();
    let (x, y) = (
        (b.min.x + b.max.x) / 2.0 - 50.0,
        b.min.y + 0.55 * (b.max.y - b.min.y),
    );
    let line = run(
        ws,
        json!({"type": "internal_line.add", "panel": front, "start": [x, y + 113.0],
            "segments": [{"kind": "line", "to": [x, y]}, {"kind": "line", "to": [x + 97.0, y]},
                {"kind": "line", "to": [x + 97.0, y + 113.0]}]}),
    );
    let pocket = run(
        ws,
        json!({"type": "panel.create_rect", "name": "Pocket", "origin": [5003, 2001],
            "width": 97, "height": 113}),
    );
    let pocket: PanelId = pocket["created"][0].as_str().unwrap().parse().unwrap();
    let c = project(ws).panel(pocket).unwrap().contour.clone();
    run(
        ws,
        json!({"type": "seam.add", "a": {"line": line["created"][0]},
            "b": {"edges": [c[3], c[0], c[1]]}, "b_goes": "over"}),
    );
    pocket
}

#[test]
fn a_checked_shirt_is_matched_where_it_shows() {
    let (_dir, mut ws) = shirt();
    let pocket = add_pocket(&mut ws);
    let out = run(&mut ws, json!({"type": "garment.match_prints"}));
    let matched = out["report"]["matched"].as_array().unwrap();
    // Every piece but one follows another.
    let p = project(&ws).clone();
    assert_eq!(matched.len(), p.panels().len() - 1, "{matched:#?}");
    assert_eq!(assert_matched(&p, 1.0), matched.len());
    let root = p
        .panels()
        .keys()
        .find(|id| p.print_followed(**id).is_none());
    let holes = p.buttons().values().find(|b| b.panel != b.hole.panel);
    assert_eq!(root, holes.map(|b| &b.hole.panel));

    let seams = check(&mut ws);
    let fronts = between(&seams, "Front left", "Front right");
    assert!(off(&fronts[0]) < 0.5, "{fronts:?}");
    assert!(fronts[0]["button"].is_string());
    let on = p.print_followed(pocket).unwrap();
    let front = p.panel(on.to).unwrap().name.clone();
    let on_front = between(&seams, "Pocket", &front);
    assert!(off(&on_front[0]) < 0.5, "{on_front:?}");
    // One side runs on, the other is left over and said.
    let sides: Vec<f64> = ["Front left", "Front right"]
        .iter()
        .map(|f| off(&between(&seams, f, "Back")[0]))
        .collect();
    assert!(sides.iter().any(|mm| *mm < 0.5), "{sides:?}");
    let left = out["report"]["left_over"].as_array().unwrap();
    for (f, mm) in ["Front left", "Front right"].iter().zip(&sides) {
        assert_eq!(between(left, f, "Back").len(), usize::from(*mm > 0.5));
    }
    // The yoke and the collar at the centre back, the sleeves on the front.
    let follows = |name: &str| {
        let f = p.print_followed(piece(&p, name)).unwrap();
        p.panel(f.to).unwrap().name.clone()
    };
    assert_eq!(follows("Yoke"), "Back");
    assert_eq!(follows("Collar"), "Yoke");
    assert_eq!(follows("Sleeve left"), "Front left");
    assert_eq!(follows("Cuff right"), "Sleeve right");

    // Nothing more to do.
    let again = run(&mut ws, json!({"type": "garment.match_prints"}));
    assert_eq!(again["report"]["matched"], json!([]));
}

#[test]
fn a_pocket_on_a_piece_runs_on_all_over() {
    let (_dir, mut ws) = shirt();
    let pocket = add_pocket(&mut ws);
    run(&mut ws, json!({"type": "garment.match_prints"}));
    let p = project(&ws);
    let f = p.print_followed(pocket).unwrap();
    let (own, front) = (
        p.print_frame(pocket, 1.0).unwrap(),
        p.print_frame(f.to, 1.0).unwrap(),
    );
    for q in p.panel_outline(pocket).unwrap() {
        let d = own.uv(q) - front.uv(q - f.here + f.there);
        assert!((d - d.round()).length() < 1e-6);
    }
}

#[test]
fn the_match_holds_through_changes_without_a_command() {
    let (_dir, mut ws) = shirt();
    run(
        &mut ws,
        json!({"type": "grading.use_chart", "chart": "women",
            "from": "36", "to": "44", "base": "40"}),
    );
    run(&mut ws, json!({"type": "garment.match_prints"}));
    let n = assert_matched(project(&ws), 1.0);
    // The hem lengthened.
    let front = project(&ws)
        .panel(piece(project(&ws), "Front left"))
        .unwrap();
    let hem = front.contour[0];
    run(
        &mut ws,
        json!({"type": "edge.lengthen", "edge": hem, "mm": 37}),
    );
    assert_eq!(assert_matched(project(&ws), 1.0), n);
    // Every size.
    for k in 0..project(&ws).grading().unwrap().sizes.len() {
        assert_eq!(assert_matched(&project(&ws).at_size(k), 1.0), n);
    }
    // Another repeat, turned; an image known by its proportions only.
    run(
        &mut ws,
        json!({"type": "garment.set_print", "print": {"image": "textures/a.png"},
            "width_mm": 33, "angle_deg": 30}),
    );
    assert_eq!(assert_matched(project(&ws), 1.7), n);
    // An image that cannot be read: how far off is not known.
    assert!(check(&mut ws)[0]["across_mm"].is_null());
    // Its proportions are read from the file once it is there.
    let image = r3d_core::Texture {
        width: 10,
        height: 17,
        rgba: vec![200; 10 * 17 * 4],
    };
    let textures = ws.dir().join("textures");
    std::fs::create_dir_all(&textures).unwrap();
    std::fs::write(textures.join("a.png"), r3d_io::texture::encode_png(&image)).unwrap();
    let seams = check(&mut ws);
    let matched: Vec<_> = seams
        .iter()
        .filter(|s| s["matched"] == json!(true))
        .collect();
    assert_eq!(matched.len(), n);
    assert!(matched.iter().all(|s| off(s) < 1e-3));
    // A plain cloth, then a print again: the matches waited.
    run(&mut ws, json!({"type": "garment.remove_print"}));
    let p = project(&ws);
    let id = piece(p, "Back");
    assert_eq!(
        p.print_frame(id, 1.0).unwrap().origin,
        r3d_geom::DVec2::ZERO
    );
    run(
        &mut ws,
        json!({"type": "garment.set_print", "print": {"builtin": "dots"}}),
    );
    assert_eq!(assert_matched(project(&ws), 1.0), n);
}

#[test]
fn a_seam_is_matched_at_the_point_asked() {
    let (_dir, mut ws) = shirt();
    let p = project(&ws);
    let (front, back) = (piece(p, "Front left"), piece(p, "Back"));
    let side = check(&mut ws)
        .into_iter()
        .find(|s| s["names"] == json!(["Front left", "Back"]))
        .unwrap();
    let step = |at: f64| {
        json!({"type": "panel.match_print", "panel": back, "to": front,
            "seam": side["seam"], "at_mm": at})
    };
    // A drag along it is one step.
    let before = ws.session().history().undo_len();
    for at in [10.0, 60.0, 120.0] {
        run(&mut ws, step(at));
    }
    assert_eq!(ws.session().history().undo_len(), before + 1);
    let seams = check(&mut ws);
    let now = &between(&seams, "Front left", "Back")[0];
    assert_eq!(
        (&now["at_mm"], &now["matched"]),
        (&json!(120.0), &json!(true))
    );
    assert!(off(now) < 1e-3);
    let get = run(&mut ws, json!({"type": "panel.get", "panel": back}));
    assert_eq!(get["print"]["follows"]["panel"], json!(front));

    // The seam cut in two by ease added at the waist: matched on the part
    // that holds the point, whichever it is.
    let seams_were = project(&ws).seams().len();
    let garment = project(&ws).newest_garment().unwrap();
    let was = project(&ws).print_followed(back).unwrap().here;
    run(
        &mut ws,
        json!({"type": "garment.add_ease", "garment": garment, "at": "waist", "mm": 20}),
    );
    assert!(project(&ws).seams().len() > seams_were);
    let now = project(&ws).print_followed(back).unwrap().here;
    assert!(now.distance(was) < 10.0, "{now} {was}");
    assert_eq!(assert_matched(project(&ws), 1.0), 1);

    // Unpicked, there is nothing to match on.
    let Some(PrintMatch::Seam { id, .. }) = project(&ws).panel(back).unwrap().print.follows else {
        panic!("not on a seam");
    };
    run(&mut ws, json!({"type": "seam.remove", "seam": id}));
    assert_eq!(project(&ws).panel(back).unwrap().print.follows, None);
    run(&mut ws, json!({"type": "history.undo"}));
    assert!(project(&ws).print_followed(back).is_some());
}

#[test]
fn what_cannot_be_matched_is_refused() {
    let (_dir, mut ws) = shirt();
    let p = project(&ws);
    let id = |name: &str| json!(piece(p, name));
    let (left, right, back) = (id("Front left"), id("Front right"), id("Back"));
    let (collar, cuff) = (id("Collar"), id("Cuff left"));
    let mut refused = |step: Value, code: &str| {
        assert_eq!(try_run(&mut ws, step.clone()), Err(code.into()), "{step}");
    };
    let ask =
        |panel: &Value, to: &Value| json!({"type": "panel.match_print", "panel": panel, "to": to});
    refused(ask(&back, &back), "invalid.one_piece");
    refused(ask(&cuff, &collar), "invalid.not_beside");
    let mut far = ask(&back, &left);
    far["at_mm"] = json!(9000);
    refused(far, "invalid.range");
    run(&mut ws, ask(&back, &left));
    run(&mut ws, ask(&right, &back));
    let mut refused = |step: Value, code: &str| {
        assert_eq!(try_run(&mut ws, step.clone()), Err(code.into()), "{step}");
    };
    refused(ask(&left, &right), "invalid.print_loop");
    // The collar in a contrast cloth, then a garment without a print.
    run(
        &mut ws,
        json!({"type": "garment.add_cloth", "panels": [collar]}),
    );
    let mut refused = |step: Value, code: &str| {
        assert_eq!(try_run(&mut ws, step.clone()), Err(code.into()), "{step}");
    };
    refused(ask(&collar, &left), "invalid.other_cloth");
    run(&mut ws, json!({"type": "garment.remove_print"}));
    assert_eq!(
        try_run(&mut ws, ask(&back, &left)),
        Err("invalid.no_print".into())
    );
    // A piece moved to another cloth follows no more.
    run(
        &mut ws,
        json!({"type": "garment.add_cloth", "panels": [back]}),
    );
    let p = project(&ws);
    let follows = |name: &str| p.panel(piece(p, name)).unwrap().print.follows;
    assert_eq!((follows("Back"), follows("Front right")), (None, None));
}

#[test]
fn a_fine_print_is_left_alone_and_matches_made_by_hand_stay() {
    let (_dir, mut ws) = shirt();
    let set = |mm: f64| json!({"type": "garment.set_print", "print": {"builtin": "twill"}, "width_mm": mm});
    run(&mut ws, set(4.0));
    let out = run(&mut ws, json!({"type": "garment.match_prints"}));
    assert_eq!(out["report"]["matched"], json!([]));
    run(&mut ws, set(40.0));
    let p = project(&ws);
    let (yoke, front) = (piece(p, "Yoke"), piece(p, "Front left"));
    run(
        &mut ws,
        json!({"type": "panel.match_print", "panel": yoke, "to": front}),
    );
    run(&mut ws, json!({"type": "garment.match_prints"}));
    let p = project(&ws);
    assert_eq!(p.print_followed(yoke).unwrap().to, front);
    assert_eq!(assert_matched(p, 1.0), p.panels().len() - 1);
}

#[test]
fn copied_pieces_keep_their_match() {
    let (_dir, mut ws) = shirt();
    run(&mut ws, json!({"type": "garment.match_prints"}));
    let n = assert_matched(project(&ws), 1.0);
    let all: Vec<PanelId> = project(&ws).panels().keys().copied().collect();
    let clip = run(&mut ws, json!({"type": "panel.copy", "panels": all}));
    run(&mut ws, json!({"type": "panel.paste", "clip": clip}));
    assert_eq!(assert_matched(project(&ws), 1.0), 2 * n);
    // A piece alone has nothing to follow.
    let back = piece(project(&ws), "Back");
    let clip = run(&mut ws, json!({"type": "panel.copy", "panels": [back]}));
    let out = run(&mut ws, json!({"type": "panel.paste", "clip": clip}));
    let alone: PanelId = out["created"][0].as_str().unwrap().parse().unwrap();
    assert_eq!(project(&ws).panel(alone).unwrap().print.follows, None);
}

#[test]
fn patterns_carry_the_marks_and_the_marker_says_to_buy_more() {
    use r3d_io::drawing::{Stroke, pattern_drawing};
    let (_dir, mut ws) = shirt();
    let plain = pattern_drawing(project(&ws));
    let marker = |ws: &mut Workspace| run(ws, json!({"type": "marker.compute"}));
    let before = marker(&mut ws);
    assert!(before["print_matched"].is_null());
    run(&mut ws, json!({"type": "garment.match_prints"}));
    let n = assert_matched(project(&ws), 1.0);

    // A cross of two strokes on both pieces of each match.
    let lines = |d: &r3d_io::drawing::Drawing| {
        let internal = d.lines.iter().filter(|l| l.stroke == Stroke::Internal);
        internal.count()
    };
    let marked = pattern_drawing(project(&ws));
    assert_eq!(lines(&marked), lines(&plain) + 4 * n);
    let p = project(&ws);
    let back = piece(p, "Back");
    let f = p.print_followed(back).unwrap();
    assert!(p.print_marks(back).contains(&f.here));
    assert!(p.print_marks(f.to).contains(&f.there));

    // A repeat of 20 mm each, the pieces laid out as before.
    let after = marker(&mut ws);
    assert_eq!(after["yardage_m"], before["yardage_m"]);
    let more = 0.02 * n as f64;
    let print = &after["print_matched"];
    assert_eq!(print["pieces"], json!(n));
    assert!((print["extra_m"].as_f64().unwrap() - more).abs() < 1e-9);
}
