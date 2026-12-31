//! Project versions (docs/specs/44): states of the project the user saves
//! when they choose, to come back to later.
//!
//! A version is a folder `versions/<id>/` in the project folder holding
//! `project.json`, the document as saved then (byte for byte what the
//! project's own file would be), and `version.json`, its name and date.
//! Plain JSON, so versions diff and commit like the project. The files a
//! document names (bodies, prints, imports) are never overwritten in the
//! project folder, so a version finds them where it left them; the drape
//! cache is not kept.

use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use r3d_core::{file, project_dir};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::actions::ActionSpec;
use crate::spec::Described;
use crate::workspace::{Workspace, WorkspaceError};

/// The folder of versions in a project folder.
const VERSIONS: &str = "versions";
/// A version's document and its own file.
const DOCUMENT: &str = "project.json";
const META: &str = "version.json";

/// A saved version, as listed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Version {
    /// Its folder's name: the UTC time it was saved
    /// (`2026-12-03T14-05-22Z`, `-2`, `-3`… when that second is taken).
    pub id: String,
    #[serde(flatten)]
    pub meta: Meta,
}

/// A version's own file, `version.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meta {
    /// The name the user gave; absent: the front-end shows the date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// When it was saved, UTC, RFC 3339 (`2026-12-03T14:05:22Z`).
    pub saved_at: String,
    /// Kept by the app before going back to this other version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
}

impl Workspace {
    /// The project's versions, the newest first. Folders that are not
    /// versions (no readable `version.json`) are left out.
    pub fn versions(&self) -> Vec<Version> {
        let mut out: Vec<Version> = project_dir::inside(self.dir(), VERSIONS)
            .ok()
            .and_then(|dir| fs::read_dir(dir).ok())
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let id = entry
                    .file_name()
                    .to_str()
                    .filter(|id| valid_id(id))?
                    .to_owned();
                let meta = self.read(&format!("{VERSIONS}/{id}/{META}")).ok()?;
                let meta = serde_json::from_slice(&meta).ok()?;
                Some(Version { id, meta })
            })
            .collect();
        // Ids of one second differ by their `-N`: shorter first, then in
        // order.
        out.sort_by(|a, b| {
            (&b.meta.saved_at, b.id.len(), &b.id).cmp(&(&a.meta.saved_at, a.id.len(), &a.id))
        });
        out
    }

    /// Save the document as it is now as a new version.
    pub fn save_version(
        &self,
        name: Option<&str>,
        before: Option<&str>,
    ) -> Result<Version, WorkspaceError> {
        let document = file::to_json(self.session().project())?;
        let (saved_at, stamp) = now();
        let mut id = stamp.clone();
        for k in 2.. {
            if !project_dir::inside(self.dir(), &format!("{VERSIONS}/{id}"))?.exists() {
                break;
            }
            id = format!("{stamp}-{k}");
        }
        let meta = Meta {
            name: name
                .map(str::trim)
                .filter(|n| !n.is_empty())
                .map(str::to_owned),
            saved_at,
            before: before.map(str::to_owned),
        };
        let text = serde_json::to_string_pretty(&meta).map_err(|e| WorkspaceError::Write {
            path: META.to_owned(),
            detail: e.to_string(),
        })?;
        // The document first: a folder without `version.json` is not listed.
        let folder = format!("{VERSIONS}/{id}");
        self.write(&format!("{folder}/{DOCUMENT}"), document.as_bytes())?;
        self.write(&format!("{folder}/{META}"), format!("{text}\n").as_bytes())?;
        Ok(Version { id, meta })
    }

    /// Go back to version `id`: the document as it is now is kept as a
    /// version first (unless a version already holds it), then the
    /// version's document, migrated if it is older, takes its place. The
    /// undo history starts again. Returns the id of the version that holds
    /// the state left.
    pub fn restore_version(&mut self, id: &str) -> Result<String, WorkspaceError> {
        let missing = || WorkspaceError::NoVersion { id: id.to_owned() };
        if !valid_id(id) || !self.versions().iter().any(|v| v.id == id) {
            return Err(missing());
        }
        let bytes = self.read(&format!("{VERSIONS}/{id}/{DOCUMENT}"))?;
        let text = String::from_utf8(bytes).map_err(|_| missing())?;
        let project = file::from_json(&text)?.project;
        let now = file::to_json(self.session().project())?;
        let held = self.versions().into_iter().find(|v| {
            self.read(&format!("{VERSIONS}/{}/{DOCUMENT}", v.id))
                .is_ok_and(|d| d == now.as_bytes())
        });
        let kept = match held {
            Some(v) => v.id,
            None => self.save_version(None, Some(id))?.id,
        };
        crate::bodies::load(self.dir(), &project);
        self.session_mut().replace(project);
        Ok(kept)
    }
}

