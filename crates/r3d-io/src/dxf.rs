//! DXF-AAMA (ASTM D6673) pattern exchange: ASCII DXF where each piece is
//! a block, and layers say what an entity is:
//!
//! | Layer | Meaning |
//! |---|---|
//! | 1 | boundary (cutting line), piece texts |
//! | 2 | turn points (corners of the boundary) |
//! | 3 | curve points |
//! | 4, 80–83 | notches |
//! | 5 | grade reference line (the X axis of the piece's grade rules) |
//! | 7 | grainline |
//! | 8 | internal lines |
//! | 11 | internal cutouts |
//! | 14 | sewing line |
//!
//! Piece texts are `Piece Name: …` and `Quantity: …`. Curves are
//! polylines; on import they are fitted back to cubics (between turn
//! points when the file has them). Units come from `$INSUNITS` or a
//! `Units: METRIC|ENGLISH` text. A DXF without AAMA layers is read as a
//! plain drawing ([`crate::import`]'s vector rules).

mod grade;

use std::fmt::Write;

use r3d_core::measure::FLATTEN_TOLERANCE_MM;
use r3d_core::{EdgeCurve, PanelId, Project};
use r3d_geom::fit::fit_polyline;
use r3d_geom::{CubicBez, DVec2, polygon};

use self::grade::{Reading, Row, Rules};
use crate::import::vector::{Drawing, Shape, Text};
use crate::import::{
    ImportError, ImportOptions, ImportedPattern, ImportedPiece, ImportedSizes, Path, ScaleSource,
    distance_to_polyline, finish, nearest_on, seam_allowance, simplify,
};
use crate::rul::{self, Created, RuleError, RuleTable};

/// Max distance between an exported polyline and the curve (mm).
const EXPORT_TOLERANCE_MM: f64 = 0.05;
/// Two points this near are the same (mm).
const SAME_MM: f64 = 1e-6;
/// A point of the contour is a turn point when the outline turns there by
/// more than this (degrees).
const TURN_DEG: f64 = 1.0;

const BOUNDARY: &str = "1";
const TURN: &str = "2";
const CURVE: &str = "3";
const NOTCH: &str = "4";
const GRADE: &str = "5";
const GRAIN: &str = "7";
const INTERNAL: &str = "8";
const CUTOUT: &str = "11";
const SEW: &str = "14";
const NOTCH_TYPES: [&str; 4] = ["80", "81", "82", "83"];

// ---------------------------------------------------------------- export

struct Writer(String);

impl Writer {
    fn pair(&mut self, code: i32, value: impl std::fmt::Display) {
        // One line each: a name with a line break would write groups of its
        // own.
        let value = value.to_string().replace(['\r', '\n'], " ");
        let _ = write!(self.0, "{code}\n{value}\n");
    }

    fn num(&mut self, code: i32, v: f64) {
        // Four decimals (0.1 µm), without trailing zeros.
        let s = format!("{v:.4}");
        let s = s.trim_end_matches('0').trim_end_matches('.');
        let s = if s == "-0" { "0" } else { s };
        self.pair(code, s);
    }

    fn point(&mut self, layer: &str, p: DVec2) {
        self.pair(0, "POINT");
        self.pair(8, layer);
        self.num(10, p.x);
        self.num(20, p.y);
        self.num(30, 0.0);
    }

    fn line(&mut self, layer: &str, a: DVec2, b: DVec2) {
        self.pair(0, "LINE");
        self.pair(8, layer);
        self.num(10, a.x);
        self.num(20, a.y);
        self.num(30, 0.0);
        self.num(11, b.x);
        self.num(21, b.y);
        self.num(31, 0.0);
    }

    fn polyline(&mut self, layer: &str, pts: &[DVec2], closed: bool) {
        self.pair(0, "POLYLINE");
        self.pair(8, layer);
        self.pair(66, 1);
        self.num(10, 0.0);
        self.num(20, 0.0);
        self.num(30, 0.0);
        self.pair(70, i32::from(closed));
        for p in pts {
            self.pair(0, "VERTEX");
            self.pair(8, layer);
            self.num(10, p.x);
            self.num(20, p.y);
            self.num(30, 0.0);
        }
        self.pair(0, "SEQEND");
        self.pair(8, layer);
    }

    fn text(&mut self, layer: &str, at: DVec2, height: f64, text: &str) {
        self.pair(0, "TEXT");
        self.pair(8, layer);
        self.num(10, at.x);
        self.num(20, at.y);
        self.num(30, 0.0);
        self.num(40, height);
        // DXF text is one line.
        self.pair(1, text.replace(['\n', '\r'], " "));
    }
}

impl Writer {
    /// The lines of piece `id`, whose sewing line is `sew`: its outlines,
    /// notches, holes and what is drawn inside.
    fn lines(&mut self, project: &Project, id: PanelId, sew: &[(DVec2, Vertex)]) {
        let Some(panel) = project.panel(id) else {
            return;
        };
        let sa = panel.seam_allowance_mm;
        let flat: Vec<DVec2> = sew.iter().map(|(p, _)| *p).collect();
        if sa > 0.0 {
            // At the drawing's tolerance when an edge is bound.
            let cut = if project.has_bound_edge(id) {
                project.cutting_line(id).unwrap_or_default()
            } else {
                polygon::offset_outward(&flat, sa)
            };
            self.polyline(BOUNDARY, &cut, true);
            self.polyline(SEW, &flat, true);
        } else {
            self.polyline(BOUNDARY, &flat, true);
            for (p, kind) in sew {
                match kind {
                    Vertex::Turn => self.point(TURN, *p),
                    Vertex::Curve => self.point(CURVE, *p),
                    Vertex::Between => {}
                }
            }
        }
        for p in notch_marks(project, id) {
            self.point(NOTCH, p);
        }
        // Holes: internal cut-outs.
        for hole in project.hole_outlines(id) {
            self.polyline(CUTOUT, &hole, true);
        }
        for (lid, _) in project
            .internal_lines()
            .iter()
            .filter(|(_, l)| l.panel == id)
        {
            if let Some(pts) = project.internal_line_polyline(*lid) {
                self.polyline(INTERNAL, &thin(&pts), false);
            }
        }
        for line in project.strips_on(id) {
            self.polyline(INTERNAL, &thin(&line), false);
        }
        if let Some(line) = project.lapel_line(id) {
            self.polyline(INTERNAL, &line, false);
        }
        for at in project.print_marks(id) {
            for stroke in crate::drawing::cross(at) {
                self.polyline(INTERNAL, &stroke, false);
            }
        }
    }

