//! Where a scene's cloth can be. Cloth out of it was thrown away: the
//! drape has blown up (docs/specs/74-blow-up-stops.md). It says nothing of
//! speed: a sound drape's seams snap shut at tens of metres a second.

use glam::{Vec2, Vec3};

use crate::model::{join, root};
use crate::scene::SimScene;

/// The box around everything cloth starts on, falls on or is held by,
/// grown on every side by the longest dimension of the largest piece and,
/// over a floor, sideways by its height: cloth that falls from there and
/// glances off the body lands no farther than about the height it fell.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reach {
    lo: Vec3,
    hi: Vec3,
    /// The longest dimension of the largest piece (m).
    piece: f32,
    ground: Option<f32>,
}

impl Reach {
    /// Of `scene`, whose valid triangles are `corners`: around the cloth
    /// as it starts (its pins with it), the body over its whole motion and
    /// the floor. Without a floor, falling cloth falls for ever.
    pub(crate) fn new(scene: &SimScene, corners: &[[u32; 3]]) -> Self {
        let mut points: Vec<Vec3> = scene.particles.iter().map(|p| p.position).collect();
        if let Some(body) = &scene.collider {
            points.extend(body.bounds());
            if let Some(motion) = &scene.motion {
                points.extend(motion.bounds(body));
                points.extend(motion.carried(&scene.followers));
            }
        }
        let (mut lo, mut hi) = points.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| {
            (lo.min(*p), hi.max(*p))
        });
        if let Some(ground) = scene.ground {
            lo.y = lo.y.min(ground);
            hi.y = hi.y.max(ground);
        } else if !scene.weightless {
            lo.y = f32::NEG_INFINITY;
        }
        Self {
            lo,
            hi,
            piece: longest_piece(scene, corners),
            ground: scene.ground,
        }
    }

    /// The pointer pulls the cloth to `p`: cloth can be there from now on,
    /// and around it.
    pub fn include(&mut self, p: Vec3) {
        if p.is_finite() {
            self.lo = self.lo.min(p);
            self.hi = self.hi.max(p);
        }
    }

    /// The point of `x` farthest out of reach, or one that is not a
    /// number; `None` when all are within reach.
    pub fn left(&self, x: &[Vec3]) -> Option<usize> {
        let fall = self.ground.map_or(0.0, |y| self.hi.y - y);
        let margin = Vec3::new(fall, 0.0, fall) + self.piece;
        let (lo, hi) = (self.lo - margin, self.hi + margin);
        let out = |p: Vec3| {
            if p.is_finite() {
                p.distance(p.clamp(lo, hi))
            } else {
                f32::INFINITY
            }
        };
        x.iter()
            .enumerate()
            .map(|(i, p)| (i, out(*p)))
            .filter(|(_, d)| *d > 0.0)
            .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))
            .map(|(i, _)| i)
    }
}

/// The longest dimension of the largest piece on the pattern (m), as the
/// diagonal of its box. A piece is cloth joined by triangles.
fn longest_piece(scene: &SimScene, corners: &[[u32; 3]]) -> f32 {
    let mut parent: Vec<u32> = (0..scene.particles.len() as u32).collect();
    for [a, b, c] in corners {
        join(&mut parent, *a, *b);
        join(&mut parent, *b, *c);
    }
    let mut boxes = vec![(Vec2::MAX, Vec2::MIN); parent.len()];
    for (i, p) in (0u32..).zip(&scene.particles) {
        if let Some((lo, hi)) = boxes.get_mut(root(&mut parent, i) as usize) {
            *lo = lo.min(p.rest);
            *hi = hi.max(p.rest);
        }
    }
    boxes
        .iter()
        .filter(|(lo, hi)| lo.cmple(*hi).all())
        .map(|(lo, hi)| lo.distance(*hi))
        .fold(0.0, f32::max)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::scene::{Particle, Triangle};

    /// A right triangle of 30 and 40 cm, 1 m up.
    fn scene() -> SimScene {
        let p = |x: f32, z: f32| Particle {
            position: Vec3::new(x, 1.0, z),
            rest: Vec2::new(x, z),
            pinned: false,
        };
        SimScene {
            particles: vec![p(0.0, 0.0), p(0.3, 0.0), p(0.0, 0.4)],
            triangles: vec![Triangle {
                vertices: [0, 1, 2],
                fabric: 0,
                garment: 0,
                warp: Vec2::Y,
            }],
            ground: Some(0.0),
            ..SimScene::default()
        }
    }

    #[test]
    fn cloth_reaches_its_length_past_its_start_and_the_floor() {
        let mut reach = Reach::new(&scene(), &[[0, 1, 2]]);
        // On the floor, and 40 cm past the start.
        assert_eq!(reach.left(&[Vec3::ZERO, Vec3::new(0.7, 1.4, 0.0)]), None);
        // Fallen from 1 m and thrown aside by what it fell on, no farther.
        assert_eq!(reach.left(&[Vec3::X * 1.7]), None);
        assert_eq!(reach.left(&[Vec3::X * 1.9]), Some(0));
        // The farthest out is named; a point that is not a number first.
        let out = [Vec3::Y, Vec3::Y * 1.6, Vec3::Y * 9.0];
        assert_eq!(reach.left(&out), Some(2));
        assert_eq!(reach.left(&[out[2], Vec3::NAN]), Some(1));
        // Pulled there, it may be there.
        reach.include(Vec3::Y * 9.0);
        assert_eq!(reach.left(&out), None);
    }

    #[test]
    fn without_a_floor_cloth_may_fall_for_ever() {
        let mut s = scene();
        s.ground = None;
        let reach = Reach::new(&s, &[[0, 1, 2]]);
        assert_eq!(reach.left(&[Vec3::Y * -100.0]), None);
        assert_eq!(reach.left(&[Vec3::Y * 100.0]), Some(0));
    }
}
