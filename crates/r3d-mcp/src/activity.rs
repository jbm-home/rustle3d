//! What agents' calls are doing now, for the app to show while one takes
//! its time, and stopping them (docs/specs/09-mcp-connector.md).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use r3d_commands::Status;
use r3d_core::Message;

/// A call under way.
#[derive(Clone, Debug)]
pub struct Activity {
    /// Names the call to [`Activities::stop`].
    pub id: u32,
    /// The tool called (`simulate`).
    pub tool: String,
    /// How far it is, once it has said so. A call that reports can be
    /// stopped.
    pub status: Option<Status>,
    /// How long it has been running.
    pub elapsed: Duration,
}

#[derive(Debug)]
struct Call {
    tool: String,
    status: Option<Status>,
    since: Instant,
    cancel: Arc<AtomicBool>,
    stopped: bool,
}

#[derive(Debug, Default)]
struct Calls {
    last: u32,
    running: BTreeMap<u32, Call>,
}

/// The calls under way on one server, all agents together.
#[derive(Clone, Debug, Default)]
pub struct Activities(Arc<Mutex<Calls>>);

impl Activities {
    fn calls(&self) -> MutexGuard<'_, Calls> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Note that a call of `tool` starts; setting `cancel` stops it. It is
    /// under way until the result is dropped.
    pub(crate) fn start(&self, tool: &str, cancel: Arc<AtomicBool>) -> Running {
        let mut calls = self.calls();
        calls.last = calls.last.wrapping_add(1);
        let id = calls.last;
        calls.running.insert(
            id,
            Call {
                tool: tool.to_owned(),
                status: None,
                since: Instant::now(),
                cancel,
                stopped: false,
            },
        );
        Running {
            calls: self.clone(),
            id,
        }
    }

    /// The call under way; of several (long ones take turns), the first
    /// that started.
    pub fn current(&self) -> Option<Activity> {
        self.calls()
            .running
            .iter()
            .next()
            .map(|(id, call)| Activity {
                id: *id,
                tool: call.tool.clone(),
                status: call.status.clone(),
                elapsed: call.since.elapsed(),
            })
    }

    /// Stop call `id` for the user, if it is still under way.
    pub fn stop(&self, id: u32) {
        if let Some(call) = self.calls().running.get_mut(&id) {
            call.stopped = true;
            call.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// Stop every call: the agents are being disconnected.
    pub(crate) fn stop_all(&self) {
        for call in self.calls().running.values_mut() {
            call.stopped = true;
            call.cancel.store(true, Ordering::Relaxed);
        }
    }
}

/// A call under way, until dropped.
#[derive(Debug)]
pub(crate) struct Running {
    calls: Activities,
    id: u32,
}

impl Running {
    pub(crate) fn report(&self, status: &Status) {
        if let Some(call) = self.calls.calls().running.get_mut(&self.id) {
            call.status = Some(status.clone());
        }
    }

    /// Whether the user stopped it.
    pub(crate) fn stopped(&self) -> bool {
        self.calls
            .calls()
            .running
            .get(&self.id)
            .is_some_and(|c| c.stopped)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.calls.calls().running.remove(&self.id);
    }
}

/// What the agent reads when the user stopped its call.
pub(crate) fn stopped_by_user() -> Message {
    Message::new(
        "agent.stopped_by_user",
        "the user stopped this in the app, nothing was changed: ask them before trying again",
    )
}
