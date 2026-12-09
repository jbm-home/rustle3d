//! Welded seams (docs/physics.md §5, "Welded seams"): once a sewn pair
//! has closed, its two particles become one.
//!
//! Solved as a stiff zero-length distance after the membranes, a seam
//! undid their work every substep: the membrane shortened each panel's
//! edge, which opened the seam a little; the seam then closed it by
//! stretching the triangles at its ends. A skirt's waist stretched from
//! 3 % to 12 % that way and passed the hips. Welded, the cloth's
//! constraints see one particle with both sides' mass, and the seam no
//! longer fights them: it is mesh connectivity, as on a sewn garment.
//!
//! Each group of welded particles keeps one particle (its lowest index)
//! that the cloth's constraints act on; the others follow it. Contacts
//! still see every particle (each with its own mass), and the group is
//! then brought back together at its centre of mass ([`Welds::fold`]).
//! Seams that have not closed yet stay distances, so the sewing goes on
//! as before. Nothing is welded in the start pose: see [`Welds::update`].

use glam::Vec3;

use crate::model::UNSEWN;

/// A sewn pair this close (m) is welded at the next frame. Seams close
/// to within a tenth of a millimetre once tight; still open, they are
/// centimetres apart.
pub const WELD_GAP: f32 = 0.001;

/// Which `seams` (over `n` particles) may be welded: all but those that
/// would make one particle of two that must stay apart (`cells`: the
/// particles of each triangle, hinge, elastic segment, stack or closure;
/// welded together, a triangle would collapse) or that hold a pinned
/// particle (`pinned`). Decided once, in the seams' order, so welding at
/// run time never makes a group these did not allow: the backends'
/// constraint colours, made on these groups, stay valid.
pub fn weldable(
    n: usize,
    seams: &[[u32; 2]],
    pinned: impl Fn(usize) -> bool,
    cells: &[&[u32]],
) -> Vec<bool> {
    let mut mates: Vec<Vec<u32>> = vec![Vec::new(); n];
    for cell in cells {
        for a in *cell {
            if let Some(list) = mates.get_mut(*a as usize) {
                list.extend(cell.iter().filter(|b| *b != a));
            }
        }
    }
    for list in &mut mates {
        list.sort_unstable();
        list.dedup();
    }
    let mut groups = Groups::new(n);
    seams
        .iter()
        .map(|[a, b]| {
            let (a, b) = (*a as usize, *b as usize);
            if a >= n || b >= n {
                return false;
            }
            let (ra, rb) = (groups.rep[a], groups.rep[b]);
            if ra == rb {
                return true;
            }
            if pinned(a) || pinned(b) {
                return false;
            }
            let clash = groups.members(ra).any(|u| {
                mates
                    .get(u as usize)
                    .is_some_and(|m| m.iter().any(|v| groups.rep.get(*v as usize) == Some(&rb)))
            });
            if !clash {
                groups.join(ra, rb);
            }
            !clash
        })
        .collect()
}

/// For each of `n` particles, the particle of its group once every
/// `weldable` seam is welded: what the backends colour constraints on.
pub fn all_welded(n: usize, seams: &[[u32; 2]], weldable: &[bool]) -> Vec<u32> {
    let mut groups = Groups::new(n);
    for ([a, b], ok) in seams.iter().zip(weldable) {
        let (Some(ra), Some(rb)) = (groups.rep.get(*a as usize), groups.rep.get(*b as usize))
        else {
            continue;
        };
        if *ok && ra != rb {
            groups.join(*ra, *rb);
        }
    }
    groups.rep
}

/// Groups of particles, each named by its lowest particle.
#[derive(Debug, Clone)]
struct Groups {
    /// Per particle, its group.
    rep: Vec<u32>,
    /// Per group's particle, the others of the group (sorted).
    others: Vec<Vec<u32>>,
}

impl Groups {
    fn new(n: usize) -> Self {
        Self {
            rep: (0..n as u32).collect(),
            others: vec![Vec::new(); n],
        }
    }

    fn members(&self, r: u32) -> impl Iterator<Item = u32> + '_ {
        std::iter::once(r).chain(self.others.get(r as usize).into_iter().flatten().copied())
    }

    /// Join groups `a` and `b` (distinct); returns the joined group.
    fn join(&mut self, a: u32, b: u32) -> u32 {
        let (keep, gone) = (a.min(b), a.max(b));
        let moved: Vec<u32> = self.members(gone).collect();
        for m in &moved {
            if let Some(r) = self.rep.get_mut(*m as usize) {
                *r = keep;
            }
        }
        if let Some(o) = self.others.get_mut(gone as usize) {
            o.clear();
        }
        if let Some(o) = self.others.get_mut(keep as usize) {
            o.extend(moved);
            o.sort_unstable();
        }
        keep
    }
}

/// The welds of a running simulation.
#[derive(Debug, Clone)]
pub struct Welds {
    groups: Groups,
    /// Per particle: its own mass (kg; 0 if pinned).
    mass: Vec<f32>,
    /// Per particle: the inverse mass the cloth's constraints use: its
    /// group's for the group's particle, 0 for the others.
    inv_mass: Vec<f32>,
}

impl Welds {
    /// No welds, for particles of inverse masses `inv_mass`.
    pub fn new(inv_mass: &[f32]) -> Self {
        Self {
            groups: Groups::new(inv_mass.len()),
            mass: inv_mass
                .iter()
                .map(|w| if *w > 0.0 { 1.0 / w } else { 0.0 })
                .collect(),
            inv_mass: inv_mass.to_vec(),
        }
    }

