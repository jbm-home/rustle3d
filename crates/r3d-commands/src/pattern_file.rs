//! Pattern files (`.r3dp`, spec 41): a pattern of the user's library
//! packed to share it, with a manifest that says what it is, which
//! pattern shops read to fill a listing, and a picture of its pieces.
//!
//! A ZIP archive (PKWARE APPNOTE): `manifest.json` first, then
//! `preview/pieces.png`, then the library pattern's folder under
//! `pattern/`. The manifest is a stable contract of its own; `pattern/`
//! follows the app's project format.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use r3d_core::project_dir::{self, PROJECT_FILE};
use r3d_core::{ClothId, Fabric, GarmentId, Project};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::commands::SizeChart;
use crate::library::{self, PatternKind};
use crate::production::{self, MarkerSpec};
use crate::projects;
use crate::workspace::WorkspaceError;

/// The file's extension.
pub const EXTENSION: &str = "r3dp";
/// The manifest's `format`.
pub const FORMAT: &str = "rustle3d.pattern";
/// The manifest's version this app writes and reads.
pub const VERSION: u64 = 1;
const MANIFEST: &str = "manifest.json";
const PREVIEW: &str = "preview/pieces.png";
const PATTERN: &str = "pattern/";
/// The manifest's largest size (bytes).
const MAX_MANIFEST: u64 = 64 * 1024;
/// The picture's largest side (px).
const MAX_PREVIEW_PX: u32 = 2048;
/// Without a size range, the yardage's one entry.
const BASE: &str = "base";

/// What a pattern file holds, for the shops that list it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub format: String,
    pub version: u64,
    pub app_version: String,
    pub name: String,
    pub kind: PatternKind,
    /// The built-in pattern it was drafted from (`jeans`).
    pub template: Option<String>,
    /// An object without a body (spec 36).
    pub object: bool,
    /// Drafted again for each body: from a template, a Seamly2D or
    /// Valentina pattern, or formulas.
    pub to_measure: bool,
    pub fabric: Fabric,
    /// `#RRGGBB`.
    pub color: String,
    pub print: bool,
    /// The cloths it takes besides that one (spec 65).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contrasts: Vec<ManifestCloth>,
    /// The size chart of the range; `None` without a range.
    pub chart: Option<SizeChart>,
    /// The range's size names, smallest first; empty without a range.
    pub sizes: Vec<String>,
    /// The size it is drawn in; `None` without a range.
    pub base_size: Option<String>,
    /// Main fabric to buy for one garment; `None` when no piece is cut in
    /// it, or when they do not fit its width.
    pub yardage: Option<Yardage>,
    pub pieces: usize,
}

/// A contrast cloth of the pattern.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ManifestCloth {
    pub name: String,
    pub fabric: Fabric,
    /// `#RRGGBB`.
    pub color: String,
    pub print: bool,
    pub yardage: Option<Yardage>,
}

/// Metres of fabric to buy for one garment, by size.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Yardage {
    pub width_mm: f64,
    /// By size name (`"base"` without a range).
    pub by_size: BTreeMap<String, f64>,
}

impl Manifest {
    /// The manifest of the library pattern `project`, of kind `kind`.
    pub fn of(project: &Project, kind: PatternKind) -> Manifest {
        let garment = project.garments().values().next();
        let grading = project.grading();
        let sizes: Vec<String> = grading
            .map(|g| g.sizes.iter().map(|s| s.name.clone()).collect())
            .unwrap_or_default();
        Manifest {
            format: FORMAT.into(),
            version: VERSION,
            app_version: env!("CARGO_PKG_VERSION").into(),
            name: project.name().to_owned(),
            kind,
            template: garment.and_then(|g| g.template.as_ref().map(|t| t.name.clone())),
            object: project.object().is_some(),
            to_measure: garment.is_some_and(|g| g.template.is_some() || g.source.is_some())
                || project
                    .constraints()
                    .values()
                    .any(|c| c.formula().is_some()),
            fabric: garment.map(|g| g.cloth.fabric).unwrap_or_default(),
            color: format!("#{:06X}", garment.map_or(0, |g| g.cloth.rgb())),
            print: garment.is_some_and(|g| g.cloth.print.is_some()),
            contrasts: garment
                .into_iter()
                .flat_map(|g| &g.contrasts)
                .map(|(id, c)| ManifestCloth {
                    name: c.name.clone(),
                    fabric: c.cloth.fabric,
                    color: format!("#{:06X}", c.cloth.rgb()),
                    print: c.cloth.print.is_some(),
                    yardage: yardage(project, &sizes, Some(*id)),
                })
                .collect(),
            chart: grading
                .and(project.avatar())
                .map(|a| SizeChart::of(&a.body)),
            base_size: grading.and_then(|g| g.sizes.get(g.base).map(|s| s.name.clone())),
            yardage: yardage(project, &sizes, None),
            sizes,
            pieces: project.panels().len(),
        }
    }
}

