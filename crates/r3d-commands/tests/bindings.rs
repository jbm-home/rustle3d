// Bias bindings (spec 69, step 4): along a contour, across the seams.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use r3d_commands::{Session, Step};
use r3d_core::Project;
use serde_json::{Value, json};

fn run(s: &mut Session, v: Value) -> Value {
    s.run_step(&Step::from_value(v.clone()).unwrap())
        .unwrap_or_else(|e| panic!("{v}: {e}"))
}

fn code(s: &mut Session, v: Value) -> String {
    let e = s.run_step(&Step::from_value(v).unwrap()).unwrap_err();
    r3d_core::Localizable::message(&e).code.to_string()
}

fn rect(s: &mut Session, x: f64, w: f64, h: f64) -> Value {
    run(
        s,
        json!({"type": "panel.create_rect", "origin": [x, 0], "width": w, "height": h}),
    )["created"]
        .clone()
}

/// A tube: two 400 × 300 rectangles sewn at their sides. Each one's
/// created IDs: the panel, four points, then the bottom, right, top and
/// left edges.
fn tube() -> (Session, Value, Value) {
    let mut s = Session::new(Project::new("t"));
    let (f, b) = (
        rect(&mut s, 0.0, 400.0, 300.0),
        rect(&mut s, 500.0, 400.0, 300.0),
    );
    for (x, y) in [(6, 8), (8, 6)] {
        run(
            &mut s,
            json!({"type": "seam.add", "a": {"edge": f[x]}, "b": {"edge": b[y]}}),
        );
    }
    (s, f, b)
}

fn list(s: &mut Session) -> Vec<Value> {
    run(s, json!({"type": "binding.list"}))["bindings"]
        .as_array()
        .unwrap()
        .clone()
}

#[test]
fn one_edge_gives_the_whole_contour() {
    let (mut s, f, b) = tube();
    run(
        &mut s,
        json!({"type": "binding.add", "sides": [{"edge": f[7]}], "follow": true}),
    );
    let found = list(&mut s);
    let one = &found[0];
    assert_eq!(one["panels"], json!([f[0], b[0]]));
    assert_eq!(one["contour_mm"], 800.0);
    // Closed: no ends to finish. Double fold, four times 12 mm.
    assert_eq!(one["strip"]["length_mm"], 800.0);
    assert_eq!(one["strip"]["width_mm"], 48.0);
    assert_eq!(one["strip"]["closed"], true);

    // Without `follow`: the front only, its ends finished.
    s.undo().unwrap();
    run(
        &mut s,
        json!({"type": "binding.add", "sides": [{"edge": f[7]}], "fold": "single",
            "width_mm": 10, "length_pct": 95}),
    );
    let strip = list(&mut s)[0]["strip"].clone();
    // 380 mm and 20 to finish; twice 10 mm and two turnings.
    assert_eq!(strip["length_mm"], 400.0);
    assert_eq!(strip["width_mm"], 32.0);
    assert_eq!(strip["closed"], false);
}

#[test]
fn what_cannot_be_bound_says_why() {
    let (mut s, f, b) = tube();
    let add = |sides: Value| json!({"type": "binding.add", "sides": sides});
    assert_eq!(code(&mut s, add(json!([{"edge": f[6]}]))), "sewn");
    // The front's top and the back's bottom do not follow each other.
    assert_eq!(
        code(&mut s, add(json!([{"edge": f[7]}, {"edge": b[5]}]))),
        "invalid.not_a_contour"
    );
    assert_eq!(
        code(
            &mut s,
            json!({"type": "binding.add", "sides": [{"edge": f[7]}], "width_mm": 60})
        ),
        "invalid.range"
    );
    run(
        &mut s,
        json!({"type": "elastic.add", "side": {"edge": f[5]}}),
    );
    assert_eq!(
        code(&mut s, add(json!([{"edge": f[5]}]))),
        "invalid.has_elastic"
    );
    // Given in any order, they are put in order.
    run(&mut s, add(json!([{"edge": b[7]}, {"edge": f[7]}])));
    assert_eq!(list(&mut s)[0]["strip"]["closed"], true);
    for step in [
        add(json!([{"edge": f[7]}])),
        json!({"type": "elastic.add", "side": {"edge": f[7]}}),
        json!({"type": "seam.add", "a": {"edge": f[7]}, "b": {"edge": b[5]}}),
        json!({"type": "zipper.add", "a": {"edge": f[7]}, "b": {"edge": b[5]}}),
    ] {
        assert_eq!(code(&mut s, step), "invalid.has_binding");
    }
}

