#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code
//! The petticoat and how long what is worn under a skirt is (docs/specs/88).

#[path = "common/hooped.rs"]
mod hooped;

use hooped::{run, wearing};
use r3d_commands::{Session, Step};
use r3d_core::{Fabric, Localizable, Project};
use serde_json::{Value, json};

fn circle(length_cm: f64) -> Value {
    json!({"template": "circle_skirt", "sizes": {"length_cm": length_cm}})
}

/// The length template.list gives for `template`.
fn listed(s: &mut Session, template: &str) -> f64 {
    let list = run(s, json!({"type": "template.list"}));
    let entry = list
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["template"] == json!(template))
        .unwrap();
    entry["sizes"]["length_cm"].as_f64().unwrap()
}

/// How tall `garment`'s pieces are, one above the other (mm): its back's
/// two halves side by side, and the flounces under them, each counted once.
fn tiers(p: &Project) -> Vec<f64> {
    let petticoat = p
        .garments()
        .iter()
        .find(|(_, g)| g.template.as_ref().is_some_and(|t| t.name == "petticoat"))
        .map(|(id, _)| *id)
        .unwrap();
    let heights = p
        .panels()
        .iter()
        .filter(|(_, panel)| panel.garment == petticoat)
        .map(|(id, _)| {
            let b = p.panel_bounding_box(*id).unwrap();
            b.max.y - b.min.y
        });
    // Three pieces a tier, each tier's drafted together.
    let heights: Vec<f64> = heights.collect();
    assert_eq!(heights.len() % 3, 0);
    heights.chunks(3).map(|c| c[0]).collect()
}

#[test]
fn it_hangs_5_cm_shorter_than_the_skirt_over_it() {
    let s = wearing(&[circle(90.0), json!({"template": "petticoat"})]);
    let p = s.project();
    p.check_integrity().unwrap();
    let names: Vec<String> = p
        .garments_by_layer()
        .iter()
        .map(|g| p.garments()[g].name.clone())
        .collect();
    assert_eq!(names, ["Petticoat", "Circle skirt"]);
    // A yoke and three tiers.
    let parts = tiers(p);
    assert_eq!(parts.len(), 4);
    let length: f64 = parts.iter().sum();
    assert!((length - 850.0).abs() < 2.0, "{length}");
    // The tiers are cut in net, the yoke is not.
    let net = p
        .panels()
        .keys()
        .filter(|id| p.cloth_of(**id).unwrap().fabric == Fabric::StiffNet)
        .count();
    assert_eq!(net, 9);
}

#[test]
fn what_goes_under_a_skirt_follows_its_length() {
    for template in ["petticoat", "hoop_skirt"] {
        let alone = listed(&mut wearing(&[]), template);
        assert!((listed(&mut wearing(&[circle(80.0)]), template) - 75.0).abs() < 0.2);
        // Under a train, clear of the floor; nothing to go under, the same.
        let straight = json!({"template": "straight_skirt", "sizes": {"length_cm": 70}});
        for over in [circle(130.0), straight] {
            assert_eq!(listed(&mut wearing(&[over]), template), alone);
        }
        // Under a short skirt, it can still be cut.
        wearing(&[circle(55.0), json!({"template": template})]);
    }
}

#[test]
fn it_has_two_to_four_tiers() {
    for count in 2..=4usize {
        let s = wearing(&[json!({"template": "petticoat", "tiers": count, "tier_ratio": 1.5})]);
        assert_eq!(tiers(s.project()).len(), count + 1);
    }
    let mut s = wearing(&[]);
    for count in [1, 5] {
        let step = json!({"type": "template.apply", "template": "petticoat", "tiers": count});
        let err = s.run_step(&Step::from_value(step).unwrap()).unwrap_err();
        assert_eq!(err.message().code, "invalid.range");
    }
}
