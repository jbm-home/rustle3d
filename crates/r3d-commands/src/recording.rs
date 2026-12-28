//! A motion recorded with its cloth, to export it moving (spec 59): the
//! garment goes on draping while the avatar moves, and every picture's
//! positions are kept in memory until the file is written.

use glam::Vec3;
use r3d_avatar::motion::Motion;
use r3d_core::Project;
use r3d_io::scene3d::Motion3d;
use r3d_sim::{SimScene, Solver};

use crate::drape::{Animation, Drape, Form};
use crate::error::{CommandError, Invalid};
use crate::progress::{Progress, Status};

/// How long a recording may last (s).
const SECONDS: (f64, f64) = (0.5, 30.0);
/// Pictures a second it may have.
const FPS: (f64, f64) = (1.0, 60.0);
/// The solver's frames a second.
const STEPS_PER_S: f64 = 60.0;
/// How often a recording reports its progress (solver frames).
const PROGRESS_FRAMES: u32 = 10;

/// What to record.
#[derive(Debug, Clone, PartialEq)]
pub struct Take {
    pub motion: Motion,
    /// From where the motion starts (s).
    pub seconds: f64,
    /// Pictures a second.
    pub fps: u32,
}

/// The cloth at each picture of a [`Take`].
#[derive(Debug, Clone)]
pub struct Recording {
    /// Where every particle is, picture by picture.
    pub frames: Vec<Vec<Vec3>>,
    /// The motion, and the simulated time (s) of the first picture.
    animation: Animation,
    fps: u32,
}

/// Record `take`: `drape` goes on from its particles' positions at the
/// simulated time `now` (0: from where a drape starts), the avatar
/// standing at rest, on the solver `solver` makes. The motion starts once
/// the garment has closed on the body.
pub fn record(
    project: &Project,
    drape: &mut Drape,
    form: Option<&Form>,
    now: f32,
    take: &Take,
    solver: impl FnOnce(SimScene) -> Box<dyn Solver>,
    progress: &Progress,
) -> Result<Recording, CommandError> {
    let fps = f64::from(take.fps);
    if !(SECONDS.0..=SECONDS.1).contains(&take.seconds) {
        return Err(CommandError::invalid(
            "seconds",
            Invalid::Range(SECONDS.0, SECONDS.1),
        ));
    }
    if !(FPS.0..=FPS.1).contains(&fps) {
        return Err(CommandError::invalid("fps", Invalid::Range(FPS.0, FPS.1)));
    }
    if drape.pieces.is_empty() {
        return Err(CommandError::NothingToSimulate);
    }
    // A drape that goes on had its pins checked when it started.
    if now <= 0.0 {
        drape.check_pins(project, form.map(Form::surface), None)?;
    }
    let animation = Animation::starting(take.motion.clone(), now);
    let moving = form.and_then(|f| f.body_motion(&animation));
    drape.scene.motion = Some(moving.ok_or(CommandError::NoBodyToMove)?);
    let mut solver = solver(drape.scene.clone());
    if now > 0.0 {
        solver.continue_at(now);
    }

    let pictures = (take.seconds * fps).round() as u32;
    let first = f64::from(animation.start - now) * STEPS_PER_S;
    // The solver frame a picture falls on, or between two.
    let at = |picture: u32| first + f64::from(picture) / fps * STEPS_PER_S;
    let total = at(pictures).ceil() as u32;
    let mut frames = Vec::with_capacity(pictures as usize + 1);
    let mut before = solver.positions().to_vec();
    let mut done = 0u32;
    for picture in 0..=pictures {
        let at = at(picture);
        while f64::from(done) < at - 1e-3 {
            progress.check()?;
            before.clear();
            before.extend_from_slice(solver.positions());
            solver
                .step((1.0 / STEPS_PER_S) as f32)
                .map_err(|e| drape.step_failed(project, &e))?;
            done += 1;
            if done.is_multiple_of(PROGRESS_FRAMES) || done == total {
                progress.report(&Status {
                    task: "simulate.frames",
                    done,
                    total,
                    item: String::new(),
                });
            }
        }
        let back = (f64::from(done) - at).clamp(0.0, 1.0) as f32;
        frames.push(
            solver
                .positions()
                .iter()
                .zip(&before)
                .map(|(after, before)| after.lerp(*before, back))
                .collect(),
        );
    }
    Ok(Recording {
        frames,
        animation,
        fps: take.fps,
    })
}

impl Recording {
    /// The avatar's surface (`form`) at picture `i`.
    fn body(&self, form: &Form, i: usize) -> Vec<Vec3> {
        let time = self.animation.start + i as f32 / self.fps as f32;
        form.posed(Some(&self.animation), time)
    }

