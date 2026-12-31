//! Orbit camera for the 3D view (metres, Y up).

use glam::camera::rh::{proj::directx, view};
use glam::{Mat4, Quat, Vec2, Vec3};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrbitCamera {
    pub target: Vec3,
    /// Horizontal angle around the target (radians).
    pub yaw: f32,
    /// Vertical angle (radians, clamped to avoid flipping).
    pub pitch: f32,
    pub distance: f32,
    /// Field of view along the shorter side of the view (radians).
    pub fov_y: f32,
    /// How far the view is slid along its own right and up directions
    /// (m): the camera turns about `target` all the same, off the view's
    /// centre ([`Self::pan`]).
    pub shift: Vec2,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            // Frames a standing adult (FRAMED_HEIGHT_M) from head to toe.
            target: Vec3::new(0.0, 0.9, 0.0),
            yaw: 0.5,
            pitch: 0.08,
            distance: 3.6,
            fov_y: 35f32.to_radians(),
            shift: Vec2::ZERO,
        }
    }
}

impl OrbitCamera {
    /// The height of the body the default framing is made for (m).
    pub const FRAMED_HEIGHT_M: f32 = 1.8;

    /// The height angle of a view from above (radians): 80°, the highest
    /// a photo's camera goes.
    pub const TOP_PITCH: f32 = 80.0 * std::f32::consts::PI / 180.0;

    /// The default framing, looking at the body from `yaw` (radians: 0 =
    /// from the front, π/2 = from its left side, π = from the back).
    pub fn facing(yaw: f32) -> Self {
        Self {
            yaw,
            pitch: 0.05,
            ..Self::default()
        }
    }

    /// The same view of a body `k` times as tall (both standing on the
    /// floor at the origin).
    pub fn scaled(self, k: f32) -> Self {
        let k = k.max(0.05);
        Self {
            target: self.target * k,
            distance: (self.distance * k).clamp(0.3, 20.0),
            shift: self.shift * k,
            ..self
        }
    }

    /// This framing of a standing adult made for a body `height_m` tall (a
    /// child's comes closer and lower).
    pub fn for_height(self, height_m: f32) -> Self {
        if height_m > 0.0 {
            self.scaled(height_m / Self::FRAMED_HEIGHT_M)
        } else {
            self
        }
    }

    /// Looking from `yaw` (as in [`Self::facing`]) at the box `lo`–`hi`,
    /// close enough for it to fill the view's shorter side, with a margin.
    pub fn framing(lo: Vec3, hi: Vec3, yaw: f32) -> Self {
        let defaults = Self::facing(yaw);
        let radius = ((hi - lo).length() * 0.5).max(0.05);
        Self {
            target: (lo + hi) * 0.5,
            pitch: 0.12,
            distance: (radius * 1.08 / (defaults.fov_y * 0.5).sin()).clamp(0.3, 20.0),
            ..defaults
        }
    }

    /// This view carried `turn` radians around the vertical through `axis`,
    /// counter-clockwise seen from above: what stands there seems to turn
    /// on a plate the other way, the framing kept.
    pub fn turned(self, axis: Vec3, turn: f32) -> Self {
        let axis = Vec3::new(axis.x, 0.0, axis.z);
        Self {
            target: axis + Quat::from_rotation_y(turn) * (self.target - axis),
            yaw: self.yaw + turn,
            ..self
        }
    }

    /// This view with what it looks at `k` times as large: closer, then,
    /// at the nearest a photo's camera stands, through a longer lens.
    pub fn closer(self, k: f32) -> Self {
        let wanted = self.distance / k.max(1e-3);
        let distance = wanted.clamp(0.3, 20.0);
        let lens = (distance / wanted).max(1.0);
        Self {
            distance,
            fov_y: 2.0 * ((self.fov_y * 0.5).tan() / lens).atan(),
            ..self
        }
    }

    pub fn eye(&self) -> Vec3 {
        self.orbit_eye() + self.slide()
    }

    /// The point in the middle of the view: `target`, slid with the view.
    pub fn centre(&self) -> Vec3 {
        self.target + self.slide()
    }

    /// The eye before the view is slid.
    fn orbit_eye(&self) -> Vec3 {
        let pitch = self.pitch.clamp(-1.4, 1.4);
        self.target
            + self.distance
                * Vec3::new(
                    self.yaw.sin() * pitch.cos(),
                    pitch.sin(),
                    self.yaw.cos() * pitch.cos(),
                )
    }

