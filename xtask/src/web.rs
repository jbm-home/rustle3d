//! `cargo xtask web [--out <folder>]`: build what the web pages load
//! (docs/specs/92) into `target/web`, for the site's repository to take.
//! Needs the `wasm32-unknown-unknown` target, the `wasm-bindgen` program
//! in the version of `Cargo.toml`, and, to make the files smaller,
//! `wasm-opt` (Binaryen).

use std::path::{Path, PathBuf};
use std::process::Command;

const TARGET: &str = "wasm32-unknown-unknown";

pub fn run(root: &Path, args: &[String]) -> Result<(), String> {
    let out = match args {
        [] => root.join("target/web"),
        [flag, folder] if flag == "--out" => PathBuf::from(folder),
        _ => return Err("usage: cargo xtask web [--out <folder>]".into()),
    };
    call(
        Command::new("cargo")
            .current_dir(root)
            .args(["build", "--profile", "web", "--target", TARGET])
            .args(["-p", "r3d-listing"]),
        "cargo",
    )?;
    let listing = out.join("listing");
    call(
        Command::new("wasm-bindgen")
            .args(["--target", "web", "--out-name", "listing", "--out-dir"])
            .arg(&listing)
            .arg(
                root.join("target")
                    .join(TARGET)
                    .join("web/r3d_listing.wasm"),
            ),
        "wasm-bindgen (cargo install wasm-bindgen-cli)",
    )?;
    let wasm = listing.join("listing_bg.wasm");
    // What every current browser runs, and no more.
    let features = [
        "bulk-memory",
        "multivalue",
        "mutable-globals",
        "nontrapping-float-to-int",
        "reference-types",
        "sign-ext",
    ]
    .map(|f| format!("--enable-{f}"));
    call(
        Command::new("wasm-opt")
            .arg("-Os")
            .args(features)
            .arg(&wasm)
            .arg("-o")
            .arg(&wasm),
        "wasm-opt (Binaryen)",
    )?;
    let bytes = std::fs::metadata(&wasm).map_or(0, |m| m.len());
    eprintln!("wrote {} ({} KB)", listing.display(), bytes / 1024);
    Ok(())
}

fn call(command: &mut Command, name: &str) -> Result<(), String> {
    match command.status() {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("{name}: {s}")),
        Err(e) => Err(format!("{name}: {e}")),
    }
}
