//! An agent's headless drape on its way to the 3D view
//! (docs/specs/09-mcp-connector.md): the agent's thread leaves the cloth
//! here as it is computed, and the views pick up the latest.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use glam::Vec3;
use r3d_commands::drape::{Animation, Drape, Draping};

/// Whether the 3D view shows the drape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// Not seen by the views yet.
    New,
    Shown,
    /// The app's own drape took over (an edit, the user running it), or
    /// the project had changed: what follows is not shown.
    Left,
}

#[derive(Debug)]
struct Run {
    /// Taken when the views start showing it.
    drape: Option<Box<Drape>>,
    fingerprint: u64,
    animation: Option<Animation>,
    positions: Vec<Vec3>,
    time: f32,
    over: bool,
    /// `positions` are new to the views (taken by them since, otherwise).
    fresh: bool,
    stage: Stage,
}

/// What the 3D view has to do to follow the agent.
#[derive(Debug)]
pub(crate) enum News {
    /// Show this drape in place of the app's, if it is of the project as
    /// it is now (`fingerprint`).
    Start {
        drape: Box<Drape>,
        fingerprint: u64,
        animation: Option<Animation>,
    },
    /// The cloth is there now.
    At { positions: Vec<Vec3>, time: f32 },
    /// Finished or stopped: the app's own solver goes on from there.
    Over,
}

/// The last drape an agent computed, or is computing.
#[derive(Clone, Debug, Default)]
pub(crate) struct AgentDrape(Arc<Mutex<Option<Run>>>);

impl AgentDrape {
    fn run(&self) -> MutexGuard<'_, Option<Run>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// From the agent's thread, as it drapes.
    pub(crate) fn draping(&self, now: Draping<'_>) {
        let mut run = self.run();
        match (now, run.as_mut()) {
            (
                Draping::Start {
                    drape,
                    fingerprint,
                    animation,
                },
                _,
            ) => {
                *run = Some(Run {
                    drape: Some(Box::new(drape.clone())),
                    fingerprint,
                    animation: animation.cloned(),
                    positions: drape.scene.particles.iter().map(|p| p.position).collect(),
                    time: 0.0,
                    over: false,
                    fresh: true,
                    stage: Stage::New,
                });
            }
            (Draping::Frame { positions, time }, Some(run)) => {
                run.positions.clear();
                run.positions.extend_from_slice(positions);
                run.time = time;
                run.fresh = true;
            }
            (Draping::End, Some(run)) => {
                run.over = true;
            }
            (_, None) => {}
        }
    }

    /// What to do next to follow the agent, until `None`.
    pub(crate) fn news(&self) -> Option<News> {
        let mut run = self.run();
        let r = run.as_mut()?;
        match r.stage {
            Stage::Left => {
                *run = None;
                None
            }
            Stage::New => {
                r.stage = Stage::Shown;
                Some(News::Start {
                    drape: r.drape.take()?,
                    fingerprint: r.fingerprint,
                    animation: r.animation.take(),
                })
            }
            Stage::Shown if std::mem::take(&mut r.fresh) => Some(News::At {
                positions: std::mem::take(&mut r.positions),
                time: r.time,
            }),
            Stage::Shown if r.over => {
                *run = None;
                Some(News::Over)
            }
            Stage::Shown => None,
        }
    }

    /// Whether the 3D view is showing it.
    pub(crate) fn shown(&self) -> bool {
        self.run().as_ref().is_some_and(|r| r.stage == Stage::Shown)
    }

    /// Stop showing it, if the 3D view does.
    pub(crate) fn leave(&self) {
        if let Some(run) = self.run().as_mut().filter(|r| r.stage == Stage::Shown) {
            run.stage = Stage::Left;
        }
    }
}
