//! The tech pack (M30, `docs/specs/23-production.md`): the project's
//! production file as a PDF: views of the garment, colourways, the bill of
//! materials with the fabric each garment takes, the measurements (size
//! chart, pieces, pieces by size), the pattern and the sewing notes.
//!
//! The words in the file are labels with stable keys and English
//! defaults; a front-end passes its own (the app, in the user's
//! language). Pictures of the garment are rendered by the front-ends
//! (this crate has no GPU) and passed in, or read from PNG files in the
//! project folder.

use std::collections::BTreeMap;

use r3d_core::{ClothRef, GarmentId, PanelId, Project};
use r3d_geom::DVec2;
pub use r3d_io::techpack::Image;
use r3d_io::techpack::{
    Block, Column, PageSize, Section, Swatch, TechPack, to_pdf as techpack_pdf,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::actions::{ActionSpec, export_stem};
use crate::drape::strap::Strap;
use crate::error::{CommandError, Invalid};
use crate::prints::Looks;
use crate::production::{self, Cut, MarkerSpec, MatchedPrint, mass_g};
use crate::spec::Described;
use crate::workspace::{Workspace, WorkspaceError};

/// The seam allowance on each side of a strap's strip (mm).
const STRAP_ALLOWANCE_MM: f64 = 6.0;

/// The labels and their English text. A key missing from a request's
/// `labels` takes this text.
pub const LABELS: &[(&str, &str)] = &[
    ("decimal", "."),
    ("sizes", "Sizes"),
    ("sample", "sample"),
    ("views", "Views"),
    ("front", "Front"),
    ("back", "Back"),
    ("colourways", "Colourways"),
    ("materials", "Bill of materials"),
    ("fabrics", "Fabrics"),
    ("garment", "Garment"),
    ("fabric", "Fabric"),
    ("colour", "Colour"),
    ("weight", "Weight (g/m²)"),
    ("width", "Width (cm)"),
    ("price", "Price per metre"),
    ("consumption", "Fabric per garment (m)"),
    ("prints_matched", "Prints are matched: allow more cloth"),
    ("cost", "Cost per garment"),
    ("total", "Total"),
    ("consumption_by_size", "Fabric per garment by size (m)"),
    ("trims", "Trims"),
    ("no_trims", "No trims."),
    ("trim", "Trim"),
    ("trim_size", "Size"),
    ("quantity", "Quantity"),
    ("placement", "On"),
    ("button", "Button"),
    ("zipper", "Zipper"),
    ("elastic", "Elastic"),
    ("interfacing", "Interfacing"),
    ("padding", "Padding"),
    ("loft", "Loft (mm)"),
    ("padding_weight", "Weight (g/m²)"),
    ("quilting", "Quilting"),
    ("pattern_kind", "Pattern"),
    ("channels", "channels"),
    ("diamonds", "diamonds"),
    ("angle", "Angle (°)"),
    ("spacing", "Spacing (mm)"),
    ("placed_images", "Images on the pieces"),
    ("image", "Image"),
    ("image_size", "Size (cm)"),
    ("from_left", "Middle from the left (cm)"),
    ("from_top", "Middle from the top (cm)"),
    ("interfacing_fabric", "Kind"),
    ("interfacing_weight", "Weight"),
    ("interfacing_area", "Area (m²)"),
    ("woven", "woven"),
    ("non_woven", "non-woven"),
    ("knit", "knit"),
    ("light", "light"),
    ("medium", "medium"),
    ("heavy", "heavy"),
    ("elastic_by_size", "Elastic per garment by size (cm)"),
    ("measurements", "Measurements"),
    ("size_chart", "Size chart (body, cm)"),
    ("size", "Size"),
    ("height", "Height"),
    ("bust", "Bust"),
    ("waist", "Waist"),
    ("hips", "Hips"),
    ("pieces", "Pieces"),
    ("piece", "Piece"),
    ("facing_of", "facing of"),
    ("length", "Length (cm)"),
    ("piece_width", "Width (cm)"),
    ("perimeter", "Sewing line (cm)"),
    ("area", "Area (cm²)"),
    ("cut_area", "Cut area (cm²)"),
    ("allowance", "Allowance (mm)"),
    ("mass", "Mass (g)"),
    ("pieces_by_size", "Pieces by size: length x width (cm)"),
    ("pattern", "Pattern"),
    ("sewing", "Sewing notes"),
    ("seams", "Seams"),
    ("topstitching", "Topstitching"),
    ("rows", "Rows"),
    ("row_distance", "From the edge (mm)"),
    ("row_gap", "Between rows (mm)"),
    ("stitch", "Stitch (mm)"),
    ("spi", "Stitches per inch"),
    ("thread", "Thread"),
    ("thread_normal", "normal"),
    ("thread_heavy", "heavy"),
    ("bones", "Bones"),
    ("bone_material", "Material"),
    ("bone_plastic", "plastic"),
    ("bone_steel", "steel"),
    ("hoops", "Hoops"),
    ("hoop_tape", "cotton tape"),
    ("elastics", "Elastics"),
    ("ratio", "Relaxed length (%)"),
    ("elastic_width", "Width (mm)"),
    ("relaxed", "Relaxed (cm)"),
    ("straps", "Straps"),
    ("strap_cut", "Cut width (mm)"),
    ("bindings", "Bias bindings (cut at 45° to the grain)"),
    ("binding_fold", "Fold"),
    ("fold_double", "double"),
    ("fold_single", "single"),
    ("strip_length", "Strip (cm)"),
    ("side_a", "Side A"),
    ("side_b", "Side B"),
    ("length_a", "Length A (mm)"),
    ("length_b", "Length B (mm)"),
    ("ease", "Ease (mm)"),
    ("gathered", "Gathered"),
    ("yes", "yes"),
    ("no_seams", "No seams yet."),
    ("notes", "Notes"),
    ("cotton", "Cotton"),
    ("denim", "Denim"),
    ("jersey", "Jersey"),
    ("silk", "Silk"),
    ("wool", "Wool"),
    ("tulle", "Tulle"),
    ("stiff_net", "Stiff net"),
    ("organza", "Organza"),
    ("satin", "Satin"),
    ("taffeta", "Taffeta"),
    ("brocade", "Brocade"),
    ("linen", "Linen"),
    ("viscose", "Viscose"),
    ("gabardine", "Gabardine"),
    ("sweatshirting", "Sweatshirt fleece"),
    ("stretch_knit", "Stretch knit"),
    ("chiffon", "Chiffon"),
    ("lace", "Lace"),
    ("lambskin", "Lambskin"),
    ("cowhide", "Cowhide"),
    ("suede", "Suede"),
    ("imitation_leather", "Imitation leather"),
    ("patent", "Patent"),
    ("crepe", "Crepe"),
    ("corduroy", "Corduroy"),
    ("velvet", "Velvet"),
];

/// Page size of a tech pack (landscape).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum TechPackPaper {
    #[default]
    A4,
    Letter,
}

