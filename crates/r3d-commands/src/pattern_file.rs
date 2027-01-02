//! Pattern files (`.r3dp`, spec 41): a pattern of the user's library
//! packed to share it, with a manifest that says what it is, which
//! pattern shops read to fill a listing, and a picture of its pieces.
//!
//! A ZIP archive (PKWARE APPNOTE): `manifest.json` first, then
//! `preview/pieces.png` and, when the garment is draped,
//! `preview/garment.glb` ([`crate::viewing`]), then the library pattern's
//! folder under `pattern/`. The manifest is a stable contract of its own; `pattern/`
//! follows the app's project format.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};

use r3d_core::project_dir::{self, PROJECT_FILE};
use r3d_core::{ClothId, Fabric, GarmentId, Project};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::blender::WorkFolder;
use crate::commands::SizeChart;
use crate::error::{CommandError, Invalid};
use crate::library::{self, PatternKind};
use crate::production::{self, MarkerSpec};
use crate::projects;
use crate::workspace::WorkspaceError;

/// The file's extension.
pub const EXTENSION: &str = "r3dp";
/// The manifest's `format`.
pub const FORMAT: &str = "rustle3d.pattern";
/// The manifest's version this app writes; it reads those before too (1:
/// without the 3D view).
pub const VERSION: u64 = 2;
const MANIFEST: &str = "manifest.json";
const PREVIEW: &str = "preview/pieces.png";
const VIEW: &str = "preview/garment.glb";
const PATTERN: &str = "pattern/";
/// The manifest's largest size (bytes).
const MAX_MANIFEST: u64 = 64 * 1024;
/// The pictures' largest side (px): the pieces', and those in the 3D view.
const MAX_PICTURE_PX: u32 = 2048;
/// The pieces picture's largest size (bytes).
const MAX_PREVIEW: u64 = 8 << 20;
/// The 3D view's largest size (bytes).
const MAX_VIEW: u64 = 32 << 20;
/// The pattern's largest size (bytes), its images and avatar apart.
const MAX_PROJECT: u64 = 16 << 20;
/// What the pattern's folder unpacks to at most (bytes).
const MAX_PATTERN: u64 = 256 << 20;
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
/// pattern file `out`, with its 3D view if given
/// ([`crate::viewing::view`]).
pub fn write(
    dir: &Path,
    kind: PatternKind,
    view: Option<&[u8]>,
    out: &Path,
) -> Result<(), WorkspaceError> {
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
    if let Some(view) = view {
        zip.start_file(VIEW, options).map_err(|e| write_err(&e))?;
        zip.write_all(view).map_err(|e| write_err(&e))?;
    }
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
    view: Option<&[u8]>,
    out: &Path,
) -> Result<(), WorkspaceError> {
    let tmp = WorkFolder::new().map_err(|e| WorkspaceError::Write {
        path: out.display().to_string(),
        detail: e.to_string(),
    })?;
    library::write_pattern(tmp.path(), project_dir, project, garment, name, kind)?;
    write(tmp.path(), kind, view, out)
}

/// Check the pattern file `archive` and unpack its pattern into a new
/// folder of `parent`, named after it; returns that folder. Nothing is
/// left behind when it is refused.
pub fn unpack(archive: &Path, parent: &Path) -> Result<PathBuf, WorkspaceError> {
    let mut checked = Checked::open(named(archive)?)?;
    let name = checked.contents.project.name().to_owned();
    projects::unpack_at(&mut checked.zip, PATTERN, MAX_PATTERN, parent, &name)
}

/// What a pattern file holds, for who lists it.
#[derive(Clone, Debug)]
pub struct Listed {
    /// Made again from the pattern: a file can say anything of itself.
    pub manifest: Manifest,
    /// The pieces picture (PNG).
    pub picture: Vec<u8>,
    /// The garment to turn around (GLB), if it was draped.
    pub view: Option<Vec<u8>>,
    pub project: Project,
}