/// A version id names a folder: letters, digits and `-` only.
fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// The time now, UTC: as RFC 3339 and as a file name.
pub(crate) fn now() -> (String, String) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    let (y, mo, d) = civil(secs / 86_400);
    let (h, mi, s) = (secs / 3600 % 24, secs / 60 % 60, secs % 60);
    (
        format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}Z"),
        format!("{y:04}-{mo:02}-{d:02}T{h:02}-{mi:02}-{s:02}Z"),
    )
}

/// The proleptic Gregorian date `days` days after 1970-01-01 (H. Hinnant,
/// "chrono-Compatible Low-Level Date Algorithms", `civil_from_days`).
fn civil(days: u64) -> (u64, u64, u64) {
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + u64::from(m <= 2);
    (y, m, d)
}

/// Save the project as it is now as a version.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VersionSave {
    /// The version's name ("before the collar"). Omitted or blank: none,
    /// and the version is shown by its date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl Described for VersionSave {
    const SUMMARY: &'static str = "Save the project as it is now as a version, to come back to later with version.restore (the pattern, the body and every setting; not the drape, which is computed again). Versions live in the project folder's versions/ as plain JSON. Returns the version: its id, name and date (UTC).";
}

impl ActionSpec for VersionSave {
    fn run(&self, ws: &mut Workspace) -> Result<Value, WorkspaceError> {
        Ok(json!(ws.save_version(self.name.as_deref(), None)?))
    }
}

/// List the project's versions.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VersionList {}

impl Described for VersionList {
    const SUMMARY: &'static str = "The project's saved versions, the newest first: each its id, name (absent: none given), date saved (UTC, RFC 3339) and, for a version kept on going back to another, `before`: that other version's id.";
}

impl ActionSpec for VersionList {
    fn run(&self, ws: &mut Workspace) -> Result<Value, WorkspaceError> {
        Ok(json!({ "versions": ws.versions() }))
    }
}

/// Go back to a saved version.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VersionRestore {
    /// The version's id (see version.list).
    pub id: String,
}

impl Described for VersionRestore {
    const SUMMARY: &'static str = "Bring the project back to a saved version (see version.list). The project as it is now is kept as a version first (unless one already holds it), so nothing is lost; a version saved by an older Rustle3D is migrated. Not undoable: the undo history starts again, and the state left is brought back by restoring the version kept. Returns `restored` and `kept`, the id of the version holding the state left.";
}

