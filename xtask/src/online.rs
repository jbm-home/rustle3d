//! `cargo xtask online-library <folder> [--out <folder>]`: build the online
//! pattern catalogue (docs/specs/47) from a folder of pattern files
//! (`.r3dp`), ready to upload under `library/v1/` on the site.

use std::path::{Path, PathBuf};

pub fn run(root: &Path, args: &[String]) -> Result<(), String> {
    let mut from: Option<PathBuf> = None;
    let mut out = root.join("target/online-library");
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--out" => {
                out = it.next().map(PathBuf::from).ok_or("--out needs a folder")?;
            }
            _ if from.is_none() => from = Some(PathBuf::from(a)),
            _ => return Err(format!("unexpected argument `{a}`")),
        }
    }
    let from =
        from.ok_or("usage: cargo xtask online-library <folder of .r3dp> [--out <folder>]")?;
    let mut files: Vec<PathBuf> = std::fs::read_dir(&from)
        .map_err(|e| format!("{}: {e}", from.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("r3dp"))
        })
        .collect();
    files.sort();
    if files.is_empty() {
        return Err(format!("no .r3dp file in {}", from.display()));
    }
    let index = r3d_commands::online::build(&files, &out).map_err(|e| e.to_string())?;
    for p in &index.patterns {
        eprintln!(
            "{}  {}",
            p["id"].as_str().unwrap_or("?"),
            p["manifest"]["name"].as_str().unwrap_or("?")
        );
    }
    eprintln!(
        "wrote {} pattern(s) to {}: upload its files under library/v1/",
        index.patterns.len(),
        out.display()
    );
    Ok(())
}
