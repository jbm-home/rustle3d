//! Contrast fabrics (docs/specs/65): a garment's pieces cut in several
//! cloths, from the command to the drape, the marker and the exports.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code

use r3d_commands::drape::{DEFAULT_SPACING_MM, Form, Latest, build, cloth_fabric, scene3d};
use r3d_commands::prints::Looks;
use r3d_commands::production::{MarkerSpec, compute};
use r3d_commands::{CommandError, Session, Step, Workspace};
use r3d_core::{ClothId, ClothRef, Fabric, GarmentId, Localizable, PanelId, Project};
use serde_json::{Value, json};

fn run(s: &mut Session, step: Value) -> Result<Value, CommandError> {
    s.run_step(&Step::from_value(step)?)
}

fn ok(s: &mut Session, step: Value) -> Value {
    run(s, step).unwrap()
}

/// A shirt on the standard women's M body.
fn shirt() -> Session {
    let mut s = Session::new(Project::new("Shirt"));
    ok(
        &mut s,
        json!({"type": "avatar.set", "preset": "Women M", "body": {"masculinity": 0,
            "height_cm": 168, "bust_cm": 90, "waist_cm": 73, "hips_cm": 98}}),
    );
    ok(
        &mut s,
        json!({"type": "template.apply", "template": "shirt"}),
    );
    s
}

fn garment(s: &Session) -> GarmentId {
    *s.project().garments().keys().next().unwrap()
}

/// The pieces whose name holds `part`.
fn pieces(p: &Project, part: &str) -> Vec<PanelId> {
    let out: Vec<PanelId> = p
        .panels()
        .iter()
        .filter(|(_, pn)| pn.name.to_lowercase().contains(part))
        .map(|(id, _)| *id)
        .collect();
    assert!(!out.is_empty(), "no {part}");
    out
}

fn names(ids: &[PanelId]) -> Vec<String> {
    ids.iter().map(ToString::to_string).collect()
}

/// Cut the shirt's collar in denim; the cloth's id.
fn denim_collar(s: &mut Session) -> ClothId {
    let collar = names(&pieces(s.project(), "collar"));
    let out = ok(
        s,
        json!({"type": "garment.add_cloth", "name": "Collar", "fabric": "denim",
            "color": "#223355", "panels": collar}),
    );
    out["created"][0].as_str().unwrap().parse().unwrap()
}

#[test]
fn a_contrast_cloth_is_shared_by_its_pieces_and_leaves_the_others_alone() {
    let mut s = shirt();
    let g = garment(&s);
    let cloth = denim_collar(&mut s);
    let collar = pieces(s.project(), "collar");
    let front = pieces(s.project(), "front")[0];
    let main = s.project().cloth_of(front).unwrap().clone();
    assert_eq!(
        s.project().cloth_of(collar[0]).unwrap().fabric,
        Fabric::Denim
    );
    assert_eq!(main.fabric, Fabric::Cotton);

    // The garment's colour is its main cloth's.
    ok(
        &mut s,
        json!({"type": "garment.set_color", "color": "#AA0000"}),
    );
    let p = s.project();
    assert_eq!(p.cloth_of(front).unwrap().rgb(), 0xAA0000);
    assert_eq!(p.cloth_of(collar[0]).unwrap().rgb(), 0x223355);

    // The contrast's, all its pieces'; so are its print and fabric.
    let id = cloth.to_string();
    for step in [
        json!({"type": "garment.set_color", "cloth": id, "color": "#00AA00"}),
        json!({"type": "garment.set_fabric", "cloth": id, "fabric": "linen"}),
        json!({"type": "garment.set_print", "cloth": id, "print": {"builtin": "dots"}}),
        json!({"type": "garment.set_relief", "cloth": id, "relief": {"weave": "twill"}}),
        json!({"type": "garment.set_fabric_details", "cloth": id, "price_per_m": 30}),
    ] {
        ok(&mut s, step);
    }
    let p = s.project();
    for piece in &collar {
        let c = p.cloth_of(*piece).unwrap();
        assert_eq!((c.fabric, c.rgb()), (Fabric::Linen, 0x00AA00));
        assert!(c.print.is_some() && c.relief.is_some());
        assert_eq!(c.fabric_details.price_per_m, Some(30.0));
    }
    let main = p.cloth_of(front).unwrap();
    assert_eq!(main.fabric, Fabric::Cotton);
    assert!(main.print.is_none() && main.relief.is_none());
    assert_eq!(main.fabric_details.price_per_m, None);
    assert_eq!(
        p.cloth_name(ClothRef {
            garment: g,
            cloth: Some(cloth)
        }),
        format!("{} - Collar", p.garments()[&g].name)
    );
}

