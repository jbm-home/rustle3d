#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code

use r3d_commands::{CommandError, Session, Step};
use r3d_core::{Localizable, Project};
use serde_json::{Value, json};

fn run(s: &mut Session, v: Value) -> Result<Value, CommandError> {
    Step::from_value(v).and_then(|step| s.run_step(&step))
}

#[test]
fn pins_are_validated_listed_and_follow_their_panel() {
    let mut s = Session::new(Project::new("t"));
    let rect = run(
        &mut s,
        json!({"type": "panel.create_rect", "width": 100, "height": 200}),
    )
    .unwrap();
    let panel = rect["created"][0].clone();
    let err = run(
        &mut s,
        json!({"type": "pin.add", "panel": "panel:99", "at": [0, 0], "position": [0, 1, 0]}),
    )
    .unwrap_err();
    assert_eq!(err.message().code, "not_found");
    let out = run(
        &mut s,
        json!({"type": "pin.add", "panel": panel, "at": [50, 190], "position": [0.0, 1.5, 0.2]}),
    )
    .unwrap();
    let list = run(&mut s, json!({"type": "pin.list"})).unwrap();
    assert_eq!(list[0]["id"], out["created"][0]);
    assert_eq!(list[0]["position"], json!([0.0, 1.5, 0.2]));

    run(
        &mut s,
        json!({"type": "panel.delete", "panel": panel, "confirm": true}),
    )
    .unwrap();
    assert!(s.project().pins().is_empty());
    s.undo().unwrap();
    assert_eq!(s.project().pins().len(), 1);
}

#[test]
fn a_pin_is_on_its_piece() {
    let mut s = Session::new(Project::new("t"));
    let rect = run(
        &mut s,
        json!({"type": "panel.create_rect", "width": 100, "height": 200}),
    )
    .unwrap();
    let panel = rect["created"][0].clone();
    let pin = |at: [f64; 2]| json!({"type": "pin.add", "panel": panel, "at": at, "position": [0.0, 1.5, 0.2]});
    for off in [[110.0, 100.0], [50.0, -400.0]] {
        let err = run(&mut s, pin(off)).unwrap_err().message();
        assert_eq!(err.code, "invalid.outside_piece", "{err:?}");
        assert_eq!(err.args["field"], "at", "{err:?}");
    }
    assert!(s.project().pins().is_empty());
    // On the outline: a hem or a neckline is held there.
    run(&mut s, pin([50.0, 0.0])).unwrap();
    run(&mut s, pin([100.0, 100.0])).unwrap();
}

#[test]
fn every_command_takes_confirm() {
    let mut s = Session::new(Project::new("t"));
    let rect = run(
        &mut s,
        json!({"type": "panel.create_rect", "width": 100, "height": 200}),
    )
    .unwrap();
    let panel = rect["created"][0].clone();
    let pin = run(
        &mut s,
        json!({"type": "pin.add", "panel": panel, "at": [50, 190], "position": [0.0, 1.5, 0.2]}),
    )
    .unwrap()["created"][0]
        .clone();
    // Anything but a yes or no is still a mistake.
    let err = run(
        &mut s,
        json!({"type": "pin.remove", "pin": pin, "confirm": "yes"}),
    )
    .unwrap_err();
    assert_eq!(err.message().code, "malformed");
    run(
        &mut s,
        json!({"type": "pin.remove", "pin": pin, "confirm": true}),
    )
    .unwrap();
    assert!(s.project().pins().is_empty());
    let err = run(&mut s, json!({"type": "panel.delete", "panel": panel})).unwrap_err();
    assert_eq!(err.message().code, "confirmation_required");
}

mod common;

/// A skirt on a woman's body, and its front's middle top (mm).
fn skirt() -> (Session, Value, [f64; 2]) {
    let mut s = Session::new(Project::new("t"));
    common::women_m(&mut s);
    let front = common::a_line_skirt(&mut s).panel;
    let id = front.as_str().unwrap().parse().unwrap();
    let b = s.project().panel_bounding_box(id).unwrap();
    let hem = [(b.min.x + b.max.x) / 2.0, b.min.y];
    (s, front, hem)
}

fn drape(s: &Session, frames: u32) -> Result<(), CommandError> {
    r3d_commands::drape::simulate(
        s.project(),
        frames,
        None,
        &r3d_commands::Progress::default(),
    )
    .map(|_| ())
}

