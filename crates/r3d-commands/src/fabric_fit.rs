//! A fabric's drape parameters fitted to the user's measurements (spec
//! 49): a weighed square, a thickness, strips stretched under loads, strips
//! bent over a table's edge, a board tilted until the fabric slides.
//!
//! Stretch and shear come from the membrane's own law (strain-based
//! constraints, docs/physics.md §3); bending is fitted by running the
//! cantilever test of F. T. Peirce ("The 'handle' of cloth as a
//! measurable quantity", J. Textile Inst. 21, 1930) in our solver, at the
//! drape's mesh size, so the coarse mesh's own stiffness is part of it.

use glam::{DVec2, Vec2, Vec3};
use r3d_core::{Cantilever, FabricFit, FabricMeasurements, StripTest, Weighed};
use r3d_geom::mesh::mesh_panel;
use r3d_sim::scene::{Particle, Triangle};
use r3d_sim::{CpuSolver, FabricParams, SimScene, Solver};

use crate::drape::DEFAULT_SPACING_MM;
use crate::error::{CommandError, Invalid};

/// Standard gravity (m/s²): a load's mass to its weight.
const G: f64 = 9.81;

/// What a fabric can be: weight (g/m²), stretch and shear (N/m), bending
/// (µN·m), friction, thickness (mm).
pub const WEIGHT_GSM: (f64, f64) = (10.0, 2000.0);
pub const STRETCH_N_M: (f64, f64) = (1.0, 200_000.0);
pub const SHEAR_N_M: (f64, f64) = (0.1, 10_000.0);
pub const BENDING_UN_M: (f64, f64) = (0.01, 100_000.0);
pub const THICKNESS_MM: (f64, f64) = (0.05, 20.0);
/// The board's angle where the fabric slides (°): friction 0.02–1.5.
pub const SLIDE_ANGLE_DEG: (f64, f64) = (1.0, 56.0);
/// A cantilever's overhang (mm).
pub const OVERHANG_MM: (f64, f64) = (20.0, 1000.0);

/// The cantilever strip's width (mm): two triangles across.
const STRIP_WIDTH_MM: f64 = 2.0 * DEFAULT_SPACING_MM;
/// Seconds the strip hangs before its tip is read.
const HANG_SECONDS: f32 = 4.0;
/// Velocity damping while it hangs (per second): it settles in a second
/// or so; the shape it rests in does not depend on it.
const HANG_DAMPING: f32 = 10.0;
/// Bisection steps on the bending's logarithm (7 decades to 0.03 %).
const BISECTIONS: usize = 16;

fn within(field: &'static str, v: f64, (min, max): (f64, f64)) -> Result<f64, CommandError> {
    if !v.is_finite() {
        return Err(CommandError::invalid(field, Invalid::NotFinite));
    }
    if (min..=max).contains(&v) {
        Ok(v)
    } else {
        Err(CommandError::invalid(field, Invalid::Range(min, max)))
    }
}

fn fitted(field: &'static str, v: f64, (min, max): (f64, f64)) -> Result<f64, CommandError> {
    if v.is_finite() && (min..=max).contains(&v) {
        Ok(v)
    } else {
        Err(CommandError::invalid(field, Invalid::Fitted(v, min, max)))
    }
}

fn positive(field: &'static str, v: f64) -> Result<f64, CommandError> {
    crate::error::positive(field, v)?;
    Ok(v)
}

/// The weight of a weighed rectangle (g/m²).
pub fn weight_gsm(w: &Weighed) -> Result<f64, CommandError> {
    let area_m2 = positive("measurements.weighed.length_mm", w.length_mm)?
        * positive("measurements.weighed.width_mm", w.width_mm)?
        / 1e6;
    let mass = positive("measurements.weighed.mass_g", w.mass_g)?;
    fitted("measurements.weighed", mass / area_m2, WEIGHT_GSM)
}

/// A strip's stiffness (N/m): the line through zero that best fits its
/// tension per width against its strain (least squares).
fn strip_stiffness(field: &'static str, s: &StripTest) -> Result<f64, CommandError> {
    let width_m = positive(field, s.width_mm)? / 1000.0;
    let rest = positive(field, s.length_mm)?;
    if s.loads.is_empty() {
        return Err(CommandError::invalid(field, Invalid::Empty));
    }
    let (mut fe, mut ee) = (0.0, 0.0);
    for load in &s.loads {
        let tension = positive(field, load.mass_g)? / 1000.0 * G / width_m;
        let strain = (within(field, load.length_mm, (rest, 10.0 * rest))? - rest) / rest;
        fe += tension * strain;
        ee += strain * strain;
    }
    if ee <= 0.0 {
        return Err(CommandError::invalid(field, Invalid::NotStretched));
    }
    fitted(field, fe / ee, STRETCH_N_M)
}