    /// The same lines with the same points in every size, each point
    /// marked with its grade rule. `None`, and nothing drawn, for an
    /// outline that is not the same in every size.
    fn graded_lines(&mut self, g: &mut Graded<'_>, id: PanelId) -> Option<()> {
        let base = g.rules.base;
        let project = g.sizes.get(base)?;
        let (panel, sew) = (project.panel(id)?, sewing_line(project, id)?);
        let outline = grade::ring(g.sizes, &panel.contour)?;
        let drawn = |rows: &[Row]| -> Vec<DVec2> {
            rows.iter().filter_map(|r| r.get(base).copied()).collect()
        };
        let turns: Vec<DVec2> = sew
            .iter()
            .filter(|(_, kind)| *kind == Vertex::Turn)
            .map(|(p, _)| *p)
            .collect();
        let points = drawn(&outline);
        // A point of either outline turns where the sewing line does.
        let kind = |p: DVec2| {
            let near = points
                .iter()
                .min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)));
            let turn = near.is_some_and(|q| turns.iter().any(|t| t.distance(*q) < SAME_MM));
            if turn { TURN } else { CURVE }
        };

        // The reference line: rules are along the drawing's X and Y.
        if let Some(b) = polygon::bounding_box(&points) {
            let y = (b.min.y + b.max.y) / 2.0;
            self.line(GRADE, DVec2::new(b.min.x, y), DVec2::new(b.max.x, y));
        }
        let sa = panel.seam_allowance_mm;
        if sa > 0.0 {
            let cuts: Vec<Vec<DVec2>> = g
                .sizes
                .iter()
                .enumerate()
                .map(|(k, p)| {
                    if p.has_bound_edge(id) {
                        return p.cutting_line(id).unwrap_or_default();
                    }
                    let line: Vec<DVec2> =
                        outline.iter().filter_map(|r| r.get(k).copied()).collect();
                    polygon::offset_outward(&line, sa)
                })
                .collect();
            let cut = grade::rows(&cuts, base, &outline);
            self.polyline(BOUNDARY, &drawn(&cut), true);
            self.ruled(g.rules, &cut, kind);
            self.polyline(SEW, &points, true);
        } else {
            self.polyline(BOUNDARY, &points, true);
        }
        self.ruled(g.rules, &outline, kind);

        let each = |of: &dyn Fn(&Project) -> Vec<DVec2>| -> Vec<Row> {
            let lists: Vec<Vec<DVec2>> = g.sizes.iter().map(of).collect();
            grade::rows(&lists, base, &outline)
        };
        let notches = each(&|p| notch_marks(p, id));
        for p in drawn(&notches) {
            self.point(NOTCH, p);
        }
        let mut open: Vec<Vec<Row>> = project
            .internal_lines()
            .iter()
            .filter(|(_, l)| l.panel == id)
            .filter_map(|(l, _)| grade::line(g.sizes, *l))
            .collect();
        for k in 0..project.strips_on(id).len() {
            open.push(each(&|p| {
                let strips = p.strips_on(id);
                strips.get(k).map_or_else(Vec::new, |line| thin(line))
            }));
        }
        open.push(each(&|p| {
            p.lapel_line(id).map_or_else(Vec::new, |l| l.to_vec())
        }));
        for k in 0..2 * project.print_marks(id).len() {
            open.push(each(&|p| {
                let strokes = p
                    .print_marks(id)
                    .into_iter()
                    .flat_map(crate::drawing::cross);
                strokes.skip(k).take(1).flatten().collect()
            }));
        }
        let holes: Vec<Vec<Row>> = panel
            .holes
            .iter()
            .filter_map(|h| grade::ring(g.sizes, h))
            .collect();
        self.rule_texts(g.rules, &notches, |_| NOTCH);
        for hole in &holes {
            self.polyline(CUTOUT, &drawn(hole), true);
            self.ruled(g.rules, hole, |_| CURVE);
        }
        for line in open.iter().filter(|l| l.len() > 1) {
            self.polyline(INTERNAL, &drawn(line), false);
            self.ruled(g.rules, line, |_| CURVE);
        }
        Some(())
    }

    /// The points of a graded line, on the layer `on` gives each, with
    /// their rules.
    fn ruled(&mut self, rules: &mut Rules, line: &[Row], on: impl Fn(DVec2) -> &'static str) {
        for p in line.iter().filter_map(|r| r.get(rules.base)) {
            self.point(on(*p), *p);
        }
        self.rule_texts(rules, line, on);
    }

    /// The number of each point's rule, written where the point is, on its
    /// layer.
    fn rule_texts(&mut self, rules: &mut Rules, line: &[Row], on: impl Fn(DVec2) -> &'static str) {
        for row in line {
            if let Some(p) = row.get(rules.base).copied() {
                let number = rules.number(row);
                self.text(on(p), p, 2.0, &format!("# {number}"));
            }
        }
    }
}

/// Where the notches of piece `id` are, on its cutting line.
fn notch_marks(project: &Project, id: PanelId) -> Vec<DVec2> {
    let Some(panel) = project.panel(id) else {
        return Vec::new();
    };
    project
        .notches()
        .iter()
        .filter(|(_, notch)| panel.contour.contains(&notch.edge))
        .filter_map(|(nid, _)| {
            let at = project.notch_placement(*nid)?;
            let outward = DVec2::new(at.tangent.y, -at.tangent.x);
            let sa = project
                .notch_allowance(*nid)
                .unwrap_or(panel.seam_allowance_mm);
            Some(at.pos + outward * sa)
        })
        .collect()
}

/// The pattern as DXF-AAMA, in millimetres. Each panel is a block drawn
/// where it is on the board: the boundary is the cutting line (the
/// sewing line offset by the seam allowance), with the sewing line on its
/// own layer when they differ.
pub fn to_dxf(project: &Project) -> String {
    write_dxf(project, &[(project.clone(), None)], None)
}

