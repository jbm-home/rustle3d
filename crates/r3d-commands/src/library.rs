//! The user's pattern library (docs/specs/32): garments saved from a
//! project to add to others. It lives in the user's library folder,
//! shared by every project, next to the body presets and motions; the
//! prints' and fabrics' libraries will sit beside it in the same way.
//!
//! A library pattern is a small project folder, `patterns/<Name>.r3d/`,
//! holding the garment alone with the body it was drafted for (its size
//! range too), so it migrates, opens, renders and packs like any
//! project; `library.json` beside its `project.json` says its kind.

use std::fs;
use std::path::{Path, PathBuf};

use r3d_core::file::FileError;
use r3d_core::project_dir::{self, PROJECT_FILE};
use r3d_core::{GarmentId, Project};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::actions::ActionSpec;
use crate::commands::{GarmentRemove, PatternAdd};
use crate::error::{CommandError, Invalid};
use crate::pattern_file;
use crate::progress::Progress;
use crate::projects;
use crate::registry::Command;
use crate::session::Session;
use crate::spec::Described;
use crate::step::Step;
use crate::templates::Template;
use crate::viewing;
use crate::workspace::{Workspace, WorkspaceError};

/// The folder of library patterns in the user's library folder.
const PATTERNS: &str = "patterns";
/// A library pattern's own file: its kind.
const META_FILE: &str = "library.json";

/// What a pattern is, to sort the library.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PatternKind {
    #[default]
    Tops,
    Bottoms,
    DressesAndSkirts,
    Accessories,
    /// Babies' and children's clothes.
    Children,
}

/// A library pattern's own file.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Meta {
    #[serde(default)]
    kind: PatternKind,
    /// Where it was downloaded from (spec 47).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    online: Option<Origin>,
}

/// The pattern of the online catalogue a library pattern was downloaded
/// from (spec 47).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Origin {
    /// Its id in the catalogue.
    pub id: String,
    /// The SHA-256 of the pattern file downloaded.
    pub sha256: String,
}

/// A pattern of the user's library, as listed.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LibraryPattern {
    pub name: String,
    pub kind: PatternKind,
    /// Its folder (a project folder: the app draws its thumbnail from it).
    pub path: PathBuf,
    /// The template it was drafted from (`t_shirt`…), if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
    /// The online pattern it was downloaded from, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub online: Option<Origin>,
}

/// The pattern library in a user's library folder.
#[derive(Clone, Debug)]
pub struct PatternLibrary {
    dir: PathBuf,
}

fn write_err(path: &Path, e: impl std::fmt::Display) -> WorkspaceError {
    WorkspaceError::Write {
        path: path.display().to_string(),
        detail: e.to_string(),
    }
}

impl PatternLibrary {
    /// The pattern library of the user's library folder `library_dir`.
    pub fn new(library_dir: &Path) -> Self {
        Self {
            dir: library_dir.join(PATTERNS),
        }
    }

    /// The folder of its patterns.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Every pattern, by name (case aside); folders that do not open are
    /// left out.
    pub fn list(&self) -> Vec<LibraryPattern> {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut out: Vec<LibraryPattern> = entries
            .filter_map(Result::ok)
            .filter(|e| e.path().join(PROJECT_FILE).is_file())
            .filter_map(|e| Self::read(&e.path()))
            .collect();
        out.sort_by_key(|p| p.name.to_lowercase());
        out
    }

    fn read(dir: &Path) -> Option<LibraryPattern> {
        let project = project_dir::load(dir).ok()?.project;
        let meta: Meta = fs::read(dir.join(META_FILE))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let template = project
            .garments()
            .values()
            .find_map(|g| g.template.as_ref().map(|t| t.name.clone()));
        Some(LibraryPattern {
            name: project.name().to_owned(),
            kind: meta.kind,
            path: dir.to_path_buf(),
            template,
            online: meta.online,
        })
    }

    /// Say where the pattern in `dir` came from (`None`: from no catalogue).
    fn set_origin(dir: &Path, online: Option<Origin>) -> Result<(), WorkspaceError> {
        let file = dir.join(META_FILE);
        let mut meta: Meta = fs::read(&file)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        meta.online = online;
        let bytes = serde_json::to_vec_pretty(&meta).map_err(|e| FileError::Json {
            detail: e.to_string(),
        })?;
        fs::write(&file, bytes).map_err(|e| write_err(&file, e))
    }