#[test]
fn linked_copies_are_cut_with_their_source() {
    let mut s = shirt();
    let copy = s
        .project()
        .panels()
        .iter()
        .find_map(|(id, p)| Some((*id, p.mirror_of.as_ref()?.source)))
        .unwrap();
    // Asked on the copy: its source follows.
    ok(
        &mut s,
        json!({"type": "garment.add_cloth", "panels": [copy.0.to_string()]}),
    );
    let p = s.project();
    let cloth = p.panel(copy.0).unwrap().cloth;
    assert!(cloth.is_some());
    assert_eq!(p.panel(copy.1).unwrap().cloth, cloth);
    // Asked back on the source: the copy follows.
    ok(
        &mut s,
        json!({"type": "panel.set_cloth", "panels": [copy.1.to_string()]}),
    );
    assert_eq!(s.project().panel(copy.0).unwrap().cloth, None);
}

#[test]
fn removing_a_cloth_gives_its_pieces_back_to_the_main_one() {
    let mut s = shirt();
    let before = s.project().clone();
    let cloth = denim_collar(&mut s);
    let with = s.project().clone();
    ok(
        &mut s,
        json!({"type": "garment.remove_cloth", "cloth": cloth.to_string()}),
    );
    let p = s.project();
    assert!(p.panels().values().all(|pn| pn.cloth.is_none()));
    assert!(p.garments().values().all(|g| g.contrasts.is_empty()));
    let after = p.clone();
    s.undo().unwrap();
    assert_eq!(s.project(), &with);
    s.undo().unwrap();
    assert_eq!(s.project(), &before);
    s.redo().unwrap();
    s.redo().unwrap();
    assert_eq!(s.project(), &after);
}

#[test]
fn a_piece_cannot_take_the_cloth_of_another_garment() {
    let mut s = shirt();
    let cloth = denim_collar(&mut s).to_string();
    let front = pieces(s.project(), "front")[0].to_string();
    let other = ok(&mut s, json!({"type": "garment.add", "name": "Jacket"}))["created"][0]
        .as_str()
        .unwrap()
        .to_owned();
    // A piece given to another garment is cut in that one's main cloth.
    let collar = pieces(s.project(), "collar")[0];
    ok(
        &mut s,
        json!({"type": "panel.set_garment", "panel": collar.to_string(), "garment": other}),
    );
    assert_eq!(s.project().panel(collar).unwrap().cloth, None);
    let before = s.project().clone();
    let e = run(
        &mut s,
        json!({"type": "panel.set_cloth", "panels": [front, collar.to_string()], "cloth": cloth}),
    )
    .unwrap_err();
    assert_eq!(e.message().code, "invalid.other_garment");
    for step in [
        json!({"type": "garment.set_color", "garment": other, "cloth": cloth, "color": "#000000"}),
        json!({"type": "garment.set_color", "cloth": "cloth:9999", "color": "#000000"}),
        json!({"type": "garment.rename_cloth", "cloth": cloth, "name": "  "}),
        json!({"type": "garment.add_cloth", "color": "blue"}),
        json!({"type": "panel.set_cloth", "panels": []}),
    ] {
        assert!(run(&mut s, step.clone()).is_err(), "{step}");
    }
    assert_eq!(s.project(), &before);
}

#[test]
fn pasted_pieces_keep_their_cloth() {
    let mut a = shirt();
    let cloth = denim_collar(&mut a);
    let collar = names(&pieces(a.project(), "collar"));
    let clip = ok(&mut a, json!({"type": "panel.copy", "panels": collar}));

    // In the same project: the same cloth, not another one like it.
    let before: Vec<PanelId> = a.project().panels().keys().copied().collect();
    ok(&mut a, json!({"type": "panel.paste", "clip": clip}));
    let p = a.project();
    assert_eq!(p.garments()[&garment(&a)].contrasts.len(), 1);
    for (_, pn) in p.panels().iter().filter(|(id, _)| !before.contains(id)) {
        assert_eq!(pn.cloth, Some(cloth));
    }

    // In another project: the cloth comes along.
    let mut b = shirt();
    let before: Vec<PanelId> = b.project().panels().keys().copied().collect();
    ok(&mut b, json!({"type": "panel.paste", "clip": clip}));
    let p = b.project();
    let contrasts = &p.garments()[&garment(&b)].contrasts;
    assert_eq!(contrasts.len(), 1);
    let (id, c) = contrasts.iter().next().unwrap();
    assert_eq!((c.name.as_str(), c.cloth.fabric), ("Collar", Fabric::Denim));
    for (_, pn) in p.panels().iter().filter(|(id, _)| !before.contains(id)) {
        assert_eq!(pn.cloth, Some(*id));
    }
}

