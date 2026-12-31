//! A session bound to a project folder: saving, and actions that write
//! files (exports). Every file it writes stays inside the project folder.

use std::fs;
use std::path::{Component, Path, PathBuf};

use r3d_core::file::FileError;
use r3d_core::{Localizable, Message, Project, project_dir};
use serde_json::Value;

use crate::error::CommandError;
use crate::progress::Progress;
use crate::session::Session;
use crate::step::Step;

/// Errors of workspace operations.
#[derive(Debug, thiserror::Error)]
pub enum WorkspaceError {
    #[error(transparent)]
    Command(#[from] CommandError),
    #[error(transparent)]
    File(#[from] FileError),
    #[error("`{path}` is one of the project's own files or folders: export under another name")]
    Reserved { path: String },
    #[error("cannot write {path}: {detail}")]
    Write { path: String, detail: String },
    #[error("cannot read {path}: {detail}")]
    Read { path: String, detail: String },
    #[error(transparent)]
    Import(#[from] r3d_io::import::ImportError),
    #[error(transparent)]
    Image(#[from] r3d_io::techpack::TechPackError),
    #[error(transparent)]
    Texture(#[from] r3d_io::texture::TextureError),
    #[error(transparent)]
    Model(#[from] r3d_io::model::ModelError),
    #[error(transparent)]
    Hdr(#[from] r3d_io::hdr::HdrError),
    #[error("not a readable zip archive: {detail}")]
    Archive { detail: String },
    #[error(
        "the archive holds no Rustle3D project (one project.json, at the top or in one folder)"
    )]
    NotAProjectArchive,
    #[error("the archive unpacks to more than {limit_mb} MB")]
    ArchiveTooLarge { limit_mb: u64 },
    #[error("no pattern library: give the library folder (r3d --library <folder>)")]
    NoLibrary,
    #[error("the library has no pattern called {name}")]
    NotInLibrary { name: String },
    #[error("the library already has a pattern called {name}")]
    InLibrary { name: String },
    #[error("not a Rustle3D pattern file (.r3dp): {detail}")]
    NotAPatternFile { detail: String },
    #[error("this pattern file was made with a newer Rustle3D (version {version}): update the app")]
    PatternFileNewer { version: u64 },
    #[error(transparent)]
    Preview(#[from] r3d_io::preview::PreviewError),
    #[error("the project has no version {id}")]
    NoVersion { id: String },
    #[error("the online library cannot be reached: {detail}")]
    OnlineUnreachable { detail: String },
    #[error("the online library sent something unexpected: {detail}")]
    OnlineInvalid { detail: String },
    #[error("the online library needs a newer Rustle3D: update the app")]
    OnlineNewer,
    #[error("this pattern needs Rustle3D {version} or newer: update the app")]
    OnlinePatternNewer { version: String },
    #[error("the online library has no pattern {id}")]
    NotOnline { id: String },
    #[error(
        "Blender is needed for this format and was not found: install it (blender.org), or name its program in RUSTLE3D_BLENDER"
    )]
    NoBlender,
    #[error("Blender could not convert the garment: {detail}")]
    BlenderFailed { detail: String },
}

impl Localizable for WorkspaceError {
    fn message(&self) -> Message {
        match self {
            Self::Command(e) => e.message(),
            Self::File(e) => e.message(),
            Self::Reserved { path } => {
                Message::new("reserved_path", self.to_string()).arg("path", path)
            }
            Self::Write { path, detail } => Message::new("write_failed", self.to_string())
                .arg("path", path)
                .arg("detail", detail),
            Self::Read { path, detail } => Message::new("read_failed", self.to_string())
                .arg("path", path)
                .arg("detail", detail),
            Self::Import(e) => e.message(),
            Self::Image(e) => e.message(),
            Self::Texture(e) => e.message(),
            Self::Model(e) => e.message(),
            Self::Hdr(e) => e.message(),
            Self::Archive { detail } => {
                Message::new("archive.invalid", self.to_string()).arg("detail", detail)
            }
            Self::NotAProjectArchive => Message::new("archive.no_project", self.to_string()),
            Self::ArchiveTooLarge { limit_mb } => {
                Message::new("archive.too_large", self.to_string()).arg("limit_mb", limit_mb)
            }
            Self::NoLibrary => Message::new("library.none", self.to_string()),
            Self::NotInLibrary { name } => {
                Message::new("library.pattern_missing", self.to_string()).arg("name", name)
            }
            Self::InLibrary { name } => {
                Message::new("library.pattern_exists", self.to_string()).arg("name", name)
            }
            Self::NotAPatternFile { detail } => {
                Message::new("pattern_file.invalid", self.to_string()).arg("detail", detail)
            }
            Self::PatternFileNewer { version } => {
                Message::new("pattern_file.newer", self.to_string()).arg("version", version)
            }
            Self::Preview(e) => e.message(),
            Self::NoVersion { id } => {
                Message::new("version.missing", self.to_string()).arg("id", id)
            }
            Self::OnlineUnreachable { detail } => {
                Message::new("online.unreachable", self.to_string()).arg("detail", detail)
            }
            Self::OnlineInvalid { detail } => {
                Message::new("online.invalid", self.to_string()).arg("detail", detail)
            }
            Self::OnlineNewer => Message::new("online.newer", self.to_string()),
            Self::OnlinePatternNewer { version } => {
                Message::new("online.pattern_newer", self.to_string()).arg("version", version)
            }
            Self::NotOnline { id } => {
                Message::new("online.missing", self.to_string()).arg("id", id)
            }
            Self::NoBlender => Message::new("blender.missing", self.to_string()),
            Self::BlenderFailed { detail } => {
                Message::new("blender.failed", self.to_string()).arg("detail", detail)
            }
        }
    }
}

/// Read the file `relative` of the project folder `dir`, refusing a path
/// that leaves it ([`project_dir::inside`]).
pub(crate) fn read_inside(dir: &Path, relative: &str) -> Result<Vec<u8>, WorkspaceError> {
    let path = project_dir::inside(dir, relative)?;
    fs::read(path).map_err(|e| WorkspaceError::Read {
        path: relative.to_owned(),
        detail: e.to_string(),
    })
}

/// What a project is made of, at the top of its folder: exports go
/// elsewhere.
const OWN_NAMES: [&str; 8] = [
    project_dir::PROJECT_FILE,
    "versions",
    "textures",
    "imports",
    "avatars",
    "motions",
    "environments",
    ".r3d-cache",
];

/// The measurement files a Seamly2D or Valentina pattern can name.
const MEASUREMENT_EXTENSIONS: [&str; 4] = ["vit", "vst", "smis", "smms"];

/// The measurement file at `link`, as a pattern in `folder` writes it, if
/// it is there. The pattern may come from anyone, and the file found is
/// copied into the project, which may be sent on: `link` can go up (`..`),
/// as these programs write it, but only to a measurement file, by a
/// relative path, and through no link of the file system, which could lead
/// to a network share (see [`project_dir::inside`]).
fn measurement_file(folder: &Path, link: &Path) -> Option<PathBuf> {
    let known = link.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        MEASUREMENT_EXTENSIONS
            .iter()
            .any(|k| e.eq_ignore_ascii_case(k))
    });
    if !known {
        return None;
    }
    let mut path = folder.to_path_buf();
    for part in link.components() {
        match part {
            Component::Prefix(_) | Component::RootDir => return None,
            Component::CurDir | Component::ParentDir => path.push(part),
            Component::Normal(name) => {
                path.push(name);
                if fs::symlink_metadata(&path).ok()?.is_symlink() {
                    return None;
                }
            }
        }
    }
    path.is_file().then_some(path)
}

/// A pattern file copied into the project, and what came with it: paths in
/// the project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Adopted {
    pub pattern: String,
    /// The measurement file a parametric pattern names.
    pub measurements: Option<String>,
    /// The grade rule table next to a DXF.
    pub rules: Option<String>,
}

/// A project folder opened for editing.
#[derive(Debug)]
pub struct Workspace {
    dir: PathBuf,
    session: Session,
    /// Set when the file was migrated from an older schema and the original
    /// has not been backed up yet.
    pending_backup: Option<u32>,
    /// The user's library folder (spec 32), if the front-end gave one.
    library: Option<PathBuf>,
    /// The online catalogue (spec 47), if not the site's.
    online: Option<String>,
}

impl Workspace {
    /// Create a new project folder.
    pub fn create(dir: &Path, name: &str) -> Result<Self, WorkspaceError> {
        let project = Project::new(name);
        project_dir::create(dir, &project)?;
        Ok(Self {
            dir: dir.to_path_buf(),
            session: Session::new(project),
            pending_backup: None,
            library: None,
            online: None,
        })
    }