    /// The pattern called `name` (case aside).
    pub fn get(&self, name: &str) -> Result<LibraryPattern, WorkspaceError> {
        let key = name.trim().to_lowercase();
        self.list()
            .into_iter()
            .find(|p| p.name.to_lowercase() == key)
            .ok_or_else(|| WorkspaceError::NotInLibrary {
                name: name.to_owned(),
            })
    }

    /// The project document of the pattern called `name`, as its file
    /// holds it (any schema version), and its folder.
    pub fn document(&self, name: &str) -> Result<(Value, PathBuf), WorkspaceError> {
        let dir = self.get(name)?.path;
        let file = dir.join(PROJECT_FILE);
        let text = fs::read_to_string(&file).map_err(|e| WorkspaceError::Read {
            path: file.display().to_string(),
            detail: e.to_string(),
        })?;
        let doc = serde_json::from_str(&text).map_err(|e| FileError::Json {
            detail: e.to_string(),
        })?;
        Ok((doc, dir))
    }

    /// Save `garment` of `project` (whose folder is `project_dir`) as
    /// the pattern `name`: the garment alone, with the project's body,
    /// size range and variables, and the images its print and relief use. A pattern
    /// of that name is replaced only if `replace`.
    pub fn save(
        &self,
        project_dir: &Path,
        project: &Project,
        garment: GarmentId,
        name: &str,
        kind: PatternKind,
        replace: bool,
    ) -> Result<LibraryPattern, WorkspaceError> {
        let name = name.trim();
        let existing = self.get(name).ok();
        if existing.is_some() && !replace {
            return Err(WorkspaceError::InLibrary {
                name: name.to_owned(),
            });
        }
        fs::create_dir_all(&self.dir).map_err(|e| write_err(&self.dir, e))?;
        // Written aside, then put in place: a failed save leaves the
        // library as it was.
        let tmp = self.dir.join(format!(".saving-{}.tmp", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        if let Err(e) = write_pattern(&tmp, project_dir, project, garment, name, kind) {
            let _ = fs::remove_dir_all(&tmp);
            return Err(e);
        }
        if let Some(old) = existing {
            projects::delete(&old.path)?;
        }
        let target = projects::free_path(&self.dir, name);
        fs::rename(&tmp, &target).map_err(|e| write_err(&target, e))?;
        Self::read(&target).ok_or_else(|| WorkspaceError::NotInLibrary {
            name: name.to_owned(),
        })
    }

    /// Rename the pattern `name` to `to`.
    pub fn rename(&self, name: &str, to: &str) -> Result<LibraryPattern, WorkspaceError> {
        let pattern = self.get(name)?;
        let to = to.trim();
        if to.is_empty() {
            return Err(CommandError::invalid("to", Invalid::Empty).into());
        }
        if self.get(to).is_ok_and(|other| other.path != pattern.path) {
            return Err(WorkspaceError::InLibrary {
                name: to.to_owned(),
            });
        }
        let dir = projects::rename(&pattern.path, to)?;
        Self::read(&dir).ok_or_else(|| WorkspaceError::NotInLibrary {
            name: to.to_owned(),
        })
    }

    /// Delete the pattern `name` (the projects it was added to keep their
    /// garments).
    pub fn delete(&self, name: &str) -> Result<(), WorkspaceError> {
        projects::delete(&self.get(name)?.path)
    }

    /// Write the pattern `name` as the pattern file `out` (spec 41), to
    /// share it, with the 3D view of its latest drape; whether it has one.
    pub fn export(&self, name: &str, out: &Path) -> Result<bool, WorkspaceError> {
        let pattern = self.get(name)?;
        let project = project_dir::load(&pattern.path)?.project;
        let garment = project.garments().keys().next();
        let view = garment.and_then(|g| viewing::latest_view(&pattern.path, &project, *g));
        pattern_file::write(&pattern.path, pattern.kind, view.as_deref(), out)?;
        Ok(view.is_some())
    }

    /// Add the pattern of the pattern file `archive` (by [`Self::export`]);
    /// it takes a numbered name when its own is taken.
    pub fn import(&self, archive: &Path) -> Result<LibraryPattern, WorkspaceError> {
        self.import_from(archive, None)
    }

    /// Add the pattern file `archive` downloaded from the online catalogue
    /// (spec 47); it replaces the pattern downloaded before from the same
    /// catalogue pattern, under the name the user gave that one.
    pub fn import_online(
        &self,
        archive: &Path,
        origin: Origin,
    ) -> Result<LibraryPattern, WorkspaceError> {
        let before = self
            .list()
            .into_iter()
            .find(|p| p.online.as_ref().is_some_and(|o| o.id == origin.id));
        let added = self.import_from(archive, Some(origin))?;
        let Some(before) = before else {
            return Ok(added);
        };
        projects::delete(&before.path)?;
        let dir = projects::rename(&added.path, &before.name)?;
        Self::read(&dir).ok_or(WorkspaceError::NotInLibrary { name: before.name })
    }

    fn import_from(
        &self,
        archive: &Path,
        origin: Option<Origin>,
    ) -> Result<LibraryPattern, WorkspaceError> {
        fs::create_dir_all(&self.dir).map_err(|e| write_err(&self.dir, e))?;
        let taken: Vec<String> = self.list().into_iter().map(|p| p.name).collect();
        let dir = pattern_file::unpack(archive, &self.dir)?;
        let refuse = |e: WorkspaceError| {
            let _ = fs::remove_dir_all(&dir);
            Err(e)
        };
        let project = match project_dir::load(&dir) {
            Ok(l) => l.project,
            Err(e) => return refuse(e.into()),
        };
        if project.panels().is_empty() {
            return refuse(CommandError::invalid("archive", Invalid::Empty).into());
        }
        // A shared file does not say where it was downloaded from.
        if let Err(e) = Self::set_origin(&dir, origin) {
            return refuse(e);
        }
        let Some(added) = Self::read(&dir) else {
            return refuse(FileError::NotAProject.into());
        };
        let lower = |n: &str| n.to_lowercase();
        if !taken.iter().any(|t| lower(t) == lower(&added.name)) {
            return Ok(added);
        }
        let free = (2..)
            .map(|k| format!("{} {k}", added.name))
            .find(|n| !taken.iter().any(|t| lower(t) == lower(n)))
            .unwrap_or_else(|| added.name.clone());
        let dir = projects::rename(&dir, &free)?;
        Self::read(&dir).ok_or(WorkspaceError::NotInLibrary { name: free })
    }
}

/// Write `garment` of `project` (whose folder is `project_dir`) as a
/// library pattern folder `dest` named `name`, of kind `kind`: the garment
/// alone, with the project's body, size range and variables, and the
/// images its cloths and pieces use.
pub fn write_pattern(
    dest: &Path,
    project_dir: &Path,
    project: &Project,
    garment: GarmentId,
    name: &str,
    kind: PatternKind,
) -> Result<(), WorkspaceError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(CommandError::invalid("name", Invalid::Empty).into());
    }
    let g = project
        .garments()
        .get(&garment)
        .ok_or_else(|| CommandError::not_found(garment))?;
    if !project.panels().values().any(|p| p.garment == garment) {
        return Err(CommandError::invalid("garment", Invalid::Empty).into());
    }
    // The garment alone.
    let mut s = Session::new(project.clone());
    let others: Vec<GarmentId> = project
        .garments()
        .keys()
        .copied()
        .filter(|id| *id != garment)
        .collect();
    for other in others {
        s.execute(&Command::GarmentRemove(GarmentRemove {
            garment: other,
            confirm: true,
        }))?;
    }
    s.run_step(&Step::from_value(
        json!({"type": "project.rename", "name": name}),
    )?)?;
    project_dir::create(dest, s.project())?;
    let images = project
        .placed_images()
        .filter(|(_, i)| project.panel(i.panel).is_some_and(|p| p.garment == garment))
        .map(|(_, i)| &i.file);
    for file in g.image_files().into_iter().chain(images) {
        let from = project_dir::inside(project_dir, file)?;
        let to = dest.join(file);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(|e| write_err(parent, e))?;
        }
        fs::copy(&from, &to).map_err(|e| WorkspaceError::Read {
            path: from.display().to_string(),
            detail: e.to_string(),
        })?;
    }
    let meta =
        serde_json::to_vec_pretty(&Meta { kind, online: None }).map_err(|e| FileError::Json {
            detail: e.to_string(),
        })?;
    fs::write(dest.join(META_FILE), meta).map_err(|e| write_err(dest, e))
}

