//! The online pattern library (docs/specs/47): a catalogue of pattern
//! files (`.r3dp`, spec 41) the Rustle3D site serves beside an index,
//! downloaded on demand into the user's library, where they stay.
//!
//! The catalogue is read from a URL or, without a network, from a folder
//! holding the same files (to check one before uploading it, and in
//! tests). Every file is checked before use: the index's format, version
//! and size, each pattern file's size and SHA-256 (FIPS 180-4), then the
//! pattern file's own checks.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use r3d_core::Fabric;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::actions::ActionSpec;
use crate::commands::SizeChart;
use crate::library::{LibraryPattern, Origin, PatternKind, PatternLibrary};
use crate::pattern_file::{self, Manifest};
use crate::spec::Described;
use crate::workspace::{Workspace, WorkspaceError};
use schemars::JsonSchema;

/// The site's catalogue.
pub const DEFAULT_SOURCE: &str = "https://app.rustle3d.com/library/v1/index.json";
/// The index's file name in a catalogue folder.
pub const INDEX: &str = "index.json";
/// The index's `format`.
pub const FORMAT: &str = "rustle3d.library";
/// The index's version this app writes and reads.
pub const VERSION: u64 = 1;
/// The index's largest size (bytes).
const MAX_INDEX: u64 = 1 << 20;
/// A picture's largest size (bytes).
const MAX_PICTURE: u64 = 4 << 20;
/// A pattern file's largest size (bytes).
const MAX_PATTERN: u64 = 64 << 20;
/// How long a request may take.
const TIMEOUT: Duration = Duration::from_secs(30);

/// The catalogue's index.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Index {
    pub format: String,
    pub version: u64,
    /// Each pattern, as JSON: one the app cannot read is left out.
    pub patterns: Vec<Value>,
}

/// A pattern of the index.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    /// The pattern file, beside the index.
    pub file: String,
    /// Its pieces picture, beside the index.
    pub picture: String,
    /// The pattern file's size.
    pub bytes: u64,
    /// The pattern file's SHA-256, in lower-case hex.
    pub sha256: String,
    pub manifest: Manifest,
}

impl Entry {
    /// Ids and file names are plain names: they never leave the catalogue.
    fn is_valid(&self) -> bool {
        let id = !self.id.is_empty()
            && self
                .id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        id && is_plain(&self.file) && is_plain(&self.picture) && self.sha256.len() == 64
    }
}

/// A file name of the catalogue's folder: letters, digits, `-`, `_` and
/// `.`, not starting with a dot.
fn is_plain(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

/// A pattern of the catalogue, as listed.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OnlinePattern {
    pub id: String,
    pub name: String,
    pub kind: PatternKind,
    pub template: Option<String>,
    pub object: bool,
    pub to_measure: bool,
    pub fabric: Fabric,
    pub color: String,
    pub chart: Option<SizeChart>,
    pub sizes: Vec<String>,
    pub pieces: usize,
    /// Its pieces picture, beside the index.
    pub picture: String,
    pub bytes: u64,
    /// The Rustle3D version that wrote it.
    pub app_version: String,
    /// Written by a newer Rustle3D: it cannot be added yet.
    pub newer_app: bool,
    /// The name of the library pattern downloaded from it, if any.
    pub added: Option<String>,
    /// The catalogue's file changed since it was downloaded.
    pub update: bool,
}

/// Whether the dotted version `a` is newer than `b` (26.12.10 is newer
/// than 26.12.9); false if either is not a version.
pub fn is_newer(a: &str, b: &str) -> bool {
    let parse = |v: &str| -> Option<Vec<u64>> { v.split('.').map(|p| p.parse().ok()).collect() };
    let (Some(x), Some(y)) = (parse(a), parse(b)) else {
        return false;
    };
    for i in 0..x.len().max(y.len()) {
        let p = x.get(i).copied().unwrap_or(0);
        let q = y.get(i).copied().unwrap_or(0);
        if p != q {
            return p > q;
        }
    }
    false
}

/// The SHA-256 of `bytes`, in lower-case hex.
pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn unreachable(what: &str, e: impl std::fmt::Display) -> WorkspaceError {
    WorkspaceError::OnlineUnreachable {
        detail: format!("{what}: {e}"),
    }
}

