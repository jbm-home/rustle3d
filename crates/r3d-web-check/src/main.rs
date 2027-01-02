//! What a web page asks of the core, run by `scripts/web-check.sh` in Node
//! as WebAssembly (spec 91): code that compiles for the web can still stop
//! there, at a clock or a file. A panic ends the program, a wrong result
//! gives the number of the stage that failed.

use std::process::ExitCode;

use r3d_avatar::model::BodyModel;
use r3d_commands::drape::{Form, prepare};
use r3d_commands::{Session, Step};
use r3d_core::Project;
use r3d_io::pdf::{Paper, print_drawing, to_pdf};
use r3d_sim::{CpuSolver, Solver};
use serde_json::json;

/// The stages, in order.
#[derive(Debug, Clone, Copy)]
enum Stage {
    Body = 1,
    Template,
    Pdf,
    Drape,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(stage) => ExitCode::from(stage as u8),
    }
}

/// A T-shirt drafted for a body, printed and draped for a few frames.
fn run() -> Result<(), Stage> {
    body()?;
    let mut session = Session::new(Project::new("T-shirt"));
    for step in [
        json!({ "type": "avatar.set", "preset": "Women M", "body": { "masculinity": 0,
            "height_cm": 168, "bust_cm": 90, "waist_cm": 73, "hips_cm": 98 } }),
        json!({ "type": "template.apply", "template": "t_shirt" }),
    ] {
        let step = Step::from_value(step).map_err(|_| Stage::Template)?;
        session.run_step(&step).map_err(|_| Stage::Template)?;
    }
    let project = session.project();

    let pdf = to_pdf(&print_drawing(project, None, Paper::A4), Paper::A4);
    if !pdf.is_ok_and(|bytes| bytes.starts_with(b"%PDF")) {
        return Err(Stage::Pdf);
    }

    let form = Form::of_project(project).map_err(|_| Stage::Drape)?;
    let drape = prepare(project, form.as_ref()).map_err(|_| Stage::Drape)?;
    let mut solver = CpuSolver::new(drape.scene);
    for _ in 0..3 {
        solver.step(1.0 / 60.0).map_err(|_| Stage::Drape)?;
    }
    let cloth = solver.positions();
    if cloth.is_empty() || !cloth.iter().all(|p| p.is_finite()) {
        return Err(Stage::Drape);
    }
    Ok(())
}

/// The built-in body; on the web it arrives after a first use of it, which
/// must not be kept as a failure.
fn body() -> Result<(), Stage> {
    #[cfg(target_arch = "wasm32")]
    {
        if BodyModel::shared().is_ok() {
            return Err(Stage::Body);
        }
        let pack = include_bytes!("../../../assets/avatars/makehuman-body.r3dbody");
        r3d_avatar::files::give(r3d_avatar::model::BUILTIN_PACK, pack.to_vec());
    }
    BodyModel::shared().map(drop).map_err(|_| Stage::Body)
}