/// The user's library folder when none is given: the desktop app's
/// support folder, where it keeps its body presets and motions (the
/// first of the platform's places that exists, else the usual one).
pub fn default_dir() -> Option<PathBuf> {
    let places = support_dirs();
    places
        .iter()
        .find(|p| p.is_dir())
        .or_else(|| places.last())
        .cloned()
}

/// Where the desktop app keeps its support folder, by platform.
pub fn support_dirs() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let mut found = Vec::new();
    if cfg!(target_os = "macos") {
        if let Some(home) = &home {
            // Sandboxed builds live in their container.
            found.push(home.join(
                "Library/Containers/dev.rustle3d.rustle3d/Data/Library/Application Support/dev.rustle3d.rustle3d",
            ));
            found.push(home.join("Library/Application Support/dev.rustle3d.rustle3d"));
        }
    } else if cfg!(windows) {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            found.push(PathBuf::from(appdata).join("dev.rustle3d").join("rustle3d"));
        }
    } else {
        let data = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| home.as_ref().map(|h| h.join(".local/share")));
        if let Some(data) = data {
            // The folder of the app id before M64, until the app moves
            // it, then the one of today's id.
            found.push(data.join("dev.rustle3d.rustle3d"));
            found.push(data.join("com.rustle3d.Rustle3D"));
        }
    }
    found
}