#[test]
fn it_follows_what_happens_to_its_edges() {
    let (mut s, f, b) = tube();
    run(
        &mut s,
        json!({"type": "binding.add", "sides": [{"edge": f[7]}], "follow": true}),
    );
    // A point added on it: still one contour.
    run(
        &mut s,
        json!({"type": "edge.split", "edge": f[7], "at_mm": 100}),
    );
    let one = list(&mut s);
    assert_eq!((one.len(), &one[0]["contour_mm"]), (1, &json!(800.0)));
    assert_eq!(one[0]["strip"]["closed"], true);
    // The back cut down the middle and sewn: across the cut.
    run(
        &mut s,
        json!({"type": "panel.cut", "start": [700, -50], "segments": [{"kind": "line", "to": [700, 350]}],
            "panel": b[0]}),
    );
    let one = list(&mut s);
    assert_eq!((one.len(), &one[0]["contour_mm"]), (1, &json!(800.0)));
    assert_eq!(one[0]["panels"].as_array().unwrap().len(), 3);
    // One half gone: the rest of the contour, open where it was.
    run(
        &mut s,
        json!({"type": "panel.delete", "panel": b[0], "confirm": true}),
    );
    let rest = list(&mut s);
    assert_eq!(rest.len(), 1);
    assert_eq!(rest[0]["contour_mm"], 600.0);
    assert_eq!(rest[0]["strip"]["closed"], false);
    // Unsewn from the front: two bindings.
    let seams = run(&mut s, json!({"type": "seam.list"}));
    let side = seams.as_array().unwrap().iter().next().unwrap()["id"].clone();
    run(&mut s, json!({"type": "seam.remove", "seam": side}));
    assert_eq!(list(&mut s).len(), 2);
    // Every step undone.
    while s.undo().is_ok() {}
    assert!(s.project().panels().is_empty());
}

#[test]
fn a_binding_makes_its_own_cloth_in_one_step() {
    let (mut s, f, _) = tube();
    let garment = s.project().default_garment().unwrap();
    let contrasts = |s: &Session| {
        let g = &s.project().garments()[&garment];
        g.contrasts.values().cloned().collect::<Vec<_>>()
    };
    let id = run(
        &mut s,
        json!({"type": "binding.add", "sides": [{"edge": f[7]}],
            "cloth": {"name": "Trim", "fabric": "satin", "color": "#FF0000"}}),
    )["created"][0]
        .clone();
    assert_eq!(list(&mut s)[0]["cloth_name"], "Garment 1 - Trim");
    let made = contrasts(&s);
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].cloth.color.as_deref(), Some("#FF0000"));
    // Another, a copy of the main cloth; undone with the change.
    run(
        &mut s,
        json!({"type": "binding.set", "binding": id, "cloth": {}}),
    );
    assert_eq!(list(&mut s)[0]["cloth_name"], "Garment 1 - Contrast 1");
    assert_eq!(contrasts(&s).len(), 2);
    s.undo().unwrap();
    assert_eq!(list(&mut s)[0]["cloth_name"], "Garment 1 - Trim");
    assert_eq!(contrasts(&s).len(), 1);
    // Refused, it leaves no cloth behind.
    let step = json!({"type": "binding.set", "binding": id, "cloth": {}, "width_mm": 900});
    assert!(s.run_step(&Step::from_value(step).unwrap()).is_err());
    assert_eq!(contrasts(&s).len(), 1);
    s.undo().unwrap();
    assert!(contrasts(&s).is_empty() && list(&mut s).is_empty());
}