/// The pattern in its base size, each of its points naming its grade rule,
/// and the rule table with every size (`.rul`, docs/specs/86). `None` for
/// a pattern without sizes.
pub fn to_dxf_with_rules(project: &Project, created: &Created) -> Option<(String, String)> {
    let g = project.grading()?;
    let sizes: Vec<Project> = (0..g.sizes.len()).map(|k| project.at_size(k)).collect();
    let names = rul::size_names(g.sizes.iter().map(|s| s.name.as_str()));
    let table = project.name().replace(['\r', '\n'], " ");
    let table = table.trim();
    let mut rules = Rules::new(g.base);
    let graded = Graded {
        sizes: &sizes,
        rules: &mut rules,
        table,
        sample: names.get(g.base)?,
    };
    let dxf = write_dxf(project, &[(project.clone(), None)], Some(graded));
    let rul = rul::write(table, created, &names, g.base, &rules.list);
    Some((dxf, rul))
}

/// What a pattern written with grade rules needs: itself in every size,
/// the rules met so far, and the names of its table and of its size.
struct Graded<'a> {
    sizes: &'a [Project],
    rules: &'a mut Rules,
    table: &'a str,
    sample: &'a str,
}

/// The pattern in sizes `sizes` of its range (indices), as a graded nest:
/// every piece once per size, each a block with a `Size:` text, the sizes
/// drawn over each other where they are on the board.
pub fn to_dxf_sizes(project: &Project, sizes: &[usize]) -> String {
    let Some(g) = project.grading() else {
        return to_dxf(project);
    };
    let sized: Vec<(Project, Option<String>)> = sizes
        .iter()
        .filter_map(|k| Some((project.at_size(*k), Some(g.sizes.get(*k)?.name.clone()))))
        .collect();
    write_dxf(project, &sized, None)
}

fn write_dxf(
    project: &Project,
    sized: &[(Project, Option<String>)],
    mut graded: Option<Graded<'_>>,
) -> String {
    let mut w = Writer(String::new());
    w.pair(0, "SECTION");
    w.pair(2, "HEADER");
    w.pair(9, "$ACADVER");
    w.pair(1, "AC1009");
    w.pair(9, "$INSUNITS");
    w.pair(70, 4); // millimetres
    w.pair(9, "$MEASUREMENT");
    w.pair(70, 1); // metric
    w.pair(0, "ENDSEC");

    w.pair(0, "SECTION");
    w.pair(2, "TABLES");
    w.pair(0, "TABLE");
    w.pair(2, "LAYER");
    let layers = [
        "0", BOUNDARY, TURN, CURVE, NOTCH, GRADE, GRAIN, INTERNAL, CUTOUT, SEW,
    ];
    w.pair(70, layers.len());
    for l in layers {
        w.pair(0, "LAYER");
        w.pair(2, l);
        w.pair(70, 0);
        w.pair(62, 7);
        w.pair(6, "CONTINUOUS");
    }
    w.pair(0, "ENDTAB");
    w.pair(0, "ENDSEC");

    let mut names = Vec::new();
    w.pair(0, "SECTION");
    w.pair(2, "BLOCKS");
    for (project, size) in sized {
        for (k, (id, panel)) in project.panels().iter().enumerate() {
            let Some(sew) = sewing_line(project, *id) else {
                continue;
            };
            let block = match size {
                Some(size) => format!("P{}-{size}", k + 1),
                None => format!("P{}", k + 1),
            };
            w.pair(0, "BLOCK");
            w.pair(8, "0");
            w.pair(2, &block);
            w.pair(70, 0);
            w.num(10, 0.0);
            w.num(20, 0.0);
            w.num(30, 0.0);
            w.pair(3, &block);
            let flat: Vec<DVec2> = sew.iter().map(|(p, _)| *p).collect();
            if let Some((a, b)) = crate::drawing::grainline(&flat, panel.grain_angle_deg) {
                w.line(GRAIN, a, b);
                let side = (a + b) * 0.5 + (b - a).normalize_or_zero().perp() * 15.0;
                w.text(BOUNDARY, side, 5.0, &format!("Piece Name: {}", panel.name));
                w.text(BOUNDARY, side - DVec2::new(0.0, 8.0), 5.0, "Quantity: 1");
                if let Some(size) = size {
                    w.text(
                        BOUNDARY,
                        side - DVec2::new(0.0, 16.0),
                        5.0,
                        &format!("Size: {size}"),
                    );
                }
            }
            let ruled = graded.as_mut().and_then(|g| w.graded_lines(g, *id));
            if ruled.is_none() {
                w.lines(project, *id, &sew);
            }
            w.pair(0, "ENDBLK");
            w.pair(8, "0");
            names.push(block);
        }
    }
    w.pair(0, "ENDSEC");

    w.pair(0, "SECTION");
    w.pair(2, "ENTITIES");
    w.text(
        "1",
        DVec2::ZERO,
        5.0,
        &format!("Style Name: {}", project.name()),
    );
    w.text("1", DVec2::new(0.0, -8.0), 5.0, "Units: METRIC");
    if let Some(g) = &graded {
        let table = format!("Grade Rule Table: {}", g.table);
        w.text("1", DVec2::new(0.0, -16.0), 5.0, &table);
        let sample = format!("Sample Size: {}", g.sample);
        w.text("1", DVec2::new(0.0, -24.0), 5.0, &sample);
    }
    for block in names {
        w.pair(0, "INSERT");
        w.pair(8, "1");
        w.pair(2, block);
        w.num(10, 0.0);
        w.num(20, 0.0);
        w.num(30, 0.0);
    }
    w.pair(0, "ENDSEC");
    w.pair(0, "EOF");
    w.0
}

#[derive(Clone, Copy, PartialEq)]
enum Vertex {
    /// A contour point where the outline turns.
    Turn,
    /// A contour point on a smooth curve.
    Curve,
    /// A point added to draw a curve.
    Between,
}

