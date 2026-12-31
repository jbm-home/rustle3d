//! The avatar as the views draw it (specs 51 and 52): the dress form, or
//! skin, with its face, hair and shoes (see [`r3d_avatar::look`]).

use std::sync::Arc;

use glam::Vec3;
use r3d_core::Texture;

use crate::mesh::Mesh;
use crate::photo::Surface;
use crate::print::{Printed, ReliefMap};
use crate::theme::Theme;
use crate::view3d::{Draw, Material, Shading};

pub use r3d_avatar::look::{Appearance, Kind};

/// A part of the avatar to draw: its mesh, and the image on it (a key
/// that changes with its pixels, and the pixels).
#[derive(Debug, Clone)]
pub struct Part {
    pub kind: Kind,
    pub mesh: Mesh,
    pub image: Option<(u64, Arc<Texture>)>,
    /// Its bumps, on the mesh's `relief_uvs`.
    pub relief: Option<(u64, Arc<Texture>)>,
}

impl Part {
    /// It as the 3D view draws it.
    pub fn draw(&self, theme: &Theme) -> Draw<'_> {
        Draw {
            mesh: &self.mesh,
            material: self.material(theme),
            print: self.image.as_ref().map(|(key, texture)| Printed {
                key: *key,
                texture,
                openwork: false,
            }),
            relief: self.relief_map(),
            overlays: &[],
        }
    }

    pub(crate) fn relief_map(&self) -> Option<ReliefMap<'_>> {
        self.relief.as_ref().map(|(key, texture)| ReliefMap {
            key: *key,
            texture,
            strength: 1.0,
            roughness: self.surface().roughness,
        })
    }

    /// Its look in the 3D view.
    pub fn material(&self, theme: &Theme) -> Material {
        match self.kind {
            Kind::Plain(skin) => Material::avatar(theme, skin),
            // The image carries the colour.
            Kind::Skin => Material {
                roughness: 0.65,
                specular: 0.7,
                shading: Shading::Skin,
                ..Material::matte([1.0; 4], [1.0; 4], 0.0)
            },
            Kind::Eye => Material {
                roughness: 0.25,
                specular: 1.0,
                shading: Shading::Eye,
                ..Material::matte([1.0; 4], [1.0; 4], 0.0)
            },
            // Its gloss runs across the strands, as the shader says.
            Kind::Hair => Material {
                roughness: 1.0,
                specular: 0.5,
                shading: Shading::Hair,
                ..Material::matte([1.0; 4], [1.0; 4], 0.0)
            },
            Kind::Shoe => Material {
                roughness: 0.45,
                specular: 1.0,
                ..Material::matte([1.0; 4], [1.0; 4], 0.0)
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
            // Its gloss runs along the strands, as the shader says.
            Kind::Hair => Surface {
                specular: 1.0,
                cutout: true,
                ..Surface::plain([1.0; 4])
            },
            Kind::Shoe => Surface {
                roughness: 0.4,
                specular: 1.0,
                ..Surface::plain([1.0; 4])
            },
        }
    }
}

/// The height of the floor an avatar of these `parts` stands on (m): 0, or
/// lower in shoes, their lowest point in any pose.
pub fn floor(parts: &[Part]) -> f32 {
    parts
        .iter()
        .filter(|p| p.kind == Kind::Shoe)
        .flat_map(|p| &p.mesh.positions)
        .map(|p| p.y)
        .fold(0.0, f32::min)
}

/// The avatar's parts: `body` (with normals) as it stands, its vertices at
/// `rest` when it moved from there, looking as `appearance` says (see
/// [`r3d_avatar::look::parts`]).
pub fn parts(rest: Option<&[Vec3]>, body: &Mesh, appearance: Appearance) -> Vec<Part> {
    let (triangles, _) = body.indices.as_chunks::<3>();
    let triangles: Vec<[u32; 3]> = triangles.to_vec();
    r3d_avatar::look::parts(rest, &body.positions, &body.normals, &triangles, appearance)
        .into_iter()
        .map(|p| Part {
            kind: p.kind,
            mesh: Mesh {
                positions: p.positions,
                normals: p.normals,
                indices: p.triangles.into_iter().flatten().collect(),
                relief_uvs: match p.relief {
                    Some(_) => p.uvs.clone(),
                    None => Vec::new(),
                },
                uvs: p.uvs,
                ..Default::default()
            },
            image: p.image,
            relief: p.relief,
        })
        .collect()
}
