//! Work that outlives the call that asked for it
//! (docs/specs/09-mcp-connector.md): clients give up on a call after a
//! minute or so, and cancel it, while a drape or a video takes several. The
//! call therefore answers after `wait_s` at the latest; the work goes on,
//! and the same call takes it up again.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use r3d_commands::{CommandError, Invalid, Progress, Status};
use r3d_core::{Localizable, Message};
use serde_json::{Map, Value, json};

/// The tools' parameter.
const WAIT: &str = "wait_s";
/// How long a call waits when it does not say (s): clients commonly give
/// up after 60.
const DEFAULT_WAIT_S: u64 = 45;
const LONGEST_WAIT_S: u64 = 3600;
/// How often a waiting call looks at whether it was cancelled.
const LOOK: Duration = Duration::from_millis(50);

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `wait_s` in a tool's schema.
pub(crate) fn add_wait(schema: &mut Map<String, Value>) {
    if let Some(Value::Object(props)) = schema.get_mut("properties") {
        props.insert(
            WAIT.into(),
            json!({
                "type": "integer",
                "minimum": 0,
                "maximum": LONGEST_WAIT_S,
                "default": DEFAULT_WAIT_S,
                "description": "Answer after this long (s) at the latest, the work going on if it is not finished"
            }),
        );
    }
}

/// Take `wait_s` out of a call's arguments.
pub(crate) fn take_wait(args: &mut Map<String, Value>) -> Result<Duration, Message> {
    let seconds = match args.remove(WAIT) {
        None => DEFAULT_WAIT_S,
        Some(v) => v.as_u64().filter(|s| *s <= LONGEST_WAIT_S).ok_or_else(|| {
            CommandError::invalid(WAIT, Invalid::Range(0.0, LONGEST_WAIT_S as f64)).message()
        })?,
    };
    Ok(Duration::from_secs(seconds))
}

/// Where the work is, for the calls that wait for it.
#[derive(Default)]
pub(crate) struct Task {
    /// Set to stop the work.
    pub cancel: Arc<AtomicBool>,
    /// The calls waiting for it.
    waiting: AtomicUsize,
    state: Mutex<State>,
    told: Condvar,
}

#[derive(Default)]
struct State {
    status: Option<Status>,
    result: Option<Result<Value, Message>>,
}

/// How a call's wait ended.
pub(crate) enum Waited {
    Over(Result<Value, Message>),
    /// The call was cancelled.
    Cancelled,
    /// The time to wait is over, the work is not.
    GoesOn,
}

impl Task {
    pub fn report(&self, status: &Status) {
        lock(&self.state).status = Some(status.clone());
        self.told.notify_all();
    }

    pub fn end(&self, result: Result<Value, Message>) {
        lock(&self.state).result = Some(result);
        self.told.notify_all();
    }

    pub fn status(&self) -> Status {
        lock(&self.state).status.clone().unwrap_or_default()
    }

    pub fn is_over(&self) -> bool {
        lock(&self.state).result.is_some()
    }

    pub fn stop(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// How many calls wait for it.
    pub fn waiting(&self) -> usize {
        self.waiting.load(Ordering::Relaxed)
    }

    /// Wait for the work until `until`, telling `progress` (the call's) how
    /// far it is.
    pub fn wait(&self, until: Instant, progress: &Progress) -> Waited {
        let mut told = None;
        let mut state = lock(&self.state);
        loop {
            if let Some(result) = &state.result {
                return Waited::Over(result.clone());
            }
            if state.status != told {
                told.clone_from(&state.status);
                if let Some(status) = &told {
                    progress.report(status);
                }
            }
            if progress.cancelled() {
                return Waited::Cancelled;
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Waited::GoesOn;
            }
            state = self
                .told
                .wait_timeout(state, left.min(LOOK))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }
}

/// A call waiting for `J`'s task, until dropped.
pub(crate) struct Waiting<J: AsRef<Task>>(pub Arc<J>);

impl<J: AsRef<Task>> Waiting<J> {
    /// To make with the list of the work under way held: none stops
    /// meanwhile.
    pub fn new(job: Arc<J>) -> Self {
        job.as_ref()
            .as_ref()
            .waiting
            .fetch_add(1, Ordering::Relaxed);
        Self(job)
    }
}

impl<J: AsRef<Task>> Drop for Waiting<J> {
    fn drop(&mut self) {
        self.0
            .as_ref()
            .as_ref()
            .waiting
            .fetch_sub(1, Ordering::Relaxed);
    }
}

/// The work of one kind under way, or finished and not yet read by an
/// agent: one, unless several agents wait for theirs.
pub(crate) struct Jobs<J>(Arc<Mutex<Vec<Arc<J>>>>);

impl<J> Clone for Jobs<J> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<J> Default for Jobs<J> {
    fn default() -> Self {
        Self(Arc::default())
    }
}

impl<J: AsRef<Task>> Jobs<J> {
    /// The job that is the `same` as the one asked for, or a `new` one in
    /// the place of those no call waits for; whether it is new.
    pub fn take_up(
        &self,
        same: impl Fn(&J) -> bool,
        new: impl FnOnce() -> J,
    ) -> (Waiting<J>, bool) {
        let mut jobs = lock(&self.0);
        if let Some(job) = jobs.iter().find(|j| same(j)) {
            return (Waiting::new(job.clone()), false);
        }
        Self::drop_idle(&mut jobs);
        let job = Arc::new(new());
        jobs.push(job.clone());
        (Waiting::new(job), true)
    }

    /// Stop the work no call waits for; whether some was going on.
    pub fn stop(&self) -> bool {
        Self::drop_idle(&mut lock(&self.0))
    }

    fn drop_idle(jobs: &mut Vec<Arc<J>>) -> bool {
        let mut going_on = false;
        jobs.retain(|job| {
            let task: &Task = job.as_ref().as_ref();
            let waited_for = task.waiting() > 0;
            if !waited_for {
                task.stop();
                going_on |= !task.is_over();
            }
            waited_for
        });
        going_on
    }

    /// Forget `job`: its result was read, or it was cancelled.
    pub fn forget(&self, job: &Arc<J>) {
        lock(&self.0).retain(|j| !Arc::ptr_eq(j, job));
    }

    /// Wait for a job until `until`: its result, or what `so_far` says of
    /// it. Cancelling the call stops the work, unless another call waits
    /// for it too.
    pub fn follow(
        &self,
        waiting: &Waiting<J>,
        until: Instant,
        progress: &Progress,
        so_far: impl FnOnce(&J) -> Value,
    ) -> Result<Value, Message> {
        let job = &waiting.0;
        let task: &Task = job.as_ref().as_ref();
        match task.wait(until, progress) {
            Waited::Over(result) => {
                self.forget(job);
                result
            }
            Waited::GoesOn => Ok(so_far(job)),
            Waited::Cancelled => {
                if task.waiting() == 1 {
                    task.stop();
                    self.forget(job);
                }
                Err(CommandError::Cancelled.message())
            }
        }
    }
}