/// The panel's sewing line as a polygon, each vertex marked.
fn sewing_line(project: &Project, panel: PanelId) -> Option<Vec<(DVec2, Vertex)>> {
    let contour = &project.panel(panel)?.contour;
    let n = contour.len();
    let mut out = Vec::new();
    for (i, e) in contour.iter().enumerate() {
        let edge = project.edge(*e)?;
        let a = project.point(edge.start)?.pos;
        let b = project.point(edge.end)?.pos;
        let prev = project.edge(contour[(i + n - 1) % n])?;
        let prev_a = project.point(prev.start)?.pos;
        let incoming = end_tangent(prev_a, &prev.curve, a);
        let outgoing = start_tangent(a, &edge.curve, b);
        let kind = if incoming.angle_to(outgoing).abs().to_degrees() > TURN_DEG {
            Vertex::Turn
        } else {
            Vertex::Curve
        };
        out.push((a, kind));
        if let EdgeCurve::Cubic { c1, c2 } = &edge.curve {
            let mut pts = Vec::new();
            CubicBez::new(a, *c1, *c2, b).flatten_into(EXPORT_TOLERANCE_MM, &mut pts);
            pts.pop(); // `b` comes with the next edge
            out.extend(pts.into_iter().map(|p| (p, Vertex::Between)));
        }
    }
    Some(out)
}

fn start_tangent(a: DVec2, curve: &EdgeCurve, b: DVec2) -> DVec2 {
    match curve {
        EdgeCurve::Line => b - a,
        EdgeCurve::Cubic { c1, c2 } => CubicBez::new(a, *c1, *c2, b).tangent(0.0),
    }
}

fn end_tangent(a: DVec2, curve: &EdgeCurve, b: DVec2) -> DVec2 {
    match curve {
        EdgeCurve::Line => b - a,
        EdgeCurve::Cubic { c1, c2 } => CubicBez::new(a, *c1, *c2, b).tangent(1.0),
    }
}

/// A polyline flattened finely by the document, with points dropped while
/// it stays within the export tolerance of the original.
fn thin(pts: &[DVec2]) -> Vec<DVec2> {
    let mut out: Vec<DVec2> = Vec::new();
    let mut anchor = 0;
    for i in 1..pts.len() {
        let straight = pts[anchor + 1..i].iter().all(|p| {
            r3d_geom::fit::distance_to_segment(*p, pts[anchor], pts[i])
                <= EXPORT_TOLERANCE_MM - FLATTEN_TOLERANCE_MM
        });
        if !straight {
            out.push(pts[anchor]);
            anchor = i - 1;
        }
    }
    out.push(pts[anchor]);
    if let Some(last) = pts.last()
        && out.last() != Some(last)
    {
        out.push(*last);
    }
    out
}

// ---------------------------------------------------------------- import

#[derive(Clone, Debug, PartialEq)]
enum Geometry {
    Polyline(Vec<DVec2>, bool),
    Point(DVec2),
    Text(DVec2, f64, String),
}

#[derive(Clone, Debug, PartialEq)]
struct Entity {
    layer: String,
    geometry: Geometry,
}

/// One entity's group codes, in order.
type Fields = Vec<(i32, String)>;

fn get(f: &Fields, code: i32) -> Option<&str> {
    f.iter().find(|(c, _)| *c == code).map(|(_, v)| v.as_str())
}

fn getf(f: &Fields, code: i32) -> Option<f64> {
    get(f, code)
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite())
}

fn malformed(detail: impl ToString) -> ImportError {
    ImportError::Malformed {
        format: "DXF",
        detail: detail.to_string(),
    }
}

/// An INSERT: which block, and how it is placed.
struct Insert {
    block: String,
    at: DVec2,
    scale: DVec2,
    rotation_deg: f64,
}

struct Block {
    base: DVec2,
    entities: Vec<Entity>,
}

/// The entities of a drawing or of one of its blocks where it is inserted,
/// and which way the block's X and Y then point.
struct Group {
    entities: Vec<Entity>,
    axes: [DVec2; 2],
}

/// Read the pattern pieces of a DXF-AAMA file (or of a plain DXF drawing).
pub fn read(bytes: &[u8], options: &ImportOptions) -> Result<ImportedPattern, ImportError> {
    let (groups, units) = groups(bytes, options)?;
    pattern(&groups, units, None)
}

/// [`read`], with the sizes the pattern's points have in `table`
/// (docs/specs/86). When they cannot be told, the pattern comes in one
/// size, with why.
pub fn read_with_rules(
    bytes: &[u8],
    options: &ImportOptions,
    table: &RuleTable,
) -> Result<(ImportedPattern, Option<RuleError>), ImportError> {
    let (groups, units) = groups(bytes, options)?;
    if let Err(why) = matches_table(&groups, table) {
        return Ok((pattern(&groups, units, None)?, Some(why)));
    }
    let scale = options.scale.unwrap_or(1.0);
    let mut read = pattern(&groups, units, Some((table, scale)))?;
    if read.pieces.iter().all(|p| p.grade.is_none()) {
        return Ok((read, Some(RuleError::Unused)));
    }
    read.sizes = Some(ImportedSizes {
        names: table.sizes.clone(),
        base: table.sample,
    });
    Ok((read, None))
}

/// Whether `table` is the one the pattern asks for, with all its rules.
fn matches_table(groups: &[Group], table: &RuleTable) -> Result<(), RuleError> {
    let texts = || {
        let entities = groups.iter().flat_map(|g| &g.entities);
        entities.filter_map(|e| match &e.geometry {
            Geometry::Text(_, _, t) => Some(t.as_str()),
            _ => None,
        })
    };
    let wanted = texts()
        .filter_map(|t| labelled(t, "grade rule table:"))
        .find(|n| !n.is_empty());
    if let (Some(wanted), Some(found)) = (wanted, &table.name)
        && !wanted.eq_ignore_ascii_case(found)
    {
        return Err(RuleError::OtherTable {
            wanted: wanted.to_owned(),
            found: found.clone(),
        });
    }
    let mut used = texts().filter_map(grade::reference).peekable();
    if used.peek().is_none() {
        return Err(RuleError::Unused);
    }
    match used.find(|n| !table.rules.contains_key(n)) {
        Some(rule) => Err(RuleError::MissingRule { rule }),
        None => Ok(()),
    }
}

/// What a text says after `label`, case aside.
fn labelled<'a>(text: &'a str, label: &str) -> Option<&'a str> {
    let head = text.get(..label.len())?;
    head.eq_ignore_ascii_case(label)
        .then(|| text.get(label.len()..).unwrap_or_default().trim())
}