    /// Weld the `weldable` `seams` closed to within [`WELD_GAP`] at `x`;
    /// whether any was. Not at `time` 0: seams that start closed in the
    /// start pose, which is stretched, would keep its stretch (the
    /// joggers dropped 6.6 cm, their hems onto the floor); after the
    /// first frame they are welded with the others.
    pub fn update(&mut self, seams: &[[u32; 2]], weldable: &[bool], x: &[Vec3], time: f32) -> bool {
        let mut changed = false;
        if time <= 0.0 {
            return false;
        }
        for ([a, b], ok) in seams.iter().zip(weldable) {
            let (Some(ra), Some(rb), Some(pa), Some(pb)) = (
                self.groups.rep.get(*a as usize).copied(),
                self.groups.rep.get(*b as usize).copied(),
                x.get(*a as usize),
                x.get(*b as usize),
            ) else {
                continue;
            };
            if !ok || ra == rb || pa.distance(*pb) > WELD_GAP {
                continue;
            }
            let (keep, gone) = (ra.min(rb), ra.max(rb));
            self.groups.join(keep, gone);
            let mass: f32 = self
                .groups
                .members(keep)
                .filter_map(|m| self.mass.get(m as usize))
                .sum();
            if let Some(w) = self.inv_mass.get_mut(keep as usize) {
                *w = if mass > 0.0 { 1.0 / mass } else { 0.0 };
            }
            if let Some(w) = self.inv_mass.get_mut(gone as usize) {
                *w = 0.0;
            }
            changed = true;
        }
        changed
    }

    /// The particle the constraints of particle `i` act on.
    pub fn rep(&self, i: u32) -> u32 {
        self.groups.rep.get(i as usize).copied().unwrap_or(i)
    }

    /// Per particle, the inverse mass the cloth's constraints use.
    pub fn inv_mass(&self) -> &[f32] {
        &self.inv_mass
    }

    /// Per particle, the others of its group if it is a group's particle.
    pub fn others(&self) -> &[Vec<u32>] {
        &self.groups.others
    }

    /// Whether any particle is welded.
    pub fn any(&self) -> bool {
        self.groups.others.iter().any(|o| !o.is_empty())
    }

    /// The seam partner each particle is held by friction with
    /// ([`crate::model::Model::partner`]), for particles that are not
    /// welded to it: none for a group's other particles and for a pair
    /// now welded.
    pub fn partners(&self, partner: &[u32]) -> Vec<u32> {
        partner
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let r = self.rep(i as u32);
                if *p == UNSEWN || r != i as u32 || self.rep(*p) == r {
                    UNSEWN
                } else {
                    self.rep(*p)
                }
            })
            .collect()
    }

    /// Bring each group together at its centre of mass.
    pub fn fold(&self, x: &mut [Vec3]) {
        for (r, others) in self.groups.others.iter().enumerate() {
            if others.is_empty() {
                continue;
            }
            let at = |i: usize| (x.get(i).copied(), self.mass.get(i).copied());
            let mut sum = Vec3::ZERO;
            let mut mass = 0.0;
            for i in std::iter::once(r).chain(others.iter().map(|o| *o as usize)) {
                if let (Some(p), Some(m)) = at(i) {
                    sum += p * m;
                    mass += m;
                }
            }
            if mass <= 0.0 {
                continue;
            }
            let centre = sum / mass;
            for i in std::iter::once(r).chain(others.iter().map(|o| *o as usize)) {
                if let Some(p) = x.get_mut(i) {
                    *p = centre;
                }
            }
        }
    }

    /// Put each group's other particles where its particle is.
    pub fn spread(&self, x: &mut [Vec3]) {
        for (r, others) in self.groups.others.iter().enumerate() {
            let Some(p) = x.get(r).copied() else {
                continue;
            };
            for o in others {
                if let Some(q) = x.get_mut(*o as usize) {
                    *q = p;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn a_seam_inside_a_triangle_is_not_weldable() {
        // Triangle 0-1-2; seams 0↔3 (fine), 3↔1 (would join 0 and 1).
        let seams = [[0, 3], [3, 1], [2, 4]];
        let ok = weldable(5, &seams, |_| false, &[&[0, 1, 2]]);
        assert_eq!(ok, vec![true, false, true]);
        assert_eq!(all_welded(5, &seams, &ok), vec![0, 1, 2, 0, 2]);
    }

    #[test]
    fn pinned_particles_are_not_welded() {
        let ok = weldable(2, &[[0, 1]], |i| i == 1, &[]);
        assert_eq!(ok, vec![false]);
    }

    #[test]
    fn closed_pairs_weld_and_fold_at_their_centre_of_mass() {
        let mut welds = Welds::new(&[1.0, 0.5, 1.0]);
        let seams = [[1, 0], [1, 2]];
        let mut x = vec![Vec3::ZERO, Vec3::new(0.0005, 0.0, 0.0), Vec3::X];
        // Not in the start pose.
        assert!(!welds.update(&seams, &[true, true], &x, 0.0));
        assert!(welds.update(&seams, &[true, true], &x, 0.1));
        // 0 and 1 welded (masses 1 and 2), 2 still 1 m away.
        assert_eq!((welds.rep(1), welds.rep(2)), (0, 2));
        assert!((welds.inv_mass()[0] - 1.0 / 3.0).abs() < 1e-6);
        assert_eq!(welds.inv_mass()[1], 0.0);
        welds.fold(&mut x);
        assert!((x[0].x - 0.001 / 3.0).abs() < 1e-7 && x[1] == x[0]);
        x[0] = Vec3::Y;
        welds.spread(&mut x);
        assert_eq!(x[1], Vec3::Y);
        assert_eq!(welds.partners(&[1, 0, UNSEWN]), vec![UNSEWN; 3]);
    }
}