    /// The recording as a scene to export, as it starts, and where each
    /// of its meshes' points go; with the avatar if `avatar`.
    pub fn scene(
        &self,
        project: &Project,
        drape: &Drape,
        form: &Form,
        avatar: bool,
        looks: &crate::prints::Looks,
    ) -> (r3d_io::scene3d::Scene3d, Motion3d) {
        let start: &[Vec3] = self.frames.first().map_or(&[], Vec::as_slice);
        let body = avatar.then(|| self.body(form, 0));
        let surface = body.as_deref().map(|b| (b, &form.triangles[..]));
        let scene = crate::drape::scene3d(project, drape, start, surface, looks);
        let bands = crate::drape::band::Bands::new(drape, project);
        let frames = self
            .frames
            .iter()
            .enumerate()
            .map(|(i, cloth)| {
                let mut meshes = crate::drape::piece_positions(drape, &bands, cloth);
                if avatar {
                    let body = self.body(form, i);
                    meshes.extend(crate::avatar_look::part_positions(
                        project,
                        &body,
                        &form.triangles,
                    ));
                }
                meshes
            })
            .collect();
        let motion = Motion3d {
            fps: self.fps,
            frames,
        };
        (scene, motion)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::*;
    use crate::{Session, drape};
    use r3d_sim::CpuSolver;

    fn cpu(scene: SimScene) -> Box<dyn Solver> {
        Box::new(CpuSolver::new(scene))
    }

    fn take(seconds: f64, fps: u32) -> Take {
        Take {
            motion: Motion::RaiseArms,
            seconds,
            fps,
        }
    }

    fn skirt() -> Session {
        let mut s = Session::new(Project::new("Skirt"));
        for step in [
            serde_json::json!({"type": "avatar.set", "preset": "Women M",
                "body": {"masculinity": 0, "height_cm": 168, "bust_cm": 90, "waist_cm": 73, "hips_cm": 98}}),
            serde_json::json!({"type": "template.apply", "template": "a_line_skirt"}),
        ] {
            s.execute(&serde_json::from_value(step).unwrap()).unwrap();
        }
        s
    }

    #[test]
    fn pictures_follow_the_moving_body() {
        let s = skirt();
        let project = s.project();
        let form = Form::of_project(project).unwrap().unwrap();
        let mut drape = drape::prepare(project, Some(&form)).unwrap();
        let none = Progress::default();
        let out = record(
            s.project(),
            &mut drape,
            Some(&form),
            0.0,
            &take(0.5, 24),
            cpu,
            &none,
        )
        .unwrap();
        // Both ends: 12 intervals.
        assert_eq!(out.frames.len(), 13);
        let looks = crate::prints::Looks::read(project, None);
        let (scene, motion) = out.scene(project, &drape, &form, true, &looks);
        let meshes: Vec<_> = scene.pieces.iter().chain(&scene.avatar).collect();
        for frame in &motion.frames {
            assert_eq!(frame.len(), meshes.len());
            for (at, mesh) in frame.iter().zip(&meshes) {
                assert_eq!(at.len(), mesh.positions.len());
                assert!(at.iter().flatten().all(|x| x.is_finite()));
            }
        }
        // It starts as the scene stands, then the arms go up.
        let body = scene.pieces.len();
        assert_eq!(motion.frames[0][body], meshes[body].positions);
        let moved = motion.frames[0][body]
            .iter()
            .zip(&motion.frames[12][body])
            .map(|(a, b)| Vec3::from(*a).distance(Vec3::from(*b)))
            .fold(0.0, f32::max);
        assert!(moved > 0.01, "{moved}");
        // A drape already made goes on at once, without jumping.
        drape.start_at(&out.frames[0]);
        let on = record(
            s.project(),
            &mut drape,
            Some(&form),
            5.0,
            &take(0.5, 30),
            cpu,
            &none,
        )
        .unwrap();
        assert_eq!(on.frames.len(), 16);
        assert_eq!(on.frames[0], out.frames[0]);
    }

    #[test]
    fn what_cannot_be_recorded_is_refused() {
        let s = skirt();
        let form = Form::of_project(s.project()).unwrap().unwrap();
        let mut drape = drape::prepare(s.project(), Some(&form)).unwrap();
        let none = Progress::default();
        for (seconds, fps) in [(0.0, 24), (f64::NAN, 24), (31.0, 24), (1.0, 0), (1.0, 61)] {
            let e = record(
                s.project(),
                &mut drape,
                Some(&form),
                0.0,
                &take(seconds, fps),
                cpu,
                &none,
            );
            assert!(
                matches!(e, Err(CommandError::Invalid { .. })),
                "{seconds} {fps}"
            );
        }
        let e = record(
            s.project(),
            &mut drape,
            None,
            0.0,
            &take(1.0, 24),
            cpu,
            &none,
        );
        assert!(matches!(e, Err(CommandError::NoBodyToMove)));
    }
}
