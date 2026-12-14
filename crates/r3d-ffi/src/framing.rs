//! What a board view shows of the pattern: all of it until the user works
//! on it, then a framing that holds still, which follows an agent's pieces
//! when they land outside (docs/specs/09-mcp-connector.md).

use std::time::{Duration, Instant};

use r3d_geom::Aabb;
use r3d_render::board::BoardView;

/// How long the board takes to show an agent's new pieces.
const GLIDE: Duration = Duration::from_millis(400);

/// The framing on its way to another one.
#[derive(Clone, Copy, Debug)]
struct Glide {
    from: BoardView,
    since: Instant,
}

/// A board's pan and zoom.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Framing {
    /// The framing held; `None` fits the pattern.
    held: Option<BoardView>,
    /// On its way to `held`.
    glide: Option<Glide>,
    /// The user panned or zoomed: it stays where they put it.
    moved: bool,
    /// What the last frame showed.
    drawn: Option<BoardView>,
    /// The agents' changes it has followed so far.
    followed: u64,
}

impl Framing {
    /// Fits the pattern; agents made `changes` changes so far.
    pub(crate) fn new(changes: u64) -> Self {
        Self {
            held: None,
            glide: None,
            moved: false,
            drawn: None,
            followed: changes,
        }
    }

    /// The same framing for a view of another size.
    pub(crate) fn resized(self) -> Self {
        Self {
            drawn: None,
            glide: None,
            ..self
        }
    }

    /// What the board shows at `now`; `None`: it fits the pattern.
    pub(crate) fn shown(&self, now: Instant) -> Option<BoardView> {
        let to = self.held?;
        let Some(Glide { from, since }) = self.glide else {
            return Some(to);
        };
        let t = (now.saturating_duration_since(since).as_secs_f64() / GLIDE.as_secs_f64()).min(1.0);
        let t = t * t * (3.0 - 2.0 * t);
        Some(BoardView {
            center: from.center.lerp(to.center, t),
            mm_per_px: from.mm_per_px + (to.mm_per_px - from.mm_per_px) * t,
        })
    }

    /// Hold `view`, shown now: the pattern is worked on.
    pub(crate) fn hold(&mut self, view: BoardView) {
        self.held = Some(view);
        self.glide = None;
    }

    /// The user panned or zoomed to `view`.
    pub(crate) fn move_to(&mut self, view: BoardView) {
        self.hold(view);
        self.moved = true;
    }

    /// Fit the pattern again, and follow the agents again.
    pub(crate) fn fit(&mut self) {
        *self = Self::new(self.followed);
    }

    /// A frame showed `view`.
    pub(crate) fn drew(&mut self, view: BoardView) {
        self.drawn = Some(view);
    }

    /// Whether agents changed the pattern since [`Self::follow`].
    pub(crate) fn behind(&self, changes: u64) -> bool {
        self.followed != changes
    }

    /// Agents changed the pattern, now within `bounds`: go and show all of
    /// it if a part is out of the `width × height` view, unless the user
    /// chose what to look at.
    pub(crate) fn follow(
        &mut self,
        changes: u64,
        bounds: Option<Aabb>,
        width: u32,
        height: u32,
        now: Instant,
    ) {
        self.followed = changes;
        if self.moved {
            return;
        }
        // Not drawn yet: it will fit the pattern.
        let (Some(from), Some(b)) = (self.shown(now).or(self.drawn), bounds) else {
            return;
        };
        let to = self.held.unwrap_or(from);
        let (a, c) = (
            to.to_pixels(b.min, width, height),
            to.to_pixels(b.max, width, height),
        );
        let inside = a.x >= 0.0 && c.y >= 0.0 && c.x <= width.into() && a.y <= height.into();
        if inside {
            // A change within the view does not move it.
            self.held = Some(to);
            return;
        }
        self.held = Some(BoardView::fit(bounds, width, height));
        self.glide = Some(Glide { from, since: now });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use r3d_geom::DVec2;

    const W: u32 = 800;
    const H: u32 = 600;

    fn piece(width: f64) -> Option<Aabb> {
        Some(Aabb {
            min: DVec2::ZERO,
            max: DVec2::new(width, 300.0),
        })
    }

    /// A board that showed a 400 mm piece, fitted.
    fn drawn() -> Framing {
        let mut f = Framing::new(0);
        f.drew(BoardView::fit(piece(400.0), W, H));
        f
    }

    fn gliding(f: &Framing, now: Instant) -> bool {
        f.shown(now) != f.shown(now + GLIDE)
    }

    #[test]
    fn a_piece_out_of_view_is_glided_to() {
        let (mut f, start) = (drawn(), Instant::now());
        assert!(f.behind(1));
        f.follow(1, piece(2000.0), W, H, start);
        assert!(!f.behind(1));
        // From what was shown, to the whole pattern.
        assert_eq!(f.shown(start), Some(BoardView::fit(piece(400.0), W, H)));
        assert!(gliding(&f, start));
        let end = start + GLIDE;
        assert!(!gliding(&f, end));
        assert_eq!(f.shown(end), Some(BoardView::fit(piece(2000.0), W, H)));
        // Another one lands on the way there: no jump.
        let mid = start + GLIDE / 2;
        let before = f.shown(mid);
        f.follow(2, piece(4000.0), W, H, mid);
        assert_eq!(f.shown(mid), before);
        assert_eq!(
            f.shown(mid + GLIDE),
            Some(BoardView::fit(piece(4000.0), W, H))
        );
    }

    #[test]
    fn a_change_in_view_does_not_move_the_board() {
        let (mut f, now) = (drawn(), Instant::now());
        f.follow(1, piece(390.0), W, H, now);
        assert!(!gliding(&f, now));
        assert_eq!(f.shown(now), Some(BoardView::fit(piece(400.0), W, H)));
    }

    #[test]
    fn pointing_does_not_stop_the_following_but_moving_does() {
        let now = Instant::now();
        let seen = BoardView::fit(piece(400.0), W, H);
        let mut f = drawn();
        f.hold(seen);
        f.follow(1, piece(2000.0), W, H, now);
        assert!(gliding(&f, now));

        let mut f = drawn();
        f.move_to(seen);
        f.follow(1, piece(2000.0), W, H, now);
        assert_eq!(f.shown(now), Some(seen));
        // Asked for the whole pattern, it follows again.
        f.fit();
        assert_eq!(f.shown(now), None);
        f.drew(seen);
        f.follow(2, piece(2000.0), W, H, now);
        assert!(gliding(&f, now));
    }
}
