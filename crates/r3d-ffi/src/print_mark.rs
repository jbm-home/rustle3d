//! The point where two pieces' prints are matched, held on the board and
//! slid along their seam (spec 79).

use r3d_core::seam::polyline_length;
use r3d_core::{EdgeId, PanelId, PrintMatch, Project, SeamId};
use r3d_geom::DVec2;

use crate::cloth::Tool;
use crate::sew::nearest;

/// The match on a seam whose mark is within `max_mm` of `at`, on either
/// piece: one on a seam of the edges `picked`. The others are not held, as
/// they may hide a corner.
pub(crate) fn print_mark_at(
    p: &Project,
    at: DVec2,
    max_mm: f64,
    picked: &[EdgeId],
) -> Option<Tool> {
    p.panels().iter().find_map(|(id, panel)| {
        let PrintMatch::Seam { id: seam, at_mm } = panel.print.follows? else {
            return None;
        };
        p.cloth_of(*id)?.print.as_ref()?;
        let sides = p.seams().get(&seam)?;
        if !picked.iter().any(|e| sides.touches(*e)) {
            return None;
        }
        let f = p.print_followed(*id)?;
        let held = if at.distance(f.here) <= max_mm {
            *id
        } else if at.distance(f.there) <= max_mm {
            f.to
        } else {
            return None;
        };
        Some(Tool::PrintMark {
            panel: *id,
            seam,
            on_b: p.side_panel(&sides.b) == Some(held),
            from: at_mm.or_else(|| Some(p.side_length(&sides.a)? / 2.0))?,
        })
    })
}

/// The point nearest to `at` on a side of `seam`: the step that matches
/// `panel` there, and how far along side a it is (mm).
pub(crate) fn slide_print_mark(
    p: &Project,
    panel: PanelId,
    seam: SeamId,
    on_b: bool,
    at: DVec2,
) -> Option<(serde_json::Value, f64)> {
    let sides = p.seams().get(&seam)?;
    let line = p.side_polyline(if on_b { &sides.b } else { &sides.a })?;
    let share = nearest(&line, at)?.1 / polyline_length(&line);
    let length = p.side_length(&sides.a)?;
    let at_mm = (share * length).round().clamp(0.0, length);
    let step = serde_json::json!({
        "type": "panel.match_print", "panel": panel,
        "to": p.print_followed(panel)?.to, "seam": seam, "at_mm": at_mm,
    });
    Some((step, at_mm))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]
    use super::*;
    use r3d_commands::{Session, Step};
    use serde_json::json;

    #[test]
    fn the_mark_is_held_on_the_seam_picked_and_slides_along_it() {
        let mut s = Session::new(Project::new("test"));
        let mut run = |step: serde_json::Value| {
            s.run_step(&Step::from_value(step).unwrap()).unwrap();
        };
        for x in [0, 500] {
            run(json!({"type": "panel.create_rect", "origin": [x, 0],
                "width": 200, "height": 400}));
        }
        run(json!({"type": "garment.set_print", "print": {"builtin": "gingham"}}));
        let of = |s: &Session| -> Vec<(PanelId, Vec<EdgeId>)> {
            let panels = s.project().panels().iter();
            panels.map(|(id, p)| (*id, p.contour.clone())).collect()
        };
        let [(left, a), (right, b)] = &of(&s)[..] else {
            panic!("two pieces");
        };
        // Up the right side of one, up the left side of the other.
        let mut run = |step: serde_json::Value| {
            s.run_step(&Step::from_value(step).unwrap()).unwrap();
        };
        run(json!({"type": "seam.add", "a": {"edge": a[1]},
            "b": {"edge": b[3], "reversed": true}}));
        run(json!({"type": "panel.match_print", "panel": right, "to": left}));
        let p = s.project();
        let on_right = DVec2::new(502.0, 198.0);
        assert!(print_mark_at(p, on_right, 5.0, &[]).is_none());
        assert!(print_mark_at(p, DVec2::new(502.0, 180.0), 5.0, &[b[3]]).is_none());
        let Some(Tool::PrintMark {
            panel,
            seam,
            on_b,
            from,
        }) = print_mark_at(p, on_right, 5.0, &[b[3]])
        else {
            panic!("not held");
        };
        assert_eq!((panel, on_b, from), (*right, true, 200.0));
        // The pointer drags it past the seam's end: it stops there.
        for (y, at) in [(90.0, 90.0), (450.0, 400.0)] {
            let (step, mm) = slide_print_mark(p, panel, seam, on_b, DVec2::new(530.0, y)).unwrap();
            assert_eq!((mm, &step["at_mm"]), (at, &json!(at)));
            assert_eq!(step["to"], json!(left));
        }
    }
}