/// A drawing's entities in millimetres, and what a unit of it is.
fn groups(
    bytes: &[u8],
    options: &ImportOptions,
) -> Result<(Vec<Group>, (f64, ScaleSource)), ImportError> {
    if bytes.starts_with(b"AutoCAD Binary DXF") {
        return Err(ImportError::BinaryDxf);
    }
    let text = match std::str::from_utf8(bytes) {
        Ok(t) => t.to_owned(),
        // Older files are in a Windows code page; Latin-1 keeps the digits.
        Err(_) => bytes.iter().map(|&b| char::from(b)).collect(),
    };
    let mut lines = text.lines();
    let mut pairs: Vec<(i32, String)> = Vec::new();
    while let Some(code) = lines.next() {
        let Some(value) = lines.next() else {
            break;
        };
        let code = code
            .trim()
            .parse::<i32>()
            .map_err(|_| malformed(format!("group code expected, found `{}`", code.trim())))?;
        pairs.push((code, value.trim_end().to_owned()));
    }
    if pairs.is_empty() {
        return Err(malformed("empty file"));
    }

    // Sections → entity lists.
    let mut insunits: Option<i64> = None;
    let mut blocks: Vec<(String, Block)> = Vec::new();
    let mut loose: Vec<Entity> = Vec::new();
    let mut inserts: Vec<Insert> = Vec::new();
    let mut section = String::new();
    let mut i = 0;
    while i < pairs.len() {
        let (code, value) = &pairs[i];
        if *code == 0 && value == "SECTION" {
            section = pairs
                .get(i + 1)
                .filter(|(c, _)| *c == 2)
                .map(|(_, v)| v.clone())
                .unwrap_or_default();
            i += 2;
            continue;
        }
        if section == "HEADER" && *code == 9 && value == "$INSUNITS" {
            insunits = pairs
                .get(i + 1)
                .and_then(|(_, v)| v.trim().parse::<i64>().ok());
        }
        if *code != 0 || !(section == "BLOCKS" || section == "ENTITIES") {
            i += 1;
            continue;
        }
        // An entity: its fields up to the next code 0.
        let kind = value.clone();
        let mut fields: Fields = Vec::new();
        i += 1;
        while i < pairs.len() && pairs[i].0 != 0 {
            fields.push(pairs[i].clone());
            i += 1;
        }
        match kind.as_str() {
            "BLOCK" => {
                let name = get(&fields, 2).unwrap_or_default().to_owned();
                let base = DVec2::new(
                    getf(&fields, 10).unwrap_or(0.0),
                    getf(&fields, 20).unwrap_or(0.0),
                );
                blocks.push((
                    name,
                    Block {
                        base,
                        entities: Vec::new(),
                    },
                ));
            }
            "ENDBLK" | "ENDSEC" | "SEQEND" | "VERTEX" => {}
            "INSERT" if section == "ENTITIES" => inserts.push(Insert {
                block: get(&fields, 2).unwrap_or_default().to_owned(),
                at: DVec2::new(
                    getf(&fields, 10).unwrap_or(0.0),
                    getf(&fields, 20).unwrap_or(0.0),
                ),
                scale: DVec2::new(
                    getf(&fields, 41).unwrap_or(1.0),
                    getf(&fields, 42).unwrap_or(1.0),
                ),
                rotation_deg: getf(&fields, 50).unwrap_or(0.0),
            }),
            _ => {
                // A POLYLINE's vertices follow it as their own entities.
                let mut vertices: Vec<Fields> = Vec::new();
                if kind == "POLYLINE" {
                    while i < pairs.len() && pairs[i].1 == "VERTEX" && pairs[i].0 == 0 {
                        let mut vf: Fields = Vec::new();
                        i += 1;
                        while i < pairs.len() && pairs[i].0 != 0 {
                            vf.push(pairs[i].clone());
                            i += 1;
                        }
                        vertices.push(vf);
                    }
                }
                if let Some(e) = entity(&kind, &fields, &vertices) {
                    match (section.as_str(), blocks.last_mut()) {
                        ("BLOCKS", Some((_, b))) => b.entities.push(e),
                        _ => loose.push(e),
                    }
                }
            }
        }
    }

    // Units.
    let all_texts = blocks
        .iter()
        .flat_map(|(_, b)| b.entities.iter())
        .chain(loose.iter())
        .filter_map(|e| match &e.geometry {
            Geometry::Text(_, _, t) => Some(t.to_lowercase()),
            _ => None,
        });
    let mut stated: Option<f64> = match insunits {
        Some(1) => Some(25.4),
        Some(4) => Some(1.0),
        Some(5) => Some(10.0),
        Some(6) => Some(1000.0),
        _ => None,
    };
    for t in all_texts {
        if let Some(u) = t.strip_prefix("units:") {
            let u = u.trim();
            if stated.is_none() {
                stated = match u {
                    "metric" | "mm" => Some(1.0),
                    "english" | "inch" | "inches" => Some(25.4),
                    "cm" => Some(10.0),
                    _ => None,
                };
            }
        }
    }
    let (mm_per_unit, scale) = options.mm_per_unit(match stated {
        Some(mm) => (mm, ScaleSource::File),
        None => (1.0, ScaleSource::Assumed),
    });

    // Groups of entities: one per inserted block, plus the loose ones.
    let mut groups: Vec<Group> = Vec::new();
    for ins in &inserts {
        let Some((_, block)) = blocks.iter().find(|(n, _)| *n == ins.block) else {
            continue;
        };
        let rot = DVec2::from_angle(ins.rotation_deg.to_radians());
        let place = |p: DVec2| ins.at + rot.rotate((p - block.base) * ins.scale);
        let along = |v: DVec2| rot.rotate(v * ins.scale).normalize_or_zero();
        groups.push(Group {
            entities: block
                .entities
                .iter()
                .map(|e| transformed(e, &place))
                .collect(),
            axes: [along(DVec2::X), along(DVec2::Y)],
        });
    }
    if !loose.is_empty() {
        groups.push(Group {
            entities: loose,
            axes: [DVec2::X, DVec2::Y],
        });
    }
    let to_mm = |p: DVec2| p * mm_per_unit;
    for g in &mut groups {
        g.entities = g.entities.iter().map(|e| transformed(e, &to_mm)).collect();
        // Scaled, a huge number may have left the reals.
        g.entities.retain(|e| match &e.geometry {
            Geometry::Polyline(points, _) => points.iter().all(|p| p.is_finite()),
            Geometry::Point(at) => at.is_finite(),
            Geometry::Text(at, height, _) => at.is_finite() && height.is_finite(),
        });
    }
    Ok((groups, (mm_per_unit, scale)))
}

