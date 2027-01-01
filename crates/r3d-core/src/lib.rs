//! Document model for Rustle3D.
//!
//! Projects, garments, panels, points and edges, with stable typed IDs and
//! versioned JSON serialization (schema version + migrations). No GUI, no
//! GPU, no simulation.
//!
//! The document can only be modified through an [`edit::Transaction`], which
//! records every entity change so that undo/redo is generic and cannot drift
//! from what a command actually did. See `docs/architecture.md` §3–4.

pub mod binding;
pub mod body;
pub mod bone;
pub mod cloth;
pub mod constraints;
pub mod detail;
pub mod edit;
pub mod face;
pub mod file;
pub mod formula;
pub mod grading;
pub mod hair;
pub mod hoop;
pub mod id;
pub mod imported;
pub mod integrity;
pub mod lace;
pub mod measure;
pub mod measured;
pub mod message;
pub mod model;
pub mod object;
pub mod photo;
pub mod placed;
pub mod print;
pub mod print_match;
pub mod project_dir;
pub mod relief;
pub mod remap;
pub mod seam;
pub mod shoes;
pub mod skin;
mod stretch;
pub mod trim;
pub mod underwear;

pub use binding::{Binding, BindingFold};
pub use body::{Measure, MeasureGroup, MeasureValue, Measures};
pub use bone::{Bone, BoneMaterial};
pub use cloth::{Cloth, ClothRef, Contrast, Motif};
pub use detail::{
    Detail, Elastic, Interfacing, InterfacingArea, InterfacingFabric, InterfacingWeight,
    QuiltPattern, Quilting, Thread, Topstitch,
};
pub use edit::{ChangeSet, Transaction};
pub use face::Face;
pub use hair::{Hair, HairColour, HairGroup, Hairstyle};
pub use hoop::{Hoop, HoopMaterial};
pub use id::DetailId;
pub use id::{
    AnyId, ButtonId, ClothId, ConstraintId, EdgeId, GarmentId, GuideId, InternalLineId, NotchId,
    PanelId, PinId, PointId, SeamId, ZipperId,
};
pub use imported::{AvatarMesh, BodyPoint, UpAxis};
pub use lace::{Lace, LaceMotif, LaceSource};
pub use measured::{
    Cantilever, FabricFit, FabricMeasurements, Load, MeasuredFabric, StripTest, Weighed,
};
pub use message::{Localizable, Message};
pub use model::{
    Along, Around, Avatar, Bodice, Body, Constraint, DisplayUnit, Edge, EdgeCurve, EdgeEnd, Fabric,
    FabricDetails, FabricFamily, FabricLook, FacingEdge, FacingLink, FacingPart, Garment, Grading,
    Guide, Hoops, InternalLine, Lapel, MAX_TIER, MirrorLink, NeckShape, Neckline, Notch,
    PIN_RADIUS_MM, Panel, PathSegment, PatternSource, Pin, Placement, Point, Project, Seam,
    SeamSide, Shaping, Size, SourcePiece, Symmetry, TemplateRef,
};
pub use object::ObjectSetup;
pub use photo::{PhotoCamera, PhotoLight, PhotoSetup};
pub use placed::PlacedImage;
pub use print::{BuiltinPrint, Print, PrintPlacement, PrintSource, Texture, UvFrame};
pub use print_match::{Followed, PrintMatch};
pub use relief::{Relief, ReliefImages, ReliefSource, Weave};
pub use remap::Remap;
pub use shoes::{ShoeColour, ShoeStyle, Shoes};
pub use skin::Skin;
pub use trim::{Button, Buttonhole, Zipper};
pub use underwear::{Underwear, UnderwearBottom, UnderwearColour, UnderwearTop};