/// Each size's marker of a cloth (spec 23), or the pattern as drawn without a range.
fn yardage(project: &Project, sizes: &[String], cloth: Option<ClothId>) -> Option<Yardage> {
    let runs: Vec<(String, Option<Vec<String>>)> = if sizes.is_empty() {
        vec![(BASE.into(), None)]
    } else {
        sizes
            .iter()
            .map(|s| (s.clone(), Some(vec![s.clone()])))
            .collect()
    };
    let mut width_mm = 0.0;
    let mut by_size = BTreeMap::new();
    for (name, sizes) in runs {
        let spec = MarkerSpec {
            cloth,
            sizes,
            ..MarkerSpec::default()
        };
        let marker = production::compute(project, &spec).ok()?;
        width_mm = marker.width_mm;
        by_size.insert(name, marker.yardage_m);
    }
    Some(Yardage { width_mm, by_size })
}

fn invalid(detail: impl Into<String>) -> WorkspaceError {
    WorkspaceError::NotAPatternFile {
        detail: detail.into(),
    }
}

/// Write the library pattern in the folder `dir`, of kind `kind`, as the
/// pattern file `out`.
pub fn write(dir: &Path, kind: PatternKind, out: &Path) -> Result<(), WorkspaceError> {
    let project = project_dir::load(dir)?.project;
    let manifest = Manifest::of(&project, kind);
    let preview = r3d_io::preview::pieces_png(&project)?;
    let json = serde_json::to_vec_pretty(&manifest).map_err(|e| WorkspaceError::Write {
        path: out.display().to_string(),
        detail: e.to_string(),
    })?;

    let write_err = |e: &dyn std::fmt::Display| WorkspaceError::Write {
        path: out.display().to_string(),
        detail: e.to_string(),
    };
    // Listed before the file is created, in case it is written inside.
    let folder = projects::Folder::list(dir)?;
    let mut zip = ZipWriter::new(File::create(out).map_err(|e| write_err(&e))?);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    zip.start_file(MANIFEST, options)
        .map_err(|e| write_err(&e))?;
    zip.write_all(&json).map_err(|e| write_err(&e))?;
    // Already compressed.
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    zip.start_file(PREVIEW, stored).map_err(|e| write_err(&e))?;
    zip.write_all(&preview).map_err(|e| write_err(&e))?;
    folder.add_to(&mut zip, PATTERN.trim_end_matches('/'), out)?;
    zip.finish().map_err(|e| write_err(&e))?;
    Ok(())
}