// The library through the command layer: actions, since they read and
// write the user's library folder.

/// The built-in patterns and the user's own.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LibraryList {}

impl Described for LibraryList {
    const SUMMARY: &'static str = "The pattern library: `builtin`, the built-in patterns (each a template: its id, English title and kind; add one with template.apply), and `patterns`, the user's own saved with library.save (name, kind, folder, and the template it was drafted from if any; add one with library.add). Kinds: tops, bottoms, dresses_and_skirts, accessories, children.";
}

impl ActionSpec for LibraryList {
    fn run(&self, ws: &mut Workspace) -> Result<Value, WorkspaceError> {
        let builtin: Vec<Value> = Template::ALL
            .into_iter()
            .map(|t| json!({"template": t, "title": t.title(), "kind": t.kind()}))
            .collect();
        let patterns = ws.patterns()?.list();
        Ok(json!({"builtin": builtin, "patterns": patterns}))
    }
}

/// Add a pattern of the user's library to the project.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LibraryAdd {
    /// The pattern's name in the library.
    pub name: String,
}

impl Described for LibraryAdd {
    const SUMMARY: &'static str = "Add a pattern of the user's library (see library.list) to the project as a new garment, worn over the others, drafted again for the avatar (pattern.add: pieces drafted from a template, a Seamly2D/Valentina pattern or formulas follow the body, the others come as drawn; graded in a size range). Its images are copied into textures/. One undo step. Returns the garment, then the panels and seams.";
}

impl ActionSpec for LibraryAdd {
    fn run(&self, ws: &mut Workspace) -> Result<Value, WorkspaceError> {
        self.run_with(ws, &Progress::default())
    }

    fn run_with(&self, ws: &mut Workspace, progress: &Progress) -> Result<Value, WorkspaceError> {
        let (doc, dir) = ws.patterns()?.document(&self.name)?;
        // In today's schema, whichever the file has.
        let saved = r3d_core::file::to_json(&r3d_core::file::from_value(doc)?.project)?;
        let mut doc: Value = serde_json::from_str(&saved).map_err(|e| FileError::Json {
            detail: e.to_string(),
        })?;
        // Its images come into the project; the pattern names their copies.
        let bring = |image: &mut Value| -> Result<(), WorkspaceError> {
            if let Some(file) = image.as_str()
                && let from = project_dir::inside(&dir, file)?
                && from.is_file()
            {
                *image = Value::String(ws.adopt(&from, "textures")?);
            }
            Ok(())
        };
        if let Some(details) = doc
            .pointer_mut("/project/details")
            .and_then(Value::as_object_mut)
        {
            for detail in details.values_mut().filter(|d| d["kind"] == "image") {
                if let Some(file) = detail.get_mut("file") {
                    bring(file)?;
                }
            }
        }
        if let Some(garments) = doc
            .pointer_mut("/project/garments")
            .and_then(Value::as_object_mut)
        {
            for cloth in garments.values_mut().flat_map(cloths_mut) {
                for at in [
                    "/print/source/image",
                    "/lace/source/image",
                    "/relief/source/images/normal",
                    "/relief/source/images/roughness",
                ] {
                    if let Some(image) = cloth.pointer_mut(at) {
                        bring(image)?;
                    }
                }
            }
        }
        let cmd = Command::PatternAdd(PatternAdd { pattern: doc });
        let out = ws.session_mut().execute_with(&cmd, progress)?;
        Ok(json!({ "created": out.created }))
    }
}