/// The shear stiffness (N/m) that makes a bias strip as stiff as
/// `bias`: pulled at 45°, our membrane stretches by
/// ¼ (1/k_u + 1/k_v + 1/k_s) per unit tension.
fn shear_from_bias(bias: f64, warp: f64, weft: f64) -> Result<f64, CommandError> {
    let field = "measurements.stretch_bias";
    let compliance = 4.0 / bias - 1.0 / warp - 1.0 / weft;
    if compliance <= 0.0 {
        return Err(CommandError::invalid(field, Invalid::BiasTooStiff));
    }
    fitted(field, 1.0 / compliance, SHEAR_N_M)
}

/// How far (mm) the tip of a strip of `fabric` hangs below the table
/// when it overhangs by `overhang_mm`, in the CPU solver at the drape's
/// mesh size.
pub fn cantilever_drop(fabric: FabricParams, overhang_mm: f64) -> Result<f64, CommandError> {
    let s = DEFAULT_SPACING_MM;
    // The outline sampled at the spacing (the mesher keeps its points):
    // two edges lie on the table, the rest overhangs from x = 0.
    let along = (overhang_mm / s).ceil().max(1.0) as usize;
    let across = (STRIP_WIDTH_MM / s).ceil().max(1.0) as usize;
    let mut xs = vec![-2.0 * s, -s];
    xs.extend((0..=along).map(|i| overhang_mm * i as f64 / along as f64));
    let ys: Vec<f64> = (0..=across)
        .map(|j| STRIP_WIDTH_MM * j as f64 / across as f64)
        .collect();
    let (last_x, last_y) = (overhang_mm, STRIP_WIDTH_MM);
    let mut outline: Vec<DVec2> = xs.iter().map(|&x| DVec2::new(x, 0.0)).collect();
    outline.extend(ys[1..].iter().map(|&y| DVec2::new(last_x, y)));
    outline.extend(xs.iter().rev().skip(1).map(|&x| DVec2::new(x, last_y)));
    outline.extend(
        ys[1..ys.len() - 1]
            .iter()
            .rev()
            .map(|&y| DVec2::new(xs[0], y)),
    );
    let mesh = mesh_panel(&outline, &[], &[], &[], s).map_err(|e| CommandError::Internal {
        detail: format!("cantilever strip: {e:?}"),
    })?;
    let particles = mesh
        .vertices
        .iter()
        .map(|v| {
            let rest = (*v / 1000.0).as_vec2();
            Particle {
                position: Vec3::new(rest.x, 1.0, rest.y),
                rest,
                pinned: v.x <= 1e-6,
            }
        })
        .collect();
    let triangles = mesh
        .triangles
        .iter()
        .map(|&vertices| Triangle {
            vertices,
            fabric: 0,
            garment: 0,
            warp: Vec2::X,
        })
        .collect();
    let mut solver = CpuSolver::new(SimScene {
        particles,
        triangles,
        fabrics: vec![FabricParams {
            damping: HANG_DAMPING,
            ..fabric
        }],
        ..SimScene::default()
    });
    for _ in 0..(HANG_SECONDS * 60.0) as usize {
        solver
            .step(1.0 / 60.0)
            .map_err(|e| CommandError::Internal {
                detail: format!("cantilever strip: {e}"),
            })?;
    }
    let tip: Vec<f32> = mesh
        .vertices
        .iter()
        .zip(solver.positions())
        .filter(|(v, _)| v.x >= overhang_mm - 1e-6)
        .map(|(_, p)| p.y)
        .collect();
    if tip.is_empty() {
        return Err(CommandError::Internal {
            detail: "cantilever strip has no tip".into(),
        });
    }
    let y = tip.iter().sum::<f32>() / tip.len() as f32;
    Ok(f64::from(1.0 - y) * 1000.0)
}

