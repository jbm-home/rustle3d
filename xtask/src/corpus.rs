//! `cargo xtask corpus`: drape a sample of GarmentCode patterns headless
//! and report what goes wrong (ROADMAP M51, spec 43).
//!
//! Each pattern is imported (`import.pattern`, placed and sewn) on a body
//! with the measurements of the patterns' own (GarmentCodeData's mean
//! body: 172 cm, bust 99.8, waist 84.3, hips 103.5), draped
//! deterministically, then read by `drape.diagnose`. The projects stay
//! under the output folder, to be opened in the app or replayed.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use r3d_commands::step::Step;
use r3d_commands::workspace::Workspace;
use serde_json::{Value, json};

const USAGE: &str =
    "usage: cargo xtask corpus <patterns folder> [--count N] [--frames F] [--out DIR]";

/// A seam open wider than this after the drape is a failure (mm).
const OPEN_SEAM_MM: f64 = 10.0;
/// A garment whose top ends this far below where it started slid down
/// the body (m). It starts sewn: after the first frame if its seams are
/// closed then, else at the end of the sewing phase if they are closed
/// then, else (still open) after the first frame. Unsewn pieces lie
/// flat, their top a few centimetres higher than the sewn garment's.
const SLID_M: f64 = 0.1;
/// The frames of the sewing phase (`r3d_sim::solver::SEWING_TIME`, 0.6 s
/// at 60 frames a second).
const SEWN_FRAMES: u32 = 36;
/// A garment whose top rose this far above where it started was thrown
/// up by the solver (m).
const BLEW_UP_M: f64 = 0.3;
/// Share of the particles deeper than 2 mm in the body that counts as
/// passing through it.
const INSIDE_SHARE: f64 = 0.01;

struct Options {
    patterns: PathBuf,
    count: usize,
    frames: u32,
    out: PathBuf,
}

fn options(root: &Path, args: &[String]) -> Result<Options, String> {
    let mut patterns = None;
    let mut count = 100;
    let mut frames = 240;
    let mut out = root.join("target/corpus");
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = || it.next().ok_or_else(|| USAGE.to_owned());
        match a.as_str() {
            "--count" => count = value()?.parse().map_err(|_| USAGE.to_owned())?,
            "--frames" => frames = value()?.parse().map_err(|_| USAGE.to_owned())?,
            "--out" => out = PathBuf::from(value()?),
            other if patterns.is_none() && !other.starts_with("--") => {
                patterns = Some(PathBuf::from(other));
            }
            _ => return Err(USAGE.to_owned()),
        }
    }
    Ok(Options {
        patterns: patterns.ok_or_else(|| USAGE.to_owned())?,
        count: count.max(1),
        frames: frames.clamp(1, 3600),
        out,
    })
}

/// Every pattern specification under `dir`, sorted.
fn specifications(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = fs::read_dir(&d) else {
            continue;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.contains("_specification") && n.ends_with(".json"))
            {
                found.push(p);
            }
        }
    }
    found.sort();
    found
}

/// `count` of them, evenly spread over the sorted list.
fn sample(all: &[PathBuf], count: usize) -> Vec<PathBuf> {
    if all.len() <= count {
        return all.to_vec();
    }
    (0..count)
        .filter_map(|i| all.get(i * all.len() / count).cloned())
        .collect()
}

fn run(ws: &mut Workspace, step: Value) -> Result<Value, String> {
    let step = Step::from_value(step).map_err(|e| e.to_string())?;
    ws.run_step(&step).map_err(|e| e.to_string())
}