fn invalid(detail: impl Into<String>) -> WorkspaceError {
    WorkspaceError::OnlineInvalid {
        detail: detail.into(),
    }
}

/// Where the catalogue is read from.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Source {
    /// The folder of the index's URL, ending in `/`.
    Url(String),
    /// A folder holding `index.json`.
    Folder(PathBuf),
}

/// The online catalogue.
#[derive(Clone, Debug)]
pub struct OnlineLibrary {
    source: Source,
}

/// The environment variable that replaces the site's catalogue, to try
/// one before uploading it.
pub const SOURCE_VAR: &str = "RUSTLE3D_ONLINE_LIBRARY";

impl Default for OnlineLibrary {
    /// The site's catalogue, unless [`SOURCE_VAR`] names another.
    fn default() -> Self {
        match std::env::var(SOURCE_VAR) {
            Ok(source) if !source.trim().is_empty() => Self::new(source.trim()),
            _ => Self::new(DEFAULT_SOURCE),
        }
    }
}

impl OnlineLibrary {
    /// The catalogue at `source`: the URL of its index (or of its folder),
    /// or a folder holding `index.json` (or that file).
    pub fn new(source: &str) -> Self {
        let source = if source.starts_with("https://") || source.starts_with("http://") {
            let folder = match source.rfind('/') {
                Some(i) if source.ends_with(".json") => &source[..=i],
                _ => source.trim_end_matches('/'),
            };
            let folder = if folder.ends_with('/') {
                folder.to_owned()
            } else {
                format!("{folder}/")
            };
            Source::Url(folder)
        } else {
            let path = PathBuf::from(source);
            let folder = if path.extension().is_some_and(|e| e == "json") {
                path.parent().map(Path::to_path_buf).unwrap_or_default()
            } else {
                path
            };
            Source::Folder(folder)
        };
        Self { source }
    }

    /// The file `name` of the catalogue, at most `limit` bytes.
    fn fetch(&self, name: &str, limit: u64) -> Result<Vec<u8>, WorkspaceError> {
        if !is_plain(name) {
            return Err(invalid(format!("`{name}` is not a file of the catalogue")));
        }
        let bytes = match &self.source {
            Source::Url(folder) => {
                let url = format!("{folder}{name}");
                let agent: ureq::Agent = ureq::Agent::config_builder()
                    .timeout_global(Some(TIMEOUT))
                    // Never sent on to an unprotected address.
                    .https_only(folder.starts_with("https://"))
                    .user_agent("Rustle3D")
                    .build()
                    .into();
                let mut response = agent.get(&url).call().map_err(|e| unreachable(&url, e))?;
                response
                    .body_mut()
                    .with_config()
                    .limit(limit + 1)
                    .read_to_vec()
                    .map_err(|e| match e {
                        ureq::Error::BodyExceedsLimit(_) => {
                            invalid(format!("{name} is over {} KB", limit / 1024))
                        }
                        e => unreachable(&url, e),
                    })?
            }
            Source::Folder(folder) => {
                let path = folder.join(name);
                let file = fs::File::open(&path).map_err(|e| WorkspaceError::Read {
                    path: path.display().to_string(),
                    detail: e.to_string(),
                })?;
                let mut bytes = Vec::new();
                file.take(limit + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|e| WorkspaceError::Read {
                        path: path.display().to_string(),
                        detail: e.to_string(),
                    })?;
                bytes
            }
        };
        if bytes.len() as u64 > limit {
            return Err(invalid(format!("{name} is over {} KB", limit / 1024)));
        }
        Ok(bytes)
    }