    /// Open an existing project folder (or its `project.json`).
    pub fn open(path: &Path) -> Result<Self, WorkspaceError> {
        let dir = project_dir::resolve(path);
        let loaded = project_dir::load(&dir)?;
        crate::bodies::load(&dir, &loaded.project);
        Ok(Self {
            dir,
            session: Session::new(loaded.project),
            pending_backup: loaded.migrated_from,
            library: None,
            online: None,
        })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Use the user's library folder `dir` (spec 32): the `library.*`
    /// actions read and write there.
    pub fn set_library(&mut self, dir: Option<PathBuf>) {
        self.library = dir;
    }

    /// Read the online catalogue (spec 47) from `source`, a URL or a
    /// folder; `None`: the site's.
    pub fn set_online(&mut self, source: Option<String>) {
        self.online = source;
    }

    /// The online catalogue.
    pub fn online(&self) -> crate::online::OnlineLibrary {
        self.online
            .as_deref()
            .map(crate::online::OnlineLibrary::new)
            .unwrap_or_default()
    }

    /// The user's pattern library, if a library folder was given.
    pub fn patterns(&self) -> Result<crate::library::PatternLibrary, WorkspaceError> {
        self.library
            .as_deref()
            .map(crate::library::PatternLibrary::new)
            .ok_or(WorkspaceError::NoLibrary)
    }

    pub fn session(&self) -> &Session {
        &self.session
    }

    /// A copy of the project and its folders, without the history, for
    /// slow read-only work (renders) done after releasing a shared lock.
    pub fn snapshot(&self) -> Self {
        Self {
            dir: self.dir.clone(),
            session: Session::new(self.session.project().clone()),
            pending_backup: None,
            library: self.library.clone(),
            online: self.online.clone(),
        }
    }

    /// End the current merge run of the history (a gesture is over).
    pub fn seal_history(&mut self) {
        self.session.seal_history();
    }

    pub(crate) fn session_mut(&mut self) -> &mut Session {
        &mut self.session
    }

    /// Save the project. The first save after a migration keeps the
    /// original file as `project.v{N}.json.bak`.
    pub fn save(&mut self) -> Result<(), WorkspaceError> {
        if let Some(version) = self.pending_backup {
            let from = project_dir::inside(&self.dir, project_dir::PROJECT_FILE)?;
            let to = project_dir::inside(&self.dir, &format!("project.v{version}.json.bak"))?;
            if !to.exists() {
                fs::copy(&from, &to).map_err(|e| WorkspaceError::Write {
                    path: to.display().to_string(),
                    detail: e.to_string(),
                })?;
            }
            self.pending_backup = None;
        }
        project_dir::save(&self.dir, self.session.project())?;
        self.session.mark_saved();
        Ok(())
    }

    /// Run any step, including actions that write files.
    pub fn run_step(&mut self, step: &Step) -> Result<Value, WorkspaceError> {
        self.run_step_with(step, &Progress::default())
    }

    /// [`Workspace::run_step`], reporting to `progress` and stopping when
    /// it asks (long steps only; see [`Progress`]).
    pub fn run_step_with(
        &mut self,
        step: &Step,
        progress: &Progress,
    ) -> Result<Value, WorkspaceError> {
        match step {
            Step::Action(action) => action.run(self, progress),
            other => Ok(self.session.run_step_with(other, progress)?),
        }
    }

    /// Where to write an export a caller calls `relative`: as
    /// [`Self::confined`], but never over what the project is made of (its
    /// document, versions and source files), which undo would not bring
    /// back.
    pub(crate) fn export_path(&self, relative: &str) -> Result<PathBuf, WorkspaceError> {
        let first = Path::new(relative).components().next();
        let top = first.map(|c| c.as_os_str().to_string_lossy().to_lowercase());
        // Windows drops the dots and spaces at the end of a name.
        let top = top
            .as_deref()
            .unwrap_or_default()
            .trim_end_matches(['.', ' ']);
        if OWN_NAMES.contains(&top) {
            return Err(WorkspaceError::Reserved {
                path: relative.to_owned(),
            });
        }
        self.confined(relative)
    }

    /// Write the export `relative` ([`Self::export_path`]); returns its
    /// path in the project.
    pub(crate) fn export(&self, relative: &str, bytes: &[u8]) -> Result<String, WorkspaceError> {
        self.export_path(relative)?;
        self.write(relative, bytes)
    }

    /// Where [`Self::export_video`] may write a video of the garment (MP4):
    /// `path` in the project folder, or among its exports under the
    /// project's name. To ask before making it, which takes minutes.
    pub fn video_path(&self, path: Option<&str>) -> Result<String, WorkspaceError> {
        let usual = || {
            format!(
                "exports/{}-turntable.mp4",
                crate::actions::export_stem(self)
            )
        };
        let path = path.map_or_else(usual, str::to_owned);
        self.export_path(&path)?;
        Ok(path)
    }

    /// Write a video at `path` ([`Self::video_path`]); where it was written.
    pub fn export_video(&self, path: &str, mp4: &[u8]) -> Result<String, WorkspaceError> {
        self.export(path, mp4)
    }

    /// Where to write `relative` in the project folder, its folder made if
    /// needed; refuses anything that could leave the project
    /// ([`project_dir::inside`]).
    fn confined(&self, relative: &str) -> Result<PathBuf, WorkspaceError> {
        let path = project_dir::inside(&self.dir, relative)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| WorkspaceError::Write {
                path: relative.to_owned(),
                detail: e.to_string(),
            })?;
        }
        Ok(path)
    }