#[test]
fn pins_that_cannot_be_right_are_refused_and_named() {
    let (mut s, front, hem) = skirt();
    // Where the hem starts, in front of the knees.
    let form = r3d_commands::drape::Form::of_project(s.project())
        .unwrap()
        .unwrap();
    let built = r3d_commands::drape::prepare(s.project(), Some(&form)).unwrap();
    let id = front.as_str().unwrap().parse().unwrap();
    let start = r3d_commands::drape::Locator::new(&built)
        .position(
            id,
            (r3d_geom::DVec2::from(hem) / 1000.0).as_vec2(),
            &built
                .scene
                .particles
                .iter()
                .map(|p| p.position)
                .collect::<Vec<_>>(),
        )
        .unwrap();
    let pin = |s: &mut Session, dx: f64, at: [f32; 3]| {
        run(
            s,
            json!({"type": "pin.add", "panel": front, "at": [hem[0] + dx, hem[1]], "position": at}),
        )
        .unwrap()["created"][0]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let refused = |s: &Session| drape(s, 1).unwrap_err().message();

    // 60 cm from its cloth: far, but it settles.
    pin(&mut s, 0.0, [start.x, start.y + 0.6, start.z]);
    drape(&s, 1).unwrap();
    s.undo().unwrap();

    // 2 m too high; the pin beside it is right and not named.
    let high = pin(&mut s, 0.0, [start.x, start.y + 2.0, start.z]);
    pin(&mut s, 100.0, [start.x + 0.1, start.y, start.z]);
    let e = refused(&s);
    assert_eq!(e.code, "pin.far", "{e:?}");
    assert_eq!(e.args["pins"], high);
    assert_eq!(e.args["distances_mm"], "2000");
    assert!(
        e.text.contains(&s.project().panel(id).unwrap().name),
        "{e:?}"
    );
    s.undo().unwrap();
    s.undo().unwrap();

    // In the middle of a thigh.
    let thigh = form
        .positions
        .iter()
        .filter(|p| (p.y - 0.65).abs() < 0.03 && p.x > 0.0 && p.x < 0.25)
        .fold((glam::Vec3::ZERO, 0.0), |(sum, n), p| (sum + *p, n + 1.0));
    pin(&mut s, 0.0, (thigh.0 / thigh.1).to_array());
    let e = refused(&s);
    assert_eq!(e.code, "pin.in_body", "{e:?}");
    s.undo().unwrap();

    // 1.2 m apart for 26 cm of cloth, both named by one fault.
    let left = pin(&mut s, -130.0, [start.x - 0.6, start.y, start.z]);
    let right = pin(&mut s, 130.0, [start.x + 0.6, start.y, start.z]);
    let e = refused(&s);
    assert_eq!(e.code, "pin.apart", "{e:?}");
    assert_eq!(e.args["pins"], left);
    assert!(e.text.contains(&right), "{e:?}");
    assert_eq!(e.args["distances_mm"], "1200");
}

/// The two sides of a slit are next to each other on the pattern, and may
/// be pinned well apart: the cloth between them goes round the slit.
#[test]
fn pins_on_both_sides_of_a_slit_may_be_apart() {
    let mut s = Session::new(Project::new("t"));
    let piece = run(
        &mut s,
        json!({"type": "panel.create_polygon", "points":
            [[0, 0], [195, 0], [195, 500], [205, 500], [205, 0], [400, 0], [400, 600], [0, 600]]}),
    )
    .unwrap()["created"][0]
        .clone();
    run(
        &mut s,
        json!({"type": "panel.place", "panel": piece, "angle_deg": 0, "top_cm": 130, "offset_mm": 60}),
    )
    .unwrap();
    let mut pin = |x: f64, at: f64| {
        run(
            &mut s,
            json!({"type": "pin.add", "panel": piece, "at": [x, 20], "position": [at, 0.72, 0.3]}),
        )
        .unwrap();
    };
    pin(180.0, -0.2);
    pin(220.0, 0.2);
    drape(&s, 1).unwrap();
}

/// A drape that is refused, or that blows up, writes nothing: an earlier
/// one, and the project, stay as they were.
#[test]
fn a_refused_drape_leaves_the_earlier_one() {
    let tmp = tempfile::tempdir().unwrap();
    let mut ws = r3d_commands::Workspace::create(&tmp.path().join("P.r3d"), "P").unwrap();
    let mut step = |v: Value| ws.run_step(&Step::from_value(v).unwrap());
    step(json!({"type": "panel.create_rect", "width": 200, "height": 300})).unwrap();
    let panel = step(json!({"type": "panel.list"})).unwrap()[0]["id"].clone();
    step(json!({"type": "panel.place", "panel": panel, "angle_deg": 0, "top_cm": 130})).unwrap();
    step(json!({"type": "simulate", "frames": 2})).unwrap();
    let cache = tmp
        .path()
        .join("P.r3d")
        .join(r3d_commands::drape::CACHE_FILE);
    let before = std::fs::read(&cache).unwrap();
    step(json!({"type": "pin.add", "panel": panel, "at": [100, 290], "position": [0, 4, 0]}))
        .unwrap();
    let e = step(json!({"type": "simulate", "frames": 2})).unwrap_err();
    assert_eq!(e.message().code, "pin.far", "{e}");
    assert_eq!(std::fs::read(&cache).unwrap(), before);
    assert_eq!(ws.session().project().pins().len(), 1);
}

/// A blow-up is told by its piece and the place on its pattern.
#[test]
fn a_blow_up_names_the_piece_that_gave_way() {
    let (s, front, _) = skirt();
    let drape = r3d_commands::drape::prepare(s.project(), None).unwrap();
    let id: r3d_core::PanelId = front.as_str().unwrap().parse().unwrap();
    let piece = drape.pieces.iter().find(|p| p.panel == id).unwrap();
    let particle = piece.particles.start + 3;
    let e = r3d_sim::StepError::BlewUp {
        particle,
        time: 0.5,
    };
    let m = drape.step_failed(s.project(), &e).message();
    assert_eq!(m.code, "simulate.blew_up");
    assert_eq!(m.args["panel"], front.as_str().unwrap());
    assert_eq!(m.args["name"], "Front");
    assert_eq!(m.args["time_s"], "0.50");
    let at = drape.scene.particles[particle].rest * 1000.0;
    assert_eq!(m.args["at"], format!("{:.0}, {:.0}", at.x, at.y));
}
