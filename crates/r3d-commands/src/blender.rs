//! Conversions done by the Blender installed on the user's computer
//! (spec 59): Rustle3D hands it a glTF file and runs it without a window.
//! Rustle3D neither reads nor writes the closed formats itself, and ships
//! no Blender.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use crate::workspace::WorkspaceError;

/// The environment variable naming the Blender program to use, before the
/// usual places.
pub const PROGRAM_VAR: &str = "RUSTLE3D_BLENDER";

/// The script Blender runs: opens a GLB, saves an FBX.
const TO_FBX: &str = include_str!("blender_to_fbx.py");

/// A conversion takes a few seconds; past this, Blender is stopped.
const TIME_LIMIT: Duration = Duration::from_secs(300);

/// The Blender to use: [`PROGRAM_VAR`]'s if set, else the newest one
/// installed in the system's usual place, else the one on the `PATH`.
pub fn find() -> Option<PathBuf> {
    if let Some(set) = std::env::var_os(PROGRAM_VAR).filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(set)).filter(|p| p.is_file());
    }
    installed().or_else(|| {
        let name = format!("blender{}", std::env::consts::EXE_SUFFIX);
        std::env::split_paths(&std::env::var_os("PATH")?)
            .map(|dir| dir.join(&name))
            .find(|p| p.is_file())
    })
}

#[cfg(windows)]
fn installed() -> Option<PathBuf> {
    newest(&PathBuf::from(std::env::var_os("ProgramFiles")?).join("Blender Foundation"))
}

#[cfg(target_os = "macos")]
fn installed() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    std::iter::once(PathBuf::from("/"))
        .chain(home)
        .map(|root| root.join("Applications/Blender.app/Contents/MacOS/Blender"))
        .find(|p| p.is_file())
}

#[cfg(not(any(windows, target_os = "macos")))]
fn installed() -> Option<PathBuf> {
    None
}

/// The program of the highest version among the `Blender X.Y` folders of
/// `dir`. A folder may be left without its program by an uninstall.
#[cfg(any(windows, test))]
fn newest(dir: &Path) -> Option<PathBuf> {
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let version: Vec<u32> = name
                .strip_prefix("Blender ")?
                .split('.')
                .map(|part| part.parse().ok())
                .collect::<Option<_>>()?;
            let program = entry.path().join("blender.exe");
            program.is_file().then_some((version, program))
        })
        .max()
        .map(|(_, program)| program)
}

/// The GLB file `glb` as an FBX file, its images inside.
pub fn to_fbx(glb: &[u8]) -> Result<Vec<u8>, WorkspaceError> {
    let program = find().ok_or(WorkspaceError::NoBlender)?;
    let folder = WorkFolder::new().map_err(failed)?;
    let [script, source, target, log] =
        ["to_fbx.py", "garment.glb", "garment.fbx", "log.txt"].map(|name| folder.0.join(name));
    fs::write(&script, TO_FBX).map_err(failed)?;
    fs::write(&source, glb).map_err(failed)?;
    let said = fs::File::create(&log).map_err(failed)?;

    let mut command = Command::new(program);
    command
        // The user's own start-up file and add-ons stay out of it.
        .args(["--background", "--factory-startup"])
        .args(["--python-exit-code", "1", "--python"])
        .arg(&script)
        .arg("--")
        .args([&source, &target])
        .stdin(Stdio::null())
        .stdout(said.try_clone().map_err(failed)?)
        .stderr(said);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command.spawn().map_err(failed)?;
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(failed)? {
            break status;
        }
        if start.elapsed() > TIME_LIMIT {
            // Already gone if it cannot be stopped.
            let _ = child.kill();
            let _ = child.wait();
            return Err(failed("no answer"));
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    if !status.success() {
        return Err(failed(last_words(&log).unwrap_or(status.to_string())));
    }
    fs::read(&target).map_err(failed)
}

fn failed(detail: impl ToString) -> WorkspaceError {
    WorkspaceError::BlenderFailed {
        detail: detail.to_string(),
    }
}

/// The last error line Blender printed.
fn last_words(log: &Path) -> Option<String> {
    let text = String::from_utf8_lossy(&fs::read(log).ok()?).into_owned();
    text.lines()
        .rev()
        .map(str::trim)
        .find(|l| l.contains("Error"))
        .map(str::to_owned)
}

/// A folder of our own for files on the way, deleted afterwards.
pub(crate) struct WorkFolder(PathBuf);

impl WorkFolder {
    pub(crate) fn path(&self) -> &Path {
        &self.0
    }

    pub(crate) fn new() -> std::io::Result<Self> {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let since = std::time::SystemTime::UNIX_EPOCH
            .elapsed()
            .map_or(0, |d| d.as_nanos());
        let name = format!("rustle3d-work-{}-{n}-{since}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        // Fails if it exists: never a folder someone else prepared.
        fs::create_dir(&dir)?;
        Ok(Self(dir))
    }
}

impl Drop for WorkFolder {
    fn drop(&mut self) {
        // A file still held is left to the system's own cleaning.
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_blender_with_its_program_is_chosen() {
        let tmp = tempfile::tempdir().unwrap();
        for (version, program) in [("4.2", true), ("5.3", true), ("5.10", true), ("6.0", false)] {
            let dir = tmp.path().join(format!("Blender {version}"));
            fs::create_dir(&dir).unwrap();
            if program {
                fs::write(dir.join("blender.exe"), "").unwrap();
            }
        }
        fs::create_dir(tmp.path().join("Blender notes")).unwrap();
        let found = newest(tmp.path()).unwrap();
        assert!(found.ends_with(Path::new("Blender 5.10").join("blender.exe")));
        assert_eq!(newest(&tmp.path().join("missing")), None);
    }
}