/// A picture to put in the tech pack.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TechPackImage {
    /// A PNG file inside the project folder (a render, a photo).
    pub path: String,
    /// Written under it; omitted: none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
}

/// Write the project's tech pack as a PDF.
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportTechPack {
    /// Pictures of the garment (PNG files in the project folder), shown
    /// side by side first. The CLI and the MCP server render a front
    /// and a back view of their own before these (`views`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<TechPackImage>,
    /// The words of the file, by key (see `docs/specs/23-production.md`;
    /// `decimal` is the decimal separator). Omitted ones are in English.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub labels: BTreeMap<String, String>,
    /// `a4` (default) or `letter`, landscape.
    #[serde(default)]
    pub paper: TechPackPaper,
    /// Output path relative to the project folder. Defaults to
    /// `exports/<project name>-techpack.pdf`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

impl Described for ExportTechPack {
    const SUMMARY: &'static str = "Write the project's tech pack as a PDF (landscape A4 or Letter): pictures of the garment, colourways (each cloth's colour and fabric), the bill of materials (each garment's main and contrast cloths with weight, width and price, how much one garment takes of each from its marker in the sample size, and by size when graded; trims), the measurements (size chart, every piece's length along the grain, width, sewing line, areas, allowance and mass, and by size), the pattern to scale, and the sewing notes (every seam with its sides' lengths, ease, gathering; the garments' notes). Returns the path and the fabric per garment.";
}

/// Text of a label: the request's, or the English default.
fn label<'a>(labels: &'a BTreeMap<String, String>, key: &'a str) -> &'a str {
    if let Some(v) = labels.get(key) {
        return v;
    }
    LABELS
        .iter()
        .find(|(k, _)| *k == key)
        .map_or(key, |(_, v)| *v)
}

/// What one cloth's marker takes in the sample size.
#[derive(Clone, Debug, PartialEq)]
struct Consumption {
    cloth: ClothRef,
    yardage_m: Option<f64>,
    cost: Option<f64>,
    matched: Option<MatchedPrint>,
}

/// Builds the content.
struct Writer<'a> {
    project: &'a Project,
    looks: &'a Looks,
    labels: &'a BTreeMap<String, String>,
}

impl Writer<'_> {
    fn t(&self, key: &'static str) -> String {
        label(self.labels, key).to_owned()
    }

    /// `v` with `digits` decimals and the labels' decimal separator.
    fn num(&self, v: f64, digits: usize) -> String {
        let s = format!("{v:.digits$}");
        let sep = label(self.labels, "decimal");
        if sep == "." { s } else { s.replace('.', sep) }
    }

    fn garments(&self) -> Vec<GarmentId> {
        self.project.garments_by_layer()
    }

    /// The cloths to buy: those pieces or bias strips are cut in, and the main cloth of a
    /// garment still without pieces.
    fn cloths(&self) -> Vec<ClothRef> {
        let p = self.project;
        let used = |at: ClothRef| {
            p.panels().keys().any(|id| p.cloth_ref(*id) == Some(at))
                || p.bindings().any(|(_, b)| p.binding_cloth(b) == Some(at))
        };
        let empty = |g: GarmentId| p.panels().values().all(|panel| panel.garment != g);
        p.cloths()
            .into_iter()
            .filter(|at| used(*at) || (at.cloth.is_none() && empty(at.garment)))
            .collect()
    }

    fn garment_name(&self, id: GarmentId) -> String {
        self.project
            .garments()
            .get(&id)
            .map(|g| g.name.clone())
            .unwrap_or_default()
    }

    fn fabric_name(&self, at: ClothRef) -> String {
        let key = self
            .project
            .cloth(at)
            .and_then(|c| serde_json::to_value(c.fabric).ok())
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default();
        self.labels
            .get(&key)
            .cloned()
            .or_else(|| {
                LABELS
                    .iter()
                    .find(|(k, _)| *k == key)
                    .map(|(_, v)| (*v).to_owned())
            })
            .unwrap_or(key)
    }

    /// A piece named for the table: with its garment when there are
    /// several.
    fn piece_name(&self, project: &Project, id: PanelId) -> String {
        let name = project
            .panel(id)
            .map(|p| p.name.clone())
            .unwrap_or_default();
        if project.garments().len() > 1
            && let Some(g) = project.garment_of(id)
        {
            return format!("{} - {name}", g.name);
        }
        name
    }

    /// What a piece is cut in: its contrast cloth's name, or its
    /// garment's main fabric.
    fn piece_cloth(&self, id: PanelId) -> String {
        let contrast = self.project.panel(id).and_then(|p| {
            self.project
                .garments()
                .get(&p.garment)?
                .contrasts
                .get(&p.cloth?)
        });
        match (contrast, self.project.cloth_ref(id)) {
            (Some(c), _) => c.name.clone(),
            (None, Some(at)) => self.fabric_name(at),
            (None, None) => String::new(),
        }
    }

    fn sizes(&self) -> Vec<String> {
        self.project
            .grading()
            .map(|g| g.sizes.iter().map(|s| s.name.clone()).collect())
            .unwrap_or_default()
    }

    fn subtitle(&self) -> String {
        let names: Vec<String> = self
            .garments()
            .into_iter()
            .map(|g| self.garment_name(g))
            .collect();
        let mut s = names.join(", ");
        if let Some(g) = self.project.grading() {
            let first = g.sizes.first().map(|s| s.name.as_str()).unwrap_or("");
            let last = g.sizes.last().map(|s| s.name.as_str()).unwrap_or("");
            let base = g.sizes.get(g.base).map(|s| s.name.as_str()).unwrap_or("");
            s.push_str(&format!(
                " - {} {first}-{last} ({} {base})",
                self.t("sizes"),
                self.t("sample")
            ));
        }
        s
    }

    fn colourways(&self) -> Section {
        let swatches = self
            .cloths()
            .into_iter()
            .filter_map(|at| {
                let rgb = self.project.cloth(at)?.rgb();
                Some(Swatch {
                    rgb,
                    lines: vec![
                        self.project.cloth_name(at),
                        self.fabric_name(at),
                        format!("#{rgb:06X}"),
                    ],
                })
            })
            .collect();
        Section {
            title: self.t("colourways"),
            blocks: vec![Block::Swatches(swatches)],
        }
    }

    /// How much one garment takes of a cloth: its marker in the sample
    /// size, or in size `size`.
    fn consumption(&self, cloth: ClothRef, size: Option<&str>) -> Consumption {
        let spec = MarkerSpec {
            garment: Some(cloth.garment),
            cloth: cloth.cloth,
            sizes: size.map(|s| vec![s.to_owned()]),
            ..MarkerSpec::default()
        };
        match production::compute(self.project, &spec) {
            Ok(m) => Consumption {
                cloth,
                yardage_m: Some(m.yardage_m),
                cost: m.cost,
                matched: m.matched,
            },
            Err(_) => Consumption {
                cloth,
                yardage_m: None,
                cost: None,
                matched: None,
            },
        }
    }

    fn materials(&self, consumption: &[Consumption]) -> Section {
        let dash = || "-".to_owned();
        let mut rows: Vec<Vec<String>> = consumption
            .iter()
            .filter_map(|c| {
                let cloth = self.project.cloth(c.cloth)?;
                let d = cloth.fabric_details;
                Some(vec![
                    self.project.cloth_name(c.cloth),
                    self.fabric_name(c.cloth),
                    format!("#{:06X}", cloth.rgb()),
                    self.num(cloth.weight_gsm(), 0),
                    d.width_mm
                        .or(Some(production::DEFAULT_WIDTH_MM))
                        .map_or_else(dash, |w| self.num(w / 10.0, 0)),
                    d.price_per_m.map_or_else(dash, |p| self.num(p, 2)),
                    c.yardage_m.map_or_else(dash, |y| self.num(y, 2)),
                    c.cost.map_or_else(dash, |v| self.num(v, 2)),
                ])
            })
            .collect();
        // What a garment cut in several cloths costs, once all are priced.
        for id in self.garments() {
            let own = || consumption.iter().filter(|c| c.cloth.garment == id);
            let costs: Option<Vec<f64>> = own().map(|c| c.cost).collect();
            if let Some(costs) = costs.filter(|c| c.len() > 1) {
                let mut row = vec![format!("{} - {}", self.garment_name(id), self.t("total"))];
                row.resize(7, String::new());
                row.push(self.num(costs.iter().sum(), 2));
                rows.push(row);
            }
        }
        let mut blocks = vec![
            Block::Subheading(self.t("fabrics")),
            Block::Table {
                columns: vec![
                    Column::text(self.t("garment"), 2.0),
                    Column::text(self.t("fabric"), 1.5),
                    Column::text(self.t("colour"), 1.2),
                    Column::number(self.t("weight"), 1.3),
                    Column::number(self.t("width"), 1.1),
                    Column::number(self.t("price"), 1.3),
                    Column::number(self.t("consumption"), 1.8),
                    Column::number(self.t("cost"), 1.4),
                ],
                rows,
            },
        ];
        for c in consumption {
            let Some(m) = c.matched else { continue };
            let more = m
                .extra_m
                .map(|v| format!(" (+{} m)", self.num(v, 2)))
                .unwrap_or_default();
            let note = self.t("prints_matched");
            let name = self.project.cloth_name(c.cloth);
            blocks.push(Block::Text(format!("{name} - {note}{more}")));
        }
        let sizes = self.sizes();
        if !sizes.is_empty() {
            let mut columns = vec![Column::text(self.t("garment"), 2.0)];
            columns.extend(sizes.iter().map(|s| Column::number(s.clone(), 1.0)));
            let rows = self
                .cloths()
                .into_iter()
                .map(|at| {
                    let mut row = vec![self.project.cloth_name(at)];
                    row.extend(sizes.iter().map(|s| {
                        self.consumption(at, Some(s))
                            .yardage_m
                            .map_or_else(dash, |y| self.num(y, 2))
                    }));
                    row
                })
                .collect();
            blocks.push(Block::Subheading(self.t("consumption_by_size")));
            blocks.push(Block::Table { columns, rows });
        }
        blocks.push(Block::Subheading(self.t("trims")));
        let mut trims = self.trims();
        trims.extend(self.elastics());
        if trims.is_empty() {
            blocks.push(Block::Text(self.t("no_trims")));
        } else {
            blocks.push(Block::Table {
                columns: vec![
                    Column::text(self.t("garment"), 2.0),
                    Column::text(self.t("trim"), 1.5),
                    Column::number(self.t("trim_size"), 1.2),
                    Column::number(self.t("quantity"), 1.2),
                    Column::text(self.t("placement"), 4.0),
                ],
                rows: trims,
            });
        }
        let interfacing = self.interfacing();
        if !interfacing.is_empty() {
            blocks.push(Block::Subheading(self.t("interfacing")));
            blocks.push(Block::Table {
                columns: vec![
                    Column::text(self.t("garment"), 2.0),
                    Column::text(self.t("interfacing_fabric"), 1.2),
                    Column::text(self.t("interfacing_weight"), 1.0),
                    Column::number(self.t("interfacing_area"), 1.0),
                    Column::text(self.t("placement"), 4.0),
                ],
                rows: interfacing,
            });
        }
        let padding = self.padding();
        if !padding.is_empty() {
            blocks.push(Block::Subheading(self.t("padding")));
            blocks.push(Block::Table {
                columns: vec![
                    Column::text(self.t("garment"), 2.0),
                    Column::number(self.t("loft"), 1.0),
                    Column::number(self.t("padding_weight"), 1.2),
                    Column::number(self.t("interfacing_area"), 1.0),
                    Column::text(self.t("placement"), 4.0),
                ],
                rows: padding,
            });
        }
        let by_size = self.elastics_by_size(&sizes);
        if !by_size.is_empty() {
            let mut columns = vec![
                Column::text(self.t("garment"), 2.0),
                Column::number(self.t("trim_size"), 1.2),
            ];
            columns.extend(sizes.iter().map(|s| Column::number(s.clone(), 1.0)));
            blocks.push(Block::Subheading(self.t("elastic_by_size")));
            blocks.push(Block::Table {
                columns,
                rows: by_size,
            });
        }
        Section {
            title: self.t("materials"),
            blocks,
        }
    }

    /// The construction details to sew: topstitching, quilting, elastics,
    /// bones, hoops and the images on the pieces, each a table when there are any.
    fn details(&self) -> Vec<Block> {
        let p = self.project;
        let piece = |s: &r3d_core::SeamSide| {
            p.side_panel(s)
                .map(|id| self.piece_name(p, id))
                .unwrap_or_default()
        };
        let length =
            |s: &r3d_core::SeamSide| self.num(p.side_length(s).unwrap_or_default() / 10.0, 1);
        let mut blocks = Vec::new();
        let stitched: Vec<Vec<String>> = p
            .topstitches()
            .map(|(_, t)| {
                vec![
                    piece(&t.side),
                    length(&t.side),
                    t.rows.to_string(),
                    self.num(t.offset_mm.abs(), 1),
                    if t.rows > 1 {
                        self.num(t.gap_mm, 1)
                    } else {
                        String::new()
                    },
                    self.num(t.stitch_mm, 1),
                    self.num(25.4 / t.stitch_mm, 1),
                    self.t(match t.thread {
                        r3d_core::Thread::Normal => "thread_normal",
                        r3d_core::Thread::Heavy => "thread_heavy",
                    }),
                    format!("#{:06X}", p.thread_rgb(t)),
                ]
            })
            .collect();
        if !stitched.is_empty() {
            blocks.push(Block::Subheading(self.t("topstitching")));
            blocks.push(Block::Table {
                columns: vec![
                    Column::text(self.t("piece"), 2.0),
                    Column::number(self.t("length"), 1.1),
                    Column::number(self.t("rows"), 0.7),
                    Column::number(self.t("row_distance"), 1.2),
                    Column::number(self.t("row_gap"), 1.2),
                    Column::number(self.t("stitch"), 1.0),
                    Column::number(self.t("spi"), 1.0),
                    Column::text(self.t("thread"), 1.0),
                    Column::text(self.t("colour"), 1.1),
                ],
                rows: stitched,
            });
        }
        let elastics: Vec<Vec<String>> = p
            .elastics()
            .map(|(_, e)| {
                vec![
                    piece(&e.side),
                    length(&e.side),
                    self.num(e.ratio * 100.0, 0),
                    self.num(e.width_mm, 0),
                    self.num(p.elastic_length(e).unwrap_or_default() / 10.0, 1),
                ]
            })
            .collect();
        let quilted: Vec<Vec<String>> = p
            .quiltings()
            .map(|(_, q)| {
                vec![
                    self.piece_name(p, q.panel),
                    self.t(match q.pattern {
                        r3d_core::QuiltPattern::Channels => "channels",
                        r3d_core::QuiltPattern::Diamonds => "diamonds",
                    }),
                    self.num(q.angle_deg, 0),
                    self.num(q.spacing_mm, 0),
                    self.num(q.loft_mm, 1),
                    self.num(q.stitch_mm, 1),
                    format!("#{:06X}", p.quilting_rgb(q)),
                ]
            })
            .collect();
        if !quilted.is_empty() {
            blocks.push(Block::Subheading(self.t("quilting")));
            blocks.push(Block::Table {
                columns: vec![
                    Column::text(self.t("piece"), 2.0),
                    Column::text(self.t("pattern_kind"), 1.2),
                    Column::number(self.t("angle"), 0.9),
                    Column::number(self.t("spacing"), 1.1),
                    Column::number(self.t("loft"), 1.0),
                    Column::number(self.t("stitch"), 1.0),
                    Column::text(self.t("colour"), 1.1),
                ],
                rows: quilted,
            });
        }
        if !elastics.is_empty() {
            blocks.push(Block::Subheading(self.t("elastics")));
            blocks.push(Block::Table {
                columns: vec![
                    Column::text(self.t("piece"), 2.0),
                    Column::number(self.t("length"), 1.1),
                    Column::number(self.t("ratio"), 1.3),
                    Column::number(self.t("elastic_width"), 1.1),
                    Column::number(self.t("relaxed"), 1.1),
                ],
                rows: elastics,
            });
        }
        let bones: Vec<Vec<String>> = p
            .bones()
            .map(|(_, b)| {
                vec![
                    piece(&b.side),
                    self.t(match b.material {
                        r3d_core::BoneMaterial::Plastic => "bone_plastic",
                        r3d_core::BoneMaterial::Steel => "bone_steel",
                    }),
                    self.num(p.bone_length(b).unwrap_or_default() / 10.0, 1),
                    self.num(b.material.section_mm().0, 0),
                ]
            })
            .collect();
        if !bones.is_empty() {
            blocks.push(Block::Subheading(self.t("bones")));
            blocks.push(Block::Table {
                columns: vec![
                    Column::text(self.t("piece"), 2.0),
                    Column::text(self.t("bone_material"), 1.1),
                    Column::number(self.t("length"), 1.1),
                    Column::number(self.t("elastic_width"), 1.1),
                ],
                rows: bones,
            });
        }
        let hoops: Vec<Vec<String>> = p
            .hoops()
            .map(|(_, h)| {
                let garment = h
                    .sides
                    .first()
                    .and_then(|s| p.panel(p.side_panel(s)?))
                    .and_then(|panel| p.garments().get(&panel.garment));
                let round = p.hoop_length(h) / 10.0;
                vec![
                    garment.map(|g| g.name.clone()).unwrap_or_default(),
                    self.t(match h.material {
                        r3d_core::HoopMaterial::Steel => "bone_steel",
                        r3d_core::HoopMaterial::Tape => "hoop_tape",
                    }),
                    self.num(round, 1),
                    self.num(r3d_core::hoop::HOOP_WIDTH_MM, 0),
                ]
            })
            .collect();
        if !hoops.is_empty() {
            blocks.push(Block::Subheading(self.t("hoops")));
            blocks.push(Block::Table {
                columns: vec![
                    Column::text(self.t("garment"), 2.0),
                    Column::text(self.t("bone_material"), 1.1),
                    Column::number(self.t("length"), 1.1),
                    Column::number(self.t("elastic_width"), 1.1),
                ],
                rows: hoops,
            });
        }
        let straps = self.straps();
        if !straps.is_empty() {
            blocks.push(Block::Subheading(self.t("straps")));
            blocks.push(Block::Table {
                columns: vec![
                    Column::text(self.t("piece"), 2.0),
                    Column::number(self.t("length"), 1.1),
                    Column::number(self.t("elastic_width"), 1.1),
                    Column::number(self.t("strap_cut"), 1.3),
                ],
                rows: straps,
            });
        }
        let bindings = self.bindings();
        if !bindings.is_empty() {
            blocks.push(Block::Subheading(self.t("bindings")));
            blocks.push(Block::Table {
                columns: vec![
                    Column::text(self.t("garment"), 1.4),
                    Column::text(self.t("pieces"), 2.0),
                    Column::number(self.t("elastic_width"), 1.0),
                    Column::text(self.t("binding_fold"), 0.8),
                    Column::number(self.t("strip_length"), 1.0),
                    Column::number(self.t("strap_cut"), 1.2),
                    Column::text(self.t("fabric"), 1.4),
                ],
                rows: bindings,
            });
        }
        let images: Vec<Vec<String>> = p
            .placed_images()
            .filter_map(|(id, i)| {
                let bounds = p.panel_bounding_box(i.panel)?;
                // An image that cannot be read keeps the size it was given.
                let aspect = self.looks.images.get(&id).map_or(1.0, |image| image.aspect);
                let size = i.size_mm(aspect) / 10.0;
                Some(vec![
                    self.piece_name(p, i.panel),
                    i.file.rsplit('/').next().unwrap_or_default().to_owned(),
                    format!("{} × {}", self.num(size.x, 1), self.num(size.y, 1)),
                    self.num((i.at.x - bounds.min.x) / 10.0, 1),
                    self.num((bounds.max.y - i.at.y) / 10.0, 1),
                    self.num(i.angle_deg, 0),
                ])
            })
            .collect();
        if !images.is_empty() {
            blocks.push(Block::Subheading(self.t("placed_images")));
            blocks.push(Block::Table {
                columns: vec![
                    Column::text(self.t("piece"), 2.0),
                    Column::text(self.t("image"), 2.0),
                    Column::number(self.t("image_size"), 1.3),
                    Column::number(self.t("from_left"), 1.4),
                    Column::number(self.t("from_top"), 1.4),
                    Column::number(self.t("angle"), 0.9),
                ],
                rows: images,
            });
        }
        blocks
    }

    /// The padding each garment takes, by loft and weight: its area in
    /// the drawn size (m²) and the pieces it goes in.
    fn padding(&self) -> Vec<Vec<String>> {
        let p = self.project;
        let mut rows: std::collections::BTreeMap<(GarmentId, i64, i64), (Vec<String>, f64)> =
            Default::default();
        for (_, q) in p.quiltings() {
            let (Some(panel), Some(outline)) = (p.panel(q.panel), p.quilting_outline(q)) else {
                continue;
            };
            let key = (
                panel.garment,
                (q.loft_mm * 10.0).round() as i64,
                q.padding_gsm.round() as i64,
            );
            let row = rows.entry(key).or_default();
            let name = self.piece_name(p, q.panel);
            if !row.0.contains(&name) {
                row.0.push(name);
            }
            row.1 += r3d_geom::polygon::signed_area(&outline).abs() / 1e6;
        }
        rows.into_iter()
            .map(|((g, loft, gsm), (pieces, m2))| {
                vec![
                    self.garment_name(g),
                    self.num(loft as f64 / 10.0, 1),
                    self.num(gsm as f64, 0),
                    self.num(m2, 2),
                    pieces.join(", "),
                ]
            })
            .collect()
    }

    /// The interfacing each garment takes, by kind and weight: its area
    /// in the drawn size (m²) and the pieces it goes on.
    fn interfacing(&self) -> Vec<Vec<String>> {
        use r3d_core::{InterfacingFabric as F, InterfacingWeight as W};
        let p = self.project;
        let mut rows: std::collections::BTreeMap<(GarmentId, F, W), (Vec<String>, f64)> =
            Default::default();
        for (_, i) in p.interfacings() {
            let (Some(panel), Some(outline)) = (p.panel(i.panel), p.interfacing_outline(i)) else {
                continue;
            };
            let row = rows.entry((panel.garment, i.fabric, i.weight)).or_default();
            let name = self.piece_name(p, i.panel);
            if !row.0.contains(&name) {
                row.0.push(name);
            }
            row.1 += r3d_geom::polygon::signed_area(&outline).abs() / 1e6;
        }
        rows.into_iter()
            .map(|((g, fabric, weight), (pieces, m2))| {
                vec![
                    self.garment_name(g),
                    self.t(match fabric {
                        F::Woven => "woven",
                        F::NonWoven => "non_woven",
                        F::Knit => "knit",
                    }),
                    self.t(match weight {
                        W::Light => "light",
                        W::Medium => "medium",
                        W::Heavy => "heavy",
                    }),
                    self.num(m2, 2),
                    pieces.join(", "),
                ]
            })
            .collect()
    }

    /// Each strap's length, finished width and the width its strip is cut
    /// at: sewn as a tube and turned (front and back when they differ).
    fn straps(&self) -> Vec<Vec<String>> {
        let p = self.project;
        p.panels()
            .keys()
            .filter_map(|id| {
                let strap = Strap::of(p, *id)?;
                let [a, b] = strap.widths;
                let widths = |of: &dyn Fn(f64) -> f64| {
                    let (a, b) = (self.num(of(a), 0), self.num(of(b), 0));
                    if a == b { a } else { format!("{a} / {b}") }
                };
                Some(vec![
                    self.piece_name(p, *id),
                    self.num(strap.middles[0].distance(strap.middles[1]), 0),
                    widths(&|w| w),
                    widths(&|w| 2.0 * w + 2.0 * STRAP_ALLOWANCE_MM),
                ])
            })
            .collect()
    }

    /// Each bias binding, with the strip to cut for it.
    fn bindings(&self) -> Vec<Vec<String>> {
        let p = self.project;
        p.bindings()
            .filter_map(|(_, b)| {
                let at = p.binding_cloth(b)?;
                let strip = p.binding_strip(b);
                let mut pieces: Vec<String> = Vec::new();
                for panel in b.sides.iter().filter_map(|s| p.side_panel(s)) {
                    let name = self.piece_name(p, panel);
                    if !pieces.contains(&name) {
                        pieces.push(name);
                    }
                }
                Some(vec![
                    self.garment_name(at.garment),
                    pieces.join(", "),
                    self.num(b.width_mm, 0),
                    self.t(match b.fold {
                        r3d_core::BindingFold::Double => "fold_double",
                        r3d_core::BindingFold::Single => "fold_single",
                    }),
                    self.num(strip.length_mm / 10.0, 0),
                    self.num(strip.width_mm, 0),
                    p.cloth_name(at),
                ])
            })
            .collect()
    }

    /// The elastic each garment takes, by width: its length (relaxed, each
    /// elastic rounded up to the centimetre) in the drawn size, and
    /// where it goes.
    fn elastics(&self) -> Vec<Vec<String>> {
        let p = self.project;
        // (garment, width in 0.1 mm) → pieces, length (cm).
        let mut rows: std::collections::BTreeMap<(GarmentId, i64), (Vec<String>, f64)> =
            Default::default();
        for (_, e) in p.elastics() {
            let (Some(panel), Some(len)) = (
                p.side_panel(&e.side).and_then(|id| p.panel(id)),
                p.elastic_length(e),
            ) else {
                continue;
            };
            let row = rows
                .entry((panel.garment, (e.width_mm * 10.0).round() as i64))
                .or_default();
            if !row.0.contains(&panel.name) {
                row.0.push(panel.name.clone());
            }
            row.1 += (len / 10.0).ceil();
        }
        rows.into_iter()
            .map(|((g, width), (pieces, cm))| {
                vec![
                    self.garment_name(g),
                    self.t("elastic"),
                    format!("{} mm", self.num(width as f64 / 10.0, 0)),
                    format!("{} cm", self.num(cm, 0)),
                    pieces.join(", "),
                ]
            })
            .collect()
    }

    /// Per garment and elastic width, the elastic it takes in each of
    /// `sizes` (cm, each elastic rounded up). Empty without sizes or
    /// elastics.
    fn elastics_by_size(&self, sizes: &[String]) -> Vec<Vec<String>> {
        let p = self.project;
        if sizes.is_empty() {
            return Vec::new();
        }
        let lengths = crate::commands::elastic_lengths(p);
        let mut rows: std::collections::BTreeMap<(GarmentId, i64), Vec<f64>> = Default::default();
        for (id, e) in p.elastics() {
            let Some(panel) = p.side_panel(&e.side).and_then(|id| p.panel(id)) else {
                continue;
            };
            let row = rows
                .entry((panel.garment, (e.width_mm * 10.0).round() as i64))
                .or_insert_with(|| vec![0.0; sizes.len()]);
            for (size, len) in lengths.get(&id).into_iter().flatten() {
                let k = sizes.iter().position(|s| Some(s) == size.as_ref());
                if let Some(slot) = k.and_then(|k| row.get_mut(k)) {
                    *slot += (len / 10.0).ceil();
                }
            }
        }
        rows.into_iter()
            .map(|((g, width), cms)| {
                let mut row = vec![
                    self.garment_name(g),
                    format!("{} mm", self.num(width as f64 / 10.0, 0)),
                ];
                row.extend(cms.iter().map(|cm| self.num(*cm, 0)));
                row
            })
            .collect()
    }

    /// The trims one garment takes: buttons by diameter (with their
    /// buttonholes), zippers by length; where they go.
    fn trims(&self) -> Vec<Vec<String>> {
        let p = self.project;
        let piece = |id: PanelId| p.panel(id).map(|x| x.name.clone()).unwrap_or_default();
        let garment = |id: PanelId| p.panel(id).map(|x| x.garment);
        // (garment, kind, size in mm) → pieces, count.
        let mut rows: std::collections::BTreeMap<(GarmentId, u8, i64), (Vec<String>, usize)> =
            Default::default();
        let mut add = |g: GarmentId, kind: u8, size: f64, pieces: Vec<String>| {
            let e = rows
                .entry((g, kind, (size * 10.0).round() as i64))
                .or_default();
            for name in pieces {
                if !e.0.contains(&name) {
                    e.0.push(name);
                }
            }
            e.1 += 1;
        };
        for b in p.buttons().values() {
            if let Some(g) = garment(b.panel) {
                add(
                    g,
                    0,
                    b.diameter_mm,
                    vec![piece(b.panel), piece(b.hole.panel)],
                );
            }
        }
        for z in p.zippers().values() {
            let on: Vec<PanelId> = z.stretches().filter_map(|s| p.side_panel(s)).collect();
            let (Some(a), Some(len)) = (on.first(), p.zipper_length(z)) else {
                continue;
            };
            let Some(g) = garment(*a) else {
                continue;
            };
            let pieces = on.into_iter().map(piece).collect();
            // Zippers are bought by the centimetre.
            add(g, 1, (len / 10.0).ceil() * 10.0, pieces);
        }
        rows.into_iter()
            .map(|((g, kind, size), (pieces, count))| {
                let size = size as f64 / 10.0;
                vec![
                    self.garment_name(g),
                    self.t(if kind == 0 { "button" } else { "zipper" }),
                    if kind == 0 {
                        format!("{} mm", self.num(size, 0))
                    } else {
                        format!("{} cm", self.num(size / 10.0, 0))
                    },
                    count.to_string(),
                    pieces.join(", "),
                ]
            })
            .collect()
    }

    /// A piece's extent along its grainline and across it (mm).
    fn extent(project: &Project, id: PanelId) -> Option<(f64, f64)> {
        let panel = project.panel(id)?;
        let outline = project.panel_outline(id)?;
        let a = -panel.grain_angle_deg.to_radians();
        let (s, c) = a.sin_cos();
        let turned: Vec<DVec2> = outline
            .iter()
            .map(|p| DVec2::new(p.x * c - p.y * s, p.x * s + p.y * c))
            .collect();
        let bb = r3d_geom::polygon::bounding_box(&turned)?;
        let size = bb.max - bb.min;
        Some((size.x, size.y))
    }

    fn measurements(&self) -> Section {
        let p = self.project;
        let mut blocks = Vec::new();
        let sizes = self.sizes();
        if let Some(g) = p.grading()
            && p.avatar().is_some()
        {
            let rows = (0..g.sizes.len())
                .filter_map(|i| {
                    let body = p.size_body(i)?;
                    let mut name = g.sizes.get(i)?.name.clone();
                    if i == g.base {
                        name.push_str(" *");
                    }
                    Some(vec![
                        name,
                        self.num(body.height_cm, 1),
                        self.num(body.bust_cm, 1),
                        self.num(body.waist_cm, 1),
                        self.num(body.hips_cm, 1),
                    ])
                })
                .collect();
            blocks.push(Block::Subheading(self.t("size_chart")));
            blocks.push(Block::Table {
                columns: vec![
                    Column::text(self.t("size"), 1.0),
                    Column::number(self.t("height"), 1.0),
                    Column::number(self.t("bust"), 1.0),
                    Column::number(self.t("waist"), 1.0),
                    Column::number(self.t("hips"), 1.0),
                ],
                rows,
            });
        }
        let ids: Vec<PanelId> = self
            .garments()
            .into_iter()
            .flat_map(|g| {
                p.panels()
                    .iter()
                    .filter(move |(_, panel)| panel.garment == g)
                    .map(|(id, _)| *id)
            })
            .collect();
        // Which cloth each piece is cut in, when there is a choice.
        let several = p.garments().values().any(|g| !g.contrasts.is_empty());
        let rows = ids
            .iter()
            .filter_map(|id| {
                let panel = p.panel(*id)?;
                let cut = Cut::of(p, *id)?;
                let (len, wid) = Self::extent(p, *id)?;
                let gsm = p.cloth_of(*id).map_or(0.0, |c| c.weight_gsm());
                let mut name = self.piece_name(p, *id);
                if let Some(of) = p.facing_source(*id).and_then(|of| p.panel(of)) {
                    name = format!("{name} ({} {})", self.t("facing_of"), of.name);
                }
                let mut row = vec![name];
                if several {
                    row.push(self.piece_cloth(*id));
                }
                row.extend([
                    self.num(len / 10.0, 1),
                    self.num(wid / 10.0, 1),
                    self.num(p.panel_perimeter(*id).unwrap_or_default() / 10.0, 1),
                    self.num(cut.area() / 100.0, 0),
                    self.num(cut.cut_area() / 100.0, 0),
                    self.num(panel.seam_allowance_mm, 0),
                    self.num(mass_g(cut.cut_area(), gsm), 1),
                ]);
                Some(row)
            })
            .collect();
        let mut title = self.t("pieces");
        if let Some(g) = p.grading()
            && let Some(base) = g.sizes.get(g.base)
        {
            title = format!("{title} - {}", base.name);
        }
        blocks.push(Block::Subheading(title));
        let mut columns = vec![Column::text(self.t("piece"), 2.6)];
        if several {
            columns.push(Column::text(self.t("fabric"), 1.4));
        }
        columns.extend([
            Column::number(self.t("length"), 1.0),
            Column::number(self.t("piece_width"), 1.0),
            Column::number(self.t("perimeter"), 1.2),
            Column::number(self.t("area"), 1.0),
            Column::number(self.t("cut_area"), 1.1),
            Column::number(self.t("allowance"), 1.1),
            Column::number(self.t("mass"), 0.9),
        ]);
        blocks.push(Block::Table { columns, rows });
        if !sizes.is_empty() {
            let sized: Vec<Project> = (0..sizes.len()).map(|i| p.at_size(i)).collect();
            let mut columns = vec![Column::text(self.t("piece"), 2.2)];
            columns.extend(sizes.iter().map(|s| Column::number(s.clone(), 1.0)));
            let rows = ids
                .iter()
                .map(|id| {
                    let mut row = vec![self.piece_name(p, *id)];
                    row.extend(sized.iter().map(|sp| {
                        Self::extent(sp, *id).map_or_else(
                            || "-".to_owned(),
                            |(l, w)| {
                                format!("{} x {}", self.num(l / 10.0, 1), self.num(w / 10.0, 1))
                            },
                        )
                    }));
                    row
                })
                .collect();
            blocks.push(Block::Subheading(self.t("pieces_by_size")));
            blocks.push(Block::Table { columns, rows });
        }
        Section {
            title: self.t("measurements"),
            blocks,
        }
    }

    fn pattern(&self) -> Section {
        let p = self.project;
        let every: Vec<usize> = p
            .grading()
            .map(|g| (0..g.sizes.len()).collect())
            .unwrap_or_default();
        let mut blocks = Vec::new();
        if !every.is_empty() {
            let colors = r3d_io::drawing::size_colors(p, &every);
            blocks.push(Block::Legend(
                colors.into_iter().zip(self.sizes()).collect(),
            ));
        }
        blocks.push(Block::Drawing {
            drawing: r3d_io::pieces_drawing(p, &every, None),
            caption: self.t("pattern"),
        });
        Section {
            title: self.t("pattern"),
            blocks,
        }
    }

    fn sewing(&self) -> Section {
        let p = self.project;
        let side = |s: &r3d_core::SeamSide| -> (String, String) {
            let name = p
                .side_panel(s)
                .map(|id| self.piece_name(p, id))
                .unwrap_or_default();
            let len = p.side_length(s).unwrap_or_default();
            (name, self.num(len, 1))
        };
        let rows: Vec<Vec<String>> = p
            .seams()
            .values()
            .enumerate()
            .map(|(i, s)| {
                let (a, la) = side(&s.a);
                let (b, lb) = side(&s.b);
                vec![
                    format!("{}", i + 1),
                    a,
                    b,
                    la,
                    lb,
                    if s.ease_mm == 0.0 {
                        String::new()
                    } else {
                        self.num(s.ease_mm, 1)
                    },
                    if s.gathered {
                        self.t("yes")
                    } else {
                        String::new()
                    },
                ]
            })
            .collect();
        let mut blocks = vec![Block::Subheading(self.t("seams"))];
        if rows.is_empty() {
            blocks.push(Block::Text(self.t("no_seams")));
        } else {
            blocks.push(Block::Table {
                columns: vec![
                    Column::number("#", 0.4),
                    Column::text(self.t("side_a"), 2.2),
                    Column::text(self.t("side_b"), 2.2),
                    Column::number(self.t("length_a"), 1.2),
                    Column::number(self.t("length_b"), 1.2),
                    Column::number(self.t("ease"), 0.9),
                    Column::text(self.t("gathered"), 0.9),
                ],
                rows,
            });
        }
        blocks.extend(self.details());
        for id in self.garments() {
            if let Some(g) = p.garments().get(&id)
                && !g.notes.trim().is_empty()
            {
                let title = if p.garments().len() > 1 {
                    format!("{} - {}", self.t("notes"), g.name)
                } else {
                    self.t("notes")
                };
                blocks.push(Block::Subheading(title));
                blocks.push(Block::Text(g.notes.clone()));
            }
        }
        Section {
            title: self.t("sewing"),
            blocks,
        }
    }
}

