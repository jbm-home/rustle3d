#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code

use r3d_commands::{Session, Step};
use r3d_core::{Localizable, Project};
use serde_json::json;

#[test]
fn avatar_is_validated_fitted_and_undoable() {
    let mut s = Session::new(Project::new("t"));
    let run = |s: &mut Session, v| s.run_step(&Step::from_value(v).unwrap());
    assert_eq!(
        run(&mut s, json!({"type": "avatar.get"})).unwrap(),
        json!(null)
    );

    let bad = json!({"type": "avatar.set", "body": {"masculinity": 0, "height_cm": 300, "bust_cm": 90, "waist_cm": 73, "hips_cm": 98}});
    let err = run(&mut s, bad).unwrap_err();
    assert_eq!(err.message().code, "invalid.range");
    assert_eq!(
        err.message().args.get("field").map(String::as_str),
        Some("height_cm")
    );

    let presets = run(&mut s, json!({"type": "avatar.presets"})).unwrap();
    let m = presets
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "Women M")
        .unwrap()
        .clone();
    run(
        &mut s,
        json!({"type": "avatar.set", "body": m["body"], "preset": "Women M"}),
    )
    .unwrap();
    let got = run(&mut s, json!({"type": "avatar.get"})).unwrap();
    assert_eq!(got["preset"], "Women M");
    let achieved = got["achieved"]["waist_cm"].as_f64().unwrap();
    assert!((achieved - m["body"]["waist_cm"].as_f64().unwrap()).abs() < 1.5);
    // A 168 cm body: the waist, then the hips (the widest tape, low on the
    // seat), then the crotch, about where general anthropometry has them
    // (0.63, 0.50 and 0.46 of the stature).
    let at = |k: &str| got["heights_cm"][k].as_f64().unwrap();
    let (waist, hips, crotch) = (at("waist"), at("hips"), at("crotch"));
    assert!(waist > 100.0 && waist < 112.0, "waist at {waist}");
    assert!(hips > 78.0 && hips < waist - 15.0, "hips at {hips}");
    assert!(crotch > 72.0 && crotch < hips, "crotch at {crotch}");

    s.undo().unwrap();
    assert!(s.project().avatar().is_none());
}

#[test]
fn the_skin_stays_with_new_measurements_and_needs_a_body() {
    let mut s = Session::new(Project::new("skin"));
    let run = |s: &mut Session, v| s.run_step(&Step::from_value(v).unwrap());
    let refused = run(&mut s, json!({"type": "avatar.set_skin", "skin": "dark"}));
    assert!(refused.is_err());
    let body =
        json!({"masculinity": 0, "height_cm": 168, "bust_cm": 90, "waist_cm": 73, "hips_cm": 98});
    run(&mut s, json!({"type": "avatar.set", "body": body})).unwrap();
    run(&mut s, json!({"type": "avatar.set_skin", "skin": "dark"})).unwrap();
    let bigger =
        json!({"masculinity": 0, "height_cm": 170, "bust_cm": 98, "waist_cm": 81, "hips_cm": 106});
    run(&mut s, json!({"type": "avatar.set", "body": bigger})).unwrap();
    assert_eq!(s.project().avatar().unwrap().skin, r3d_core::Skin::Dark);
}

#[test]
fn the_hair_stays_with_new_measurements_and_keeps_its_colour() {
    let mut s = Session::new(Project::new("hair"));
    let run = |s: &mut Session, v| s.run_step(&Step::from_value(v).unwrap());
    assert!(run(&mut s, json!({"type": "avatar.set_hair", "style": "long"})).is_err());
    let body =
        json!({"masculinity": 0, "height_cm": 168, "bust_cm": 90, "waist_cm": 73, "hips_cm": 98});
    run(&mut s, json!({"type": "avatar.set", "body": body})).unwrap();
    run(
        &mut s,
        json!({"type": "avatar.set_hair", "style": "long", "colour": "blonde"}),
    )
    .unwrap();
    // A new style without a colour keeps the colour.
    run(&mut s, json!({"type": "avatar.set_hair", "style": "braid"})).unwrap();
    let bigger =
        json!({"masculinity": 0, "height_cm": 170, "bust_cm": 98, "waist_cm": 81, "hips_cm": 106});
    run(&mut s, json!({"type": "avatar.set", "body": bigger})).unwrap();
    let hair = s.project().avatar().unwrap().hair;
    assert_eq!(hair.style, r3d_core::Hairstyle::Braid);
    assert_eq!(hair.colour, r3d_core::HairColour::Blonde);
}