    /// `shift` in the world: along the view's right and up.
    fn slide(&self) -> Vec3 {
        let forward = (self.target - self.orbit_eye())
            .try_normalize()
            .unwrap_or(Vec3::NEG_Z);
        let right = forward.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
        let up = right.cross(forward);
        right * self.shift.x + up * self.shift.y
    }

    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        // wgpu uses the DirectX clip-space convention (z in 0..1, y up).
        let view = view::look_at_mat4(self.eye(), self.centre(), Vec3::Y);
        let aspect = aspect.max(1e-3);
        let proj = directx::perspective(self.vertical_fov(aspect), aspect, 0.05, 50.0);
        proj * view
    }

    /// `fov_y` is the field of view along the *shorter* side, so the subject
    /// stays framed in tall, narrow views as well as wide ones.
    fn vertical_fov(&self, aspect: f32) -> f32 {
        if aspect >= 1.0 {
            self.fov_y
        } else {
            2.0 * ((self.fov_y / 2.0).tan() / aspect).atan()
        }
    }

    /// The camera a project's photo setup describes.
    pub fn from_photo(c: &r3d_core::PhotoCamera) -> Self {
        let [x, y, z] = c.target_mm.map(|v| (v / 1000.0) as f32);
        Self {
            target: Vec3::new(x, y, z),
            yaw: (c.yaw_deg.to_radians()) as f32,
            pitch: (c.pitch_deg.to_radians()) as f32,
            distance: (c.distance_mm / 1000.0) as f32,
            fov_y: c.field_of_view() as f32,
            shift: Vec2::ZERO,
        }
    }

    /// This camera as a project's photo setup holds it, within its ranges.
    pub fn to_photo(&self) -> r3d_core::PhotoCamera {
        use r3d_core::photo::{DISTANCE_MM, FOCAL_MM, PITCH_DEG};
        let clamp = |v: f64, r: std::ops::RangeInclusive<f64>| v.clamp(*r.start(), *r.end());
        let yaw = f64::from(self.yaw).to_degrees().rem_euclid(360.0);
        r3d_core::PhotoCamera {
            // A slid view is the same photo turned about its middle.
            target_mm: self.centre().to_array().map(|v| f64::from(v) * 1000.0),
            yaw_deg: if yaw > 180.0 { yaw - 360.0 } else { yaw },
            pitch_deg: clamp(f64::from(self.pitch).to_degrees(), PITCH_DEG),
            distance_mm: clamp(f64::from(self.distance) * 1000.0, DISTANCE_MM),
            focal_mm: clamp(
                r3d_core::PhotoCamera::focal_for(f64::from(self.fov_y)),
                FOCAL_MM,
            ),
        }
    }

    /// Rotate by a pointer drag (in pixels).
    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.yaw -= dx * 0.008;
        self.pitch = (self.pitch + dy * 0.008).clamp(-1.4, 1.4);
    }

    /// Where `p` appears in a `width × height` view: pixel position (x
    /// right, y down) and depth along the viewing direction (m). `None`
    /// behind the camera.
    pub fn project(&self, p: Vec3, width: u32, height: u32) -> Option<(Vec2, f32)> {
        let (w, h) = (width.max(1) as f32, height.max(1) as f32);
        let clip = self.view_proj(w / h) * p.extend(1.0);
        if clip.w <= 1e-6 {
            return None;
        }
        let ndc = clip.truncate() / clip.w;
        let pixel = Vec2::new((ndc.x + 1.0) / 2.0 * w, (1.0 - ndc.y) / 2.0 * h);
        Some((pixel, (p - self.eye()).dot(self.forward())))
    }

    /// The ray through pixel (`x`, `y`): origin (the eye) and unit
    /// direction.
    pub fn ray(&self, x: f32, y: f32, width: u32, height: u32) -> (Vec3, Vec3) {
        let (w, h) = (width.max(1) as f32, height.max(1) as f32);
        let ndc = Vec2::new(2.0 * x / w - 1.0, 1.0 - 2.0 * y / h);
        let inverse = self.view_proj(w / h).inverse();
        let near = inverse.project_point3(ndc.extend(0.0));
        let far = inverse.project_point3(ndc.extend(1.0));
        let eye = self.eye();
        (eye, (far - near).try_normalize().unwrap_or(self.forward()))
    }

    /// Unit viewing direction.
    pub fn forward(&self) -> Vec3 {
        (self.target - self.orbit_eye())
            .try_normalize()
            .unwrap_or(Vec3::NEG_Z)
    }

    /// Slide the view by a pointer drag of (`dx`, `dy`) pixels in a
    /// `width × height` view: what lies at the depth of `target` follows
    /// the pointer, and zooming goes towards the view's new middle. The
    /// camera still turns about `target`.
    pub fn pan(&mut self, dx: f32, dy: f32, width: u32, height: u32) {
        let (w, h) = (width.max(1) as f32, height.max(1) as f32);
        let per_px = 2.0 * self.distance * (self.vertical_fov(w / h) * 0.5).tan() / h;
        self.shift += Vec2::new(-dx, dy) * per_px;
    }

    /// Zoom by a scroll amount (positive = closer).
    pub fn zoom(&mut self, amount: f32) {
        self.distance = (self.distance * (1.0 - amount * 0.1)).clamp(0.3, 20.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pan_keeps_the_point_under_the_pointer() {
        let mut c = OrbitCamera::default();
        let (pixel, _) = c.project(c.target, 800, 600).unwrap();
        let held = c.target;
        c.pan(120.0, -45.0, 800, 600);
        let (moved, _) = c.project(held, 800, 600).unwrap();
        assert!(
            (moved - pixel - Vec2::new(120.0, -45.0)).length() < 0.5,
            "{moved}"
        );
        // It slides: the point turned about, the angles and the distance
        // stay.
        let d = OrbitCamera::default();
        assert_eq!(
            (c.target, c.yaw, c.pitch, c.distance),
            (d.target, d.yaw, d.pitch, d.distance)
        );
        // Zooming in keeps the new middle in the middle.
        let middle = c.centre();
        c.zoom(5.0);
        let (at, _) = c.project(middle, 800, 600).unwrap();
        assert!((at - Vec2::new(400.0, 300.0)).length() < 0.5, "{at}");
    }

    #[test]
    fn facing_looks_from_that_side() {
        let front = OrbitCamera::facing(0.0).eye();
        assert!(front.z > 3.0 && front.x.abs() < 1e-5);
        let left = OrbitCamera::facing(std::f32::consts::FRAC_PI_2).eye();
        assert!(left.x > 3.0);
    }

    #[test]
    fn framing_shows_the_whole_box() {
        let (lo, hi) = (Vec3::new(-0.3, 0.8, -0.15), Vec3::new(0.3, 1.5, 0.15));
        let c = OrbitCamera::framing(lo, hi, 0.4);
        for corner in 0..8 {
            let p = Vec3::new(
                if corner & 1 == 0 { lo.x } else { hi.x },
                if corner & 2 == 0 { lo.y } else { hi.y },
                if corner & 4 == 0 { lo.z } else { hi.z },
            );
            let (px, _) = c.project(p, 800, 600).unwrap();
            assert!(px.x > 0.0 && px.x < 800.0 && px.y > 0.0 && px.y < 600.0);
        }
        assert!(c.distance < OrbitCamera::default().distance);
    }

    #[test]
    fn a_turn_keeps_the_axis_where_it_is_in_the_view() {
        let mut c = OrbitCamera {
            target: Vec3::new(0.2, 1.1, 0.1),
            ..OrbitCamera::default()
        };
        c.pan(60.0, 25.0, 800, 600);
        let axis = Vec3::new(0.05, 0.9, -0.02);
        let (before, depth) = c.project(axis, 800, 600).unwrap();
        for turn in [0.3, 2.0, 5.0] {
            let (at, d) = c.turned(axis, turn).project(axis, 800, 600).unwrap();
            assert!((at - before).length() < 0.01 && (d - depth).abs() < 1e-4);
        }
        // A quarter turn from the front looks at the left side.
        let side = OrbitCamera::facing(0.0).turned(Vec3::ZERO, std::f32::consts::FRAC_PI_2);
        assert!(side.eye().x > 3.0);
    }

    #[test]
    fn closer_makes_things_larger() {
        let near = OrbitCamera::framing(Vec3::new(-0.1, 1.0, -0.1), Vec3::splat(0.1), 0.0);
        for c in [OrbitCamera::default(), near] {
            // A point beside the target, across the view.
            let beside = c.target + Vec3::new(c.yaw.cos(), 0.0, -c.yaw.sin()) * 0.05;
            let off = |c: OrbitCamera| c.project(beside, 800, 800).unwrap().0.x - 400.0;
            for k in [0.5, 2.0, 8.0] {
                let ratio = off(c.closer(k)) / off(c);
                assert!((ratio / k - 1.0).abs() < 0.02, "{k}: {ratio}");
            }
            assert_eq!(c.closer(1.0).distance, c.distance);
        }
    }

    #[test]
    fn rays_go_through_projected_points() {
        let c = OrbitCamera::default();
        let p = Vec3::new(0.1, 1.2, -0.05);
        for (w, h) in [(800, 600), (300, 900)] {
            let (pixel, depth) = c.project(p, w, h).unwrap();
            let (origin, dir) = c.ray(pixel.x, pixel.y, w, h);
            let along = (p - origin).dot(dir);
            assert!((origin + dir * along - p).length() < 1e-4);
            assert!((depth - (p - c.eye()).dot(c.forward())).abs() < 1e-6);
        }
        // The target is in the middle of the view.
        let (centre, _) = c.project(c.target, 800, 600).unwrap();
        assert!((centre - Vec2::new(400.0, 300.0)).length() < 1e-2);
    }

    #[test]
    fn photo_setups_hold_the_camera() {
        let c = OrbitCamera {
            yaw: 7.0,
            ..OrbitCamera::default()
        };
        let back = OrbitCamera::from_photo(&c.to_photo());
        assert!(back.target.distance(c.target) < 1e-5);
        assert!((back.eye() - c.eye()).length() < 1e-4);
        assert!((back.fov_y - c.fov_y).abs() < 1e-6);
        // The default lens is a 38 mm.
        assert!((c.to_photo().focal_mm - 38.06).abs() < 0.01);
    }

    #[test]
    fn narrow_views_widen_the_vertical_fov() {
        let c = OrbitCamera::default();
        assert_eq!(c.vertical_fov(1.5), c.fov_y);
        // Horizontal FOV of a half-width view equals fov_y.
        let v = c.vertical_fov(0.5);
        let horizontal = 2.0 * ((v / 2.0).tan() * 0.5).atan();
        assert!((horizontal - c.fov_y).abs() < 1e-5);
    }
}