#[test]
fn a_saved_pattern_is_added_with_its_cloths() {
    let mut a = shirt();
    denim_collar(&mut a);
    let pattern: Value =
        serde_json::from_str(&r3d_core::file::to_json(a.project()).unwrap()).unwrap();
    let mut b = Session::new(Project::new("b"));
    ok(&mut b, json!({"type": "pattern.add", "pattern": pattern}));
    let p = b.project();
    for id in pieces(p, "collar") {
        assert_eq!(p.cloth_of(id).unwrap().fabric, Fabric::Denim);
    }
    for id in pieces(p, "front") {
        assert_eq!(p.cloth_of(id).unwrap().fabric, Fabric::Cotton);
    }
    assert_eq!(p.garments().len(), 1);
    assert_eq!(p.cloths().len(), 2);
}

/// The denim collar's triangles have denim's values, the rest cotton's.
#[test]
fn each_piece_drapes_in_its_own_cloth() {
    let mut s = shirt();
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let plain = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    denim_collar(&mut s);
    let p = s.project();
    let drape = build(p, Some(&form), DEFAULT_SPACING_MM).unwrap();
    // Same mesh, same seams: only the cloth's own values change.
    assert_eq!(drape.scene.particles.len(), plain.scene.particles.len());
    assert_eq!(drape.scene.seams, plain.scene.seams);
    let collar = pieces(p, "collar");
    let mut seen = [false; 2];
    for piece in &drape.pieces {
        let cloth = p.cloth_of(piece.panel).unwrap();
        let own = cloth_fabric(cloth);
        let denim = collar.contains(&piece.panel);
        assert_eq!(cloth.fabric == Fabric::Denim, denim);
        seen[usize::from(denim)] = true;
        // Interfaced and topstitched cloth has values of its own, never
        // lighter than its cloth's.
        for t in &drape.scene.triangles {
            if piece.particles.contains(&(t.vertices[0] as usize)) {
                let f = &drape.scene.fabrics[usize::from(t.fabric)];
                assert!(
                    f.density >= own.density,
                    "{}",
                    p.panel(piece.panel).unwrap().name
                );
            }
        }
        // Found as it is on some triangle of the piece, unless covered.
        let as_is = drape.scene.triangles.iter().any(|t| {
            piece.particles.contains(&(t.vertices[0] as usize))
                && drape.scene.fabrics[usize::from(t.fabric)] == own
        });
        assert!(as_is || denim || p.panel(piece.panel).unwrap().name.contains("uff"));
    }
    assert_eq!(seen, [true; 2]);

    // Each cloth is a material of the exports, named after it.
    let scene = scene3d(
        p,
        &drape,
        &drape
            .scene
            .particles
            .iter()
            .map(|q| q.position)
            .collect::<Vec<_>>(),
        None,
        None,
        &Looks::read(p, None),
    );
    let of = |panel: PanelId| {
        let k = drape.pieces.iter().position(|q| q.panel == panel).unwrap();
        scene.pieces[k].material
    };
    let front = pieces(p, "front")[0];
    assert_ne!(of(collar[0]), of(front));
    assert!(scene.materials[of(collar[0])].name.ends_with(" - Collar"));
}

