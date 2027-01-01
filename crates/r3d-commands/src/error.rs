//! Command errors: structured (code + args) for translation, with an
//! English `Display` fallback. See `docs/architecture.md` §7.7.

use r3d_core::integrity::MAX_REACH_MM;
use r3d_core::{AnyId, Localizable, Message, PanelId};
use r3d_geom::DVec2;

use crate::drape::BadPin;

/// Why an argument is invalid.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum Invalid {
    #[error("must be a finite number")]
    NotFinite,
    #[error("must be greater than zero")]
    NotPositive,
    #[error("needs at least {0} points")]
    TooFewPoints(usize),
    #[error("must form a simple outline (no crossing, overlapping or repeated edges)")]
    NotSimple,
    #[error("must not be empty")]
    Empty,
    #[error("must refer to two different points")]
    SamePoint,
    #[error("must not be negative")]
    Negative,
    #[error("must be a non-zero vector")]
    ZeroVector,
    #[error("must be strictly between 0 and the edge length ({0:.3} mm)")]
    OutsideEdge(f64),
    #[error("the edge is too short: {needed:.1} mm needed, {left:.1} mm left")]
    EdgeTooShort { needed: f64, left: f64 },
    #[error("the edge curves too tightly for a line this far from it")]
    OffsetTooFar,
    #[error("is no longer a flounce: its outline was changed, it is an ordinary piece now")]
    NotAFlounce,
    #[error("is not a linked mirror copy")]
    NotLinked,
    #[error("must be pieces of one garment")]
    OtherGarment,
    #[error("cannot go under or over itself")]
    OwnLayer,
    #[error("would lie too many pieces away from the main cloth")]
    TooManyLayers,
    #[error("would lie on the layer of another piece sewn to the same edge")]
    SharedLayer,
    #[error("cannot lie between a button and its buttonhole, on pieces buttoned both ways")]
    BetweenButtons,
    #[error("must be on the same panel")]
    OtherPanel,
    #[error("must be between {0} and {1}")]
    Range(f64, f64),
    #[error("has an invalid format")]
    Format,
    #[error("would turn a panel inside out")]
    Inverted,
    #[error("must be an end point of the seam")]
    NotSeamEnd,
    #[error("must be one of the seam's two edges")]
    NotSeamSide,
    #[error("must cross the panel's outline exactly twice, both ends outside the panel")]
    NotAcross,
    #[error("has a linked mirror copy: unlink it first")]
    Mirrored,
    #[error("is the project's only garment")]
    LastGarment,
    #[error("needs a size range: set one first (grading.set_sizes or grading.use_chart)")]
    NoSizes,
    #[error("is not a size of the range")]
    UnknownSize,
    #[error("cannot be added: the project has a size range already")]
    HasSizes,
    #[error("cannot be chosen: a rule table holds every size")]
    EverySize,
    #[error("needs at least two sizes")]
    TooFewSizes,
    #[error("must not repeat a name")]
    DuplicateName,
    #[error("gives a size a body outside the accepted measurements")]
    BodyOutOfRange,
    #[error("must be zero in the base size")]
    BaseOffset,
    #[error("needs either `step` or `offsets`")]
    StepOrOffsets,
    #[error("is symmetric: make its halves independent first (panel.unlink)")]
    Symmetric,
    #[error("cannot be given with a `count` over 1: the slashes are shared evenly")]
    WithCount,
    #[error("must be another edge than the one that opens")]
    SameEdge,
    #[error("must be a straight edge")]
    NotStraight,
    #[error("is not a dimension (distance, length or angle)")]
    NotDimension,
    #[error("is already constrained this way")]
    Duplicate,
    #[error("must name points and edges of the same piece's outline")]
    NotJoined,
    #[error("is graded by its template or its pattern already")]
    GradedByTemplate,
    #[error("is graded already: pass \"replace\": true to grade it again")]
    AlreadyGraded,
    #[error("has no piece placed around the body")]
    NothingPlaced,
    #[error("is graded by formulas: change them, or the sizes")]
    GradedByFormula,
    #[error("works on seams between two whole edges")]
    NotWholeEdges,
    #[error("overlaps a stretch already sewn")]
    Overlaps,
    #[error("would leave several pieces, or nothing")]
    Apart,
    #[error("cannot be chosen so on this template (template.list gives each one's necklines)")]
    NoNeckline,
    #[error("can only be given to a bustier")]
    NoBodice,
    #[error("can only be given to a straight_skirt or an a_line_skirt")]
    NoTiers,
    #[error(
        "leaves the tiers too short: the top reaches 5 cm under the hips, give fewer tiers or a longer skirt"
    )]
    TiersTooShort,
    #[error(
        "is no longer a strap: a four-sided piece sewn at its two short ends, and nowhere else"
    )]
    NotAStrap,
    #[error("must be on two different pieces of one garment")]
    OnePiece,
    #[error("has no mirror image to make a pair with: give `mirrored: false`")]
    NoPair,
    #[error(
        "cannot be measured over the body from these points (no body, or across the neck): give it"
    )]
    NoTape,
    #[error("has holes: fill them first (panel.remove_hole)")]
    HasHoles,
    #[error("the piece's dimensions or constraints would no longer hold: remove them first")]
    Constrained,
    #[error("does not hold as drawn")]
    NotAsDrawn,
    #[error("must be inside the piece")]
    OutsidePiece,
    #[error("must start at 1 and decrease, each above 0, at most five levels")]
    Lods,
    #[error("must be 0 or a power of two from 256 to 4096")]
    TextureSize,
    #[error("cannot be given with `motion`")]
    WithMotion,
    #[error("or `path` must be given, and not both")]
    BodyOrFile,
    #[error("needs a body: set the avatar first (avatar.set)")]
    NoBody,
    #[error("is not in the drape: place the piece, and leave its garment in the drape")]
    NotInDrape,
    #[error(
        "cannot be set: the project makes an object, which has no body (object.clear makes it a garment)"
    )]
    Object,
    #[error("is missing a measurement our bodies need (height, bust_circ, waist_circ, hip_circ)")]
    MissingMeasurement,
    #[error("already has an elastic there")]
    HasElastic,
    #[error("already has a bone there, on this piece or on the one sewn to it")]
    HasBone,
    #[error("is shorter than what the bone leaves free at both ends")]
    TooShortForBone,
    #[error(
        "must go around the garment and come back to where they start: an outline edge or an internal line on each piece, each ending at the points where the next one, sewn to it, starts"
    )]
    NotARing,
    #[error("already has a bone or a hoop there")]
    HasHoop,
    #[error("has no hoops: only a hoop skirt does")]
    NoHoops,
    #[error("already has a bias binding there: remove it first (binding.remove)")]
    HasBinding,
    #[error(
        "must be edges that follow each other around the garment, each ending where the next starts"
    )]
    NotAContour,
    #[error("is another kind of detail")]
    OtherKind,
    #[error("closes on itself: a zipper needs a bottom and a top")]
    Closes,
    #[error("goes over the same stretch twice")]
    Twice,
    #[error(
        "must be zippers end to end: one's bottom stop at the other's top on both sides, the pieces sewn together there"
    )]
    NotEndToEnd,
    #[error("must be a closed line (its ends together) on the piece")]
    NotClosed,
    #[error("must stretch under at least one load")]
    NotStretched,
    #[error("gives {0:.3}, outside what a fabric can be ({1}–{2})")]
    Fitted(f64, f64, f64),
    #[error("stretches less than the warp and the weft allow: check the bias strip's readings")]
    BiasTooStiff,
    #[error("hangs as if limp on the drape's mesh: push the strip less far over the edge")]
    TooLimp,
    #[error("does not go around the body there")]
    NotAround,
    #[error("has no upright seam to take it: cut the piece (panel.cut), or name a seam")]
    NoUprightSeam,
    #[error("must be seams that go up between two pieces of the garment placed around the body")]
    NotUpright,
    #[error("cannot name the level that changes")]
    KeptLevel,
    #[error("is wider than the piece has room for along these edges")]
    TooNarrow,
    #[error("has a facing along these edges already")]
    HasFacing,
    #[error("is not a facing linked to a piece")]
    NotAFacing,
    #[error("folds nothing back: the roll line must cross the piece from edge to edge")]
    NoFlap,
    #[error("has a facing narrower than the lapel")]
    LapelPartlyFaced,
    #[error("has a closed button on its lapel: it folds back above the buttons only")]
    LapelButtoned,
    #[error("has no lapel")]
    NoLapel,
    #[error("has no print")]
    NoPrint,
    #[error("is not made of lace")]
    NotLace,
    #[error("is made of lace: it shows its motif, not a print")]
    IsLace,
    #[error("is cut in another cloth")]
    OtherCloth,
    #[error("does not join the two pieces: they are neither sewn nor buttoned together there")]
    NotBeside,
    #[error("follows this piece's print already")]
    PrintLoop,
}

