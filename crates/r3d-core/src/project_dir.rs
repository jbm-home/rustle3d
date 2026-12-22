//! Project folders on disk.
//!
//! ```text
//! MySkirt.r3d/
//!  ├─ project.json   the document
//!  ├─ avatars/       imported avatar meshes
//!  ├─ exports/       default output location
//!  └─ .r3d-cache/    derived data, safe to delete
//! ```

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write as _};
use std::path::{Component, Path, PathBuf};

use crate::file::{self, FileError, LoadedProject};
use crate::model::Project;

pub const PROJECT_FILE: &str = "project.json";
pub const SUBDIRS: [&str; 2] = ["avatars", "exports"];
const TMP_FILE: &str = ".project.json.tmp";

/// Accept either the project folder or its `project.json`.
pub fn resolve(path: &Path) -> PathBuf {
    if path.file_name().is_some_and(|n| n == PROJECT_FILE) && path.is_file() {
        path.parent().map(Path::to_path_buf).unwrap_or_default()
    } else {
        path.to_path_buf()
    }
}

/// Where the file or folder `relative` of the project folder `dir` is,
/// whether it exists or not. Every access inside a project goes through
/// here: the folder may come from anyone, so a path that is not made of
/// plain names is refused, and so is one through a link (a symbolic link,
/// a Windows junction), which could lead to the user's other files or to
/// a network share. The links are found without following them: only
/// looking at a file on a share already tells it who the user is.
pub fn inside(dir: &Path, relative: &str) -> Result<PathBuf, FileError> {
    let outside = || FileError::OutsideProject {
        path: relative.to_owned(),
    };
    if relative.is_empty() {
        return Err(outside());
    }
    let mut path = dir.to_path_buf();
    for part in Path::new(relative).components() {
        let Component::Normal(name) = part else {
            return Err(outside());
        };
        path.push(name);
        if fs::symlink_metadata(&path).is_ok_and(|m| m.is_symlink()) {
            return Err(outside());
        }
    }
    Ok(path)
}

/// Create a new project folder. Fails if `dir` exists and is not empty.
pub fn create(dir: &Path, project: &Project) -> Result<(), FileError> {
    if dir.exists() {
        let mut entries = fs::read_dir(dir).map_err(|e| FileError::io(dir, e))?;
        if entries.next().is_some() {
            return Err(FileError::AlreadyExists {
                path: dir.to_path_buf(),
            });
        }
    }
    for sub in SUBDIRS {
        let p = dir.join(sub);
        fs::create_dir_all(&p).map_err(|e| FileError::io(p, e))?;
    }
    save(dir, project)
}

/// Save atomically: write a temporary file, then rename it over
/// `project.json`, so a crash never leaves a truncated document.
pub fn save(dir: &Path, project: &Project) -> Result<(), FileError> {
    let json = file::to_json(project)?;
    let tmp = dir.join(TMP_FILE);
    write_new(&tmp, json.as_bytes()).map_err(|e| FileError::io(&tmp, e))?;
    let target = dir.join(PROJECT_FILE);
    fs::rename(&tmp, &target).map_err(|e| FileError::io(target, e))
}

/// Write a file of our own at `path`, in place of what an interrupted
/// save left there. Never through a link: a received folder could hold one
/// under this name, leading to any of the user's files.
fn write_new(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?
        .write_all(bytes)
}

/// Load (and migrate) the project in `dir`.
pub fn load(dir: &Path) -> Result<LoadedProject, FileError> {
    let path = inside(&resolve(dir), PROJECT_FILE)?;
    let text = fs::read_to_string(&path).map_err(|e| FileError::io(&path, e))?;
    file::from_json(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_save_load() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Skirt.r3d");
        let p = Project::new("Skirt");
        create(&dir, &p).unwrap();
        assert!(dir.join("avatars").is_dir());
        assert!(dir.join("exports").is_dir());
        assert_eq!(load(&dir).unwrap().project, p);
        assert_eq!(load(&dir.join(PROJECT_FILE)).unwrap().project, p);
        assert!(matches!(
            create(&dir, &p),
            Err(FileError::AlreadyExists { .. })
        ));
    }

    #[test]
    fn paths_stay_inside() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        assert_eq!(inside(dir, "a/b.svg").unwrap(), dir.join("a/b.svg"));
        for bad in ["", "../x", "a/../../x", "/tmp/x", "./x"] {
            assert!(
                matches!(inside(dir, bad), Err(FileError::OutsideProject { .. })),
                "{bad}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn links_are_not_followed() {
        use std::os::unix::fs::symlink;
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("P.r3d");
        let p = Project::new("P");
        create(&dir, &p).unwrap();
        let mine = tmp.path().join("mine.txt");
        fs::write(&mine, "keep").unwrap();
        // To a file, to a folder, to nothing, and through a folder.
        symlink(&mine, dir.join("file.png")).unwrap();
        symlink(tmp.path(), dir.join("folder")).unwrap();
        symlink("/nowhere/at/all", dir.join("dangling")).unwrap();
        for bad in ["file.png", "folder", "folder/mine.txt", "dangling"] {
            assert!(
                matches!(inside(&dir, bad), Err(FileError::OutsideProject { .. })),
                "{bad}"
            );
        }
        // Saving replaces a link under its temporary file's name.
        symlink(&mine, dir.join(TMP_FILE)).unwrap();
        save(&dir, &p).unwrap();
        assert_eq!(fs::read_to_string(&mine).unwrap(), "keep");
        assert!(!dir.join(PROJECT_FILE).is_symlink());
        // A project.json that is a link is not opened.
        fs::rename(dir.join(PROJECT_FILE), tmp.path().join("p.json")).unwrap();
        symlink(tmp.path().join("p.json"), dir.join(PROJECT_FILE)).unwrap();
        assert!(matches!(load(&dir), Err(FileError::OutsideProject { .. })));
    }

    #[test]
    fn missing_project_is_an_error_not_a_panic() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(matches!(load(tmp.path()), Err(FileError::Io { .. })));
    }
}