    /// The patterns of the index the app can read.
    pub fn entries(&self) -> Result<Vec<Entry>, WorkspaceError> {
        let bytes = self.fetch(INDEX, MAX_INDEX)?;
        let index: Value =
            serde_json::from_slice(&bytes).map_err(|e| invalid(format!("{INDEX}: {e}")))?;
        if index.get("format").and_then(Value::as_str) != Some(FORMAT) {
            return Err(invalid(format!("{INDEX} is not a {FORMAT}")));
        }
        match index.get("version").and_then(Value::as_u64) {
            Some(VERSION) => {}
            Some(v) if v > VERSION => return Err(WorkspaceError::OnlineNewer),
            _ => return Err(invalid(format!("{INDEX} has no known version"))),
        }
        let index: Index =
            serde_json::from_value(index).map_err(|e| invalid(format!("{INDEX}: {e}")))?;
        let mut out: Vec<Entry> = Vec::new();
        for entry in index.patterns {
            let Ok(entry) = serde_json::from_value::<Entry>(entry) else {
                continue;
            };
            if entry.is_valid() && !out.iter().any(|e| e.id == entry.id) {
                out.push(entry);
            }
        }
        Ok(out)
    }

    /// The catalogue's patterns, with what the user's `library` holds of
    /// them.
    pub fn list(&self, library: &PatternLibrary) -> Result<Vec<OnlinePattern>, WorkspaceError> {
        let mine = library.list();
        let here = env!("CARGO_PKG_VERSION");
        Ok(self
            .entries()?
            .into_iter()
            .map(|e| {
                let added = mine
                    .iter()
                    .find(|p| p.online.as_ref().is_some_and(|o| o.id == e.id));
                let m = e.manifest;
                OnlinePattern {
                    newer_app: is_newer(&m.app_version, here),
                    added: added.map(|p| p.name.clone()),
                    update: added
                        .and_then(|p| p.online.as_ref())
                        .is_some_and(|o| o.sha256 != e.sha256),
                    id: e.id,
                    name: m.name,
                    kind: m.kind,
                    template: m.template,
                    object: m.object,
                    to_measure: m.to_measure,
                    fabric: m.fabric,
                    color: m.color,
                    chart: m.chart,
                    sizes: m.sizes,
                    pieces: m.pieces,
                    picture: e.picture,
                    bytes: e.bytes,
                    app_version: m.app_version,
                }
            })
            .collect())
    }

    /// The picture `name` of the catalogue (an [`OnlinePattern`]'s
    /// `picture`): a PNG.
    pub fn picture(&self, name: &str) -> Result<Vec<u8>, WorkspaceError> {
        let bytes = self.fetch(name, MAX_PICTURE)?;
        if r3d_io::preview::png_size(bytes.as_slice()).is_none() {
            return Err(invalid(format!("{name} is not a PNG")));
        }
        Ok(bytes)
    }

    /// Download the pattern `id` into the user's `library` (replacing the
    /// one downloaded from it before, under its name there).
    pub fn download(
        &self,
        id: &str,
        library: &PatternLibrary,
    ) -> Result<LibraryPattern, WorkspaceError> {
        let entry = self
            .entries()?
            .into_iter()
            .find(|e| e.id == id)
            .ok_or_else(|| WorkspaceError::NotOnline { id: id.to_owned() })?;
        if is_newer(&entry.manifest.app_version, env!("CARGO_PKG_VERSION")) {
            return Err(WorkspaceError::OnlinePatternNewer {
                version: entry.manifest.app_version,
            });
        }
        let bytes = self.fetch(&entry.file, MAX_PATTERN.min(entry.bytes))?;
        let sum = sha256(&bytes);
        if bytes.len() as u64 != entry.bytes || sum != entry.sha256 {
            return Err(invalid(format!(
                "{} is not the file the index describes",
                entry.file
            )));
        }
        let tmp = tempdir_in(library)?;
        let archive = tmp.join(&entry.file);
        let result = fs::write(&archive, &bytes)
            .map_err(|e| WorkspaceError::Write {
                path: archive.display().to_string(),
                detail: e.to_string(),
            })
            .and_then(|()| {
                library.import_online(
                    &archive,
                    Origin {
                        id: entry.id,
                        sha256: sum,
                    },
                )
            });
        let _ = fs::remove_dir_all(&tmp);
        result
    }
}