/// The tech pack of `project` as PDF bytes, with `images` (renders of
/// the garment) first, and what each garment takes of its fabric.
pub fn techpack(
    project: &Project,
    looks: &Looks,
    labels: &BTreeMap<String, String>,
    paper: TechPackPaper,
    images: Vec<Image>,
) -> Result<(Vec<u8>, Value), CommandError> {
    if project.panels().is_empty() {
        return Err(CommandError::invalid("panels", Invalid::Empty));
    }
    let w = Writer {
        project,
        looks,
        labels,
    };
    let consumption: Vec<Consumption> = w
        .cloths()
        .into_iter()
        .filter(|at| project.panels().values().any(|p| p.garment == at.garment))
        .map(|at| w.consumption(at, None))
        .collect();
    let mut sections = Vec::new();
    if !images.is_empty() {
        sections.push(Section {
            title: w.t("views"),
            blocks: vec![Block::Images(images)],
        });
    }
    sections.push(w.colourways());
    sections.push(w.materials(&consumption));
    sections.push(w.measurements());
    sections.push(w.pattern());
    sections.push(w.sewing());
    let tp = TechPack {
        title: project.name().to_owned(),
        subtitle: w.subtitle(),
        sections,
        page: match paper {
            TechPackPaper::A4 => PageSize::A4,
            TechPackPaper::Letter => PageSize::Letter,
        },
    };
    let fabric: Vec<Value> = consumption
        .iter()
        .map(|c| {
            json!({
                "garment": c.cloth.garment,
                "cloth": c.cloth.cloth,
                "yardage_m": c.yardage_m,
                "cost": c.cost,
            })
        })
        .collect();
    Ok((techpack_pdf(&tp), json!({ "fabric": fabric })))
}