#[test]
fn each_cloth_has_its_marker_and_holds_each_piece_once() {
    let mut s = shirt();
    let cloth = denim_collar(&mut s);
    ok(
        &mut s,
        json!({"type": "garment.set_fabric_details", "price_per_m": 10}),
    );
    ok(
        &mut s,
        json!({"type": "garment.set_fabric_details", "cloth": cloth.to_string(),
            "price_per_m": 24, "width_mm": 1300}),
    );
    let p = s.project();
    let main = compute(p, &MarkerSpec::default()).unwrap();
    let contrast = compute(
        p,
        &MarkerSpec {
            cloth: Some(cloth),
            ..MarkerSpec::default()
        },
    )
    .unwrap();
    assert_eq!((main.width_mm, contrast.width_mm), (1500.0, 1300.0));
    assert_eq!(contrast.price_per_m, Some(24.0));
    let mut laid: Vec<PanelId> = main
        .pieces
        .iter()
        .chain(&contrast.pieces)
        .filter_map(|m| match m.what {
            r3d_commands::production::Marked::Panel(id) => Some(id),
            _ => None,
        })
        .collect();
    laid.sort_unstable();
    let all: Vec<PanelId> = p.panels().keys().copied().collect();
    assert_eq!(laid, all);
    assert_eq!(contrast.pieces.len(), pieces(p, "collar").len());

    // The figures of the garment add its cloths up.
    let out = ok(&mut s, json!({"type": "production.indicators"}));
    let g = &out["garments"][0];
    let mass: f64 = g["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["mass_g"].as_f64().unwrap())
        .sum();
    assert!((g["totals"]["mass_g"].as_f64().unwrap() - mass).abs() < 0.2);
    let c = &g["contrasts"][0];
    assert_eq!(c["name"], "Collar");
    assert_eq!(c["fabric"], "denim");
    assert_eq!(c["totals"]["pieces"], contrast.pieces.len());

    // A cloth nothing is cut in has no marker.
    let empty = ok(&mut s, json!({"type": "garment.add_cloth"}))["created"][0].clone();
    assert!(
        run(
            &mut s,
            json!({"type": "marker.compute", "marker": {"cloth": empty}})
        )
        .is_err()
    );
}

#[test]
fn the_tech_pack_buys_each_cloth() {
    let dir = tempfile::tempdir().unwrap();
    let mut ws = Workspace::create(&dir.path().join("p.r3d"), "p").unwrap();
    let mut step = |v: Value| ws.run_step(&Step::from_value(v).unwrap()).unwrap();
    step(
        json!({"type": "avatar.set", "preset": "Women M", "body": {"masculinity": 0,
        "height_cm": 168, "bust_cm": 90, "waist_cm": 73, "hips_cm": 98}}),
    );
    step(json!({"type": "template.apply", "template": "shirt"}));
    let panels = step(json!({"type": "panel.list"}));
    let collar: Vec<&Value> = panels
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| {
            p["name"]
                .as_str()
                .unwrap()
                .to_lowercase()
                .contains("collar")
        })
        .map(|p| &p["id"])
        .collect();
    let cloth =
        step(json!({"type": "garment.add_cloth", "fabric": "denim", "panels": collar}))["created"]
            [0]
        .clone();
    step(json!({"type": "garment.set_fabric_details", "price_per_m": 10}));
    step(json!({"type": "garment.set_fabric_details", "cloth": cloth, "price_per_m": 20}));
    let out = step(json!({"type": "export.techpack"}));
    let fabric = out["fabric"].as_array().unwrap();
    assert_eq!(fabric.len(), 2);
    assert_eq!(fabric[0]["cloth"], Value::Null);
    assert_eq!(fabric[1]["cloth"], cloth);
    for (f, price) in fabric.iter().zip([10.0, 20.0]) {
        let metres = f["yardage_m"].as_f64().unwrap();
        assert!((f["cost"].as_f64().unwrap() - metres * price).abs() < 0.006);
    }
    // The starting positions export with both cloths.
    let latest = Latest::load(ws.dir(), ws.session().project()).unwrap();
    assert!(!latest.drape.pieces.is_empty());
}

#[test]
fn dragging_the_colour_of_two_cloths_makes_two_undo_steps() {
    let mut s = shirt();
    let cloth = denim_collar(&mut s).to_string();
    let before = s.project().clone();
    for (cloth, color) in [
        (None, "#111111"),
        (None, "#222222"),
        (Some(&cloth), "#333333"),
        (Some(&cloth), "#444444"),
    ] {
        let mut step = json!({"type": "garment.set_color", "color": color});
        if let Some(c) = cloth {
            step["cloth"] = json!(c);
        }
        let cmd = serde_json::from_value::<r3d_commands::Command>(step).unwrap();
        s.execute(&cmd).unwrap();
    }
    s.undo().unwrap();
    let front = pieces(s.project(), "front")[0];
    assert_eq!(s.project().cloth_of(front).unwrap().rgb(), 0x222222);
    s.undo().unwrap();
    assert_eq!(s.project(), &before);
}
