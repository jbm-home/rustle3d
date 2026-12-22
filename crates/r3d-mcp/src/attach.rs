//! Attached mode (docs/specs/09-mcp-connector.md): the desktop app serves
//! its open project to agents, so the user sees every change live and can
//! undo it. Several agents may be connected at once (a desktop assistant
//! starts one server for its chat and another for its coding sessions);
//! their calls take turns on the one project. The app listens on a local
//! TCP port (loopback only) and writes the port and a secret token to
//! `agent.json` in its support folder; `r3d mcp --attach`
//! ([`crate::relay`]) reads that file, connects, sends the token and passes
//! the agent's calls on. Nothing listens until the user allows agents in
//! the app, and they can disconnect them at any time.

use std::hash::{BuildHasher, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rmcp::ServiceExt;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;
use tokio::task::JoinSet;

use crate::activity::Activities;
use crate::{ServeError, Server};

/// The file the app writes in its support folder while it accepts agents.
pub const ENDPOINT_FILE: &str = "agent.json";
/// The first line a client sends: this word, a space, the token.
pub(crate) const HELLO: &str = "R3D-ATTACH";
/// The longest first line read (bytes).
const MAX_HELLO: u64 = 128;
/// How long a client has to say hello.
const HELLO_TIMEOUT: Duration = Duration::from_secs(5);

/// Where and how to reach the app.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Endpoint {
    pub port: u16,
    pub token: String,
    /// The app's process, for information.
    pub pid: u32,
    /// The open project's name, for information.
    pub project: String,
}

/// What the app shows about agents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentState {
    /// Listening; no agent yet.
    Waiting,
    /// At least one agent is connected.
    Connected,
}

struct Shared {
    /// Agents connected now.
    connected: AtomicUsize,
    disconnect: Notify,
    stop: Notify,
}

/// The app's side: accepts agents until dropped.
pub struct Host {
    shared: Arc<Shared>,
    activities: Activities,
    thread: Option<std::thread::JoinHandle<()>>,
    file: PathBuf,
    token: String,
}

impl std::fmt::Debug for Host {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Host").field("file", &self.file).finish()
    }
}

/// A token nobody else can guess: the process's random hashing keys
/// (seeded by the OS) over the time and the process id.
fn new_token() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    (0..2)
        .map(|i| {
            let mut h = std::collections::hash_map::RandomState::new().build_hasher();
            h.write_u128(now);
            h.write_u32(std::process::id());
            h.write_u8(i);
            format!("{:016x}", h.finish())
        })
        .collect()
}

/// Write `file` for this user alone: who reads the token can work on the
/// open project, and on a shared machine the folder may be open to others.
/// Replaced rather than rewritten, as a file keeps the rights it was made
/// with. (On Windows the user's folders are closed to the others.)
fn write_private(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    match std::fs::remove_file(file) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    std::io::Write::write_all(&mut options.open(file)?, bytes)
}

fn io_error(e: impl std::fmt::Display) -> ServeError {
    ServeError::Transport(e.to_string())
}

impl Host {
    /// Listen for agents on `server` (which runs their calls on the app's
    /// project), and write the endpoint into `dir`.
    pub fn start(server: Server, dir: &Path, project: &str) -> Result<Self, ServeError> {
        let shared = Arc::new(Shared {
            connected: AtomicUsize::new(0),
            disconnect: Notify::new(),
            stop: Notify::new(),
        });
        let activities = server.activities.clone();
        let token = new_token();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let thread = {
            let (shared, token) = (shared.clone(), token.clone());
            std::thread::Builder::new()
                .name("r3d-agent".into())
                .spawn(move || {
                    let runtime = match tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                    {
                        Ok(r) => r,
                        Err(e) => {
                            let _ = ready_tx.send(Err(io_error(e)));
                            return;
                        }
                    };
                    runtime.block_on(accept(server, shared, token, ready_tx));
                })
                .map_err(ServeError::Runtime)?
        };
        let port = ready_rx
            .recv()
            .map_err(|_| io_error("the agent listener stopped"))??;
        let file = dir.join(ENDPOINT_FILE);
        let endpoint = Endpoint {
            port,
            token: token.clone(),
            pid: std::process::id(),
            project: project.to_owned(),
        };
        let host = Self {
            shared,
            activities,
            thread: Some(thread),
            file,
            token,
        };
        std::fs::create_dir_all(dir).map_err(io_error)?;
        let json = serde_json::to_vec_pretty(&endpoint).map_err(io_error)?;
        write_private(&host.file, &json).map_err(io_error)?;
        Ok(host)
    }

