//! A drape that outlives the call that asked for it ([`crate::background`]):
//! an outfit takes minutes.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use glam::Vec3;
use r3d_commands::drape::{Drape, Draping, fingerprint};
use r3d_commands::{CommandError, Progress, Status, Step, Watch};
use r3d_core::{Localizable, Message, Project};
use serde_json::{Map, Value, json};

use crate::Server;
use crate::activity::stopped_by_user;
use crate::background::{Jobs, Task, Waiting, lock, take_wait};

/// The action run here.
pub(crate) const SIMULATE: &str = "simulate";

/// What the tool's description says of waiting.
pub(crate) const WAIT_SUMMARY: &str = " It answers after `wait_s` at the latest (default 45, so that the client does not give up on it): an unfinished drape goes on in the background, and the answer has `running`: true, `done` of `frames`, and `crossings` and `crossed` as they are so far (many already: simulate_stop, and fix these pieces). Call it again with the same parameters to wait for the rest; with others, or once the project has changed, it starts over.";

pub(crate) const STOP_SUMMARY: &str = "Stop the drape `simulate` left going on in the background; nothing is cached. Returns `stopped`: whether there was one.";

pub(crate) type Drapes = Jobs<Job>;

pub(crate) struct Job {
    /// What was asked for, and of which cloth.
    step: Value,
    fingerprint: u64,
    project: Project,
    task: Task,
    cloth: Mutex<Cloth>,
}

/// The cloth while it moves.
#[derive(Default)]
struct Cloth {
    drape: Option<Arc<Drape>>,
    positions: Vec<Vec3>,
}

impl AsRef<Task> for Job {
    fn as_ref(&self) -> &Task {
        &self.task
    }
}

impl Job {
    /// Follows the drape, for the answers given before it ends; `also`: the
    /// app's view.
    fn watch(self: &Arc<Self>, also: Option<Watch>) -> Watch {
        let job = self.clone();
        Arc::new(move |now: Draping<'_>| {
            match now {
                Draping::Start { drape, .. } => {
                    lock(&job.cloth).drape = Some(Arc::new(drape.clone()));
                }
                Draping::Frame { positions, .. } => {
                    let mut cloth = lock(&job.cloth);
                    cloth.positions.clear();
                    cloth.positions.extend_from_slice(positions);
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
        let (drape, positions) = {
            let cloth = lock(&self.cloth);
            (cloth.drape.clone(), cloth.positions.clone())
        };
        let (crossings, crossed) = drape
            .filter(|_| !positions.is_empty())
            .map(|d| r3d_commands::actions::crossings(&self.project, &d, &positions))
            .unwrap_or_default();
        json!({
            "running": true,
            "done": self.task.status().done,
            "frames": self.step.get("frames"),
            "crossings": crossings,
            "crossed": crossed,
        })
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
        let until = Instant::now() + take_wait(&mut args)?;
        args.insert("type".into(), SIMULATE.into());
        let step = Step::from_value(Value::Object(args)).map_err(|e| e.message())?;
        let waiting = self.draping(step)?;
        self.drapes.follow(&waiting, until, progress, Job::so_far)
    }

    /// The drape under way asked the same as `step`, of the same cloth, or a
    /// new one.
    fn draping(&self, step: Step) -> Result<Waiting<Job>, Message> {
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
        let (waiting, new) = self.drapes.take_up(
            |job| job.step == asked && job.fingerprint == fingerprint,
            || Job {
                step: asked.clone(),
                fingerprint,
                project,
                task: Task::default(),
                cloth: Mutex::default(),
            },
        );
        if !new {
            return Ok(waiting);
        }
        let run = waiting.0.clone();
        let running = self.activities.start(SIMULATE, run.task.cancel.clone());
        let server = self.clone();
        std::thread::spawn(move || {
            let running = Arc::new(running);
            let (shown, reported) = (running.clone(), run.clone());
            let progress = Progress::new(
                move |s: &Status| {
                    shown.report(s);
                    reported.task.report(s);
                },
                run.task.cancel.clone(),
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
            *lock(&run.cloth) = Cloth::default();
            run.task.end(result);
        });
        Ok(waiting)
    }
}