    /// Read a file inside the project folder.
    pub(crate) fn read(&self, relative: &str) -> Result<Vec<u8>, WorkspaceError> {
        read_inside(&self.dir, relative)
    }

    /// The files in the project's folder `folder` whose names end in
    /// `extension` (`.bvh`, case aside), by path in the project, sorted.
    pub(crate) fn files_in(&self, folder: &str, extension: &str) -> Vec<String> {
        let mut out: Vec<String> = project_dir::inside(&self.dir, folder)
            .ok()
            .and_then(|dir| fs::read_dir(dir).ok())
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .filter_map(|e| e.file_name().to_str().map(str::to_owned))
            .filter(|n| n.to_ascii_lowercase().ends_with(extension))
            .map(|n| format!("{folder}/{n}"))
            .collect();
        out.sort();
        out
    }

    /// Copy a print image from anywhere (one the user picked) into the
    /// project's `textures/` folder, as [`Self::adopt`] does, after
    /// checking that it is a PNG or JPEG that can be read (spec 25).
    pub fn adopt_texture(&self, source: &Path) -> Result<String, WorkspaceError> {
        let bytes = fs::read(source).map_err(|e| WorkspaceError::Read {
            path: source.display().to_string(),
            detail: e.to_string(),
        })?;
        r3d_io::texture::decode(&bytes)?;
        self.adopt(source, "textures")
    }

