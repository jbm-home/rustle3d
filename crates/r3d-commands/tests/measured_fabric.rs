//! A fabric measured at home (spec 49): readings fitted to drape
//! parameters, and the garment draping with them.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use r3d_commands::drape::{cloth_fabric, fabric_preset};
use r3d_commands::fabric_fit::{cantilever_drop, fit};
use r3d_commands::{Session, Step};
use r3d_core::{Cantilever, Fabric, FabricMeasurements, Load, StripTest};
use r3d_sim::FabricParams;
use serde_json::{Value, json};

const G: f64 = 9.81;

/// The strip a fabric of stiffness `k` (N/m) gives: 50 mm wide, 200 mm
/// between its marks, under 100 g and 300 g.
fn strip(k: f32) -> StripTest {
    let length = |mass_g: f64| 200.0 * (1.0 + mass_g / 1000.0 * G / 0.05 / f64::from(k));
    StripTest {
        width_mm: 50.0,
        length_mm: 200.0,
        loads: [100.0, 300.0]
            .map(|mass_g| Load {
                mass_g,
                length_mm: length(mass_g),
            })
            .to_vec(),
    }
}

fn close(got: f64, want: f64, tol: f64) -> bool {
    (got / want - 1.0).abs() <= tol
}

#[test]
fn a_preset_s_readings_give_its_parameters_back() {
    // Denim's bends, a jersey's membrane: both measured.
    let jersey = FabricParams {
        bending: 60e-6,
        ..fabric_preset(Fabric::Jersey).params()
    };
    // The bias strip of our membrane: ¼ (1/k_u + 1/k_v + 1/k_s) per
    // unit tension.
    let bias = 4.0 / (1.0 / jersey.stretch_warp + 1.0 / jersey.stretch_weft + 1.0 / jersey.shear);
    // About 2 bending lengths (3.2 cm), Peirce's regime: farther out the
    // strip hangs limp in theory too.
    let overhang = 75.0;
    let drop = cantilever_drop(jersey, overhang).unwrap();
    assert!(
        drop > 0.2 * overhang && drop < 0.9 * overhang,
        "the strip drops {drop} mm"
    );
    let m = FabricMeasurements {
        stretch_warp: Some(strip(jersey.stretch_warp)),
        stretch_weft: Some(strip(jersey.stretch_weft)),
        stretch_bias: Some(strip(bias)),
        bend_warp: Some(Cantilever {
            overhang_mm: overhang,
            drop_mm: drop,
        }),
        ..FabricMeasurements::default()
    };
    // Fitted against another preset: what is measured wins.
    let f = fit(
        &m,
        FabricParams {
            density: jersey.density,
            ..fabric_preset(Fabric::Silk).params()
        },
    )
    .unwrap();
    let warp = f.stretch_warp_n_m.unwrap();
    let weft = f.stretch_weft_n_m.unwrap();
    let shear = f.shear_n_m.unwrap();
    let bending = f.bending_un_m.unwrap();
    assert!(
        close(warp, f64::from(jersey.stretch_warp), 0.02),
        "warp {warp}"
    );
    assert!(
        close(weft, f64::from(jersey.stretch_weft), 0.02),
        "weft {weft}"
    );
    assert!(close(shear, f64::from(jersey.shear), 0.02), "shear {shear}");
    assert!(
        close(bending, f64::from(jersey.bending) * 1e6, 0.1),
        "bending {bending} µN·m"
    );
}

#[test]
fn a_soft_fabric_is_measured_on_a_short_overhang() {
    // A jersey's bending length is 1.3 cm: 15 cm of it hangs as limp on
    // the 25 mm mesh, 4 cm tells it apart, barely (39 mm of drop against
    // 40 limp).
    let jersey = fabric_preset(Fabric::Jersey).params();
    let bend = |overhang_mm, drop_mm| FabricMeasurements {
        bend_weft: Some(Cantilever {
            overhang_mm,
            drop_mm,
        }),
        ..FabricMeasurements::default()
    };
    let err = fit(&bend(150.0, 147.0), jersey).unwrap_err();
    assert!(err.to_string().contains("less far"), "{err}");
    let drop = cantilever_drop(jersey, 40.0).unwrap();
    let bending = fit(&bend(40.0, drop), jersey)
        .unwrap()
        .bending_un_m
        .unwrap();
    assert!(close(bending, 4.0, 0.1), "{bending} µN·m");
}

#[test]
fn a_stiffer_fabric_drops_less_over_the_edge() {
    let cotton = fabric_preset(Fabric::Cotton).params();
    // About 2.5 bending lengths of cotton (2.9 cm).
    let soft = cantilever_drop(cotton, 75.0).unwrap();
    let stiff = cantilever_drop(
        FabricParams {
            bending: cotton.bending * 8.0,
            ..cotton
        },
        75.0,
    )
    .unwrap();
    assert!(stiff < 0.8 * soft, "{stiff} mm, against {soft} mm softer");
}

