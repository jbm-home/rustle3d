//! Stretches of outline in a graded size (`docs/specs/18-grading.md`): the
//! seams, zippers, elastics, topstitching and bindings that run along
//! part of a path (`from_mm`, `to_mm`) follow its length.
//!
//! Every edge or line has one map from its base length to its length in
//! the size, so stretches that touch still do. A stretch sewn flat to a
//! whole side grows by as much as that side (not at all for a strap, a
//! lace, a belt loop); the rest of the path takes the difference, evenly.

use std::collections::BTreeMap;

use crate::detail::Detail;
use crate::model::{Project, SeamSide};
use crate::seam::{Span, Track};
use crate::trim::Zipper;

/// Lengths closer than this are the same (mm).
const SAME_MM: f64 = 1e-6;

/// A stretch whose length in the size is known.
struct Known {
    from: f64,
    to: f64,
    sized: f64,
}

/// How places along one track move from the base size to another.
struct TrackMap {
    base: f64,
    sized: f64,
    /// In no order, apart from each other.
    known: Vec<Known>,
}

impl TrackMap {
    fn changes(&self) -> bool {
        (self.base - self.sized).abs() > SAME_MM
    }

    /// The stretch from `from` to `to` is `sized` long in the size. One
    /// over a stretch already known says nothing more: several layers
    /// sewn there share it.
    fn know(&mut self, from: f64, to: f64, sized: f64) {
        let apart = |k: &Known| to <= k.from + SAME_MM || from >= k.to - SAME_MM;
        if to - from > SAME_MM && sized > 0.0 && self.known.iter().all(apart) {
            self.known.push(Known { from, to, sized });
        }
    }

    /// Where the place `s` mm along the track in the base size is in the
    /// other.
    fn at(&self, s: f64) -> f64 {
        if self.base <= SAME_MM {
            return 0.0;
        }
        let s = s.clamp(0.0, self.base);
        let even = s * self.sized / self.base;
        let known: f64 = self.known.iter().map(|k| k.to - k.from).sum();
        let known_sized: f64 = self.known.iter().map(|k| k.sized).sum();
        let (rest, sized_rest) = (self.base - known, self.sized - known_sized);
        // What the known stretches and the rest are multiplied by.
        let (fit, stretch) = if rest <= SAME_MM {
            // They are all of the track: they share its length.
            (self.sized / known_sized, 0.0)
        } else if sized_rest >= 0.0 {
            (1.0, sized_rest / rest)
        } else {
            // They do not fit on the track.
            return even;
        };
        let (mut before, mut out) = (0.0, 0.0);
        for k in &self.known {
            let part = (s.min(k.to) - k.from).max(0.0);
            before += part;
            out += part / (k.to - k.from) * k.sized * fit;
        }
        out + (s - before) * stretch
    }
}

struct Maps(BTreeMap<Track, TrackMap>);

impl Maps {
    /// Whether the path of `side` has another length in the size.
    fn changes(&self, side: &SeamSide) -> bool {
        side.tracks()
            .iter()
            .any(|t| self.0.get(t).is_some_and(TrackMap::changes))
    }

    /// Where `s` mm along the path of `side` is in the size.
    fn at(&self, side: &SeamSide, s: f64) -> f64 {
        let mut left = s;
        let mut out = 0.0;
        for map in side.tracks().iter().filter_map(|t| self.0.get(t)) {
            out += map.at(left);
            left -= map.base;
            if left <= 0.0 {
                break;
            }
        }
        out
    }

    fn follow(&self, side: &mut SeamSide) {
        if self.changes(side) {
            let (from, to) = (side.from_mm, side.to_mm);
            side.from_mm = from.map(|s| self.at(side, s));
            side.to_mm = to.map(|s| self.at(side, s));
        }
    }
}

fn partial(side: &SeamSide) -> bool {
    side.from_mm.is_some() || side.to_mm.is_some()
}

