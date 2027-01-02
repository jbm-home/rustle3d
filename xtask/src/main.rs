//! Developer tasks: `cargo xtask <task>`.
//!
//! - `gen-docs`: regenerate `docs/commands.md` from the command registry.
//! - `fetch-makehuman`: rebuild the avatar body pack from MakeHuman's CC0
//!   assets (network).
//! - `run [--release] [-- <flutter args>]`: launch the desktop app for this
//!   OS in debug (default) or release.
//! - `build [--release] [-- <flutter args>]`: build the CLI and the desktop
//!   app for this OS.
//! - `version [YY.M.D]`: set the version to a release date (today's by
//!   default) in `Cargo.toml` and `app/pubspec.yaml`.
//! - `make-help`: print the `Makefile`'s header and its targets (`make`).
//! - `corpus <patterns folder> [--count N] [--frames F] [--out DIR]`: drape
//!   a sample of GarmentCode patterns headless and report what goes wrong
//!   (spec 43).
//! - `online-library <folder> [--out DIR]`: build the online pattern
//!   catalogue from a folder of `.r3dp` files (spec 47).
//! - `web [--out DIR]`: build what the web pages load (spec 92).

mod corpus;
mod dev;
mod makehuman;
mod makehuman_face;
mod makehuman_head;
mod makehuman_look;
mod makehuman_shoes;
mod online;
mod version;
mod web;

use std::path::PathBuf;
use std::process::ExitCode;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn gen_docs() -> Result<(), String> {
    let path = root().join("docs/commands.md");
    let mut md = r3d_commands::docs::commands_markdown();
    md.push('\n');
    std::fs::write(&path, md).map_err(|e| format!("{}: {e}", path.display()))?;
    eprintln!("wrote {}", path.display());
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (task, rest) = match args.split_first() {
        Some((task, rest)) => (Some(task.as_str()), rest),
        None => (None, &[][..]),
    };
    let result = match task {
        Some("gen-docs") => gen_docs(),
        Some("fetch-makehuman") => makehuman::run(&root()),
        Some("run") => dev::run(&root(), dev::Task::Run, rest),
        Some("build") => dev::run(&root(), dev::Task::Build, rest),
        Some("make-help") => dev::make_help(&root()),
        Some("version") => version::run(&root(), rest),
        Some("corpus") => corpus::run_corpus(&root(), rest),
        Some("online-library") => online::run(&root(), rest),
        Some("web") => web::run(&root(), rest),
        _ => Err(
            "usage: cargo xtask <gen-docs|fetch-makehuman|run|build|version|make-help|corpus|online-library|web> [--release] [-- <flutter args>]"
                .to_owned(),
        ),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