#[test]
fn a_contrast_binding_goes_back_to_the_main_cloth_with_it() {
    let (mut s, f, _) = tube();
    let garment = s.project().default_garment().unwrap();
    let cloth = run(
        &mut s,
        json!({"type": "garment.add_cloth", "garment": garment, "panels": []}),
    )["created"][0]
        .clone();
    let id = run(
        &mut s,
        json!({"type": "binding.add", "sides": [{"edge": f[7]}], "follow": true, "cloth": cloth}),
    )["created"][0]
        .clone();
    assert_eq!(list(&mut s)[0]["cloth"], cloth);
    // Copied with a piece, it brings its cloth.
    let clip = run(&mut s, json!({"type": "panel.copy", "panels": [f[0]]}));
    let mut other = Session::new(Project::new("other"));
    run(&mut other, json!({"type": "panel.paste", "clip": clip}));
    let pasted = list(&mut other);
    assert_eq!(pasted[0]["contour_mm"], 400.0);
    assert!(pasted[0]["cloth"].is_string());
    run(
        &mut s,
        json!({"type": "garment.remove_cloth", "cloth": cloth}),
    );
    assert_eq!(list(&mut s)[0]["cloth"], Value::Null);
    run(
        &mut s,
        json!({"type": "binding.set", "binding": id, "cloth": "main", "width_mm": 8}),
    );
    assert_eq!(list(&mut s)[0]["width_mm"], 8.0);
}

#[test]
fn a_bound_edge_has_no_allowance_and_its_strip_is_on_the_marker() {
    let (mut s, f, b) = tube();
    for id in [&f[0], &b[0]] {
        run(
            &mut s,
            json!({"type": "panel.set_seam_allowance", "panel": id, "mm": 10}),
        );
    }
    run(
        &mut s,
        json!({"type": "binding.add", "sides": [{"edge": f[7]}], "follow": true}),
    );
    let p = s.project();
    let panel = *p.panels().keys().next().unwrap();
    let top = p
        .cutting_line(panel)
        .unwrap()
        .iter()
        .map(|q| q.y)
        .fold(f64::MIN, f64::max);
    assert!((top - 300.0).abs() < 1e-9, "{top}");
    // 420 × 310 each, and the strip, 80 cm by 48 mm.
    let made = run(&mut s, json!({"type": "production.indicators"}));
    let totals = &made["garments"][0]["totals"];
    assert_eq!(totals["cut_area_mm2"], 2.0 * 420.0 * 310.0 + 800.0 * 48.0);
    let marker = run(
        &mut s,
        json!({"type": "marker.compute", "marker": {"width_mm": 1400}}),
    );
    let strips: Vec<&Value> = marker["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["binding"].is_string())
        .collect();
    assert_eq!(strips.len(), 1);
    let turn = strips[0]["rotation_deg"].as_f64().unwrap();
    assert!([45.0, 315.0].contains(&turn), "{turn}");
    assert_eq!(marker["bindings"][0]["joins"], 0);
    // On a narrow cloth: 400 mm across, 516 mm on the bias.
    let marker = run(
        &mut s,
        json!({"type": "marker.compute", "marker": {"width_mm": 450}}),
    );
    assert_eq!(marker["bindings"][0]["joins"], 1);
}

mod common;

use r3d_commands::drape::{self, DEFAULT_SPACING_MM, Drape, Form, build};
use r3d_commands::prints::Looks;
use r3d_sim::{CpuSolver, Solver};

fn laid(s: &Session) -> (Form, Drape) {
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let drape = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    (form, drape)
}

fn mass_g(d: &Drape) -> f64 {
    d.scene
        .triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t
                .vertices
                .map(|v| d.scene.particles[v as usize].rest.as_dvec2());
            let density = d.scene.fabrics[usize::from(t.fabric)].density;
            (b - a).perp_dot(c - a).abs() / 2.0 * f64::from(density) * 1000.0
        })
        .sum()
}

/// After 4 s: how long the bound neckline is on the cloth over its
/// contour, and the fastest point (m/s).
fn neck_length(pct: f64) -> (f32, f32) {
    let s = common::bound_t_shirt(Some(pct));
    let (_, d) = laid(&s);
    let mut solver = CpuSolver::new(d.scene.clone());
    for _ in 0..240 {
        solver.step(1.0 / 60.0).unwrap();
    }
    let x = solver.positions();
    let p = s.project();
    let (_, b) = p.bindings().next().unwrap();
    let on = b.sides.iter().map(|side| {
        let along = &d.edges[&side.edges[0]];
        along
            .windows(2)
            .map(|w| x[w[0]].distance(x[w[1]]))
            .sum::<f32>()
    });
    (
        on.sum::<f32>() * 1000.0 / p.binding_contour_mm(b) as f32,
        solver.stats().max_speed,
    )
}