impl Project {
    /// Move the stretches of this project, whose points and lines were
    /// just put in another size than `base`'s, to where they are along
    /// their paths in that size.
    pub(crate) fn follow_stretches(&mut self, base: &Project) {
        let joins: Vec<(&SeamSide, &SeamSide)> = base
            .seams
            .values()
            .filter(|s| !s.gathered)
            .map(|s| (&s.a, &s.b))
            .chain(base.zippers.values().flat_map(Zipper::facing))
            .collect();
        let sides = base
            .seams
            .values()
            .flat_map(|s| [&s.a, &s.b])
            .chain(base.zippers.values().flat_map(Zipper::stretches))
            .chain(base.details.values().flat_map(Detail::sides));
        let mut maps = Maps(BTreeMap::new());
        for track in sides.flat_map(SeamSide::tracks) {
            if let (false, Some(from), Some(to)) = (
                maps.0.contains_key(&track),
                base.track_length(track),
                self.track_length(track),
            ) {
                maps.0.insert(
                    track,
                    TrackMap {
                        base: from,
                        sized: to,
                        known: Vec::new(),
                    },
                );
            }
        }
        for (a, b) in joins {
            for (side, other) in [(a, b), (b, a)] {
                if !partial(side) || !maps.changes(side) {
                    continue;
                }
                // The other side's growth, when it does not itself depend
                // on where a stretch ends.
                let growth = if !maps.changes(other) {
                    0.0
                } else if partial(other) {
                    continue;
                } else {
                    let length = |p: &Project| p.side_length(other).unwrap_or_default();
                    length(self) - length(base)
                };
                let spans = base.side_spans(side).unwrap_or_default();
                let length: f64 = spans.iter().map(Span::length).sum();
                if length <= SAME_MM {
                    continue;
                }
                for span in spans {
                    if let Some(map) = maps.0.get_mut(&span.track) {
                        let sized = span.length() * (1.0 + growth / length);
                        map.know(span.from, span.to, sized);
                    }
                }
            }
        }
        for s in self.seams.values_mut() {
            maps.follow(&mut s.a);
            maps.follow(&mut s.b);
        }
        for z in self.zippers.values_mut() {
            for side in z.stretches_mut() {
                maps.follow(side);
            }
        }
        for d in self.details.values_mut() {
            for side in d.sides_mut() {
                maps.follow(side);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(base: f64, sized: f64, known: &[(f64, f64, f64)]) -> TrackMap {
        let mut m = TrackMap {
            base,
            sized,
            known: Vec::new(),
        };
        for (from, to, sized) in known {
            m.know(*from, *to, *sized);
        }
        m
    }

    #[test]
    fn places_move_evenly() {
        let m = map(100.0, 150.0, &[]);
        assert_eq!((m.at(0.0), m.at(40.0), m.at(100.0)), (0.0, 60.0, 150.0));
        // Past the end is the end.
        assert_eq!(m.at(120.0), 150.0);
    }

    #[test]
    fn a_known_stretch_has_its_length_and_the_rest_takes_the_difference() {
        // A strap: 80 mm outside it become 120.
        let m = map(100.0, 140.0, &[(40.0, 60.0, 20.0)]);
        assert_eq!((m.at(40.0), m.at(60.0), m.at(100.0)), (60.0, 80.0, 140.0));
        // A second layer on the same stretch changes nothing.
        let m = map(100.0, 140.0, &[(40.0, 60.0, 20.0), (40.0, 60.0, 30.0)]);
        assert_eq!((m.at(40.0), m.at(60.0), m.at(100.0)), (60.0, 80.0, 140.0));
        // A lap of 20 mm beside a sewn stretch that takes all the growth.
        let m = map(100.0, 140.0, &[(20.0, 100.0, 120.0)]);
        assert_eq!((m.at(20.0), m.at(60.0), m.at(100.0)), (20.0, 80.0, 140.0));
    }

    #[test]
    fn stretches_that_do_not_fit_share_the_track() {
        // All of the track, twice its length asked for.
        let m = map(100.0, 150.0, &[(0.0, 40.0, 100.0), (40.0, 100.0, 200.0)]);
        assert_eq!((m.at(40.0), m.at(100.0)), (50.0, 150.0));
        // Longer than the track: everything moves evenly.
        let m = map(100.0, 50.0, &[(10.0, 80.0, 70.0)]);
        assert_eq!((m.at(10.0), m.at(80.0)), (5.0, 40.0));
    }
}