impl ActionSpec for VersionRestore {
    fn run(&self, ws: &mut Workspace) -> Result<Value, WorkspaceError> {
        let kept = ws.restore_version(&self.id)?;
        Ok(json!({ "restored": self.id, "kept": kept }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::Command;
    use crate::step::Step;

    fn rename(ws: &mut Workspace, name: &str) {
        let cmd: Command =
            serde_json::from_value(json!({"type": "project.rename", "name": name})).unwrap();
        ws.run_step(&Step::Command(cmd)).unwrap();
    }

    #[test]
    fn dates_are_civil() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(11_016), (2000, 2, 29));
        assert_eq!(civil(20_790), (2026, 12, 3));
    }

    #[test]
    fn save_list_and_restore() {
        let tmp = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(&tmp.path().join("P.r3d"), "Before").unwrap();
        let first = ws.save_version(Some("  before the collar "), None).unwrap();
        assert_eq!(first.meta.name.as_deref(), Some("before the collar"));
        let unnamed = ws.save_version(Some(" "), None).unwrap();
        assert_eq!(unnamed.meta.name, None);
        assert_ne!(first.id, unnamed.id);
        let ids: Vec<_> = ws.versions().into_iter().map(|v| v.id).collect();
        assert_eq!(ids, [unnamed.id.clone(), first.id.clone()]);

        rename(&mut ws, "After");
        assert!(ws.session().history().undo_len() > 0);
        let kept = ws.restore_version(&first.id).unwrap();
        assert_eq!(ws.session().project().name(), "Before");
        assert_eq!(ws.session().history().undo_len(), 0);
        assert!(ws.session().is_dirty());
        let versions = ws.versions();
        assert_eq!(versions.len(), 3);
        assert_eq!(versions[0].id, kept);
        assert_eq!(versions[0].meta.before.as_deref(), Some(first.id.as_str()));

        // Going back to what was left: the state now is already held (by
        // the newest version holding it), so nothing new is kept.
        assert_eq!(ws.restore_version(&kept).unwrap(), unnamed.id);
        assert_eq!(ws.session().project().name(), "After");
        assert_eq!(ws.versions().len(), 3);
    }

    #[test]
    fn older_versions_are_migrated_and_bad_ids_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(&tmp.path().join("P.r3d"), "P").unwrap();
        let old = ws.save_version(None, None).unwrap();
        let golden = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../r3d-core/tests/golden/v1/sample.json"
        );
        let text = fs::read_to_string(golden).unwrap();
        fs::write(ws.dir().join(VERSIONS).join(&old.id).join(DOCUMENT), &text).unwrap();
        ws.restore_version(&old.id).unwrap();
        let expected = file::from_json(&text).unwrap().project;
        assert_eq!(ws.session().project(), &expected);

        for bad in ["", "..", "../P.r3d", "nope"] {
            assert!(
                matches!(
                    ws.restore_version(bad),
                    Err(WorkspaceError::NoVersion { .. })
                ),
                "{bad}"
            );
        }
        // A version newer than the app is refused, and nothing changes.
        let newer = ws.save_version(None, None).unwrap();
        let path = ws.dir().join(VERSIONS).join(&newer.id).join(DOCUMENT);
        let doc = fs::read_to_string(&path).unwrap();
        let bumped = doc.replacen(
            &format!("\"schema_version\": {}", r3d_core::file::SCHEMA_VERSION),
            "\"schema_version\": 9999",
            1,
        );
        fs::write(&path, bumped).unwrap();
        let count = ws.versions().len();
        assert!(matches!(
            ws.restore_version(&newer.id),
            Err(WorkspaceError::File(file::FileError::TooNew { .. }))
        ));
        assert_eq!(ws.versions().len(), count);
    }

    #[test]
    fn actions_round_trip() {
        let tmp = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(&tmp.path().join("P.r3d"), "P").unwrap();
        let step = |v: Value| Step::from_value(v).unwrap();
        let saved = ws
            .run_step(&step(json!({"type": "version.save", "name": "one"})))
            .unwrap();
        let listed = ws.run_step(&step(json!({"type": "version.list"}))).unwrap();
        assert_eq!(listed["versions"][0]["name"], "one");
        assert_eq!(listed["versions"][0]["id"], saved["id"]);
        let restored = ws
            .run_step(&step(json!({"type": "version.restore", "id": saved["id"]})))
            .unwrap();
        assert_eq!(restored["kept"], saved["id"]);
    }
}
