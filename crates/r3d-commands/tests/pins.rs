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