/// The pattern file `file`, read without a folder and refused for what
/// [`library::Library::import`] would refuse it for.
pub fn read(file: impl Read + Seek) -> Result<Listed, WorkspaceError> {
    let Contents {
        head,
        picture,
        view,
        project,
    } = Checked::open(file)?.contents;
    Ok(Listed {
        manifest: Manifest {
            version: head.version,
            app_version: head.app_version,
            ..Manifest::of(&project, head.kind)
        },
        picture,
        view,
        project,
    })
}

/// [`read`] from the file `archive`.
pub fn read_file(archive: &Path) -> Result<Listed, WorkspaceError> {
    read(named(archive)?)
}

/// The file `archive`, if its name says it is a pattern file.
fn named(archive: &Path) -> Result<File, WorkspaceError> {
    let is_ours = archive
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION));
    if !is_ours {
        return Err(invalid(format!("not a .{EXTENSION} file")));
    }
    File::open(archive).map_err(|e| WorkspaceError::Read {
        path: archive.display().to_string(),
        detail: e.to_string(),
    })
}

/// What the manifest alone knows; the rest is the pattern's.
#[derive(Deserialize)]
struct Head {
    version: u64,
    app_version: String,
    kind: PatternKind,
}

/// A pattern file's entries, each checked.
struct Contents {
    head: Head,
    picture: Vec<u8>,
    view: Option<Vec<u8>>,
    project: Project,
}

/// A pattern file that can be listed and imported: both start here, so
/// that what is sold is what opens.
struct Checked<R> {
    zip: ZipArchive<R>,
    contents: Contents,
}

impl<R: Read + Seek> Checked<R> {
    fn open(file: R) -> Result<Self, WorkspaceError> {
        let mut zip = ZipArchive::new(file).map_err(|e| invalid(e.to_string()))?;
        if zip.len() > projects::MAX_ENTRIES {
            return Err(WorkspaceError::ArchiveTooLarge {
                limit_mb: MAX_PATTERN >> 20,
            });
        }
        check_names(&mut zip)?;
        let head = head(&entry(&mut zip, MANIFEST, MAX_MANIFEST)?)?;
        let picture = entry(&mut zip, PREVIEW, MAX_PREVIEW)?;
        check_picture(PREVIEW, &picture)?;
        let view = if zip.index_for_name(VIEW).is_some() {
            let view = entry(&mut zip, VIEW, MAX_VIEW)?;
            check_view(&view)?;
            Some(view)
        } else {
            None
        };
        projects::check(&mut zip, PATTERN, MAX_PATTERN)?;
        let project = entry(&mut zip, &format!("{PATTERN}{PROJECT_FILE}"), MAX_PROJECT)?;
        let project = String::from_utf8(project).map_err(|e| invalid(e.to_string()))?;
        let project = r3d_core::file::from_json(&project)?.project;
        if project.panels().is_empty() {
            return Err(CommandError::invalid("archive", Invalid::Empty).into());
        }
        Ok(Self {
            zip,
            contents: Contents {
                head,
                picture,
                view,
                project,
            },
        })
    }
}

/// The entries are those of a pattern file, and each is one file of its
/// own wherever it is unpacked: no link, no name that another system
/// reads as another file's.
fn check_names(zip: &mut ZipArchive<impl Read + Seek>) -> Result<(), WorkspaceError> {
    if zip.has_duplicate_names() {
        return Err(invalid("two entries of the same name"));
    }
    let mut seen = BTreeSet::new();
    for i in 0..zip.len() {
        let entry = zip.by_index(i).map_err(|e| invalid(e.to_string()))?;
        let name = entry
            .name()
            .map_err(|e| invalid(e.to_string()))?
            .into_owned();
        let ours = matches!(name.as_str(), MANIFEST | PREVIEW | VIEW | "preview/");
        if !ours && !name.starts_with(PATTERN) {
            return Err(invalid(format!("unexpected entry `{name}`")));
        }
        // Windows drops what ends a name, and `a:b` is a part of file `a`.
        let strange = name.trim_end_matches('/').split('/').any(|part| {
            part.is_empty() || part.ends_with(['.', ' ']) || part.contains([':', '\\'])
        });
        // Both ways: some letters have two small forms.
        let folded = name.trim_end_matches('/').to_uppercase().to_lowercase();
        if strange || entry.is_symlink() || !seen.insert(folded) {
            return Err(invalid(format!("unsafe entry `{name}`")));
        }
    }
    Ok(())
}

