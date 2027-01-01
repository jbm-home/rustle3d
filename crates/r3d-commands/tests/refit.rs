#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code
//! A garment altered for another body (`docs/specs/54-pattern-refit.md`).

mod common;

use r3d_commands::drape::Form;
use r3d_commands::{Session, Step, Workspace};
use r3d_core::{Localizable, Project, file};
use serde_json::{Value, json};

/// `template` on women's M, as if drawn by hand: no link to the template.
fn drawn(template: &str) -> Project {
    let mut s = Session::new(Project::new("Untitled"));
    common::women_m(&mut s);
    let step = json!({"type": "template.apply", "template": template});
    s.run_step(&Step::from_value(step).unwrap()).unwrap();
    let mut doc: Value = serde_json::from_str(&file::to_json(s.project()).unwrap()).unwrap();
    let p = doc.get_mut("project").unwrap();
    for (list, field) in [("panels", "template_piece"), ("garments", "template")] {
        for item in p[list].as_object_mut().unwrap().values_mut() {
            item.as_object_mut().unwrap().remove(field);
        }
    }
    file::from_json(&doc.to_string()).unwrap().project
}

fn garment(p: &Project) -> String {
    p.garments().keys().next().unwrap().to_string()
}

fn body(bust: f64, waist: f64, hips: f64) -> Value {
    json!({"masculinity": 0.0, "height_cm": 168.0, "bust_cm": bust, "waist_cm": waist, "hips_cm": hips})
}

/// `garment.fit_to` for that body.
fn fit_to(s: &mut Session, bust: f64, waist: f64, hips: f64) -> Value {
    let step = json!({"type": "garment.fit_to", "garment": garment(s.project()),
        "avatar": {"body": body(bust, waist, hips), "preset": null}});
    s.run_step(&Step::from_value(step).unwrap()).unwrap()
}

/// The ease on the flat pattern at each level but the thigh (mm).
fn eases(s: &mut Session) -> Vec<f64> {
    let step = json!({"type": "garment.ease", "garment": garment(s.project())});
    let out = s.run_step(&Step::from_value(step).unwrap()).unwrap();
    let levels = out["levels"].as_array().unwrap().iter();
    levels
        .filter(|l| l["at"] != "thigh")
        .map(|l| l["ease_mm"].as_f64().unwrap())
        .collect()
}

/// Larger, smaller and with a belly, which the grade alone leaves up to
/// 17 cm short at the waist: the ease of every drawn garment stays, its
/// seams match.
#[test]
fn the_ease_stays_on_another_body() {
    for template in ["t_shirt", "a_line_skirt", "dress", "shirt", "trousers"] {
        for (bust, waist, hips) in [
            (106.0, 89.0, 114.0),
            (80.0, 63.0, 88.0),
            (94.0, 92.0, 102.0),
        ] {
            let mut s = Session::new(drawn(template));
            let was = eases(&mut s);
            let out = fit_to(&mut s, bust, waist, hips);
            let now = eases(&mut s);
            assert_eq!(was.len(), now.len(), "{template}");
            for (was, now) in was.iter().zip(&now) {
                assert!(
                    (was - now).abs() < 6.0,
                    "{template} {bust}: {was} became {now}"
                );
            }
            for d in out["report"]["differences"].as_array().unwrap() {
                assert!(
                    d["mm"].as_f64().unwrap().abs() < 1.0,
                    "{template} {bust}: {d}"
                );
            }
        }
    }
}

#[test]
fn fitting_to_a_body_undoes_and_redoes() {
    let mut s = Session::new(drawn("dress"));
    let before = s.project().clone();
    fit_to(&mut s, 106.0, 89.0, 114.0);
    let after = s.project().clone();
    assert_eq!(after.avatar().unwrap().body.bust_cm, 106.0);
    assert!(after.grading().is_none());
    s.undo().unwrap();
    assert_eq!(s.project(), &before);
    s.redo().unwrap();
    assert_eq!(s.project(), &after);
}

/// The sizes drafted stay, each from the new base.
#[test]
fn the_size_range_stays() {
    let mut s = Session::new(drawn("a_line_skirt"));
    for step in [
        json!({"type": "grading.use_chart", "chart": "women", "from": "36", "to": "44", "base": "40"}),
        json!({"type": "garment.grade", "garment": garment(s.project())}),
    ] {
        s.run_step(&Step::from_value(step).unwrap()).unwrap();
    }
    let before = s.project().clone();
    fit_to(&mut s, 106.0, 89.0, 114.0);
    assert_eq!(s.project().grading(), before.grading());
    for (id, p) in before.points() {
        let now = s.project().point(*id).unwrap();
        assert_eq!(now.grade, p.grade, "{id}");
    }
}

/// That body as a file of triangles (OBJ, m).
fn body_obj(bust: f64, waist: f64, hips: f64) -> String {
    let mut s = Session::new(Project::new("t"));
    let step = json!({"type": "avatar.set", "body": body(bust, waist, hips)});
    s.run_step(&Step::from_value(step).unwrap()).unwrap();
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let points = form
        .positions
        .iter()
        .map(|p| format!("v {} {} {}\n", p.x, p.y, p.z));
    let faces = form.triangles.iter().map(|t| {
        let [a, b, c] = t.map(|i| i + 1);
        format!("f {a} {b} {c}\n")
    });
    points.chain(faces).collect()
}

#[test]
fn a_garment_is_refitted_to_measurements_or_to_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("t.r3d");
    Workspace::create(&path, "t").unwrap();
    r3d_core::project_dir::save(&path, &drawn("dress")).unwrap();
    let mut ws = Workspace::open(&path).unwrap();
    let before = ws.session().project().clone();
    let id = garment(&before);
    let mut refit = |more: Value| {
        let mut step = json!({"type": "garment.refit", "garment": id});
        step.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        let out = ws.run_step(&Step::from_value(step).unwrap());
        let avatar = ws.session().project().avatar().unwrap().clone();
        if out.is_ok() {
            // One step back.
            ws.run_step(&Step::Undo).unwrap();
        }
        assert_eq!(ws.session().project(), &before);
        out.map(|o| (o, avatar))
            .map_err(|e| e.message().code.to_string())
    };
    let wide = body(92.0, 80.0, 114.0);
    let (out, avatar) = refit(json!({"body": wide, "preset": "Wide"})).unwrap();
    assert_eq!(avatar.preset.as_deref(), Some("Wide"));
    assert_eq!(out["others"], json!([]));
    for level in out["levels"].as_array().unwrap() {
        assert_eq!(level["refused"], false, "{level}");
    }

    std::fs::create_dir_all(path.join("avatars")).unwrap();
    std::fs::write(path.join("avatars/scan.obj"), body_obj(106.0, 89.0, 114.0)).unwrap();
    let (_, avatar) = refit(json!({"path": "avatars/scan.obj"})).unwrap();
    assert_eq!(avatar.mesh.unwrap().file, "avatars/scan.obj");

    let both = refit(json!({"body": wide, "path": "avatars/scan.obj"}));
    assert_eq!(both.unwrap_err(), "invalid.body_or_file");
    assert_eq!(refit(json!({})).unwrap_err(), "invalid.body_or_file");
}