/// A new folder for a download, beside the library's patterns.
fn tempdir_in(library: &PatternLibrary) -> Result<PathBuf, WorkspaceError> {
    let dir = library
        .dir()
        .join(format!(".download-{}.tmp", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|e| WorkspaceError::Write {
        path: dir.display().to_string(),
        detail: e.to_string(),
    })?;
    Ok(dir)
}

/// Build a catalogue in the folder `out` from the pattern files `files`:
/// each checked as an import checks it, copied with its pieces picture,
/// and listed in `index.json` in the order given. Returns the index.
pub fn build(files: &[PathBuf], out: &Path) -> Result<Index, WorkspaceError> {
    let write = |path: &Path, bytes: &[u8]| {
        fs::write(path, bytes).map_err(|e| WorkspaceError::Write {
            path: path.display().to_string(),
            detail: e.to_string(),
        })
    };
    fs::create_dir_all(out).map_err(|e| WorkspaceError::Write {
        path: out.display().to_string(),
        detail: e.to_string(),
    })?;
    let mut patterns = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    for file in files {
        let (manifest, picture) = pattern_file::summary(file)?;
        let stem = file
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let id = catalogue_id(&stem);
        if id.is_empty() || ids.contains(&id) {
            return Err(invalid(format!(
                "{}: its id `{id}` is empty or taken",
                file.display()
            )));
        }
        let bytes = fs::read(file).map_err(|e| WorkspaceError::Read {
            path: file.display().to_string(),
            detail: e.to_string(),
        })?;
        let entry = Entry {
            id: id.clone(),
            file: format!("{id}.{}", pattern_file::EXTENSION),
            picture: format!("{id}.png"),
            bytes: bytes.len() as u64,
            sha256: sha256(&bytes),
            manifest,
        };
        write(&out.join(&entry.file), &bytes)?;
        write(&out.join(&entry.picture), &picture)?;
        patterns.push(json!(entry));
        ids.push(id);
    }
    let index = Index {
        format: FORMAT.into(),
        version: VERSION,
        patterns,
    };
    let text = serde_json::to_vec_pretty(&index).map_err(|e| invalid(e.to_string()))?;
    write(&out.join(INDEX), &text)?;
    Ok(index)
}

/// A file name made a catalogue id: lower-case ASCII letters and digits,
/// `-` for anything else, accents dropped (`Robe Été` → `robe-ete`).
pub fn catalogue_id(name: &str) -> String {
    let mut id = String::new();
    for c in name.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' | 'ì' => 'i',
            'ô' | 'ö' | 'ó' | 'ò' | 'õ' => 'o',
            'û' | 'ü' | 'ú' | 'ù' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            c => c,
        };
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            id.push(c);
        } else if !id.is_empty() && !id.ends_with('-') {
            id.push('-');
        }
    }
    id.trim_end_matches('-').to_owned()
}

// Through the command layer: actions, since they read the network and
// write the user's library folder.

/// The patterns of the online catalogue.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LibraryOnline {}

impl Described for LibraryOnline {
    const SUMMARY: &'static str = "The patterns of the online catalogue (the Rustle3D site's, or `r3d --online-library <url or folder>`): each with its id, name, kind, template, sizes, size chart, fabric, colour, pieces, picture file, size in bytes, the app version that wrote it, `newer_app` (it needs a newer Rustle3D), `added` (the name of the library pattern downloaded from it, if any) and `update` (the catalogue's file changed since). Add one with library.download.";
}

impl ActionSpec for LibraryOnline {
    const READS_ONLY: bool = true;

    fn run(&self, ws: &mut Workspace) -> Result<Value, WorkspaceError> {
        let patterns = ws.online().list(&ws.patterns()?)?;
        Ok(json!({ "patterns": patterns }))
    }
}

/// Download a pattern of the online catalogue into the user's library.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LibraryDownload {
    /// Its id in the catalogue (see library.online).
    pub id: String,
}

impl Described for LibraryDownload {
    const SUMMARY: &'static str = "Download a pattern of the online catalogue (see library.online) into the user's library, after checking its size and SHA-256 against the catalogue and its pattern file's manifest; it takes a numbered name when its own is taken, and replaces the pattern downloaded from it before (an update) under the name the user gave it. Then library.add adds it to the project. Returns it as library.list lists it.";
}

impl ActionSpec for LibraryDownload {
    const READS_ONLY: bool = true;

    fn run(&self, ws: &mut Workspace) -> Result<Value, WorkspaceError> {
        let added = ws.online().download(&self.id, &ws.patterns()?)?;
        Ok(json!(added))
    }
}