/// The main cloth of a garment's JSON, then its contrast ones.
fn cloths_mut(garment: &mut Value) -> Vec<&mut Value> {
    let Some(g) = garment.as_object_mut() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (key, value) in g {
        match key.as_str() {
            "cloth" => out.push(value),
            "contrasts" => out.extend(
                value
                    .as_object_mut()
                    .into_iter()
                    .flat_map(|c| c.values_mut())
                    .filter_map(|c| c.get_mut("cloth")),
            ),
            _ => {}
        }
    }
    out
}

/// Save a garment to the user's library.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LibrarySave {
    pub garment: GarmentId,
    /// Its name in the library.
    pub name: String,
    /// What it is, to sort the library.
    #[serde(default)]
    pub kind: PatternKind,
    /// Replace the library's pattern of that name, if there is one.
    #[serde(default)]
    pub replace: bool,
}

impl Described for LibrarySave {
    const SUMMARY: &'static str = "Save a garment to the user's pattern library, shared by every project, under a name and a kind (tops, bottoms, dresses_and_skirts, accessories; default tops): its pieces, seams, notches, internal lines, construction details, trims, constraints, fabric, colour, print, notes and grading, with the body it is drafted for. A name already in the library is refused unless `replace`. Returns the pattern as library.list lists it.";
}

impl ActionSpec for LibrarySave {
    fn run(&self, ws: &mut Workspace) -> Result<Value, WorkspaceError> {
        let saved = ws.patterns()?.save(
            ws.dir(),
            ws.session().project(),
            self.garment,
            &self.name,
            self.kind,
            self.replace,
        )?;
        Ok(json!(saved))
    }
}

/// Rename a pattern of the user's library.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LibraryRename {
    pub name: String,
    pub to: String,
}

impl Described for LibraryRename {
    const SUMMARY: &'static str =
        "Rename a pattern of the user's library. Returns it as library.list lists it.";
}

impl ActionSpec for LibraryRename {
    fn run(&self, ws: &mut Workspace) -> Result<Value, WorkspaceError> {
        Ok(json!(ws.patterns()?.rename(&self.name, &self.to)?))
    }
}

/// Delete a pattern of the user's library.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LibraryDelete {
    pub name: String,
    /// Must be `true`: it cannot be undone.
    #[serde(default)]
    pub confirm: bool,
}

impl Described for LibraryDelete {
    const SUMMARY: &'static str = "Delete a pattern of the user's library (projects it was added to keep their garments). Cannot be undone: requires \"confirm\": true.";
}

impl ActionSpec for LibraryDelete {
    fn run(&self, ws: &mut Workspace) -> Result<Value, WorkspaceError> {
        if !self.confirm {
            return Err(CommandError::ConfirmationRequired {
                command: "library.delete",
            }
            .into());
        }
        ws.patterns()?.delete(&self.name)?;
        Ok(json!({}))
    }
}

/// Write a pattern of the user's library as a pattern file (.r3dp, spec
/// 41), to share it.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LibraryExport {
    pub name: String,
    /// Output path relative to the project folder, ending in `.r3dp`.
    /// Defaults to `exports/<name>.r3dp`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

