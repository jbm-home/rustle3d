#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code
//! `r3d mcp --attach` serves an agent whether the app is open or not, and
//! passes its calls on to the app.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};

use r3d_commands::Workspace;
use r3d_commands::drape::CACHE_FILE;
use r3d_mcp::Server;
use r3d_mcp::attach::{AgentState, ENDPOINT_FILE, Host};
use serde_json::{Value, json};

/// An agent and the `r3d mcp --attach` it started.
struct Agent {
    relay: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    last_id: u64,
}

impl Agent {
    fn start(support: &Path) -> Self {
        let mut relay = Command::new(env!("CARGO_BIN_EXE_r3d"))
            .args(["mcp", "--attach", "--endpoint"])
            .arg(support.join(ENDPOINT_FILE))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut agent = Self {
            stdin: relay.stdin.take().unwrap(),
            stdout: BufReader::new(relay.stdout.take().unwrap()),
            relay,
            last_id: 0,
        };
        let init = agent.request(
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {},
                "clientInfo": {"name": "test", "version": "0"}}),
        );
        assert_eq!(init["result"]["serverInfo"]["name"], "rustle3d", "{init}");
        agent.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        agent
    }

    fn send(&mut self, message: &Value) {
        writeln!(self.stdin, "{message}").unwrap();
    }

    fn receive(&mut self) -> Value {
        let mut line = String::new();
        self.stdout.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.last_id += 1;
        let id = self.last_id;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        let answer = self.receive();
        assert_eq!(answer["id"], id, "{answer}");
        answer
    }

    /// Draw a rectangle; the error's code if it fails.
    fn draw(&mut self) -> Result<(), String> {
        let answer = self.request(
            "tools/call",
            json!({"name": "panel_create_rect", "arguments": {"width": 100, "height": 100}}),
        );
        let result = &answer["result"];
        if result["isError"] == false {
            return Ok(());
        }
        let body: Value =
            serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap();
        Err(body["error"]["code"].as_str().unwrap().to_owned())
    }

    /// The agent leaves: its server ends without an error.
    fn leave(self) {
        let Self {
            mut relay, stdin, ..
        } = self;
        drop(stdin);
        assert!(relay.wait().unwrap().success());
    }
}

fn workspace(dir: &Path) -> Arc<Mutex<Workspace>> {
    Arc::new(Mutex::new(
        Workspace::create(&dir.join("P.r3d"), "P").unwrap(),
    ))
}

fn pieces(ws: &Mutex<Workspace>) -> usize {
    ws.lock().unwrap().session().project().panels().len()
}

#[test]
fn the_server_outlives_the_app() {
    let tmp = tempfile::tempdir().unwrap();
    let ws = workspace(tmp.path());
    // Stands in for the app.
    let open = || Host::start(Server::shared(ws.clone(), None), tmp.path(), "P").unwrap();

    // The app is closed: the server starts and lists its tools all the
    // same, and a call says what is missing.
    let mut agent = Agent::start(tmp.path());
    let list = agent.request("tools/list", json!({}));
    assert_eq!(
        list["result"]["tools"].as_array().unwrap().len(),
        Server::shared(ws.clone(), None).tool_names().len()
    );
    assert_eq!(agent.draw(), Err("agent.app_not_open".into()));

    // Opened later, then closed and opened again (another port, another
    // token): the calls go through.
    let host = open();
    assert_eq!(agent.draw(), Ok(()));
    assert_eq!(pieces(&ws), 1);
    drop(host);
    assert_eq!(agent.draw(), Err("agent.app_not_open".into()));
    let host = open();
    assert_eq!(agent.draw(), Ok(()));
    assert_eq!(pieces(&ws), 2);

    drop(host);
    agent.leave();
}

#[test]
fn disconnected_by_the_user_it_waits_to_be_allowed_again() {
    let tmp = tempfile::tempdir().unwrap();
    let ws = workspace(tmp.path());
    let host = Host::start(Server::shared(ws.clone(), None), tmp.path(), "P").unwrap();
    let mut agent = Agent::start(tmp.path());
    // The app sees the agent before its first call.
    while host.state() == AgentState::Waiting {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(agent.draw(), Ok(()));

    host.disconnect();
    while host.state() == AgentState::Connected {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    // A call may still meet the closing connection.
    while agent.draw() == Err("agent.connection_lost".into()) {}
    assert_eq!(agent.draw(), Err("agent.disconnected".into()));
    assert_eq!(pieces(&ws), 1);

    // Agents turned off and on again.
    drop(host);
    let _host = Host::start(Server::shared(ws.clone(), None), tmp.path(), "P").unwrap();
    assert_eq!(agent.draw(), Ok(()));
    agent.leave();
}

/// Progress reaches the agent under its own token, and cancelling stops
/// the app's step.
#[test]
fn progress_and_cancelling_pass_through() {
    let tmp = tempfile::tempdir().unwrap();
    let ws = workspace(tmp.path());
    let _host = Host::start(Server::shared(ws.clone(), None), tmp.path(), "P").unwrap();
    let mut agent = Agent::start(tmp.path());
    assert_eq!(agent.draw(), Ok(()));
    let placed = agent.request(
        "tools/call",
        json!({"name": "panel_place", "arguments": {"panel": "panel:2", "angle_deg": 0,
            "top_cm": 130, "offset_mm": 30}}),
    );
    assert_eq!(placed["result"]["isError"], false, "{placed}");
    let simulate = |id: &str, frames: u32| {
        json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {
            "name": "simulate", "arguments": {"frames": frames},
            "_meta": {"progressToken": "mine"}}})
    };
    agent.send(&simulate("long", 3600));
    let note = agent.receive();
    assert_eq!(note["method"], "notifications/progress", "{note}");
    assert_eq!(note["params"]["progressToken"], "mine");
    agent.send(
        &json!({"jsonrpc": "2.0", "method": "notifications/cancelled",
        "params": {"requestId": "long"}}),
    );
    // The project is free again: the next call is answered.
    agent.last_id += 1;
    let id = agent.last_id;
    agent.send(
        &json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {
        "name": "project_summary", "arguments": {}}}),
    );
    while agent.receive()["id"] != id {}
    assert!(
        !tmp.path().join("P.r3d").join(CACHE_FILE).exists(),
        "the drape went on to its end"
    );
    agent.leave();
}
