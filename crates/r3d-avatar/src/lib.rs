//! Parametric body model: an avatar built from body measurements.
//!
//! The geometry (a base body mesh and morph targets) comes from MakeHuman's
//! assets, released under CC0 (see `assets/avatars/README.md`). Only the
//! data is used: the model, the measurement method and the fitting below
//! are our own (clean-room; MakeHuman's code is AGPL and is not used).
//!
//! - [`pack`]: the compact binary body pack (`assets/avatars/*.r3dbody`).
//! - [`model`]: shape parameters → vertex positions.
//! - [`measure`]: stature and girths, measured like a tailor would.
//! - [`files`]: the files above, built in or given by a web page.
//! - [`fit`]: the shape that matches given measurements.
//! - [`tape`]: every measurement of a body (neck, shoulders, arms,
//!   legs…).
//! - [`presets`]: built-in sizes and the user's own presets.
//! - [`skeleton`]: the body's bones, poses and skinning.
//! - [`motion`]: walking, turning, raising the arms, captured motions.
//! - [`bvh`], [`captured`]: motions captured on real people, from BVH
//!   files, played by our skeleton.
//! - [`rig`]: our skeleton on an imported body.
//! - [`motion_library`]: the user's captured motions, shared by every
//!   project.
//! - [`look`], [`underwear`]: how the body looks: skin, face, hair,
//!   underwear.
//! - [`shoes`]: shoes, drawn and as the cloth meets them.

pub mod bvh;
pub mod captured;
pub mod files;
pub mod fit;
mod gait;
mod hat;
mod legs;
pub mod look;
pub mod measure;
pub mod model;
pub mod motion;
pub mod motion_library;
pub mod pack;
pub mod presets;
pub mod rig;
pub mod shoes;
pub mod skeleton;
pub mod tape;
pub mod torso;
pub mod underwear;