/// The pieces of a drawing; with a rule table (and by how much its shifts
/// are enlarged), how they grow.
fn pattern(
    groups: &[Group],
    (mm_per_unit, scale): (f64, ScaleSource),
    table: Option<(&RuleTable, f64)>,
) -> Result<ImportedPattern, ImportError> {
    let aama = groups
        .iter()
        .flat_map(|g| &g.entities)
        .any(|e| e.layer == BOUNDARY && matches!(e.geometry, Geometry::Polyline(_, true)));
    let (raw, ignored) = if aama {
        aama_pieces(groups, table)
    } else {
        let mut d = Drawing::default();
        for e in groups.iter().flat_map(|g| &g.entities) {
            match &e.geometry {
                Geometry::Polyline(pts, closed) => {
                    if let Some(path) = Path::from_polyline(pts) {
                        d.shapes.push(Shape {
                            path,
                            closed: *closed,
                            dashed: false,
                        });
                    }
                }
                Geometry::Text(pos, size, text) => d.texts.push(Text {
                    pos: *pos,
                    text: text.clone(),
                    size_mm: *size,
                }),
                Geometry::Point(_) => {}
            }
        }
        crate::import::vector::pieces(&d)
    };
    finish(raw, ignored, mm_per_unit, scale)
}

fn transformed(e: &Entity, f: &impl Fn(DVec2) -> DVec2) -> Entity {
    let geometry = match &e.geometry {
        Geometry::Polyline(pts, closed) => {
            Geometry::Polyline(pts.iter().map(|p| f(*p)).collect(), *closed)
        }
        Geometry::Point(p) => Geometry::Point(f(*p)),
        Geometry::Text(p, h, t) => {
            let scale = f(DVec2::X).distance(f(DVec2::ZERO));
            Geometry::Text(f(*p), h * scale, t.clone())
        }
    };
    Entity {
        layer: e.layer.clone(),
        geometry,
    }
}

/// The geometry of one entity, in drawing units.
fn entity(kind: &str, f: &Fields, vertices: &[Fields]) -> Option<Entity> {
    let layer = get(f, 8).unwrap_or("0").trim().to_owned();
    let xy = |cx: i32, cy: i32| Some(DVec2::new(getf(f, cx)?, getf(f, cy)?));
    let geometry = match kind {
        "LINE" => Geometry::Polyline(vec![xy(10, 20)?, xy(11, 21)?], false),
        "POINT" => Geometry::Point(xy(10, 20)?),
        "TEXT" | "MTEXT" => Geometry::Text(
            xy(10, 20)?,
            getf(f, 40).unwrap_or(1.0),
            get(f, 1)?.to_owned(),
        ),
        "POLYLINE" => {
            let closed = get(f, 70)
                .and_then(|v| v.trim().parse::<i64>().ok())
                .unwrap_or(0)
                & 1
                == 1;
            let pts: Vec<(DVec2, f64)> = vertices
                .iter()
                .filter_map(|v| {
                    Some((
                        DVec2::new(getf(v, 10)?, getf(v, 20)?),
                        getf(v, 42).unwrap_or(0.0),
                    ))
                })
                .collect();
            Geometry::Polyline(with_bulges(&pts, closed), closed)
        }
        "LWPOLYLINE" => {
            let closed = get(f, 70)
                .and_then(|v| v.trim().parse::<i64>().ok())
                .unwrap_or(0)
                & 1
                == 1;
            // Bulges (42) follow the vertex they belong to.
            let mut pts: Vec<(DVec2, f64)> = Vec::new();
            let mut x = None;
            for (code, value) in f {
                let v = value.trim().parse::<f64>().ok().filter(|v| v.is_finite());
                match (code, v) {
                    (10, Some(v)) => x = Some(v),
                    (20, Some(y)) => {
                        if let Some(x) = x.take() {
                            pts.push((DVec2::new(x, y), 0.0));
                        }
                    }
                    (42, Some(b)) => {
                        if let Some(last) = pts.last_mut() {
                            last.1 = b;
                        }
                    }
                    _ => {}
                }
            }
            Geometry::Polyline(with_bulges(&pts, closed), closed)
        }
        "CIRCLE" | "ARC" => {
            let c = xy(10, 20)?;
            let r = getf(f, 40)?;
            let (a0, a1) = if kind == "CIRCLE" {
                (0.0, 360.0)
            } else {
                // Counter-clockwise from one to the other, at most a turn.
                let a0 = getf(f, 50)? % 360.0;
                let sweep = (getf(f, 51)? - a0).rem_euclid(360.0);
                (a0, a0 + if sweep > 0.0 { sweep } else { 360.0 })
            };
            let steps = ((a1 - a0) / 5.0).ceil().max(2.0) as usize;
            let mut pts: Vec<DVec2> = (0..=steps)
                .map(|k| {
                    c + DVec2::from_angle((a0 + (a1 - a0) * k as f64 / steps as f64).to_radians())
                        * r
                })
                .collect();
            let closed = kind == "CIRCLE";
            if closed {
                pts.pop();
            }
            Geometry::Polyline(pts, closed)
        }
        _ => return None,
    };
    Some(Entity { layer, geometry })
}

/// A polyline's points, with arcs (`bulge` = tan(angle / 4)) sampled.
fn with_bulges(pts: &[(DVec2, f64)], closed: bool) -> Vec<DVec2> {
    let n = pts.len();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let (a, bulge) = pts[i];
        out.push(a);
        let last = i + 1 == n;
        if bulge.abs() < 1e-9 || (last && !closed) {
            continue;
        }
        let b = pts[(i + 1) % n].0;
        let angle = 4.0 * bulge.atan();
        let chord = b - a;
        let len = chord.length();
        if len <= 0.0 {
            continue;
        }
        // Centre: on the chord's perpendicular bisector.
        let r = len / (2.0 * (angle / 2.0).sin());
        let h = r * (angle / 2.0).cos();
        let mid = (a + b) * 0.5;
        let centre = mid + chord.perp().normalize() * h;
        let steps = (angle.abs().to_degrees() / 5.0).ceil().max(2.0) as usize;
        let start = (a - centre).to_angle();
        for k in 1..steps {
            let t = start + angle * k as f64 / steps as f64;
            out.push(centre + DVec2::from_angle(t) * r.abs());
        }
    }
    out
}