/// A T-shirt's neckline lies on the body bound or not; what a short strip
/// changes is its length.
#[test]
fn a_shorter_strip_pulls_the_neckline_in() {
    let [whole, short] = std::thread::scope(|scope| {
        [100.0, 95.0]
            .map(|pct| scope.spawn(move || neck_length(pct)))
            .map(|t| t.join().unwrap())
    });
    eprintln!("neckline over its contour, speed: {whole:.3?}, at 95 % {short:.3?}");
    assert!(whole.0 > 1.0, "{whole:?}");
    assert!((0.95..0.985).contains(&short.0), "{short:?}");
    assert!(whole.1 < 0.3 && short.1 < 0.3, "still moving");
}

#[test]
fn the_edge_carries_the_strips_weight() {
    let (bare, bound) = (
        laid(&common::bound_t_shirt(None)).1,
        laid(&common::bound_t_shirt(Some(100.0))),
    );
    let s = common::bound_t_shirt(Some(100.0));
    let p = s.project();
    let (_, b) = p.bindings().next().unwrap();
    let gsm = p.cloth(p.binding_cloth(b).unwrap()).unwrap().weight_gsm();
    let strip = p.binding_contour_mm(b) * 48.0 * 1e-6 * gsm;
    let more = mass_g(&bound.1) - mass_g(&bare);
    assert!(
        (more - strip).abs() < 0.02 * strip,
        "{more} g for {strip} g"
    );
    // At its length it ties nothing.
    assert!(bound.1.scene.elastics.is_empty());
    let short = laid(&common::bound_t_shirt(Some(95.0))).1;
    assert_eq!(short.scene.elastics.len(), b.sides.len());
}

#[test]
fn the_tech_pack_counts_a_cloth_only_strips_are_cut_in() {
    let s = common::bound_t_shirt(Some(100.0));
    let (pdf, out) = r3d_commands::techpack::techpack(
        s.project(),
        &Looks::default(),
        &Default::default(),
        Default::default(),
        Vec::new(),
    )
    .unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    let fabric = out["fabric"].as_array().unwrap();
    assert_eq!(fabric.len(), 2, "{out}");
    assert!(
        fabric
            .iter()
            .all(|f| f["yardage_m"].as_f64().unwrap() > 0.0)
    );
}

#[test]
fn the_band_is_exported_in_its_cloth_around_the_edge() {
    let s = common::bound_t_shirt(Some(100.0));
    let (_, d) = laid(&s);
    let x: Vec<glam::Vec3> = d.scene.particles.iter().map(|p| p.position).collect();
    let looks = Looks::default();
    let scene = drape::scene3d(s.project(), &d, &x, None, None, &looks);
    let bands: Vec<_> = scene
        .pieces
        .iter()
        .filter(|m| m.name == "Binding")
        .collect();
    assert!(bands.len() >= 2, "one per piece: {}", bands.len());
    let marks = drape::ClothMarks::new(&d, s.project());
    let on = marks.bands(&drape::ClothAt::new(&d, &x));
    for (m, b) in bands.iter().zip(&on) {
        assert_eq!(scene.materials[m.material].rgb, 0xC8_1E1E);
        assert!(scene.materials[m.material].name.ends_with("Trim"));
        assert_eq!(m.uvs.len(), m.positions.len());
        // Its triangles face the way its normals point.
        let agree = b
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .filter(|t| {
                let [p, q, r] = t.map(|i| b.positions[i as usize]);
                let n: glam::Vec3 = t.map(|i| b.normals[i as usize]).into_iter().sum();
                (q - p).cross(r - p).dot(n) > 0.0
            })
            .count();
        assert!(
            agree * 100 >= b.indices.len() / 3 * 95,
            "{agree} of {}",
            b.indices.len() / 3
        );
    }
}
