//! A skirt whose back halves are each two pieces sewn across, one zipper
//! closing the whole centre back over those seams (spec 76).

use r3d_commands::{Session, Step};
use r3d_core::{EdgeId, Project};
use serde_json::{Value, json};

/// The skirt on the standard body, and its zipper, `open_mm` from the top.
pub fn skirt(open_mm: f64) -> (Session, Value) {
    let mut s = Session::new(Project::new("t"));
    super::common::women_m(&mut s);
    super::common::a_line_skirt(&mut s);
    let run = |s: &mut Session, v: Value| s.run_step(&Step::from_value(v).unwrap()).unwrap();
    let left = super::common::piece(&s, "Back left");
    let cb: EdgeId = left.edges[1].as_str().unwrap().parse().unwrap();
    let seam = s.project().seam_of(cb).unwrap();
    let twin = s.project().seams()[&seam].b.edges[0];
    run(
        &mut s,
        json!({"type": "seam.remove", "seam": seam.to_string()}),
    );
    let right = super::common::piece(&s, "Back right").panel;
    for panel in [&left.panel, &right] {
        if s.project()
            .panels()
            .iter()
            .any(|(id, p)| json!(id.to_string()) == *panel && p.mirror_of.is_some())
        {
            run(&mut s, json!({"type": "panel.unlink", "panel": panel}));
        }
    }
    // Both back halves cut 25 cm under the top, and sewn again there.
    let mut sides = [cb, twin].map(|e| vec![e]);
    for side in &mut sides {
        let p = s.project();
        let panel = p.edge(side[0]).unwrap().panel;
        let bb = p.panel_bounding_box(panel).unwrap();
        let y = bb.max.y - 250.0;
        let centre = p.edge_polyline(side[0]).unwrap();
        let before: Vec<EdgeId> = p.edges().keys().copied().collect();
        run(
            &mut s,
            json!({"type": "panel.cut", "panel": panel, "start": [bb.min.x - 50.0, y],
                "segments": [{"kind": "line", "to": [bb.max.x + 50.0, y]}]}),
        );
        // The centre back's other half: the new edge upright beside it (a
        // cut puts its new piece a little aside).
        let p = s.project();
        side.extend(p.edges().keys().filter(|e| {
            let line = p.edge_polyline(**e).unwrap();
            !before.contains(e) && line.iter().all(|q| (q.x - centre[0].x).abs() < 10.0)
        }));
        assert_eq!(side.len(), 2);
        // The lowest first.
        side.sort_by(|a, b| {
            let y = |e: &EdgeId| p.edge_polyline(*e).unwrap()[0].y;
            let low = |e: &EdgeId| p.edge_polyline(*e).unwrap()[1].y.min(y(e));
            low(a).total_cmp(&low(b))
        });
    }
    let run_of =
        |side: &[EdgeId]| -> Vec<Value> { side.iter().map(|e| json!({"edge": e})).collect() };
    let zip = run(
        &mut s,
        json!({"type": "zipper.add", "a": run_of(&sides[0]), "b": run_of(&sides[1]),
            "open_mm": open_mm}),
    );
    (s, zip["created"][0].clone())
}
