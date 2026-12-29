//! A drape that outlives the call that asked for it
//! (docs/specs/09-mcp-connector.md): clients give up on a call after a
//! minute or so, and cancel it, while an outfit takes several to drape.
//! `simulate` therefore answers after `wait_s` at the latest; the drape goes
//! on, and the same call takes it up again.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use glam::Vec3;
use r3d_commands::drape::{Drape, Draping, fingerprint};
use r3d_commands::{CommandError, Invalid, Progress, Status, Step, Watch};
use r3d_core::{Localizable, Message, Project};
use serde_json::{Map, Value, json};

use crate::Server;
use crate::activity::stopped_by_user;

/// The action run here, and its parameter that is the server's own.
pub(crate) const SIMULATE: &str = "simulate";
const WAIT: &str = "wait_s";
/// How long a call waits for its drape when it does not say (s): clients
/// commonly give up after 60.
const DEFAULT_WAIT_S: u64 = 45;
const LONGEST_WAIT_S: u64 = 3600;
/// How often a waiting call looks at whether it was cancelled.
const LOOK: Duration = Duration::from_millis(50);

/// `wait_s` in the tool's schema.
pub(crate) fn add_wait(schema: &mut Map<String, Value>) {
    if let Some(Value::Object(props)) = schema.get_mut("properties") {
        props.insert(
            WAIT.into(),
            json!({
                "type": "integer",
                "minimum": 0,
                "maximum": LONGEST_WAIT_S,
                "default": DEFAULT_WAIT_S,
                "description": "Answer after this long (s) at the latest, the drape going on if it is not finished"
            }),
        );
    }
}

/// What the tool's description says of it.
pub(crate) const WAIT_SUMMARY: &str = " It answers after `wait_s` at the latest (default 45, so that the client does not give up on it): an unfinished drape goes on in the background, and the answer has `running`: true, `done` of `frames`, and `crossings` and `crossed` as they are so far (many already: simulate_stop, and fix these pieces). Call it again with the same parameters to wait for the rest; with others, or once the project has changed, it starts over.";

pub(crate) const STOP_SUMMARY: &str = "Stop the drape `simulate` left going on in the background; nothing is cached. Returns `stopped`: whether there was one.";

/// The drapes under way, or finished and not yet read by an agent: one,
/// unless several agents wait for theirs (they take turns).
#[derive(Clone, Default)]
pub(crate) struct Drapes(Arc<Mutex<Vec<Arc<Job>>>>);

struct Job {
    /// What was asked for, and of which cloth.
    step: Value,
    fingerprint: u64,
    project: Project,
    cancel: Arc<AtomicBool>,
    /// The calls waiting for it.
    waiting: AtomicUsize,
    state: Mutex<State>,
    told: Condvar,
}

#[derive(Default)]
struct State {
    status: Option<Status>,
    /// The cloth, once it moves.
    drape: Option<Arc<Drape>>,
    positions: Vec<Vec3>,
    result: Option<Result<Value, Message>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Job {
    /// Follows the drape, for the answers given before it ends; `also`: the
    /// app's view.
    fn watch(self: &Arc<Self>, also: Option<Watch>) -> Watch {
        let job = self.clone();
        Arc::new(move |now: Draping<'_>| {
            match now {
                Draping::Start { drape, .. } => {
                    lock(&job.state).drape = Some(Arc::new(drape.clone()));
                }
                Draping::Frame { positions, .. } => {
                    let mut state = lock(&job.state);
                    state.positions.clear();
                    state.positions.extend_from_slice(positions);
                }
                Draping::End => {}
            }
            if let Some(also) = &also {
                also(now);
            }
        })
    }

    /// The answer while it goes on.
    fn so_far(&self) -> Value {
        let (status, drape, positions) = {
            let state = lock(&self.state);
            (
                state.status.clone().unwrap_or_default(),
                state.drape.clone(),
                state.positions.clone(),
            )
        };
        let (crossings, crossed) = drape
            .filter(|_| !positions.is_empty())
            .map(|d| r3d_commands::actions::crossings(&self.project, &d, &positions))
            .unwrap_or_default();
        json!({
            "running": true,
            "done": status.done,
            "frames": self.step.get("frames"),
            "crossings": crossings,
            "crossed": crossed,
        })
    }
}

impl Drapes {
    /// Stop the drapes no call waits for; whether one was going on.
    pub(crate) fn stop(&self) -> bool {
        let mut going_on = false;
        lock(&self.0).retain(|job| {
            let waited_for = job.waiting.load(Ordering::Relaxed) > 0;
            if !waited_for {
                job.cancel.store(true, Ordering::Relaxed);
                going_on |= lock(&job.state).result.is_none();
            }
            waited_for
        });
        going_on
    }

    /// Forget `job`: its result was read, or it was cancelled.
    fn forget(&self, job: &Arc<Job>) {
        lock(&self.0).retain(|j| !Arc::ptr_eq(j, job));
    }
}