    /// Copy a body model from anywhere (one the user picked) into the
    /// project's `avatars/` folder, as [`Self::adopt`] does, after
    /// checking that it can be read (spec 27). Returns its relative path.
    pub fn adopt_body(&self, source: &Path) -> Result<String, WorkspaceError> {
        let name = source
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let format = r3d_io::model::ModelFormat::of_name(name)
            .ok_or_else(|| CommandError::invalid("path", crate::error::Invalid::Format))?;
        let bytes = fs::read(source).map_err(|e| WorkspaceError::Read {
            path: source.display().to_string(),
            detail: e.to_string(),
        })?;
        crate::bodies::register(&bytes, format)?;
        self.adopt(source, "avatars")
    }

    /// The captured motion in the BVH file at `relative` in the project
    /// folder.
    pub fn captured_motion(
        &self,
        relative: &str,
    ) -> Result<r3d_avatar::motion::Motion, WorkspaceError> {
        Ok(crate::drape::captured_motion(
            relative,
            &self.read(relative)?,
        )?)
    }

    /// The captured motions in the project's `motions/` folder, by path
    /// in the project, sorted.
    pub fn motion_files(&self) -> Vec<String> {
        self.files_in("motions", ".bvh")
    }

    /// Copy a BVH motion capture from anywhere into the project's
    /// `motions/` folder, as [`Self::adopt`] does, after checking that the
    /// avatar can play it (spec 22). Returns its relative path.
    pub fn adopt_motion(&self, source: &Path) -> Result<String, WorkspaceError> {
        let bytes = fs::read(source).map_err(|e| WorkspaceError::Read {
            path: source.display().to_string(),
            detail: e.to_string(),
        })?;
        crate::drape::captured_motion(&source.display().to_string(), &bytes)?;
        self.adopt(source, "motions")
    }