/// The bytes of the entry `name`, at most `max`, counted as they come out:
/// the declared size can lie.
fn entry(
    zip: &mut ZipArchive<impl Read + Seek>,
    name: &str,
    max: u64,
) -> Result<Vec<u8>, WorkspaceError> {
    let mut bytes = Vec::new();
    zip.by_name(name)
        .map_err(|_| invalid(format!("no {name}")))?
        .take(max + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| invalid(e.to_string()))?;
    if bytes.len() as u64 > max {
        return Err(invalid(format!("{name} over {} KB", max >> 10)));
    }
    Ok(bytes)
}

/// The manifest's [`Head`], once its `format` and `version` are known.
fn head(manifest: &[u8]) -> Result<Head, WorkspaceError> {
    let unreadable = |e: serde_json::Error| invalid(format!("{MANIFEST}: {e}"));
    let manifest: Value = serde_json::from_slice(manifest).map_err(unreadable)?;
    if manifest.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(invalid(format!("{MANIFEST} is not a {FORMAT}")));
    }
    match manifest.get("version").and_then(Value::as_u64) {
        Some(1..=VERSION) => {}
        Some(v) if v > VERSION => return Err(WorkspaceError::PatternFileNewer { version: v }),
        _ => return Err(invalid(format!("{MANIFEST} has no known version"))),
    }
    let head: Head = serde_json::from_value(manifest).map_err(unreadable)?;
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+');
    if head.app_version.len() > 64 || !head.app_version.chars().all(plain) {
        return Err(invalid(format!("{MANIFEST}: app_version")));
    }
    Ok(head)
}

/// `bytes`, of the entry `name`, are a PNG of at most [`MAX_PICTURE_PX`] a
/// side.
fn check_picture(name: &str, bytes: &[u8]) -> Result<(), WorkspaceError> {
    match r3d_io::preview::png_size(bytes) {
        Some((w, h)) if w <= MAX_PICTURE_PX && h <= MAX_PICTURE_PX => Ok(()),
        Some(_) => Err(invalid(format!(
            "{name}: a picture over {MAX_PICTURE_PX} × {MAX_PICTURE_PX}"
        ))),
        None => Err(invalid(format!("{name}: not a PNG"))),
    }
}

/// The 3D view is a GLB as [`r3d_io::gltf`] writes them: whole in itself
/// (a page that shows it fetches nothing else), with PNG pictures.
fn check_view(bytes: &[u8]) -> Result<(), WorkspaceError> {
    let (doc, data) =
        r3d_io::gltf::read_glb(bytes).ok_or_else(|| invalid(format!("{VIEW} is not a GLB")))?;
    let list = |key: &str| doc.get(key).and_then(Value::as_array).into_iter().flatten();
    if list("buffers")
        .chain(list("images"))
        .any(|b| b.get("uri").is_some())
    {
        return Err(invalid(format!("{VIEW} needs other files")));
    }
    if let Some(other) = list("extensionsUsed")
        .chain(list("extensionsRequired"))
        .find(|e| e.as_str() != Some(r3d_io::gltf::SHEEN))
    {
        return Err(invalid(format!("{VIEW}: unexpected extension {other}")));
    }
    for image in list("images") {
        let number = |v: Option<&Value>| v.and_then(Value::as_u64).map(|n| n as usize);
        let picture = || {
            let view = doc
                .get("bufferViews")?
                .get(number(image.get("bufferView"))?)?;
            data.get(number(view.get("byteOffset")).unwrap_or(0)..)
        };
        check_picture(VIEW, picture().unwrap_or_default())?;
    }
    Ok(())
}