/// Pieces from AAMA layers: each group (block) holds one piece per
/// boundary; loose entities go to the boundary that holds them.
fn aama_pieces(
    groups: &[Group],
    table: Option<(&RuleTable, f64)>,
) -> (Vec<(ImportedPiece, Path)>, usize) {
    let mut out = Vec::new();
    let mut ignored = 0;
    for Group {
        entities: group,
        axes,
    } in groups
    {
        let boundaries: Vec<&Vec<DVec2>> = group
            .iter()
            .filter(|e| e.layer == BOUNDARY)
            .filter_map(|e| match &e.geometry {
                Geometry::Polyline(p, true) if p.len() >= 3 => Some(p),
                _ => None,
            })
            .collect();
        let owner = |p: DVec2| -> Option<usize> {
            if boundaries.len() == 1 {
                return Some(0);
            }
            boundaries
                .iter()
                .position(|b| polygon::contains(b, p) || distance_to_polyline(p, b, true) < 1.0)
        };
        let mut drafts: Vec<Vec<&Entity>> = vec![Vec::new(); boundaries.len()];
        for e in group {
            let at = match &e.geometry {
                Geometry::Polyline(p, _) => p.first().copied(),
                Geometry::Point(p) | Geometry::Text(p, _, _) => Some(*p),
            };
            match at.and_then(owner) {
                Some(k) => drafts[k].push(e),
                None if e.layer != BOUNDARY => ignored += 1,
                None => {}
            }
        }
        for (cut, entities) in boundaries.iter().zip(drafts) {
            let reading = table.map(|(table, scale)| Reading {
                table,
                axes: rule_axes(&entities, *axes),
                scale,
            });
            out.push(aama_piece(cut, &entities, reading.as_ref()));
        }
    }
    (out, ignored)
}

/// Which way the rules of a piece move its points: X along its grade
/// reference line (layer 5; one with a number is an alternate), else along
/// its block's.
fn rule_axes(entities: &[&Entity], block: [DVec2; 2]) -> [DVec2; 2] {
    let numbered = |p: DVec2| {
        entities.iter().any(|e| match &e.geometry {
            Geometry::Text(at, _, t) => {
                e.layer == GRADE && at.distance(p) < 1.0 && t.trim().parse::<i64>().is_ok()
            }
            _ => false,
        })
    };
    let line = entities.iter().find_map(|e| match &e.geometry {
        Geometry::Polyline(p, false) if e.layer == GRADE => {
            let (a, b) = (*p.first()?, *p.last()?);
            (b - a).try_normalize().filter(|_| !numbered(a))
        }
        _ => None,
    });
    // A block turned over keeps its Y on its own side.
    let [x, y] = block;
    line.map_or(block, |l| [l, l.perp() * x.perp_dot(y).signum()])
}

fn aama_piece(
    cut: &[DVec2],
    entities: &[&Entity],
    reading: Option<&Reading<'_>>,
) -> (ImportedPiece, Path) {
    let on = |layers: &[&str]| -> Vec<&Entity> {
        entities
            .iter()
            .copied()
            .filter(|e| layers.contains(&e.layer.as_str()))
            .collect()
    };
    let sew = on(&[SEW]).into_iter().find_map(|e| match &e.geometry {
        Geometry::Polyline(p, true) if p.len() >= 3 => Some(p.clone()),
        _ => None,
    });
    let turns: Vec<DVec2> = on(&[TURN])
        .into_iter()
        .filter_map(|e| match e.geometry {
            Geometry::Point(p) => Some(p),
            _ => None,
        })
        .collect();
    let (outline_pts, sa) = match sew
        .as_ref()
        .and_then(|s| seam_allowance(cut, s).map(|sa| (s, sa)))
    {
        Some((s, sa)) => (s.clone(), sa),
        None => (cut.to_vec(), 0.0),
    };
    let mut raw_pts = outline_pts.clone();
    raw_pts.push(outline_pts[0]);
    let raw = Path::from_polyline(&raw_pts).unwrap_or(Path {
        start: outline_pts[0],
        segments: Vec::new(),
    });
    let mut notch_layers = vec![NOTCH];
    notch_layers.extend(NOTCH_TYPES);
    // The rules of the outlines' points, whatever layer names them (their
    // own or the grade reference's); a notch's are its own.
    let graded = reading.and_then(|r| {
        let marks: Vec<(DVec2, i64)> = entities
            .iter()
            .filter(|e| !notch_layers.contains(&e.layer.as_str()))
            .filter_map(|e| match &e.geometry {
                Geometry::Text(at, _, t) => Some((*at, grade::reference(t)?)),
                _ => None,
            })
            .collect();
        r.outline(&outline_pts, cut, &turns, &marks)
    });
    let (outline, grade) = match graded {
        Some((outline, grade)) => (outline, Some(grade)),
        None => {
            // Turn points are the cutting line's.
            let turns: &[DVec2] = if sa > 0.0 { &[] } else { &turns };
            let outline =
                fit_between_turns(&outline_pts, turns).unwrap_or_else(|| simplify(&raw, true));
            (outline, None)
        }
    };

    // Notches sit on the cutting line; they go on the sewing line.
    let notches = on(&notch_layers)
        .into_iter()
        .filter_map(|e| match &e.geometry {
            Geometry::Point(p) => Some(*p),
            // A notch drawn as a tick: the end on the cutting line.
            Geometry::Polyline(p, _) => p.iter().copied().min_by(|a, b| {
                distance_to_polyline(*a, cut, true).total_cmp(&distance_to_polyline(*b, cut, true))
            }),
            Geometry::Text(..) => None,
        })
        .map(|p| nearest_on(p, &outline_pts))
        .collect();
    let grain = on(&[GRAIN]).into_iter().find_map(|e| match &e.geometry {
        Geometry::Polyline(p, _) if p.len() >= 2 => Some((p[0], p[p.len() - 1])),
        _ => None,
    });
    let internal_lines = on(&[INTERNAL, CUTOUT])
        .into_iter()
        .filter_map(|e| match &e.geometry {
            Geometry::Polyline(p, closed) if p.len() >= 2 => {
                let mut pts = p.clone();
                if *closed {
                    pts.push(p[0]);
                }
                Path::from_polyline(&pts).map(|path| simplify(&path, false))
            }
            _ => None,
        })
        .collect();
    let name = entities.iter().find_map(|e| match &e.geometry {
        Geometry::Text(_, _, t) => labelled(t, "piece name:")
            .filter(|n| !n.is_empty())
            .map(str::to_owned),
        _ => None,
    });
    (
        ImportedPiece {
            name,
            outline,
            seam_allowance_mm: sa,
            grain,
            notches,
            internal_lines,
            placement: None,
            grade,
        },
        raw,
    )
}