    /// Copy a pattern file from anywhere into the project's `imports/`
    /// folder, as [`Self::adopt`] does; a Seamly2D or Valentina pattern
    /// brings the measurement file it names (at that path from the
    /// pattern, else by its name next to it), if it is there and is one
    /// ([`measurement_file`]), and a DXF the grade rule table of the same
    /// name next to it.
    pub fn adopt_pattern(&self, source: &Path) -> Result<Adopted, WorkspaceError> {
        let mut adopted = Adopted {
            pattern: self.adopt(source, "imports")?,
            measurements: None,
            rules: None,
        };
        let is = |ext: &str| {
            let own = source.extension().and_then(|e| e.to_str());
            own.is_some_and(|e| e.eq_ignore_ascii_case(ext))
        };
        if is("dxf") {
            let table = ["rul", "RUL"].map(|e| source.with_extension(e));
            let file = |p: &&PathBuf| fs::symlink_metadata(p).is_ok_and(|m| m.is_file());
            if let Some(table) = table.iter().find(file) {
                adopted.rules = Some(self.adopt(table, "imports")?);
            }
        }
        if !(is("val") || is("sm2d")) {
            return Ok(adopted);
        }
        let bytes = fs::read(source).map_err(|e| WorkspaceError::Read {
            path: source.display().to_string(),
            detail: e.to_string(),
        })?;
        let Some(link) =
            r3d_io::import::val::linked_measurements(&bytes).map_err(CommandError::from)?
        else {
            return Ok(adopted);
        };
        let folder = source.parent().unwrap_or(Path::new(""));
        let link = Path::new(&link);
        let found = measurement_file(folder, link)
            .or_else(|| measurement_file(folder, Path::new(link.file_name()?)));
        if let Some(m) = found {
            adopted.measurements = Some(self.adopt(&m, "imports")?);
        }
        Ok(adopted)
    }