impl Invalid {
    pub fn code(&self) -> &'static str {
        match self {
            Invalid::NotFinite => "invalid.not_finite",
            Invalid::NotPositive => "invalid.not_positive",
            Invalid::TooFewPoints(_) => "invalid.too_few_points",
            Invalid::NotSimple => "invalid.not_simple",
            Invalid::Empty => "invalid.empty",
            Invalid::SamePoint => "invalid.same_point",
            Invalid::Negative => "invalid.negative",
            Invalid::ZeroVector => "invalid.zero_vector",
            Invalid::OutsideEdge(_) => "invalid.outside_edge",
            Invalid::EdgeTooShort { .. } => "invalid.edge_too_short",
            Invalid::OtherGarment => "invalid.other_garment",
            Invalid::OwnLayer => "invalid.own_layer",
            Invalid::TooManyLayers => "invalid.too_many_layers",
            Invalid::SharedLayer => "invalid.shared_layer",
            Invalid::BetweenButtons => "invalid.between_buttons",
            Invalid::OffsetTooFar => "invalid.offset_too_far",
            Invalid::NotAFlounce => "invalid.not_a_flounce",
            Invalid::NotLinked => "invalid.not_linked",
            Invalid::OtherPanel => "invalid.other_panel",
            Invalid::Range(..) => "invalid.range",
            Invalid::Format => "invalid.format",
            Invalid::Inverted => "invalid.inverted",
            Invalid::NotSeamEnd => "invalid.not_seam_end",
            Invalid::NotSeamSide => "invalid.not_seam_side",
            Invalid::NotAcross => "invalid.not_across",
            Invalid::Mirrored => "invalid.mirrored",
            Invalid::LastGarment => "invalid.last_garment",
            Invalid::NoSizes => "invalid.no_sizes",
            Invalid::UnknownSize => "invalid.unknown_size",
            Invalid::HasSizes => "invalid.has_sizes",
            Invalid::EverySize => "invalid.every_size",
            Invalid::TooFewSizes => "invalid.too_few_sizes",
            Invalid::DuplicateName => "invalid.duplicate_name",
            Invalid::BodyOutOfRange => "invalid.body_out_of_range",
            Invalid::BaseOffset => "invalid.base_offset",
            Invalid::StepOrOffsets => "invalid.step_or_offsets",
            Invalid::Symmetric => "invalid.symmetric",
            Invalid::WithCount => "invalid.with_count",
            Invalid::SameEdge => "invalid.same_edge",
            Invalid::NotStraight => "invalid.not_straight",
            Invalid::NotDimension => "invalid.not_dimension",
            Invalid::Duplicate => "invalid.duplicate",
            Invalid::NotJoined => "invalid.not_joined",
            Invalid::GradedByTemplate => "invalid.graded_by_template",
            Invalid::AlreadyGraded => "invalid.already_graded",
            Invalid::NothingPlaced => "invalid.nothing_placed",
            Invalid::GradedByFormula => "invalid.graded_by_formula",
            Invalid::NotWholeEdges => "invalid.not_whole_edges",
            Invalid::Overlaps => "invalid.overlaps",
            Invalid::Apart => "invalid.apart",
            Invalid::NoNeckline => "invalid.no_neckline",
            Invalid::NoBodice => "invalid.no_bodice",
            Invalid::NoTiers => "invalid.no_tiers",
            Invalid::TiersTooShort => "invalid.tiers_too_short",
            Invalid::NotAStrap => "invalid.not_a_strap",
            Invalid::OnePiece => "invalid.one_piece",
            Invalid::NoPair => "invalid.no_pair",
            Invalid::NoTape => "invalid.no_tape",
            Invalid::HasHoles => "invalid.has_holes",
            Invalid::Constrained => "invalid.constrained",
            Invalid::NotAsDrawn => "invalid.not_as_drawn",
            Invalid::OutsidePiece => "invalid.outside_piece",
            Invalid::Lods => "invalid.lods",
            Invalid::TextureSize => "invalid.texture_size",
            Invalid::WithMotion => "invalid.with_motion",
            Invalid::BodyOrFile => "invalid.body_or_file",
            Invalid::NoBody => "invalid.no_body",
            Invalid::NotInDrape => "invalid.not_in_drape",
            Invalid::Object => "invalid.object",
            Invalid::MissingMeasurement => "invalid.missing_measurement",
            Invalid::HasElastic => "invalid.has_elastic",
            Invalid::HasBone => "invalid.has_bone",
            Invalid::TooShortForBone => "invalid.too_short_for_bone",
            Invalid::NotARing => "invalid.not_a_ring",
            Invalid::HasHoop => "invalid.has_hoop",
            Invalid::NoHoops => "invalid.no_hoops",
            Invalid::HasBinding => "invalid.has_binding",
            Invalid::NotAContour => "invalid.not_a_contour",
            Invalid::OtherKind => "invalid.other_kind",
            Invalid::Closes => "invalid.closes",
            Invalid::Twice => "invalid.twice",
            Invalid::NotEndToEnd => "invalid.not_end_to_end",
            Invalid::NotClosed => "invalid.not_closed",
            Invalid::NotStretched => "invalid.not_stretched",
            Invalid::Fitted(..) => "invalid.fitted",
            Invalid::BiasTooStiff => "invalid.bias_too_stiff",
            Invalid::TooLimp => "invalid.too_limp",
            Invalid::NotAround => "invalid.not_around",
            Invalid::NoUprightSeam => "invalid.no_upright_seam",
            Invalid::NotUpright => "invalid.not_upright",
            Invalid::KeptLevel => "invalid.kept_level",
            Invalid::TooNarrow => "invalid.too_narrow",
            Invalid::HasFacing => "invalid.has_facing",
            Invalid::NotAFacing => "invalid.not_a_facing",
            Invalid::NoFlap => "invalid.no_flap",
            Invalid::LapelPartlyFaced => "invalid.lapel_partly_faced",
            Invalid::LapelButtoned => "invalid.lapel_buttoned",
            Invalid::NoLapel => "invalid.no_lapel",
            Invalid::NoPrint => "invalid.no_print",
            Invalid::NotLace => "invalid.not_lace",
            Invalid::IsLace => "invalid.is_lace",
            Invalid::OtherCloth => "invalid.other_cloth",
            Invalid::NotBeside => "invalid.not_beside",
            Invalid::PrintLoop => "invalid.print_loop",
        }
    }
}