/// A call waiting for a drape, until dropped.
struct Waiting(Arc<Job>);

impl Waiting {
    /// To make with the list of drapes held: none stops meanwhile.
    fn new(job: Arc<Job>) -> Self {
        job.waiting.fetch_add(1, Ordering::Relaxed);
        Self(job)
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        self.0.waiting.fetch_sub(1, Ordering::Relaxed);
    }
}

impl Server {
    /// Run `simulate` with `args`, or take up the one under way that was
    /// asked the same: its result, or how far it is once the time to wait
    /// is over. `progress` is this call's; cancelling the call stops the
    /// drape.
    pub(crate) fn simulate(
        &self,
        mut args: Map<String, Value>,
        progress: &Progress,
    ) -> Result<Value, Message> {
        let wait = match args.remove(WAIT) {
            None => DEFAULT_WAIT_S,
            Some(v) => v.as_u64().filter(|s| *s <= LONGEST_WAIT_S).ok_or_else(|| {
                CommandError::invalid(WAIT, Invalid::Range(0.0, LONGEST_WAIT_S as f64)).message()
            })?,
        };
        let until = Instant::now() + Duration::from_secs(wait);
        args.insert("type".into(), SIMULATE.into());
        let step = Step::from_value(Value::Object(args)).map_err(|e| e.message())?;
        let waiting = self.draping(step)?;
        let job = &waiting.0;
        let mut told = None;
        let mut state = lock(&job.state);
        loop {
            if let Some(result) = &state.result {
                let result = result.clone();
                drop(state);
                self.drapes.forget(job);
                return result;
            }
            if state.status != told {
                told.clone_from(&state.status);
                if let Some(status) = &told {
                    progress.report(status);
                }
            }
            if progress.cancelled() {
                drop(state);
                // Another agent may wait for the same one.
                if job.waiting.load(Ordering::Relaxed) == 1 {
                    job.cancel.store(true, Ordering::Relaxed);
                    self.drapes.forget(job);
                }
                return Err(CommandError::Cancelled.message());
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                drop(state);
                return Ok(job.so_far());
            }
            state = job
                .told
                .wait_timeout(state, left.min(LOOK))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    /// The drape under way asked the same as `step`, of the same cloth, or a
    /// new one, in the place of those no call waits for.
    fn draping(&self, step: Step) -> Result<Waiting, Message> {
        let asked = match &step {
            Step::Action(action) => serde_json::to_value(action).unwrap_or_default(),
            _ => Value::Null,
        };
        let project = self
            .project()
            .map_err(|e| e.message())?
            .session()
            .project()
            .clone();
        let fingerprint = fingerprint(&project).map_err(|e| e.message())?;
        let mut drapes = lock(&self.drapes.0);
        let same = |job: &&Arc<Job>| job.step == asked && job.fingerprint == fingerprint;
        if let Some(job) = drapes.iter().find(same) {
            return Ok(Waiting::new(job.clone()));
        }
        drapes.retain(|job| {
            let waited_for = job.waiting.load(Ordering::Relaxed) > 0;
            if !waited_for {
                job.cancel.store(true, Ordering::Relaxed);
            }
            waited_for
        });
        let job = Arc::new(Job {
            step: asked,
            fingerprint,
            project,
            cancel: Arc::new(AtomicBool::new(false)),
            waiting: AtomicUsize::new(0),
            state: Mutex::default(),
            told: Condvar::new(),
        });
        let waiting = Waiting::new(job.clone());
        drapes.push(job.clone());
        drop(drapes);
        let running = self.activities.start(SIMULATE, job.cancel.clone());
        let (server, run) = (self.clone(), job);
        std::thread::spawn(move || {
            let running = Arc::new(running);
            let (shown, reported) = (running.clone(), run.clone());
            let progress = Progress::new(
                move |s: &Status| {
                    shown.report(s);
                    lock(&reported.state).status = Some(s.clone());
                    reported.told.notify_all();
                },
                run.cancel.clone(),
            )
            .watched(Some(run.watch(server.watch.clone())));
            // Whatever happens, the calls waiting are answered.
            let result = catch_unwind(AssertUnwindSafe(|| server.run_on_copy(&step, &progress)))
                .unwrap_or_else(|_| {
                    let detail = "the drape's thread stopped".into();
                    Err(CommandError::Internal { detail }.into())
                })
                .map_err(|e| {
                    if running.stopped() {
                        stopped_by_user()
                    } else {
                        e.message()
                    }
                });
            // Over for the app before the agent hears of it.
            drop(progress);
            drop(running);
            let mut state = lock(&run.state);
            state.result = Some(result);
            state.drape = None;
            state.positions = Vec::new();
            drop(state);
            run.told.notify_all();
        });
        Ok(waiting)
    }
}