    pub fn state(&self) -> AgentState {
        if self.shared.connected.load(Ordering::SeqCst) > 0 {
            AgentState::Connected
        } else {
            AgentState::Waiting
        }
    }

    /// The agents' calls under way.
    pub fn activities(&self) -> &Activities {
        &self.activities
    }

    /// Close the connected agents' sessions (they may connect again), what
    /// they were running stopped.
    pub fn disconnect(&self) {
        self.activities.stop_all();
        self.shared.disconnect.notify_waiters();
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        // Unless another host (a second window) has written its own since.
        if read_endpoint(&self.file).is_some_and(|e| e.token == self.token) {
            let _ = std::fs::remove_file(&self.file);
        }
        // The thread below ends once their calls have.
        self.activities.stop_all();
        self.shared.stop.notify_one();
        self.shared.disconnect.notify_waiters();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Accept agents, each served on its own task, until stopped.
async fn accept(
    server: Server,
    shared: Arc<Shared>,
    token: String,
    ready: std::sync::mpsc::Sender<Result<u16, ServeError>>,
) {
    let listener = match TcpListener::bind(("127.0.0.1", 0)).await {
        Ok(l) => l,
        Err(e) => {
            let _ = ready.send(Err(io_error(e)));
            return;
        }
    };
    match listener.local_addr() {
        Ok(addr) => {
            let _ = ready.send(Ok(addr.port()));
        }
        Err(e) => {
            let _ = ready.send(Err(io_error(e)));
            return;
        }
    }
    // Dropped on return: every session still open is aborted.
    let mut sessions = JoinSet::new();
    loop {
        tokio::select! {
            _ = shared.stop.notified() => return,
            accepted = listener.accept() => if let Ok((stream, _)) = accepted {
                sessions.spawn(session(server.clone(), shared.clone(), token.clone(), stream));
            },
            // Reap the sessions that ended.
            Some(_) = sessions.join_next() => {}
        }
    }
}

/// One agent: check its token, then serve it until it leaves or the user
/// disconnects it.
async fn session(server: Server, shared: Arc<Shared>, token: String, stream: TcpStream) {
    let (read, mut write) = stream.into_split();
    let mut reader = BufReader::new(read);
    let mut hello = String::new();
    // No longer than the right one: whoever connects could send without end.
    let mut first = (&mut reader).take(MAX_HELLO);
    let said = tokio::time::timeout(HELLO_TIMEOUT, first.read_line(&mut hello)).await;
    let expected = format!("{HELLO} {token}");
    if !matches!(said, Ok(Ok(_))) || hello.trim_end() != expected {
        let _ = write.write_all(b"denied\n").await;
        return;
    }
    let Ok(service) = server.serve((reader, write)).await else {
        return;
    };
    shared.connected.fetch_add(1, Ordering::SeqCst);
    tokio::select! {
        _ = shared.disconnect.notified() => {}
        _ = service.waiting() => {}
    }
    shared.connected.fetch_sub(1, Ordering::SeqCst);
}

/// The endpoint written in `file`, if any.
pub(crate) fn read_endpoint(file: &Path) -> Option<Endpoint> {
    serde_json::from_slice(&std::fs::read(file).ok()?).ok()
}

/// Where the app writes its endpoint, by platform (its support folder).
pub fn default_endpoint_files() -> Vec<PathBuf> {
    r3d_commands::library::support_dirs()
        .into_iter()
        .map(|d| d.join(ENDPOINT_FILE))
        .collect()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
    use super::*;

    #[cfg(unix)]
    #[test]
    fn the_token_is_for_this_user_alone() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(ENDPOINT_FILE);
        // Left by an earlier version, open to everyone.
        std::fs::write(&file, "old").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
        write_private(&file, b"new").unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"new");
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn tokens_differ_and_are_long() {
        let (a, b) = (new_token(), new_token());
        assert_eq!(a.len(), 32);
        assert_ne!(a, b);
    }
}