impl ExportTechPack {
    /// The text of label `key` in this request.
    pub fn label<'a>(&'a self, key: &'a str) -> &'a str {
        label(&self.labels, key)
    }

    /// Write the tech pack with `views` (renders the caller made) before
    /// the pictures of `images`.
    pub fn write(&self, ws: &Workspace, views: Vec<Image>) -> Result<Value, WorkspaceError> {
        let mut pictures = views;
        for im in &self.images {
            let bytes = ws.read(&im.path)?;
            let caption = im.caption.clone().unwrap_or_default();
            pictures.push(Image::from_png(&bytes, caption)?);
        }
        let count = pictures.len();
        let project = ws.session().project();
        let looks = Looks::read(project, Some(ws.dir()));
        let (bytes, mut out) = techpack(project, &looks, &self.labels, self.paper, pictures)?;
        let path = self
            .path
            .clone()
            .unwrap_or_else(|| format!("exports/{}-techpack.pdf", export_stem(ws)));
        let written = ws.export(&path, &bytes)?;
        out["path"] = json!(written);
        out["images"] = json!(count);
        Ok(out)
    }
}

impl ActionSpec for ExportTechPack {
    const READS_ONLY: bool = true;

    fn run(&self, ws: &mut Workspace) -> Result<Value, WorkspaceError> {
        self.write(ws, Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_fall_back_to_english() {
        let mut labels = BTreeMap::new();
        labels.insert("views".to_owned(), "Vues".to_owned());
        assert_eq!(label(&labels, "views"), "Vues");
        assert_eq!(label(&labels, "front"), "Front");
        let keys: Vec<&str> = LABELS.iter().map(|(k, _)| *k).collect();
        let mut unique = keys.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(keys.len(), unique.len());
    }

    #[test]
    fn a_straps_strip_is_cut_to_be_turned() {
        #![allow(clippy::unwrap_used)]
        let mut s = crate::Session::new(Project::new("t"));
        let mut run = |v: Value| s.run_step(&crate::Step::from_value(v).unwrap()).unwrap();
        let mut tops = Vec::new();
        for x in [0, 500] {
            let r = run(json!({"type": "panel.create_rect", "origin": [x, 0],
                "width": 400, "height": 300}));
            tops.push(r["created"][7].clone());
        }
        run(
            json!({"type": "strap.add", "front": {"edge": tops[0], "at_mm": 100},
            "back": {"edge": tops[1], "at_mm": 300}, "width_mm": 12, "back_width_mm": 10,
            "length_mm": 380, "mirrored": false}),
        );
        let labels = BTreeMap::new();
        let w = Writer {
            project: s.project(),
            looks: &Looks::default(),
            labels: &labels,
        };
        assert_eq!(w.straps(), [["Strap", "380", "12 / 10", "36 / 32"]]);
    }

    #[test]
    fn elastics_are_in_the_bill_of_materials() {
        #![allow(clippy::unwrap_used)]
        let mut s = crate::Session::new(Project::new("t"));
        let mut run = |v: Value| s.run_step(&crate::Step::from_value(v).unwrap()).unwrap();
        let r = run(
            json!({"type": "panel.create_rect", "origin": [0, 0], "width": 400, "height": 300}),
        );
        let bottom = r["created"][5].clone();
        let top = r["created"][7].clone();
        run(json!({"type": "elastic.add", "side": {"edge": bottom}, "relaxed_mm": 241}));
        run(json!({"type": "elastic.add", "side": {"edge": top}, "ratio": 0.5}));
        let labels = BTreeMap::new();
        let w = Writer {
            project: s.project(),
            looks: &Looks::default(),
            labels: &labels,
        };
        // Both 10 mm wide: 24.1 cm rounded up to 25, and 20.
        let rows = w.elastics();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0][1], "Elastic");
        assert_eq!(rows[0][2], "10 mm");
        assert_eq!(rows[0][3], "45 cm");
        assert!(w.elastics_by_size(&[]).is_empty());
        // Both listed to sew, each its own row.
        assert_eq!(w.details().len(), 2);
    }

    #[test]
    fn images_on_the_pieces_are_listed_with_their_place() {
        #![allow(clippy::unwrap_used)]
        let mut s = crate::Session::new(Project::new("t"));
        let mut run = |v: Value| s.run_step(&crate::Step::from_value(v).unwrap()).unwrap();
        let r = run(
            json!({"type": "panel.create_rect", "name": "Front", "origin": [50, 20], "width": 400, "height": 300}),
        );
        run(
            json!({"type": "image.add", "panel": r["created"][0], "file": "textures/logo.png",
            "at": [150, 240], "width_mm": 80, "height_mm": 45, "angle_deg": 10}),
        );
        let labels = BTreeMap::new();
        let w = Writer {
            project: s.project(),
            looks: &Looks::default(),
            labels: &labels,
        };
        let blocks = w.details();
        let Some(Block::Table { rows, .. }) = blocks.last() else {
            panic!("no table");
        };
        let row = ["Front", "logo.png", "8.0 × 4.5", "10.0", "8.0", "10"];
        assert_eq!(rows[..], [row.map(str::to_owned).to_vec()]);
    }
}
