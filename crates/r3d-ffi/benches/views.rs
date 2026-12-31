//! How smooth the 3D view is while the cloth drapes (docs/physics.md §7,
//! spec 90): the solver alone, then with a 1080p view orbiting on the same
//! device, while the garment is sewn and after.
//!
//! `cargo bench -p r3d_ffi --bench views [-- outfit.r3d ...]`: the T-shirt,
//! the shirt and trousers, and copies of the projects given (the ball gown).

// Bench code; what it prints is its result.
#![allow(clippy::unwrap_used, clippy::panic, clippy::print_stdout)]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use r3d_commands::Workspace;
use r3d_commands::drape::{DEFAULT_SPACING_MM, Form, build};
use r3d_ffi::api::engine::{Engine, ViewKind};
use r3d_ffi::timing::{self, ViewTimes};
use r3d_render::Gpu;
use r3d_sim::Solver;
use r3d_sim::solver::SEWING_TIME;
use r3d_sim_gpu::{GpuContext, GpuSolver, StepTimes};

const FRAME: f32 = 1.0 / 60.0;
/// Simulated time measured (s): the sewing, then as long again and more.
const END: f32 = 2.6;
/// Left out after the sewing: the fabric still relaxes (s).
const SETTLED: f32 = 1.2;

const WOMEN_M: &str = r#"{"type":"avatar.set","preset":"Women M","body":{"masculinity":0,"height_cm":168,"bust_cm":90,"waist_cm":73,"hips_cm":98}}"#;

/// Which half of the drape a time belongs to: sewn (0) or after (1).
fn phase(time: f32) -> Option<usize> {
    if time < SEWING_TIME {
        Some(0)
    } else {
        (time >= SETTLED).then_some(1)
    }
}

const PHASES: [&str; 2] = ["sewing", "after"];

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

/// The value below which a share `q` of the values are.
fn quantile(values: impl Iterator<Item = f64>, q: f64) -> f64 {
    let mut v: Vec<f64> = values.collect();
    v.sort_by(f64::total_cmp);
    let at = (q * v.len().saturating_sub(1) as f64).round() as usize;
    v.get(at).copied().unwrap_or(f64::NAN)
}

fn both(values: impl Iterator<Item = f64> + Clone) -> String {
    format!(
        "{:6.1} {:6.1}",
        quantile(values.clone(), 0.5),
        quantile(values, 0.95)
    )
}

fn from_templates(dir: &Path, name: &str, templates: &[&str]) -> PathBuf {
    let path = dir.join(format!("{name}.r3d"));
    let engine = Engine::open(path.to_string_lossy().into()).unwrap();
    engine.run_long(WOMEN_M.into()).unwrap();
    for t in templates {
        engine
            .run_long(format!(r#"{{"type":"template.apply","template":"{t}"}}"#))
            .unwrap();
    }
    path
}

/// A copy of the project alone: nothing is written in the one given.
fn copied(dir: &Path, project: &Path) -> PathBuf {
    let path = dir.join(project.file_name().unwrap());
    copy(project, &path);
    path
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        if name == ".r3d-cache" || name == "versions" || name == "exports" {
            continue;
        }
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &to.join(name));
        } else {
            std::fs::copy(entry.path(), to.join(name)).unwrap();
        }
    }
}

fn solver_alone(path: &Path, gpu: &GpuContext) {
    let ws = Workspace::open(path).unwrap();
    let project = ws.session().project().as_shown();
    let form = Form::of_project(&project).unwrap();
    let scene = build(&project, form.as_ref(), DEFAULT_SPACING_MM)
        .unwrap()
        .scene;
    let mut solver = GpuSolver::new(gpu, scene).unwrap();
    println!("  {} particles", solver.positions().len());
    let mut frames: [Vec<(f64, StepTimes)>; 2] = Default::default();
    while solver.time() < END {
        let at = phase(solver.time());
        let start = Instant::now();
        solver.step(FRAME).unwrap();
        if let Some(p) = at {
            frames[p].push((ms(start.elapsed()), solver.times()));
        }
    }
    for (name, f) in PHASES.iter().zip(&frames) {
        println!(
            "  solver alone, {name:7} {:4} frames | total {} | before {} | gpu {} | after {}",
            f.len(),
            both(f.iter().map(|(t, _)| *t)),
            both(f.iter().map(|(_, s)| ms(s.before))),
            both(f.iter().map(|(_, s)| ms(s.gpu))),
            both(f.iter().map(|(_, s)| ms(s.after))),
        );
    }
}

fn view_line(name: &str, f: &[ViewTimes]) {
    println!(
        "  view, {name:12} {:5} frames | total {} | build {} | send {} | wait {}",
        f.len(),
        both(f.iter().map(ViewTimes::total_ms)),
        both(f.iter().map(|t| ms(t.build))),
        both(f.iter().map(|t| ms(t.send))),
        both(f.iter().map(|t| ms(t.wait))),
    );
}

/// Turn a little and draw, at most 60 times a second.
fn turned(engine: &Engine, view: u32) -> ViewTimes {
    let start = Instant::now();
    engine.drag(view, 4.0, 0.0).unwrap();
    let times = timing::render_view(engine, view).unwrap().unwrap();
    std::thread::sleep(Duration::from_secs_f32(FRAME).saturating_sub(start.elapsed()));
    times
}

fn with_view(path: &Path) {
    let engine = Engine::open(path.to_string_lossy().into()).unwrap();
    let view = engine
        .attach_view(ViewKind::Garment, None, 1920, 1080)
        .unwrap();
    engine.reset_simulation().unwrap();
    turned(&engine, view);
    let still: Vec<ViewTimes> = (0..60).map(|_| turned(&engine, view)).collect();
    view_line("paused", &still);

    engine.run_simulation(true).unwrap();
    let mut frames: [Vec<ViewTimes>; 2] = Default::default();
    // A solver frame is counted once, by its time.
    let mut steps: [Vec<f64>; 2] = Default::default();
    let mut last = 0.0;
    loop {
        let times = turned(&engine, view);
        let status = engine.simulation_status().unwrap();
        assert_eq!(status.backend, "gpu", "the drape left the GPU");
        assert!(status.blew_up.is_empty(), "the drape blew up");
        let time = status.time_s as f32;
        if time >= END {
            break;
        }
        if let Some(p) = phase(time) {
            frames[p].push(times);
            if status.time_s > last {
                steps[p].push(status.step_ms);
            }
        }
        last = status.time_s;
    }
    engine.run_simulation(false).unwrap();
    for ((name, f), s) in PHASES.iter().zip(&frames).zip(&steps) {
        view_line(name, f);
        println!("  solver beside it, {name:7} | {}", both(s.iter().copied()));
    }
}

fn main() {
    let tmp = tempfile::tempdir().unwrap();
    let mut outfits = vec![
        from_templates(tmp.path(), "T-shirt", &["t_shirt"]),
        from_templates(tmp.path(), "Shirt and trousers", &["trousers", "shirt"]),
    ];
    outfits.extend(
        std::env::args()
            .skip(1)
            .filter(|a| !a.starts_with("--"))
            .map(|p| copied(tmp.path(), Path::new(&p))),
    );
    let gpu = Gpu::headless().unwrap();
    let context = GpuContext::new(&gpu.device, &gpu.queue).unwrap();
    println!("Milliseconds: median, 95th percentile");
    for path in &outfits {
        println!("{}", path.file_stem().unwrap().to_string_lossy());
        solver_alone(path, &context);
        with_view(path);
    }
}