/// Write `garment` of `project` (whose folder is `project_dir`) as the
/// pattern file `out`, named `name`, of kind `kind`: what saving it to the
/// library and exporting it from there writes, without the library.
pub fn write_garment(
    project_dir: &Path,
    project: &Project,
    garment: GarmentId,
    name: &str,
    kind: PatternKind,
    out: &Path,
) -> Result<(), WorkspaceError> {
    static MADE: AtomicU64 = AtomicU64::new(0);
    let tmp = std::env::temp_dir().join(format!(
        "r3d-pattern-{}-{}",
        std::process::id(),
        MADE.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&tmp);
    let written = library::write_pattern(&tmp, project_dir, project, garment, name, kind)
        .and_then(|()| write(&tmp, kind, out));
    let _ = std::fs::remove_dir_all(&tmp);
    written
}

/// Check the pattern file `archive` and unpack its pattern into a new
/// folder of `parent`, named after it; returns that folder. Nothing is
/// left behind when it is refused.
pub fn unpack(archive: &Path, parent: &Path) -> Result<PathBuf, WorkspaceError> {
    let (mut zip, manifest) = open(archive)?;
    let name = manifest
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("Pattern")
        .to_owned();
    projects::unpack_at(&mut zip, PATTERN, parent, &name)
}

/// The manifest and the pieces picture of the pattern file `archive`,
/// once checked as [`unpack`] checks it.
pub fn summary(archive: &Path) -> Result<(Manifest, Vec<u8>), WorkspaceError> {
    let (mut zip, manifest) = open(archive)?;
    let manifest: Manifest =
        serde_json::from_value(manifest).map_err(|e| invalid(format!("{MANIFEST}: {e}")))?;
    let mut picture = Vec::new();
    zip.by_name(PREVIEW)
        .map_err(|_| invalid(format!("no {PREVIEW}")))?
        .read_to_end(&mut picture)
        .map_err(|e| invalid(e.to_string()))?;
    Ok((manifest, picture))
}

/// The pattern file `archive`, checked, and its manifest.
fn open(archive: &Path) -> Result<(ZipArchive<File>, Value), WorkspaceError> {
    let is_ours = archive
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION));
    if !is_ours {
        return Err(invalid(format!("not a .{EXTENSION} file")));
    }
    let file = File::open(archive).map_err(|e| WorkspaceError::Read {
        path: archive.display().to_string(),
        detail: e.to_string(),
    })?;
    let mut zip = ZipArchive::new(file).map_err(|e| invalid(e.to_string()))?;
    if zip.len() > projects::MAX_ENTRIES {
        return Err(WorkspaceError::ArchiveTooLarge {
            limit_mb: projects::MAX_UNPACKED_BYTES >> 20,
        });
    }
    let names = zip
        .file_names()
        .map(|n| n.map(|n| n.into_owned()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| invalid(e.to_string()))?;
    if let Some(other) = names
        .iter()
        .find(|n| !matches!(n.as_str(), MANIFEST | PREVIEW | "preview/") && !n.starts_with(PATTERN))
    {
        return Err(invalid(format!("unexpected entry `{other}`")));
    }
    if !names
        .iter()
        .any(|n| *n == format!("{PATTERN}{PROJECT_FILE}"))
    {
        return Err(invalid(format!("no {PATTERN}{PROJECT_FILE}")));
    }

    let manifest = read_manifest(&mut zip)?;
    if names.iter().any(|n| n == PREVIEW) {
        check_preview(&mut zip)?;
    }
    Ok((zip, manifest))
}

/// The manifest, as JSON, once its `format` and `version` are known.
fn read_manifest(zip: &mut ZipArchive<File>) -> Result<Value, WorkspaceError> {
    let mut entry = zip
        .by_name(MANIFEST)
        .map_err(|_| invalid(format!("no {MANIFEST}")))?;
    let mut bytes = Vec::new();
    (&mut entry)
        .take(MAX_MANIFEST + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| invalid(e.to_string()))?;
    if bytes.len() as u64 > MAX_MANIFEST {
        return Err(invalid(format!(
            "{MANIFEST} over {} KB",
            MAX_MANIFEST / 1024
        )));
    }
    let manifest: Value =
        serde_json::from_slice(&bytes).map_err(|e| invalid(format!("{MANIFEST}: {e}")))?;
    if manifest.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(invalid(format!("{MANIFEST} is not a {FORMAT}")));
    }
    match manifest.get("version").and_then(Value::as_u64) {
        Some(VERSION) => Ok(manifest),
        Some(v) if v > VERSION => Err(WorkspaceError::PatternFileNewer { version: v }),
        _ => Err(invalid(format!("{MANIFEST} has no known version"))),
    }
}

/// The picture is a PNG of at most [`MAX_PREVIEW_PX`] a side.
fn check_preview(zip: &mut ZipArchive<File>) -> Result<(), WorkspaceError> {
    let entry = zip.by_name(PREVIEW).map_err(|e| invalid(e.to_string()))?;
    match r3d_io::preview::png_size(entry) {
        Some((w, h)) if w <= MAX_PREVIEW_PX && h <= MAX_PREVIEW_PX => Ok(()),
        Some(_) => Err(invalid(format!(
            "{PREVIEW} over {MAX_PREVIEW_PX} × {MAX_PREVIEW_PX}"
        ))),
        None => Err(invalid(format!("{PREVIEW} is not a PNG"))),
    }
}