impl Described for LibraryExport {
    const SUMMARY: &'static str = "Write a pattern of the user's library as a pattern file (.r3dp) in the project folder (default exports/<name>.r3dp), to share it: a manifest pattern shops read (name, kind, template, fabric, colour, size chart and sizes, yardage per size, pieces), a picture of the pieces, the garment in 3D to turn around when the pattern's own project was simulated (protected, see export.gltf) and the pattern; library.import adds it to a library. Returns the written path, relative to the project folder, and whether it has the 3D `view`.";
}

impl ActionSpec for LibraryExport {
    fn run(&self, ws: &mut Workspace) -> Result<Value, WorkspaceError> {
        let library = ws.patterns()?;
        let pattern = library.get(&self.name)?;
        let path = pattern_file_path(self.path.as_deref(), &pattern.name)?;
        let out = ws.export_path(&path)?;
        let view = library.export(&pattern.name, &out)?;
        Ok(json!({ "path": path, "view": view }))
    }
}

/// `path`, or `exports/<name>.r3dp`; refused unless it ends in `.r3dp`.
fn pattern_file_path(path: Option<&str>, name: &str) -> Result<String, WorkspaceError> {
    let path = match path {
        Some(p) => p.to_owned(),
        None => {
            let folder = projects::free_path(Path::new(""), name);
            let stem = folder.file_stem().map(|s| s.to_string_lossy().into_owned());
            format!(
                "exports/{}.{}",
                stem.unwrap_or_else(|| "pattern".into()),
                pattern_file::EXTENSION
            )
        }
    };
    let ours = Path::new(&path)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(pattern_file::EXTENSION));
    if !ours {
        return Err(CommandError::invalid("path", Invalid::Format).into());
    }
    Ok(path)
}

/// Write a garment of the project as a pattern file (.r3dp, spec 41),
/// without going through the library.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportPatternFile {
    pub garment: GarmentId,
    /// The pattern's name; defaults to the garment's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What it is, for those who list it.
    #[serde(default)]
    pub kind: PatternKind,
    /// Output path relative to the project folder, ending in `.r3dp`.
    /// Defaults to `exports/<name>.r3dp`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

impl Described for ExportPatternFile {
    const SUMMARY: &'static str = "Write a garment of the project as a pattern file (.r3dp) in the project folder (default exports/<name>.r3dp), to share it or sell it: the same file library.export writes once the garment is saved to the library (a manifest with name, kind, fabric, colour, sizes and yardage per size, a picture of the pieces, and the pattern), without adding it to the library. When the garment was draped with `simulate` and has not changed since, the file also shows it in 3D on a plain body, protected (see export.gltf): simulate first, for a shop's page. Kinds: tops, bottoms, dresses_and_skirts, accessories, children (default tops). Returns the written path, relative to the project folder, and whether it has the 3D `view`.";
}

impl ActionSpec for ExportPatternFile {
    const READS_ONLY: bool = true;

    fn run(&self, ws: &mut Workspace) -> Result<Value, WorkspaceError> {
        let project = ws.session().project();
        let name = match &self.name {
            Some(n) => n.clone(),
            None => project
                .garments()
                .get(&self.garment)
                .ok_or_else(|| CommandError::not_found(self.garment))?
                .name
                .clone(),
        };
        let path = pattern_file_path(self.path.as_deref(), &name)?;
        let out = ws.export_path(&path)?;
        let view = viewing::latest_view(ws.dir(), project, self.garment);
        pattern_file::write_garment(
            ws.dir(),
            project,
            self.garment,
            &name,
            self.kind,
            view.as_deref(),
            &out,
        )?;
        Ok(json!({ "path": path, "view": view.is_some() }))
    }
}

/// Add a pattern packed with library.export to the user's library.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LibraryImport {
    /// The pattern file (.r3dp), relative to the project folder.
    pub path: String,
}

impl Described for LibraryImport {
    const SUMMARY: &'static str = "Add the pattern of a pattern file written by library.export (a .r3dp in the project folder) to the user's library, after checking its manifest (format and version) and its entries; it takes a numbered name when its own is taken. Returns it as library.list lists it.";
}

impl ActionSpec for LibraryImport {
    fn run(&self, ws: &mut Workspace) -> Result<Value, WorkspaceError> {
        // Checked to be inside the project folder first.
        ws.read(&self.path)?;
        let archive = ws.dir().join(&self.path);
        Ok(json!(ws.patterns()?.import(&archive)?))
    }
}