/// The outline fitted run by run between its turn points.
fn fit_between_turns(pts: &[DVec2], turns: &[DVec2]) -> Option<Path> {
    let n = pts.len();
    let corners: Vec<usize> = (0..n)
        .filter(|&i| turns.iter().any(|t| t.distance(pts[i]) < 0.01))
        .collect();
    let first = *corners.first()?;
    let mut segments = Vec::new();
    for (k, &from) in corners.iter().enumerate() {
        let to = corners[(k + 1) % corners.len()];
        let mut run = vec![pts[from]];
        let mut i = from;
        loop {
            i = (i + 1) % n;
            run.push(pts[i]);
            if i == to {
                break;
            }
        }
        let fitted = fit_polyline(&run, false, crate::import::FIT_TOLERANCE_MM);
        segments.extend(fitted.iter().map(|f| match f {
            r3d_geom::fit::Fitted::Line(_, b) => r3d_core::PathSegment::Line { to: *b },
            r3d_geom::fit::Fitted::Cubic(c) => r3d_core::PathSegment::Cubic {
                c1: c.p1,
                c2: c.p2,
                to: c.p3,
            },
        }));
    }
    Some(Path {
        start: pts[first],
        segments,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const AAMA: &str = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n1\n0\nENDSEC\n\
0\nSECTION\n2\nBLOCKS\n\
0\nBLOCK\n8\n0\n2\nFRONT\n70\n0\n10\n0\n20\n0\n\
0\nPOLYLINE\n8\n1\n66\n1\n70\n1\n\
0\nVERTEX\n8\n1\n10\n0\n20\n0\n0\nVERTEX\n8\n1\n10\n10\n20\n0\n\
0\nVERTEX\n8\n1\n10\n10\n20\n12\n0\nVERTEX\n8\n1\n10\n0\n20\n12\n0\nSEQEND\n8\n1\n\
0\nPOINT\n8\n2\n10\n0\n20\n0\n0\nPOINT\n8\n2\n10\n10\n20\n0\n\
0\nPOINT\n8\n2\n10\n10\n20\n12\n0\nPOINT\n8\n2\n10\n0\n20\n12\n\
0\nPOINT\n8\n4\n10\n10\n20\n6\n\
0\nLINE\n8\n7\n10\n5\n20\n2\n11\n5\n21\n10\n\
0\nTEXT\n8\n1\n10\n2\n20\n5\n40\n0.2\n1\nPiece Name: Front\n\
0\nENDBLK\n0\nENDSEC\n\
0\nSECTION\n2\nENTITIES\n0\nINSERT\n8\n1\n2\nFRONT\n10\n0\n20\n0\n0\nENDSEC\n0\nEOF\n";

    #[test]
    fn an_aama_piece_in_inches() {
        let out = read(AAMA.as_bytes(), &ImportOptions::default()).unwrap();
        assert_eq!(out.scale, ScaleSource::File);
        assert_eq!(out.mm_per_unit, 25.4);
        let p = &out.pieces[0];
        assert_eq!(p.name.as_deref(), Some("Front"));
        assert_eq!(p.outline.segments.len(), 4);
        assert_eq!(p.notches.len(), 1);
        assert!(p.notches[0].distance(DVec2::new(254.0, 152.4)) < 1e-9);
        assert_eq!(crate::import::grain_angle_deg(p.grain.unwrap()), 90.0);
    }

    #[test]
    fn binary_and_garbage() {
        assert_eq!(
            read(b"AutoCAD Binary DXF\r\n\x1a\0", &ImportOptions::default()),
            Err(ImportError::BinaryDxf)
        );
        assert!(matches!(
            read(b"hello\nworld\n", &ImportOptions::default()),
            Err(ImportError::Malformed { .. })
        ));
    }

    #[test]
    fn absurd_numbers_do_not_fill_the_memory() {
        // A point light-years away, and an arc of 10²⁰ degrees.
        let far = AAMA.replace("\n10\n10\n20\n12\n", "\n10\n1e18\n20\n12\n");
        assert_ne!(far, AAMA);
        let arc = "0\nSECTION\n2\nENTITIES\n0\nARC\n8\n0\n10\n0\n20\n0\n40\n5\n\
50\n-1e20\n51\n1e20\n0\nENDSEC\n0\nEOF\n";
        for dxf in [far.as_str(), arc] {
            // Read or refused, but at once.
            let _ = read(dxf.as_bytes(), &ImportOptions::default());
        }
    }

    #[test]
    fn a_plain_drawing_without_units() {
        let dxf = "0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\nOUTLINE\n70\n1\n\
10\n0\n20\n0\n10\n100\n20\n0\n42\n0.4142135\n10\n100\n20\n100\n10\n0\n20\n100\n0\nENDSEC\n0\nEOF\n";
        let out = read(dxf.as_bytes(), &ImportOptions::default()).unwrap();
        assert_eq!(out.scale, ScaleSource::Assumed);
        assert_eq!(out.pieces.len(), 1);
        // The bulge (a quarter circle) became one curve.
        let curves = out.pieces[0]
            .outline
            .segments
            .iter()
            .filter(|s| matches!(s, r3d_core::PathSegment::Cubic { .. }))
            .count();
        assert!(curves >= 1);
    }

    #[test]
    fn thinning_keeps_the_shape() {
        let pts: Vec<DVec2> = (0..=1000)
            .map(|i| DVec2::from_angle(f64::from(i) * 0.09f64.to_radians()) * 100.0)
            .collect();
        let t = thin(&pts);
        assert!(t.len() < 100);
        assert_eq!(t.first(), pts.first());
        assert_eq!(t.last(), pts.last());
        assert!(
            pts.iter()
                .all(|p| distance_to_polyline(*p, &t, false) <= EXPORT_TOLERANCE_MM)
        );
    }
}
