//! The avatar as the views draw it (spec 51): the dress form, or skin.
//!
//! The built-in body in a skin tone wears its skin image (see
//! [`r3d_avatar::look`]) and has eyes; an imported body is the tone,
//! plain.

use std::sync::Arc;

use glam::Vec3;
use r3d_avatar::look::{Keyed, eye_image, skin_image};
use r3d_avatar::model::BodyModel;
use r3d_avatar::pack::Look;
use r3d_core::{Skin, Texture};

use crate::mesh::Mesh;
use crate::photo::Surface;
use crate::theme::Theme;
use crate::view3d::Material;

/// How the project's avatar looks: its skin, and whether it is a man's
/// (an adult's, mostly masculine).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Appearance {
    pub skin: Skin,
    pub masculine: bool,
}

impl Appearance {
    pub fn of(project: &r3d_core::Project) -> Self {
        project.avatar().map_or_else(Self::default, |a| Self {
            skin: a.skin,
            masculine: a.body.age_years.is_none() && a.body.masculinity >= 0.5,
        })
    }
}

/// What a part of the avatar is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The dress form, or an imported body in a tone.
    Plain(Skin),
    /// The built-in body's skin.
    Skin,
    Eye,
}

/// A part of the avatar to draw: its mesh, and the image on it (a key
/// that changes with its pixels, and the pixels).
#[derive(Debug, Clone)]
pub struct Part {
    pub kind: Kind,
    pub mesh: Mesh,
    pub image: Option<(u64, Arc<Texture>)>,
}

impl Part {
    /// Its look in the 3D view.
    pub fn material(&self, theme: &Theme) -> Material {
        match self.kind {
            Kind::Plain(skin) => Material::avatar(theme, skin),
            // The image carries the colour.
            Kind::Skin => Material {
                base: [1.0; 4],
                sheen: [1.0; 4],
                sheen_amount: 0.15,
                roughness: 0.6,
                specular: 0.15,
            },
            Kind::Eye => Material {
                base: [1.0; 4],
                sheen: [1.0; 4],
                sheen_amount: 0.0,
                roughness: 0.15,
                specular: 1.0,
            },
        }
    }

    /// Its look in photos.
    pub fn surface(&self) -> Surface {
        match self.kind {
            Kind::Plain(skin) => Surface::avatar(skin),
            Kind::Skin => Surface {
                roughness: 0.55,
                specular: 0.35,
                ..Surface::plain([1.0; 4])
            },
            Kind::Eye => Surface {
                roughness: 0.1,
                specular: 1.0,
                ..Surface::plain([1.0; 4])
            },
        }
    }
}

/// The avatar's parts: `body` (with normals) as it stands, looking as
/// `appearance` says.
pub fn parts(body: &Mesh, appearance: Appearance) -> Vec<Part> {
    let Appearance { skin, masculine } = appearance;
    let plain = || {
        vec![Part {
            kind: Kind::Plain(skin),
            mesh: body.clone(),
            image: None,
        }]
    };
    let Ok(model) = BodyModel::shared() else {
        return plain();
    };
    let builtin = body.indices.len() == model.triangles().len() * 3
        && body
            .indices
            .iter()
            .zip(model.triangles().iter().flatten())
            .all(|(a, b)| a == b);
    let (Some(image), true) = (skin_image(skin, masculine), builtin) else {
        return plain();
    };
    let look = model.look();
    let mut out = vec![textured(body, look, image)];
    if let Some(eye) = eye_image() {
        out.extend(eyes(body, look, eye));
    }
    out
}

/// The body on the look's vertices, with their texture coordinates.
fn textured(body: &Mesh, look: &Look, image: Keyed) -> Part {
    let at = |v: &u32, of: &[Vec3]| of.get(*v as usize).copied().unwrap_or_default();
    let mesh = Mesh {
        positions: look
            .vertices
            .iter()
            .map(|v| at(v, &body.positions))
            .collect(),
        normals: look.vertices.iter().map(|v| at(v, &body.normals)).collect(),
        indices: look.triangles.iter().flatten().copied().collect(),
        uvs: look.uvs.clone(),
        ..Default::default()
    };
    Part {
        kind: Kind::Skin,
        mesh,
        image: Some(image),
    }
}

fn eyes(body: &Mesh, look: &Look, image: Keyed) -> Vec<Part> {
    look.eyes
        .iter()
        .filter_map(|eye| {
            let positions = eye.place(&body.positions)?;
            let mut mesh = Mesh {
                positions,
                indices: eye.triangles.iter().flatten().copied().collect(),
                uvs: eye.uvs.clone(),
                ..Default::default()
            };
            // Smooth across the image's seams: the eyeball is round.
            let centre =
                mesh.positions.iter().copied().sum::<Vec3>() / mesh.positions.len().max(1) as f32;
            mesh.normals = mesh
                .positions
                .iter()
                .map(|p| (*p - centre).normalize_or_zero())
                .collect();
            Some(Part {
                kind: Kind::Eye,
                mesh,
                image: Some(image.clone()),
            })
        })
        .collect()
}