/// Error from executing a step.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum CommandError {
    #[error("{id} does not exist")]
    NotFound { id: AnyId },
    #[error("`{field}` {reason}")]
    Invalid {
        field: &'static str,
        reason: Invalid,
    },
    #[error("`{command}` is destructive: pass \"confirm\": true to run it")]
    ConfirmationRequired { command: &'static str },
    #[error("{panel} is a linked mirror copy: edit its source, or unlink it first")]
    LinkedMirror { panel: AnyId },
    #[error(
        "{panel} is a facing linked to the piece it was made from: edit that piece, or unlink it first (facing.unlink)"
    )]
    LinkedFacing { panel: AnyId },
    #[error(
        "{id} follows other geometry (a linked mirror copy or the reflected half of a symmetric piece): edit what it follows"
    )]
    Derived { id: AnyId },
    #[error("{} ({})", .error, .of)]
    Formula {
        /// The constraint or the variable whose formula it is.
        of: String,
        error: r3d_core::formula::FormulaError,
    },
    #[error("the constraints cannot all hold ({}): nothing was changed", list(.constraints))]
    Unsolvable { constraints: Vec<AnyId> },
    #[error("held by {}: change its value, or remove it first", list(.constraints))]
    HeldByConstraints { constraints: Vec<AnyId> },
    #[error("{edge} is sewn ({seam}): remove the seam first")]
    Sewn { edge: AnyId, seam: AnyId },
    #[error(
        "{edge} is already sewn ({seam}): remove that seam, or put this piece under or over the ones there"
    )]
    AlreadySewn { edge: AnyId, seam: AnyId },
    #[error(
        "{edge} is sewn ({seam}) along another stretch than the one given: a piece goes under or over the ones there along the whole of their stretch (seam.list gives it)"
    )]
    SewnAlongAnother { edge: AnyId, seam: AnyId },
    #[error(
        "{to} does not start where {from} ends: sew their pieces together first, or leave one out"
    )]
    NotFollowing { from: AnyId, to: AnyId },
    #[error("nothing to undo")]
    NothingToUndo,
    #[error("nothing to redo")]
    NothingToRedo,
    #[error("unknown step type `{name}`")]
    UnknownType { name: String },
    #[error("malformed `{name}`: {detail}")]
    Malformed { name: String, detail: String },
    #[error("step {index} failed: {source}")]
    AtStep {
        index: usize,
        source: Box<CommandError>,
    },
    #[error("`{name}` writes files and needs a project folder")]
    NeedsProject { name: &'static str },
    #[error("bad reference `{reference}`: {reason}")]
    BadReference {
        reference: String,
        reason: &'static str,
    },
    #[error("{panel} is wider than the fabric ({width_mm} mm) in every direction it may lie")]
    MarkerTooNarrow { panel: AnyId, width_mm: f64 },
    #[error(
        "{line} leaves its piece or crosses its outline: move it back inside, or remove it (internal_line.remove)"
    )]
    LineOutside { line: AnyId },
    #[error("nothing to simulate: place at least one panel around the body (panel.place)")]
    NothingToSimulate,
    /// Pins the drape cannot start with (docs/specs/74-blow-up-stops.md).
    #[error(
        "the drape cannot start, its pins cannot be right: {}; remove them (pin.remove) or pin the cloth nearer to where it is",
        each(pins, "; ")
    )]
    BadPins { pins: Vec<BadPin> },
    #[error(
        "the drape blew up after {time_s:.2} s and was stopped: {name} ({panel}) gave way at ({:.0}, {:.0}) mm; check its pins, its seams and its size",
        at.x, at.y
    )]
    BlewUp {
        panel: PanelId,
        name: String,
        /// On the pattern (mm).
        at: DVec2,
        time_s: f64,
    },
    #[error("{id} would be too large or too far away (at most {} m)", MAX_REACH_MM / 1000.0)]
    TooLarge { id: AnyId },
    #[error("the pieces placed are too large to simulate: make them smaller, or take some off")]
    TooMuchCloth,
    #[error("the pattern would print on more than {limit} pages: make it smaller")]
    TooManyPages { limit: usize },
    #[error("stopped before the end: nothing was changed")]
    Cancelled,
    #[error("the avatar has no imported body")]
    NoImportedBody,
    #[error(
        "the body file {file} is missing from the project folder or was changed since it was imported: import it again"
    )]
    BodyUnavailable { file: String },

    #[error(transparent)]
    Motion(#[from] r3d_avatar::captured::MotionError),
    #[error("the project has no avatar to skin the garment to: export without skinning")]
    NoSkeleton,
    #[error("the project has no avatar that can move: export the garment still")]
    NoBodyToMove,
    #[error(transparent)]
    Pattern(#[from] r3d_io::import::val::ValError),
    #[error("{garment} was not imported from a parametric pattern")]
    NoSource { garment: AnyId },
    /// A saved pattern (a project document) that cannot be read: the
    /// file error's message.
    #[error("{}", .0.text)]
    File(Message),
    #[error("internal error: {detail}")]
    Internal { detail: String },
}

impl From<r3d_io::pdf::TooManyPages> for CommandError {
    fn from(_: r3d_io::pdf::TooManyPages) -> Self {
        CommandError::TooManyPages {
            limit: r3d_io::pdf::MAX_PAGES,
        }
    }
}

impl From<r3d_core::file::FileError> for CommandError {
    fn from(e: r3d_core::file::FileError) -> Self {
        CommandError::File(e.message())
    }
}

impl CommandError {
    /// A broken invariant (a bug, not the user's input).
    pub fn internal(detail: impl Into<String>) -> Self {
        Self::Internal {
            detail: detail.into(),
        }
    }

    pub fn invalid(field: &'static str, reason: Invalid) -> Self {
        CommandError::Invalid { field, reason }
    }

    pub fn not_found(id: impl Into<AnyId>) -> Self {
        CommandError::NotFound { id: id.into() }
    }

    pub(crate) fn at(self, index: usize) -> Self {
        CommandError::AtStep {
            index,
            source: Box::new(self),
        }
    }
}

impl Localizable for CommandError {
    fn message(&self) -> Message {
        let text = self.to_string();
        match self {
            Self::NotFound { id } => Message::new("not_found", text).arg("id", id),
            Self::Invalid { field, reason } => {
                let m = Message::new(reason.code(), text).arg("field", field);
                match reason {
                    Invalid::TooFewPoints(n) => m.arg("min", n),
                    Invalid::OutsideEdge(len) => m.arg("length_mm", format!("{len:.3}")),
                    Invalid::EdgeTooShort { needed, left } => m
                        .arg("needed_mm", format!("{needed:.3}"))
                        .arg("left_mm", format!("{left:.3}")),
                    Invalid::Range(min, max) => m.arg("min", min).arg("max", max),
                    Invalid::Fitted(got, min, max) => m
                        .arg("value", format!("{got:.3}"))
                        .arg("min", min)
                        .arg("max", max),
                    _ => m,
                }
            }
            Self::ConfirmationRequired { command } => {
                Message::new("confirmation_required", text).arg("command", command)
            }
            Self::LinkedMirror { panel } => Message::new("linked_mirror", text).arg("panel", panel),
            Self::LinkedFacing { panel } => Message::new("linked_facing", text).arg("panel", panel),
            Self::Derived { id } => Message::new("derived", text).arg("id", id),
            Self::Formula { of, error } => {
                let mut m = error.message();
                m.args.insert("of", of.clone());
                m.text = text;
                m
            }
            Self::Unsolvable { constraints } => {
                Message::new("constraints_unsolvable", text).arg("constraints", list(constraints))
            }
            Self::HeldByConstraints { constraints } => {
                Message::new("held_by_constraints", text).arg("constraints", list(constraints))
            }
            Self::Sewn { edge, seam } => Message::new("sewn", text)
                .arg("edge", edge)
                .arg("seam", seam),
            Self::AlreadySewn { edge, seam } => Message::new("already_sewn", text)
                .arg("edge", edge)
                .arg("seam", seam),
            Self::SewnAlongAnother { edge, seam } => Message::new("sewn_along_another", text)
                .arg("edge", edge)
                .arg("seam", seam),
            Self::NotFollowing { from, to } => Message::new("not_following", text)
                .arg("from", from)
                .arg("to", to),
            Self::NothingToUndo => Message::new("nothing_to_undo", text),
            Self::NothingToRedo => Message::new("nothing_to_redo", text),
            Self::NothingToSimulate => Message::new("nothing_to_simulate", text),
            Self::BadPins { pins } => {
                let column =
                    |of: fn(&BadPin) -> String| pins.iter().map(of).collect::<Vec<_>>().join(", ");
                // The first one's fault; the text tells every one's.
                let code = pins.first().map_or("pin.far", |p| p.fault.code());
                Message::new(code, text)
                    .arg("pins", column(|p| p.pin.to_string()))
                    .arg("panels", column(|p| p.panel.to_string()))
                    .arg("names", column(|p| p.name.clone()))
                    .arg("faults", column(|p| p.fault.code().to_owned()))
                    .arg("distances_mm", column(|p| format!("{:.0}", p.fault.mm())))
            }
            Self::BlewUp {
                panel,
                name,
                at,
                time_s,
            } => Message::new("simulate.blew_up", text)
                .arg("panel", panel)
                .arg("name", name)
                .arg("at", format!("{:.0}, {:.0}", at.x, at.y))
                .arg("time_s", format!("{time_s:.2}")),
            Self::TooLarge { id } => Message::new("too_large", text).arg("id", id),
            Self::TooMuchCloth => Message::new("too_much_cloth", text),
            Self::TooManyPages { limit } => {
                Message::new("too_many_pages", text).arg("limit", limit)
            }
            Self::LineOutside { line } => Message::new("line_outside", text).arg("line", line),
            Self::MarkerTooNarrow { panel, width_mm } => Message::new("marker_too_narrow", text)
                .arg("panel", panel)
                .arg("width_mm", width_mm),
            Self::UnknownType { name } => Message::new("unknown_type", text).arg("name", name),
            Self::Malformed { name, detail } => Message::new("malformed", text)
                .arg("name", name)
                .arg("detail", detail),
            Self::AtStep { index, source } => {
                let mut m = source.message();
                m.args.insert("step", index.to_string());
                m.text = text;
                m
            }
            Self::NeedsProject { name } => Message::new("needs_project", text).arg("name", name),
            Self::BadReference { reference, reason } => Message::new("bad_reference", text)
                .arg("reference", reference)
                .arg("reason", reason),
            Self::Cancelled => Message::new("cancelled", text),
            Self::NoImportedBody => Message::new("avatar.no_mesh", text),
            Self::BodyUnavailable { file } => {
                Message::new("avatar.mesh_unavailable", text).arg("file", file)
            }

            Self::Motion(e) => e.message(),
            Self::NoSkeleton => Message::new("export.no_skeleton", text),
            Self::NoBodyToMove => Message::new("export.no_body_to_move", text),
            Self::Pattern(e) => e.message(),
            Self::File(m) => m.clone(),
            Self::NoSource { garment } => {
                Message::new("pattern.no_source", text).arg("garment", garment)
            }
            Self::Internal { detail } => Message::new("internal", text).arg("detail", detail),
        }
    }
}

/// IDs as a comma-separated list.
fn list(ids: &[AnyId]) -> String {
    each(ids, ", ")
}

fn each(items: &[impl ToString], between: &str) -> String {
    items
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(between)
}

/// Check that every number is finite.
pub(crate) fn finite(field: &'static str, values: &[f64]) -> Result<(), CommandError> {
    if values.iter().all(|v| v.is_finite()) {
        Ok(())
    } else {
        Err(CommandError::invalid(field, Invalid::NotFinite))
    }
}

/// Check a finite, non-negative number.
pub(crate) fn non_negative(field: &'static str, value: f64) -> Result<(), CommandError> {
    finite(field, &[value])?;
    if value >= 0.0 {
        Ok(())
    } else {
        Err(CommandError::invalid(field, Invalid::Negative))
    }
}

/// Check a strictly positive, finite number.
pub(crate) fn positive(field: &'static str, value: f64) -> Result<(), CommandError> {
    finite(field, &[value])?;
    if value > 0.0 {
        Ok(())
    } else {
        Err(CommandError::invalid(field, Invalid::NotPositive))
    }
}

/// Check a name that is not blank.
pub(crate) fn non_blank(field: &'static str, value: &str) -> Result<(), CommandError> {
    if value.trim().is_empty() {
        Err(CommandError::invalid(field, Invalid::Empty))
    } else {
        Ok(())
    }
}