    /// Copy a file from anywhere (one the user picked) into the project's
    /// `folder` (`imports` for patterns), so the project keeps what it was
    /// made from. Returns its path relative to the project; a different
    /// file of the same name gets a numbered name, the same file is not
    /// copied twice.
    pub fn adopt(&self, source: &Path, folder: &str) -> Result<String, WorkspaceError> {
        let failed = |e: std::io::Error| WorkspaceError::Read {
            path: source.display().to_string(),
            detail: e.to_string(),
        };
        let bytes = fs::read(source).map_err(failed)?;
        let name = source
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| !n.starts_with('.'))
            .unwrap_or("pattern");
        let (stem, ext) = match name.rsplit_once('.') {
            Some((s, e)) if !s.is_empty() => (s, format!(".{e}")),
            _ => (name, String::new()),
        };
        for k in 1.. {
            let candidate = if k == 1 {
                format!("{folder}/{stem}{ext}")
            } else {
                format!("{folder}/{stem} ({k}){ext}")
            };
            match fs::read(project_dir::inside(&self.dir, &candidate)?) {
                Ok(existing) if existing == bytes => return Ok(candidate),
                Ok(_) => continue,
                Err(_) => return self.write(&candidate, &bytes),
            }
        }
        Err(WorkspaceError::Write {
            path: source.display().to_string(),
            detail: format!("no free name in {folder}/"),
        })
    }

    /// Write a file inside the project folder; returns its relative path.
    pub(crate) fn write(&self, relative: &str, bytes: &[u8]) -> Result<String, WorkspaceError> {
        let path = self.confined(relative)?;
        fs::write(&path, bytes).map_err(|e| WorkspaceError::Write {
            path: relative.to_owned(),
            detail: e.to_string(),
        })?;
        Ok(relative.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_confined_to_the_project() {
        let tmp = tempfile::tempdir().unwrap();
        let ws = Workspace::create(&tmp.path().join("P.r3d"), "P").unwrap();
        assert!(ws.confined("exports/a.svg").is_ok());
        assert!(ws.confined("sub/dir/b.pdf").is_ok());
        for bad in [
            "",
            "../x.svg",
            "exports/../../x.svg",
            "/tmp/x.svg",
            "./x.svg",
        ] {
            assert!(
                matches!(
                    ws.confined(bad),
                    Err(WorkspaceError::File(FileError::OutsideProject { .. }))
                ),
                "{bad}"
            );
        }
    }

    #[test]
    fn exports_leave_the_projects_own_files() {
        let tmp = tempfile::tempdir().unwrap();
        let ws = Workspace::create(&tmp.path().join("P.r3d"), "P").unwrap();
        assert!(ws.export("exports/a.svg", b"a").is_ok());
        assert!(ws.export("a.svg", b"a").is_ok());
        for own in [
            "project.json",
            "Project.JSON",
            "versions/x/project.json",
            "textures/a.png",
            ".r3d-cache/drape.bin",
        ] {
            assert!(
                matches!(ws.export(own, b"a"), Err(WorkspaceError::Reserved { .. })),
                "{own}"
            );
        }
    }

    #[test]
    fn imports_are_adopted_and_read_back() {
        let tmp = tempfile::tempdir().unwrap();
        let ws = Workspace::create(&tmp.path().join("P.r3d"), "P").unwrap();
        let src = tmp.path().join("skirt.svg");
        std::fs::write(&src, "a").unwrap();
        assert_eq!(ws.adopt(&src, "imports").unwrap(), "imports/skirt.svg");
        assert_eq!(ws.adopt(&src, "imports").unwrap(), "imports/skirt.svg");
        std::fs::write(&src, "b").unwrap();
        assert_eq!(ws.adopt(&src, "imports").unwrap(), "imports/skirt (2).svg");
        assert_eq!(ws.read("imports/skirt (2).svg").unwrap(), b"b");
        std::fs::write(tmp.path().join("secret"), "x").unwrap();
        for bad in ["../secret", "/etc/passwd", ""] {
            assert!(matches!(
                ws.read(bad),
                Err(WorkspaceError::File(FileError::OutsideProject { .. }))
            ));
        }
    }

    #[test]
    fn a_pattern_brings_its_measurements_only_from_a_relative_path() {
        let tmp = tempfile::tempdir().unwrap();
        let ws = Workspace::create(&tmp.path().join("P.r3d"), "P").unwrap();
        for folder in ["patterns", "sizes"] {
            std::fs::create_dir_all(tmp.path().join(folder)).unwrap();
        }
        let sizes = tmp.path().join("sizes/me.vit");
        std::fs::write(&sizes, "m").unwrap();
        let source = tmp.path().join("patterns/skirt.val");
        let adopted = |link: &str| {
            let xml = format!("<pattern><measurements>{link}</measurements></pattern>");
            std::fs::write(&source, xml).unwrap();
            ws.adopt_pattern(&source).unwrap().measurements
        };
        assert_eq!(adopted("../sizes/me.vit").unwrap(), "imports/me.vit");
        // An absolute path, which could be on the network, is not opened…
        assert_eq!(adopted(sizes.to_str().unwrap()), None);
        // …but the file of that name next to the pattern is taken.
        std::fs::write(tmp.path().join("patterns/me.vit"), "m").unwrap();
        for link in [sizes.to_str().unwrap(), r"\\server\share\me.vit"] {
            assert_eq!(adopted(link).unwrap(), "imports/me.vit", "{link}");
        }
        // Another kind of file is not brought, however it is named.
        std::fs::write(tmp.path().join("notes.txt"), "private").unwrap();
        std::fs::write(tmp.path().join("patterns/notes.txt"), "private").unwrap();
        assert_eq!(adopted("../notes.txt"), None);
        // Nor what a link next to the pattern leads to.
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            symlink(
                tmp.path().join("notes.txt"),
                tmp.path().join("patterns/l.vit"),
            )
            .unwrap();
            symlink(tmp.path().join("sizes"), tmp.path().join("patterns/up")).unwrap();
            assert_eq!(adopted("l.vit"), None);
            assert_eq!(adopted("up/me2.vit"), None);
            std::fs::write(tmp.path().join("sizes/me2.vit"), "m").unwrap();
            assert_eq!(adopted("up/me2.vit"), None);
        }
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_cannot_escape() {
        let tmp = tempfile::tempdir().unwrap();
        let ws = Workspace::create(&tmp.path().join("P.r3d"), "P").unwrap();
        let outside = tmp.path().join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::os::unix::fs::symlink(&outside, ws.dir().join("escape")).unwrap();
        assert!(matches!(
            ws.confined("escape/x.svg"),
            Err(WorkspaceError::File(FileError::OutsideProject { .. }))
        ));
        // No folder may be created outside, even transiently.
        assert!(matches!(
            ws.confined("escape/new/dir/x.svg"),
            Err(WorkspaceError::File(FileError::OutsideProject { .. }))
        ));
        assert!(!outside.join("new").exists());

        // A file symlink inside the project pointing outside is refused too.
        let victim = outside.join("victim.txt");
        std::fs::write(&victim, "keep").unwrap();
        std::os::unix::fs::symlink(&victim, ws.dir().join("exports/link.svg")).unwrap();
        assert!(matches!(
            ws.write("exports/link.svg", b"overwritten"),
            Err(WorkspaceError::File(FileError::OutsideProject { .. }))
        ));
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "keep");

        // Nor read through one.
        assert!(matches!(
            ws.read("exports/link.svg"),
            Err(WorkspaceError::File(FileError::OutsideProject { .. }))
        ));
    }
}
