//! Import/export through open formats only.
//!
//! M2: patterns as SVG and PDF at 1:1 scale (PDF tiled on A4/Letter or one
//! large page). Both render the same format-independent [`drawing::Drawing`],
//! so they always agree. M9: draped garments as glTF (GLB), OBJ,
//! STL and USD (M68), from the same format-independent [`scene3d::Scene3d`]. M13: patterns as DXF-AAMA
//! ([`dxf`], both ways, M80: with the sizes' rule table, [`rul`]), and pattern import from DXF, SVG and PDF
//! ([`import`]). M30: the marker, pieces laid out on the fabric
//! ([`marker`]) and the tech pack ([`techpack`]). M31: a body read from
//! OBJ or glTF ([`model`]). M15: the game-ready GLB with skeleton,
//! animations and maps ([`game`]). M49: the picture of a pattern's
//! pieces in a pattern file, drawn on the processor ([`preview`]). M104: videos as MP4
//! (`video`, native only: its encoder is C++). This crate does no file I/O: it takes
//! and returns bytes, and the caller decides where they come from and go.

pub mod drawing;
pub mod dxf;
pub mod game;
pub mod gltf;
pub mod hdr;
pub mod import;
pub mod marker;
pub mod model;
pub mod obj;
pub mod pdf;
pub mod preview;
pub mod rul;
pub mod scene3d;
pub mod stl;
pub mod svg;
pub mod techpack;
pub mod texture;
pub mod usd;
#[cfg(not(target_arch = "wasm32"))]
pub mod video;

pub use drawing::{Drawing, arranged_drawing, graded_drawing, pattern_drawing, pieces_drawing};