/// Drape one pattern; its row of the report.
fn drape(spec: &Path, dir: &Path, frames: u32) -> Result<Value, String> {
    if dir.exists() {
        fs::remove_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let name = dir
        .file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or("pattern")
        .to_owned();
    let mut ws = Workspace::create(dir, &name).map_err(|e| e.to_string())?;
    run(
        &mut ws,
        json!({"type": "avatar.set", "body": {
            "masculinity": 0.5, "height_cm": 172.0,
            "bust_cm": 99.8, "waist_cm": 84.3, "hips_cm": 103.5
        }}),
    )?;
    let path = ws.adopt_pattern(spec).map_err(|e| e.to_string())?.pattern;
    let imported = run(&mut ws, json!({"type": "import.pattern", "path": path}))?;
    ws.save().map_err(|e| e.to_string())?;
    let num = |v: &Value, path: &[&str]| -> f64 {
        path.iter()
            .try_fold(v, |v, k| v.get(*k))
            .and_then(Value::as_f64)
            .unwrap_or(f64::NAN)
    };
    let closed = |v: &Value| num(v, &["max_seam_gap_mm"]) <= OPEN_SEAM_MM;
    let first = run(&mut ws, json!({"type": "simulate", "frames": 1}))?;
    let start = if closed(&first) {
        first
    } else {
        let sewn = run(&mut ws, json!({"type": "simulate", "frames": SEWN_FRAMES}))?;
        if closed(&sewn) { sewn } else { first }
    };
    let clock = Instant::now();
    let draped = run(&mut ws, json!({"type": "simulate", "frames": frames}))?;
    let seconds = clock.elapsed().as_secs_f64();
    let report = run(&mut ws, json!({"type": "drape.diagnose", "limit": 1}))?;

    let particles = num(&draped, &["particles"]);
    let non_finite = num(&report, &["counts", "non_finite"]);
    let inside = num(&report, &["counts", "inside_body"]);
    let gap = num(&draped, &["max_seam_gap_mm"]);
    let slid = num(&start, &["top_m"]) - num(&draped, &["top_m"]);
    let strain = report
        .pointer("/worst/strained/0/strain_pct")
        .and_then(Value::as_f64);
    let settled = draped.get("settled").and_then(Value::as_bool) == Some(true);
    let mut problems = Vec::new();
    if non_finite > 0.0 {
        problems.push("not_a_number");
    }
    if gap > OPEN_SEAM_MM {
        problems.push("open_seam");
    }
    if inside > INSIDE_SHARE * particles {
        problems.push("inside_body");
    }
    if slid > SLID_M {
        problems.push("slid");
    }
    if -slid > BLEW_UP_M {
        problems.push("blew_up");
    }
    if !settled {
        problems.push("not_settled");
    }
    Ok(json!({
        "panels": imported.get("panels").and_then(Value::as_array).map_or(0, Vec::len),
        "seams": imported.get("seams"),
        "ignored": imported.get("ignored"),
        "particles": particles,
        "seconds": (seconds * 10.0).round() / 10.0,
        "max_seam_gap_mm": gap,
        "slid_m": (slid * 1000.0).round() / 1000.0,
        "inside_body": inside,
        "non_finite": non_finite,
        // Edges of the cloth through a triangle of their own garment.
        "crossings": num(&draped, &["crossings"]),
        "max_strain_pct": strain,
        // The widest seam: its pieces and gap.
        "widest_seam": report.pointer("/seams/0"),
        "settled": settled,
        "problems": problems,
    }))
}

/// The crossings over the rows: their total, how many garments have
/// any, the median and the most.
fn crossing_summary(all: &[f64]) -> Value {
    let mut sorted = all.to_vec();
    sorted.sort_by(f64::total_cmp);
    json!({
        "total": sorted.iter().sum::<f64>(),
        "garments_with": sorted.iter().filter(|c| **c > 0.0).count(),
        "median": sorted.get(sorted.len() / 2),
        "most": sorted.last(),
    })
}

pub fn run_corpus(root: &Path, args: &[String]) -> Result<(), String> {
    let o = options(root, args)?;
    let all = specifications(&o.patterns);
    if all.is_empty() {
        return Err(format!(
            "no *_specification*.json under {}",
            o.patterns.display()
        ));
    }
    let chosen = sample(&all, o.count);
    let projects = o.out.join("projects");
    fs::create_dir_all(&projects).map_err(|e| format!("{}: {e}", projects.display()))?;
    let path = o.out.join("report.json");
    let mut rows = Vec::new();
    let mut tally: std::collections::BTreeMap<String, usize> = Default::default();
    let mut crossings = Vec::new();
    for (i, spec) in chosen.iter().enumerate() {
        let stem = spec
            .file_stem()
            .and_then(|n| n.to_str())
            .unwrap_or("pattern");
        let name = stem.split("_specification").next().unwrap_or(stem);
        let dir = projects.join(format!("{name}.r3d"));
        let mut row = match drape(spec, &dir, o.frames) {
            Ok(row) => row,
            Err(e) => json!({"problems": ["error"], "error": e}),
        };
        let problems: Vec<String> = row
            .get("problems")
            .and_then(Value::as_array)
            .map(|p| {
                p.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        if problems.is_empty() {
            *tally.entry("ok".into()).or_default() += 1;
        }
        for p in &problems {
            *tally.entry(p.clone()).or_default() += 1;
        }
        eprintln!(
            "[{}/{}] {name}: {}",
            i + 1,
            chosen.len(),
            if problems.is_empty() {
                "ok".to_owned()
            } else {
                problems.join(", ")
            }
        );
        if let Some(c) = row.get("crossings").and_then(Value::as_f64) {
            crossings.push(c);
        }
        if let Some(obj) = row.as_object_mut() {
            obj.insert("pattern".into(), json!(name));
            obj.insert("file".into(), json!(spec.display().to_string()));
        }
        rows.push(row);
        // Written after each pattern: a long run stopped keeps its rows.
        let report = json!({
            "patterns": rows.len(),
            "of": all.len(),
            "frames": o.frames,
            "tally": tally,
            "crossings": crossing_summary(&crossings),
            "rows": rows,
        });
        let text = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
        fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    eprintln!("{tally:?}\nwrote {}", path.display());
    Ok(())
}
