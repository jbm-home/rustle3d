//! A draped garment as triangle meshes, ready to write as glTF or OBJ:
//! metres, Y up, right-handed (the glTF convention, as in the simulation).

/// A triangle mesh: one pattern piece, or a part of the avatar.
#[derive(Clone, Debug, PartialEq)]
pub struct Mesh3d {
    pub name: String,
    pub positions: Vec<[f32; 3]>,
    /// Unit normals, one per position, or none: those of its own
    /// triangles then ([`Mesh3d::normals`]).
    pub normals: Vec<[f32; 3]>,
    /// Texture coordinates, one per position, or none. For a
    /// piece they come from its pattern along its grainline (spec 25): in
    /// repeats of its garment's print, or 1 unit = 1 m of fabric without
    /// one, `v` pointing down the image, so a texture repeats at a fixed
    /// size on every piece and follows the grain.
    pub uvs: Vec<[f32; 2]>,
    /// Texture coordinates on the material's relief (spec 40), one per
    /// position, or none: in repeats of the relief along the grain.
    pub relief_uvs: Vec<[f32; 2]>,
    /// Triangle corners, counter-clockwise seen from outside.
    pub indices: Vec<u32>,
    /// Index into [`Scene3d::materials`].
    pub material: usize,
}

/// A surface's look.
#[derive(Clone, Debug, PartialEq)]
pub struct Material3d {
    pub name: String,
    /// sRGB colour, `0xRRGGBB`.
    pub rgb: u32,
    /// Sheen strength as the app renders it (0 = matte, 1.6 = silk).
    pub sheen: f32,
    /// How spread the sheen is, 0–1.
    pub sheen_roughness: f32,
    /// How far the sheen's tint goes from the colour to white, 0–1.
    pub sheen_lift: f32,
    /// Microfacet roughness, 0–1 (with a relief's roughness map, what
    /// multiplies it).
    pub roughness: f32,
    /// Cloth is a single layer seen from both sides.
    pub double_sided: bool,
    /// What the texture's alpha does.
    pub alpha: TextureAlpha,
    /// How opaque a sheer cloth is, 0–1 (1: not seen through; glTF's
    /// `BLEND` alpha mode below), unless its texture says it point by
    /// point.
    pub opacity: f32,
    /// The print, drawn over the whole surface (the colour above is then
    /// its average, for the sheen's tint).
    pub texture: Option<Image3d>,
    /// The fabric's relief, at the meshes' relief coordinates.
    pub relief: Option<Relief3d>,
}

/// What a material's texture does with its alpha.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextureAlpha {
    /// Nothing.
    #[default]
    Unused,
    /// Hair: its transparent texels are cut out (glTF's `MASK`).
    CutOut,
    /// Lace: it is how opaque the surface is there (glTF's `BLEND`).
    Opacity,
}

impl TextureAlpha {
    /// How opaque a surface it is on is besides, given its `opacity`.
    pub(crate) fn beside(self, opacity: f32) -> f32 {
        if self == TextureAlpha::Opacity {
            1.0
        } else {
            opacity
        }
    }
}

/// A fabric's relief: a normal map and a roughness map.
#[derive(Clone, Debug, PartialEq)]
pub struct Relief3d {
    /// Tangent space, glTF's convention (green toward the image's top).
    pub normal: Option<Image3d>,
    /// Roughness in green.
    pub roughness: Option<Image3d>,
    /// How much the normal map bends the normal (glTF's `scale`).
    pub strength: f32,
}

/// An image file to embed or write beside a 3D export.
#[derive(Clone, PartialEq)]
pub struct Image3d {
    /// The file's bytes, PNG or JPEG.
    pub bytes: Vec<u8>,
    /// `image/png` or `image/jpeg`.
    pub mime: &'static str,
}

impl std::fmt::Debug for Image3d {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Image3d")
            .field("bytes", &self.bytes.len())
            .field("mime", &self.mime)
            .finish()
    }
}

impl Image3d {
    /// The image's file extension.
    pub fn extension(&self) -> &'static str {
        if self.mime == "image/jpeg" {
            "jpg"
        } else {
            "png"
        }
    }
}

/// What a 3D export holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene3d {
    /// Written in the file as the generating tool.
    pub generator: String,
    pub name: String,
    pub pieces: Vec<Mesh3d>,
    /// Buttons, zippers and stitches: a mesh for each kind and colour.
    pub trims: Vec<Mesh3d>,
    /// The avatar's parts (its body, eyes, hair…), or none.
    pub avatar: Vec<Mesh3d>,
    pub materials: Vec<Material3d>,
}

/// How a scene moves: its meshes keep their triangles, their points go
/// elsewhere at each picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Motion3d {
    /// Pictures a second.
    pub fps: u32,
    /// Picture by picture, each mesh's positions, as many as it has:
    /// [`Scene3d::meshes`], in their order.
    pub frames: Vec<Vec<Vec<[f32; 3]>>>,
}

impl Scene3d {
    /// Every mesh: the pieces, the trims, then the avatar's parts.
    pub fn meshes(&self) -> impl Iterator<Item = &Mesh3d> {
        self.pieces.iter().chain(&self.trims).chain(&self.avatar)
    }

    fn meshes_mut(&mut self) -> impl Iterator<Item = &mut Mesh3d> {
        self.pieces
            .iter_mut()
            .chain(&mut self.trims)
            .chain(&mut self.avatar)
    }

    /// Everything `by` (m) lower.
    pub fn lower(&mut self, by: f32) {
        for p in self.meshes_mut().flat_map(|m| &mut m.positions) {
            p[1] -= by;
        }
    }

    /// The scene without its fabrics' relief, for a format with a single
    /// set of texture coordinates: read at the print's, the relief would
    /// come out at the wrong size.
    pub fn without_relief(mut self) -> Self {
        for mesh in self.meshes_mut() {
            mesh.relief_uvs.clear();
        }
        for material in &mut self.materials {
            material.relief = None;
        }
        self
    }
}

impl Mesh3d {
    /// Its normals, or smooth ones when it has none of its own.
    pub fn normals(&self) -> Vec<[f32; 3]> {
        if self.normals.len() == self.positions.len() {
            self.normals.clone()
        } else {
            self.normals_at(&self.positions)
        }
    }

    /// Smooth vertex normals with the mesh's points at `positions`: the
    /// sum of the adjacent triangles' area normals, normalised.
    pub fn normals_at(&self, positions: &[[f32; 3]]) -> Vec<[f32; 3]> {
        let mut n = vec![[0.0f32; 3]; positions.len()];
        for t in self.indices.as_chunks::<3>().0 {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| i as usize);
            let (Some(pa), Some(pb), Some(pc)) =
                (positions.get(a), positions.get(b), positions.get(c))
            else {
                continue;
            };
            let u = [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]];
            let v = [pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]];
            let cross = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            for i in [a, b, c] {
                if let Some(acc) = n.get_mut(i) {
                    for k in 0..3 {
                        acc[k] += cross[k];
                    }
                }
            }
        }
        n.iter()
            .map(|v| {
                let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
                if len > 0.0 {
                    [v[0] / len, v[1] / len, v[2] / len]
                } else {
                    [0.0, 1.0, 0.0]
                }
            })
            .collect()
    }
}

/// An sRGB `0xRRGGBB` colour in linear RGB (glTF colour factors are
/// linear).
pub fn linear_rgb(rgb: u32) -> [f32; 3] {
    let channel = |shift: u32| {
        let c = ((rgb >> shift) & 0xff) as f32 / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    [channel(16), channel(8), channel(0)]
}
