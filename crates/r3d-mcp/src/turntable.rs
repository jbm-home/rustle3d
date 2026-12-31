//! A turn around the garment in photo quality, as a video (spec 89): for
//! the app, the command line and agents alike.

use std::f32::consts::TAU;

use glam::Vec3;
use r3d_io::video::Mp4;
use r3d_render::photo::{PhotoRenderer, PhotoScene, Quality, Settings};
use r3d_render::{Gpu, OrbitCamera, offscreen};

use crate::render::{RenderError, gpu_failure};

/// Pictures per second.
pub const FPS: u32 = 30;
/// How long a turn may last, and usually does (s).
pub const SECONDS: std::ops::RangeInclusive<u32> = 2..=60;
pub const SECONDS_DEFAULT: u32 = 10;
/// The video's usual size.
pub const SIZE: (u32, u32) = (1920, 1080);

/// Samples per pixel of each picture: fewer than in a photo, as noise shows
/// less in pictures that follow one another, and there are hundreds.
pub const fn samples(quality: Quality) -> u32 {
    match quality {
        Quality::Quick => 16,
        Quality::Good => 48,
        Quality::Best => 128,
    }
}

/// The video while it is made: refine [`Self::photo`] until it is done,
/// then [`Self::keep`] it, until every picture is there.
#[derive(Debug)]
pub struct Turntable {
    scene: PhotoScene,
    settings: Settings,
    /// Where the first picture is seen from.
    camera: OrbitCamera,
    /// The garment's middle, on the vertical the camera turns about.
    axis: Vec3,
    photo: PhotoRenderer,
    video: Mp4,
    done: u32,
    total: u32,
}

impl Turntable {
    /// One turn of `seconds` around `scene`, from `camera` on.
    pub fn new(
        gpu: &Gpu,
        scene: PhotoScene,
        camera: OrbitCamera,
        settings: Settings,
        (width, height): (u32, u32),
        seconds: u32,
    ) -> Result<Self, RenderError> {
        let video = Mp4::new(width, height, FPS)?;
        let axis = scene
            .bounds()
            .map_or(Vec3::ZERO, |(lo, hi)| (lo + hi) * 0.5);
        let photo = PhotoRenderer::new(gpu, &scene, &camera, settings, width, height)
            .map_err(gpu_failure)?;
        Ok(Self {
            scene,
            settings,
            camera,
            axis,
            photo,
            video,
            done: 0,
            total: seconds.clamp(*SECONDS.start(), *SECONDS.end()) * FPS,
        })
    }

    /// The picture being refined.
    pub fn photo(&mut self) -> &mut PhotoRenderer {
        &mut self.photo
    }

    /// The pictures kept so far, and in all.
    pub fn progress(&self) -> (u32, u32) {
        (self.done, self.total)
    }

    pub fn is_done(&self) -> bool {
        self.done >= self.total
    }

    /// Put the refined picture in the video and go on to the next one.
    pub fn keep(&mut self, gpu: &Gpu) -> Result<(), RenderError> {
        self.photo.resolve(gpu);
        let pixels = offscreen::read_pixels(gpu, self.photo.image()).map_err(gpu_failure)?;
        self.video.push(&pixels)?;
        self.done += 1;
        if self.is_done() {
            return Ok(());
        }
        // The last picture stops one step short of the first: played again
        // and again, the turn goes on evenly.
        let turn = TAU * self.done as f32 / self.total as f32;
        let camera = self.camera.turned(self.axis, turn);
        let s = self.settings;
        if !self
            .photo
            .aim(&camera, s.turn_deg, s.brightness, s.place_size_m)
        {
            // The camera left the studio: build it again around it.
            let (w, h) = self.photo.size();
            self.photo =
                PhotoRenderer::new(gpu, &self.scene, &camera, s, w, h).map_err(gpu_failure)?;
        }
        Ok(())
    }

    /// The MP4 file.
    pub fn finish(self) -> Result<Vec<u8>, RenderError> {
        Ok(self.video.finish()?)
    }
}
