//! The avatar as the views draw it (specs 51 and 52): the dress form, or
//! skin, with its face and hair (see [`r3d_avatar::look`]).

use std::sync::Arc;

use r3d_core::Texture;

use crate::mesh::Mesh;
use crate::photo::Surface;
use crate::theme::Theme;
use crate::view3d::Material;

pub use r3d_avatar::look::{Appearance, Kind};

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
                cutout: false,
                opacity: 1.0,
            },
            Kind::Eye => Material {
                base: [1.0; 4],
                sheen: [1.0; 4],
                sheen_amount: 0.0,
                roughness: 0.15,
                specular: 1.0,
                cutout: false,
                opacity: 1.0,
            },
            // Hair shines along its strands; a soft gloss here.
            Kind::Hair => Material {
                base: [1.0; 4],
                sheen: [1.0; 4],
                sheen_amount: 0.1,
                roughness: 0.45,
                specular: 0.3,
                cutout: true,
                opacity: 1.0,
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
            Kind::Hair => Surface {
                roughness: 0.4,
                specular: 0.4,
                cutout: true,
                ..Surface::plain([1.0; 4])
            },
        }
    }
}

/// The avatar's parts: `body` (with normals) as it stands, looking as
/// `appearance` says (see [`r3d_avatar::look::parts`]).
pub fn parts(body: &Mesh, appearance: Appearance) -> Vec<Part> {
    let (triangles, _) = body.indices.as_chunks::<3>();
    let triangles: Vec<[u32; 3]> = triangles.to_vec();
    r3d_avatar::look::parts(&body.positions, &body.normals, &triangles, appearance)
        .into_iter()
        .map(|p| Part {
            kind: p.kind,
            mesh: Mesh {
                positions: p.positions,
                normals: p.normals,
                indices: p.triangles.into_iter().flatten().collect(),
                uvs: p.uvs,
                ..Default::default()
            },
            image: p.image,
        })
        .collect()
}