/// The bending rigidity (µN·m) that makes a strip of `fabric` drop as
/// `c` says: a bisection on its logarithm, the drop falling as it grows.
/// A long strip of a soft fabric hangs as a limp one on the mesh (its
/// bends are no finer than its edges): one that drops more than the
/// softest strip is refused, a shorter overhang tells it apart.
fn bending(field: &'static str, c: &Cantilever, fabric: FabricParams) -> Result<f64, CommandError> {
    let overhang = within(field, c.overhang_mm, OVERHANG_MM)?;
    if !(c.drop_mm.is_finite() && c.drop_mm > 0.0 && c.drop_mm < overhang) {
        return Err(CommandError::invalid(field, Invalid::Range(0.0, overhang)));
    }
    let drop = |un_m: f64| {
        cantilever_drop(
            FabricParams {
                bending: (un_m * 1e-6) as f32,
                ..fabric
            },
            overhang,
        )
    };
    let (mut lo, mut hi) = (BENDING_UN_M.0.log10(), BENDING_UN_M.1.log10());
    if drop(10f64.powf(lo))? < c.drop_mm {
        return Err(CommandError::invalid(field, Invalid::TooLimp));
    }
    if drop(10f64.powf(hi))? > c.drop_mm {
        return Err(CommandError::invalid(
            field,
            Invalid::Fitted(BENDING_UN_M.1, BENDING_UN_M.0, BENDING_UN_M.1),
        ));
    }
    for _ in 0..BISECTIONS {
        let mid = 0.5 * (lo + hi);
        if drop(10f64.powf(mid))? > c.drop_mm {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Ok(10f64.powf(0.5 * (lo + hi)))
}

/// Fits what `m` measures. `preset` gives what it does not (the
/// warp's and the weft's stretch for the shear), with the garment's
/// weight (g/m², the weighed one when there is one) as its density.
pub fn fit(m: &FabricMeasurements, preset: FabricParams) -> Result<FabricFit, CommandError> {
    let thickness_mm = m
        .thickness_mm
        .map(|t| within("measurements.thickness_mm", t, THICKNESS_MM))
        .transpose()?;
    let friction = m
        .slide_angle_deg
        .map(|a| {
            within("measurements.slide_angle_deg", a, SLIDE_ANGLE_DEG).map(|a| a.to_radians().tan())
        })
        .transpose()?;
    let warp = m
        .stretch_warp
        .as_ref()
        .map(|s| strip_stiffness("measurements.stretch_warp", s))
        .transpose()?;
    let weft = m
        .stretch_weft
        .as_ref()
        .map(|s| strip_stiffness("measurements.stretch_weft", s))
        .transpose()?;
    let shear = match &m.stretch_bias {
        Some(s) => Some(shear_from_bias(
            strip_stiffness("measurements.stretch_bias", s)?,
            warp.unwrap_or(f64::from(preset.stretch_warp)),
            weft.unwrap_or(f64::from(preset.stretch_weft)),
        )?),
        None => None,
    };
    // The strips bend as the cloth stretches: measured where it was.
    let membrane = apply(
        &FabricFit {
            stretch_warp_n_m: warp,
            stretch_weft_n_m: weft,
            shear_n_m: shear,
            ..FabricFit::default()
        },
        preset,
    );
    let warp_bend = m
        .bend_warp
        .as_ref()
        .map(|c| bending("measurements.bend_warp", c, membrane))
        .transpose()?;
    let weft_bend = m
        .bend_weft
        .as_ref()
        .map(|c| bending("measurements.bend_weft", c, membrane))
        .transpose()?;
    // One bending in the solver: Peirce's overall rigidity, the
    // geometric mean of the two directions.
    let bending_un_m = match (warp_bend, weft_bend) {
        (Some(a), Some(b)) => Some((a * b).sqrt()),
        (a, b) => a.or(b),
    };
    Ok(FabricFit {
        thickness_mm,
        stretch_warp_n_m: warp,
        stretch_weft_n_m: weft,
        shear_n_m: shear,
        bending_un_m,
        friction,
    })
}

/// `params` with what `fit` sets.
pub fn apply(fit: &FabricFit, params: FabricParams) -> FabricParams {
    let or = |v: Option<f64>, scale: f64, old: f32| v.map_or(old, |v| (v * scale) as f32);
    FabricParams {
        thickness: or(fit.thickness_mm, 1e-3, params.thickness),
        stretch_warp: or(fit.stretch_warp_n_m, 1.0, params.stretch_warp),
        stretch_weft: or(fit.stretch_weft_n_m, 1.0, params.stretch_weft),
        shear: or(fit.shear_n_m, 1.0, params.shear),
        bending: or(fit.bending_un_m, 1e-6, params.bending),
        friction: or(fit.friction, 1.0, params.friction),
        ..params
    }
}