fn measure(s: &mut Session, measurements: Value) -> Result<(), String> {
    let step = json!({"type": "garment.measure_fabric", "measurements": measurements});
    s.run_step(&Step::from_value(step).unwrap())
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn garment(s: &Session) -> r3d_core::Garment {
    let p = s.project();
    p.garments()
        .get(&p.default_garment().unwrap())
        .unwrap()
        .clone()
}

#[test]
fn a_weighed_square_sets_the_weight_and_measurements_drape() {
    let mut s = Session::new(r3d_core::Project::new("t"));
    measure(
        &mut s,
        json!({"weighed": {"length_mm": 200, "width_mm": 250, "mass_g": 20}}),
    )
    .unwrap();
    let g = garment(&s);
    assert_eq!(g.cloth.fabric_details.weight_gsm, Some(400.0));
    let params = cloth_fabric(&g.cloth);
    assert!((params.density - 0.4).abs() < 1e-6);
    // Not measured: the preset's.
    let cotton = fabric_preset(Fabric::Cotton).params();
    assert_eq!(params.bending, cotton.bending);
    // No readings: back to the preset, the weight kept.
    measure(&mut s, json!({})).unwrap();
    let g = garment(&s);
    assert!(g.cloth.measured.is_none());
    assert_eq!(g.cloth.fabric_details.weight_gsm, Some(400.0));
}

#[test]
fn wrong_readings_are_refused() {
    let mut s = Session::new(r3d_core::Project::new("t"));
    let strip =
        |loads: Value| json!({"stretch_bias": {"width_mm": 50, "length_mm": 200, "loads": loads}});
    for (bad, code) in [
        (strip(json!([])), "must not be empty"),
        (
            strip(json!([{"mass_g": 100, "length_mm": 200}])),
            "must stretch",
        ),
        (strip(json!([{"mass_g": 100, "length_mm": 190}])), "between"),
        // As stiff as cotton's warp on the bias: no shear explains it.
        (
            strip(json!([{"mass_g": 1000, "length_mm": 200.5}])),
            "stretches less",
        ),
        (
            json!({"bend_warp": {"overhang_mm": 100, "drop_mm": 120}}),
            "between",
        ),
        (
            json!({"weighed": {"length_mm": 100, "width_mm": 100, "mass_g": 50}}),
            "outside",
        ),
    ] {
        let err = measure(&mut s, bad.clone()).unwrap_err();
        assert!(err.contains(code), "{bad}: {err}");
    }
    assert!(garment(&s).cloth.measured.is_none());
}

#[test]
fn a_bias_strip_stretches_in_the_solver_as_the_shear_fit_assumes() {
    use glam::{Vec2, Vec3};
    use r3d_sim::scene::{Particle, Triangle};
    use r3d_sim::{CpuSolver, SimScene, Solver};
    // A 2 × 20 cm strip cut at 45°, hung from its top under its own
    // weight. Its lower half, under the weight of up to 10 cm below,
    // stretches by ρ g s₀² / (2 k₄₅) (s₀ = 10 cm). A gauge on the lower
    // half, as an extensometer: the clamp keeps a width of the strip
    // from shearing. The shear stays under 5 %: beyond, the bias
    // stretches as √(1 + c), less than the linear law. At 10 mm spacing
    // the single sweep's residual stretch (docs/physics.md §4) is a few
    // per cent.
    let (w, l, nx, ny) = (0.02f32, 0.2f32, 3usize, 21usize);
    let fabric = FabricParams {
        density: 0.2,
        stretch_warp: 300.0,
        stretch_weft: 150.0,
        shear: 2.0,
        damping: 10.0,
        ..fabric_preset(Fabric::Jersey).params()
    };
    let bias = 4.0 / (1.0 / fabric.stretch_warp + 1.0 / fabric.stretch_weft + 1.0 / fabric.shear);
    let mut particles = Vec::new();
    for j in 0..ny {
        for i in 0..nx {
            let rest = Vec2::new(
                w * i as f32 / (nx - 1) as f32,
                -l * j as f32 / (ny - 1) as f32,
            );
            particles.push(Particle {
                position: Vec3::new(rest.x, 1.0 + rest.y, 0.0),
                rest,
                pinned: j == 0,
            });
        }
    }
    let mut triangles = Vec::new();
    for j in 0..ny - 1 {
        for i in 0..nx - 1 {
            let a = (j * nx + i) as u32;
            let (b, c, d) = (a + 1, a + nx as u32, a + nx as u32 + 1);
            for vertices in [[a, d, b], [a, c, d]] {
                triangles.push(Triangle {
                    vertices,
                    fabric: 0,
                    garment: 0,
                    warp: Vec2::new(1.0, 1.0).normalize(),
                });
            }
        }
    }
    let mut s = CpuSolver::new(SimScene {
        particles,
        triangles,
        fabrics: vec![fabric],
        ..SimScene::default()
    });
    for _ in 0..300 {
        s.step(1.0 / 60.0).unwrap();
    }
    let row = |j: usize| {
        s.positions()[j * nx..(j + 1) * nx]
            .iter()
            .map(|p| p.y)
            .sum::<f32>()
            / nx as f32
    };
    let gauge = l / 2.0;
    let stretched = f64::from(row(ny / 2) - row(ny - 1) - gauge);
    let want = f64::from(fabric.density * 9.81 * gauge * gauge / (2.0 * bias));
    assert!(
        close(stretched, want, 0.05),
        "{stretched} m, {want} m by the formula"
    );
}
