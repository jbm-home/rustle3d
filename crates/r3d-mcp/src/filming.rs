//! `render_turntable`: a turn around the garment as a video in the
//! project's folder (spec 89), made in the background
//! ([`crate::background`]) as it takes minutes.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::time::Instant;

use r3d_commands::{CommandError, Invalid, Progress, Status, Workspace, WorkspaceError};
use r3d_core::{Localizable, Message};
use serde_json::{Map, Value, json};

use crate::Server;
use crate::activity::stopped_by_user;
use crate::background::{Jobs, Task, Waiting, take_wait};
use crate::render::{self, PhotoOptions, RenderError, View, ViewFrom};
use crate::turntable::{SECONDS, SECONDS_DEFAULT, SIZE};

pub(crate) const TURNTABLE: &str = "render_turntable";

pub(crate) const SUMMARY: &str = "Make a video (MP4, H.264, 30 pictures per second) of the garment turning once on the spot in photo quality, for a shop's page or social media, and write it in the project folder. Light, camera and view as in `render_photo`, whose arguments it takes; the light and what is behind stay still. It takes minutes: 10 s in 1920 × 1080 with a recent graphics card, about 5 in quick, 15 in good, 40 in best. Try the view with `render_photo` first, at the same width and height. It answers after `wait_s` at the latest (default 45): an unfinished video goes on in the background, and the answer has `running`: true and `done` of `pictures`. Call it again with the same parameters to wait for the rest; with others, or once the project has changed, it starts over. The answer once finished has `path` and `bytes`.";

pub(crate) const STOP_SUMMARY: &str = "Stop the video `render_turntable` left going on in the background; no file is written. Returns `stopped`: whether there was one.";

pub(crate) type Films = Jobs<Film>;

pub(crate) struct Film {
    /// What was asked for, and of which state of the project.
    args: Map<String, Value>,
    revision: u64,
    task: Task,
}

impl AsRef<Task> for Film {
    fn as_ref(&self) -> &Task {
        &self.task
    }
}

/// What to film, and where to write it.
struct Shot {
    view: View,
    size: (u32, u32),
    path: String,
}

impl Shot {
    fn from_args(args: &Map<String, Value>, ws: &Workspace) -> Result<Self, WorkspaceError> {
        const KEYS: [&str; 4] = ["width", "height", "seconds", "path"];
        let known = [&KEYS[..], &PhotoOptions::KEYS, &ViewFrom::KEYS].concat();
        if let Some(key) = args.keys().find(|k| !known.contains(&k.as_str())) {
            return Err(CommandError::Malformed {
                name: key.clone(),
                detail: format!("unknown parameter (expected {})", known.join(", ")),
            }
            .into());
        }
        let whole = |key: &str, default: u32| match args.get(key) {
            None => Ok(default),
            Some(v) => v
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .ok_or_else(|| CommandError::Malformed {
                    name: key.into(),
                    detail: "expected a whole number".into(),
                }),
        };
        let seconds = whole("seconds", SECONDS_DEFAULT)?;
        if !SECONDS.contains(&seconds) {
            let range = Invalid::Range((*SECONDS.start()).into(), (*SECONDS.end()).into());
            return Err(CommandError::invalid("seconds", range).into());
        }
        let path = match args.get("path") {
            None => None,
            Some(Value::String(p)) => Some(p.as_str()),
            Some(_) => {
                return Err(CommandError::Malformed {
                    name: "path".into(),
                    detail: "expected a path in the project folder".into(),
                }
                .into());
            }
        };
        Ok(Self {
            view: View::Turntable {
                photo: PhotoOptions::for_video(args, ws.session().project().photo())?,
                seconds,
            },
            size: (whole("width", SIZE.0)?, whole("height", SIZE.1)?),
            path: ws.video_path(path)?,
        })
    }

    /// Make the video and write it; on a graphics device of its own, so
    /// that agents can look at their work meanwhile.
    fn film(self, ws: &Workspace, progress: &Progress) -> Result<Value, RenderError> {
        let (width, height) = self.size;
        let gpu = render::headless_gpu()?;
        let (mp4, mut facts) = render::render(&gpu, ws, self.view, width, height, progress)?;
        facts["path"] = json!(ws.export_video(&self.path, &mp4)?);
        facts["bytes"] = json!(mp4.len());
        Ok(facts)
    }
}

impl Server {
    /// Make the video `args` ask for, or take up the one under way that was
    /// asked the same: its facts, or how far it is once the time to wait is
    /// over.
    pub(crate) fn turntable(
        &self,
        mut args: Map<String, Value>,
        progress: &Progress,
    ) -> Result<Value, Message> {
        let until = Instant::now() + take_wait(&mut args)?;
        let waiting = self.filming(args)?;
        self.films.follow(&waiting, until, progress, |film| {
            let status = film.task.status();
            json!({ "running": true, "done": status.done, "pictures": status.total })
        })
    }

    fn filming(&self, args: Map<String, Value>) -> Result<Waiting<Film>, Message> {
        let (ws, revision) = {
            let ws = self.project().map_err(|e| e.message())?;
            (ws.snapshot(), ws.session().revision())
        };
        let shot = Shot::from_args(&args, &ws).map_err(|e| e.message())?;
        let (waiting, new) = self.films.take_up(
            |film| film.args == args && film.revision == revision,
            || Film {
                args: args.clone(),
                revision,
                task: Task::default(),
            },
        );
        if !new {
            return Ok(waiting);
        }
        let run = waiting.0.clone();
        let running = Arc::new(self.activities.start(TURNTABLE, run.task.cancel.clone()));
        std::thread::spawn(move || {
            let (shown, reported) = (running.clone(), run.clone());
            let progress = Progress::new(
                move |s: &Status| {
                    shown.report(s);
                    reported.task.report(s);
                },
                run.task.cancel.clone(),
            );
            // Whatever happens, the calls waiting are answered.
            let result = catch_unwind(AssertUnwindSafe(|| shot.film(&ws, &progress)))
                .unwrap_or_else(|_| {
                    let detail = "the video's thread stopped".into();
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
            run.task.end(result);
        });
        Ok(waiting)
    }
}