#[test]
fn the_underwear_keeps_what_is_left_out_and_follows_the_body() {
    let mut s = Session::new(Project::new("underwear"));
    let run = |s: &mut Session, v| s.run_step(&Step::from_value(v).unwrap());
    assert!(
        run(
            &mut s,
            json!({"type": "avatar.set_underwear", "shown": false})
        )
        .is_err()
    );
    let woman =
        json!({"masculinity": 0, "height_cm": 168, "bust_cm": 90, "waist_cm": 73, "hips_cm": 98});
    run(&mut s, json!({"type": "avatar.set", "body": woman})).unwrap();
    let worn = |s: &mut Session| {
        let v = s
            .run_step(&Step::from_value(json!({"type": "avatar.get"})).unwrap())
            .unwrap();
        let u = &v["underwear"];
        (
            u["top_worn"].clone(),
            u["bottom_worn"].clone(),
            u["shown"].clone(),
        )
    };
    assert_eq!(worn(&mut s), (json!("bra"), json!("briefs"), json!(true)));
    run(
        &mut s,
        json!({"type": "avatar.set_underwear", "colour": "navy", "shown": false}),
    )
    .unwrap();
    run(
        &mut s,
        json!({"type": "avatar.set_underwear", "bottom": "boxers"}),
    )
    .unwrap();
    let u = s.project().avatar().unwrap().underwear;
    assert_eq!(u.colour, r3d_core::UnderwearColour::Navy);
    assert!(!u.shown);
    assert_eq!(u.top, r3d_core::UnderwearTop::Auto);
    // A man's body: `auto` gives no top; the boxers chosen stay.
    let man =
        json!({"masculinity": 1, "height_cm": 178, "bust_cm": 100, "waist_cm": 88, "hips_cm": 100});
    run(&mut s, json!({"type": "avatar.set", "body": man})).unwrap();
    assert_eq!(worn(&mut s), (json!(null), json!("boxers"), json!(false)));
}

#[test]
fn a_face_shapes_the_head_alone_and_keeps_the_measurements() {
    let mut s = Session::new(Project::new("face"));
    let run = |s: &mut Session, v| s.run_step(&Step::from_value(v).unwrap());
    assert!(run(&mut s, json!({"type": "avatar.set_face", "face": 3})).is_err());
    let woman =
        json!({"masculinity": 0, "height_cm": 168, "bust_cm": 90, "waist_cm": 73, "hips_cm": 98});
    run(&mut s, json!({"type": "avatar.set", "body": woman})).unwrap();
    let own = r3d_commands::drape::Form::of_project(s.project())
        .unwrap()
        .unwrap();
    let before = run(&mut s, json!({"type": "avatar.get"})).unwrap();
    assert!(Step::from_value(json!({"type": "avatar.set_face", "face": 14})).is_err());
    run(&mut s, json!({"type": "avatar.set_face", "face": 7})).unwrap();
    let after = run(&mut s, json!({"type": "avatar.get"})).unwrap();
    assert_eq!(after["face"], json!(7));
    assert_eq!(after["achieved"], before["achieved"]);
    assert_eq!(after["measures"], before["measures"]);
    // Only the head moves, by millimetres.
    let face = r3d_commands::drape::Form::of_project(s.project())
        .unwrap()
        .unwrap();
    let height = own.positions.iter().map(|p| p.y).fold(0.0, f32::max);
    let moved: Vec<_> = own
        .positions
        .iter()
        .zip(&face.positions)
        .filter(|(a, b)| a != b)
        .collect();
    assert!(moved.len() > 1000);
    assert!(moved.iter().all(|(a, _)| a.y > 0.8 * height));
    assert!(moved.iter().all(|(a, b)| a.distance(**b) < 0.01));
    // The face stays with new measurements; a child keeps its own.
    let girl = json!({"masculinity": 0, "height_cm": 140, "bust_cm": 70, "waist_cm": 62,
        "hips_cm": 74, "age_years": 10});
    run(&mut s, json!({"type": "avatar.set", "body": girl})).unwrap();
    assert_eq!(s.project().avatar().unwrap().face.number(), 7);
    let child = r3d_commands::drape::Form::of_project(s.project())
        .unwrap()
        .unwrap();
    let own_child = r3d_commands::drape::Form::of_body(
        &s.project().avatar().unwrap().body,
        &Default::default(),
        Default::default(),
        Default::default(),
    )
    .unwrap();
    assert_eq!(child.positions, own_child.positions);
}
