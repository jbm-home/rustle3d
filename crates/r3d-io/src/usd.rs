//! OpenUSD export: the scene as a text layer (`.usda`) with its images
//! beside it, or packaged with them in one file (`.usdz`). From the
//! OpenUSD documentation: UsdGeom (meshes, primvars, stage metrics), the
//! UsdPreviewSurface specification and the Usdz File Format
//! Specification.
//!
//! Metres, Y up. One `Xform` per garment (the pieces sharing a material)
//! with a `Mesh` per piece, the avatar's parts in another, the materials
//! in a `Scope`. The preview surface has no sheen: it is lost. The relief
//! (spec 40) reads its own texture coordinates, `primvars:st1`.

use std::collections::HashSet;
use std::fmt::Write;
use std::io::{self, Cursor, Write as _};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::scene3d::{Image3d, Material3d, Mesh3d, Scene3d, linear_rgb};

/// The files of a USD export, to write side by side.
#[derive(Clone, Debug, PartialEq)]
pub struct UsdFiles {
    /// The scene (`<stem>.usda`).
    pub usda: String,
    /// The images it names, and their file names.
    pub images: Vec<(String, Vec<u8>)>,
}

/// The scene as a text layer, its images named after `stem`.
pub fn to_usda(scene: &Scene3d, stem: &str) -> UsdFiles {
    let mut layer = Layer {
        out: String::new(),
        stem: identifier(stem),
        images: Vec::new(),
    };
    let mut roots = Names::default();
    let root = roots.take(&scene.name);
    layer.line(0, "#usda 1.0");
    layer.line(0, "(");
    layer.line(1, &format!("defaultPrim = \"{root}\""));
    layer.line(1, &format!("doc = {}", quoted(&scene.generator)));
    layer.line(1, "metersPerUnit = 1");
    layer.line(1, "upAxis = \"Y\"");
    layer.line(0, ")");
    layer.line(0, "");
    layer.open(0, "Xform", &root, &scene.name, &["kind = \"component\""]);

    let mut names = Names::default();
    let materials_scope = names.take("Materials");
    let mut in_scope = Names::default();
    let materials: Vec<String> = scene
        .materials
        .iter()
        .map(|m| format!("/{root}/{materials_scope}/{}", in_scope.take(&m.name)))
        .collect();

    for (i, material) in scene.materials.iter().enumerate() {
        let pieces: Vec<&Mesh3d> = scene.pieces.iter().filter(|p| p.material == i).collect();
        if !pieces.is_empty() {
            layer.group(
                &names.take(&material.name),
                &material.name,
                &pieces,
                scene,
                &materials,
            );
        }
    }
    if !scene.avatar.is_empty() {
        let parts: Vec<&Mesh3d> = scene.avatar.iter().collect();
        layer.group(&names.take("Avatar"), "Avatar", &parts, scene, &materials);
    }
    layer.open(1, "Scope", &materials_scope, &materials_scope, &[]);
    for (material, path) in scene.materials.iter().zip(&materials) {
        layer.material(material, path);
    }
    layer.line(1, "}");
    layer.line(0, "}");
    UsdFiles {
        usda: layer.out,
        images: layer.images,
    }
}

/// The scene and its images in one `.usdz` file.
pub fn to_usdz(scene: &Scene3d, stem: &str) -> io::Result<Vec<u8>> {
    let files = to_usda(scene, stem);
    // The specification: nothing compressed, each file's data aligned on
    // 64 bytes, the scene first.
    let stored = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        .with_alignment(64);
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(format!("{}.usda", identifier(stem)), stored)?;
    zip.write_all(files.usda.as_bytes())?;
    for (name, bytes) in &files.images {
        zip.start_file(name.as_str(), stored)?;
        zip.write_all(bytes)?;
    }
    Ok(zip.finish()?.into_inner())
}

/// The layer being written. Writing to a `String` cannot fail.
struct Layer {
    out: String,
    stem: String,
    images: Vec<(String, Vec<u8>)>,
}

impl Layer {
    fn line(&mut self, depth: usize, text: &str) {
        if !text.is_empty() {
            self.out.extend(std::iter::repeat_n("    ", depth));
        }
        self.out.push_str(text);
        self.out.push('\n');
    }

    /// Open a prim called `name`, shown as `shown` where programs can.
    fn open(&mut self, depth: usize, kind: &str, name: &str, shown: &str, metadata: &[&str]) {
        self.line(depth, &format!("def {kind} \"{name}\" ("));
        if shown != name {
            self.line(depth + 1, &format!("displayName = {}", quoted(shown)));
        }
        for m in metadata {
            self.line(depth + 1, m);
        }
        self.line(depth, ")");
        self.line(depth, "{");
    }

    /// Meshes under an `Xform` of their own.
    fn group(
        &mut self,
        name: &str,
        shown: &str,
        meshes: &[&Mesh3d],
        scene: &Scene3d,
        materials: &[String],
    ) {
        self.open(1, "Xform", name, shown, &[]);
        let mut names = Names::default();
        for mesh in meshes {
            let look = scene.materials.get(mesh.material);
            let path = materials.get(mesh.material);
            self.mesh(mesh, &names.take(&mesh.name), look.zip(path));
        }
        self.line(1, "}");
    }

    fn mesh(&mut self, mesh: &Mesh3d, name: &str, look: Option<(&Material3d, &String)>) {
        let d = 3;
        let api: &[&str] = match look {
            Some(_) => &["prepend apiSchemas = [\"MaterialBindingAPI\"]"],
            None => &[],
        };
        self.open(2, "Mesh", name, &mesh.name, api);
        // Cloth as draped, never subdivided.
        self.line(d, "uniform token subdivisionScheme = \"none\"");
        let triangles = mesh.indices.len() / 3;
        let counts = vec!["3"; triangles].join(", ");
        self.line(d, &format!("int[] faceVertexCounts = [{counts}]"));
        let indices: Vec<String> = mesh.indices.iter().map(u32::to_string).collect();
        self.line(
            d,
            &format!("int[] faceVertexIndices = [{}]", indices.join(", ")),
        );
        self.line(
            d,
            &format!("point3f[] points = {}", tuples(&mesh.positions)),
        );
        let bounds = |f: fn(f32, f32) -> f32| {
            mesh.positions
                .iter()
                .copied()
                .reduce(|a, b| std::array::from_fn(|k| f(a[k], b[k])))
                .unwrap_or_default()
        };
        let extent = tuples(&[bounds(f32::min), bounds(f32::max)]);
        self.line(d, &format!("float3[] extent = {extent}"));
        self.vertex_data(d, "normal3f[] normals", &tuples(&mesh.normals()));
        for (primvar, uvs) in [("st", &mesh.uvs), ("st1", &mesh.relief_uvs)] {
            if uvs.len() == mesh.positions.len() && !uvs.is_empty() {
                // USD's images start at their bottom.
                let st: Vec<[f32; 2]> = uvs.iter().map(|[u, v]| [*u, 1.0 - v]).collect();
                self.vertex_data(d, &format!("texCoord2f[] primvars:{primvar}"), &tuples(&st));
            }
        }
        if let Some((look, path)) = look {
            let sides = u8::from(look.double_sided);
            self.line(d, &format!("uniform bool doubleSided = {sides}"));
            // For views that draw no material.
            let colour = tuples(&[linear_rgb(look.rgb)]);
            self.line(d, &format!("color3f[] primvars:displayColor = {colour}"));
            self.line(d, &format!("rel material:binding = <{path}>"));
        }
        self.line(2, "}");
    }

    /// One value per vertex.
    fn vertex_data(&mut self, depth: usize, attribute: &str, values: &str) {
        self.line(depth, &format!("{attribute} = {values} ("));
        self.line(depth + 1, "interpolation = \"vertex\"");
        self.line(depth, ")");
    }

    fn material(&mut self, material: &Material3d, path: &str) {
        let name = path.rsplit('/').next().unwrap_or(path);
        self.open(2, "Material", name, &material.name, &[]);
        self.line(
            3,
            &format!("token outputs:surface.connect = <{path}/Surface.outputs:surface>"),
        );
        let relief = material.relief.as_ref();
        let normal = relief.and_then(|r| Some((r.normal.as_ref()?, r.strength)));
        let roughness = relief.and_then(|r| r.roughness.as_ref());

        self.open(3, "Shader", "Surface", "Surface", &[]);
        self.line(4, "uniform token info:id = \"UsdPreviewSurface\"");
        let source =
            |shader: &str, output: &str| format!(".connect = <{path}/{shader}.outputs:{output}>");
        if material.texture.is_some() {
            self.line(
                4,
                &format!("color3f inputs:diffuseColor{}", source("Colour", "rgb")),
            );
        } else {
            let [r, g, b] = linear_rgb(material.rgb);
            self.line(4, &format!("color3f inputs:diffuseColor = ({r}, {g}, {b})"));
        }
        if material.alpha_mask && material.texture.is_some() {
            self.line(4, &format!("float inputs:opacity{}", source("Colour", "a")));
            self.line(4, "float inputs:opacityThreshold = 0.5");
        }
        self.line(4, "float inputs:metallic = 0");
        if roughness.is_some() {
            self.line(
                4,
                &format!("float inputs:roughness{}", source("Roughness", "g")),
            );
        } else {
            self.line(
                4,
                &format!("float inputs:roughness = {}", material.roughness),
            );
        }
        if normal.is_some() {
            self.line(
                4,
                &format!("normal3f inputs:normal{}", source("Normal", "rgb")),
            );
        }
        self.line(4, "token outputs:surface");
        self.line(3, "}");

        if let Some(image) = &material.texture {
            self.reader("Coordinates", "st");
            self.texture(
                path,
                &Texture {
                    name: "Colour",
                    reader: "Coordinates",
                    image,
                    space: "sRGB",
                    remap: None,
                    outputs: if material.alpha_mask {
                        &["float3 outputs:rgb", "float outputs:a"]
                    } else {
                        &["float3 outputs:rgb"]
                    },
                },
            );
        }
        if normal.is_some() || roughness.is_some() {
            self.reader("ReliefCoordinates", "st1");
        }
        if let Some((image, s)) = normal {
            self.texture(
                path,
                &Texture {
                    name: "Normal",
                    reader: "ReliefCoordinates",
                    image,
                    space: "raw",
                    // From 0–1 to -1–1, leaning by the relief's strength.
                    remap: Some([[2.0 * s, 2.0 * s, 2.0, 1.0], [-s, -s, -1.0, 0.0]]),
                    outputs: &["float3 outputs:rgb"],
                },
            );
        }
        if let Some(image) = roughness {
            let f = material.roughness;
            self.texture(
                path,
                &Texture {
                    name: "Roughness",
                    reader: "ReliefCoordinates",
                    image,
                    space: "raw",
                    remap: Some([[f, f, f, 1.0], [0.0; 4]]),
                    outputs: &["float outputs:g"],
                },
            );
        }
        self.line(2, "}");
    }

    /// The shader reading the texture coordinates `primvar`.
    fn reader(&mut self, name: &str, primvar: &str) {
        self.open(3, "Shader", name, name, &[]);
        self.line(4, "uniform token info:id = \"UsdPrimvarReader_float2\"");
        self.line(4, &format!("string inputs:varname = \"{primvar}\""));
        self.line(4, "float2 outputs:result");
        self.line(3, "}");
    }

    fn texture(&mut self, path: &str, t: &Texture) {
        let n = self.images.len() + 1;
        let file = format!("{}_{n}.{}", self.stem, t.image.extension());
        self.open(3, "Shader", t.name, t.name, &[]);
        self.line(4, "uniform token info:id = \"UsdUVTexture\"");
        self.line(4, &format!("asset inputs:file = @./{file}@"));
        let (space, reader) = (t.space, t.reader);
        self.line(4, &format!("token inputs:sourceColorSpace = \"{space}\""));
        self.line(
            4,
            &format!("float2 inputs:st.connect = <{path}/{reader}.outputs:result>"),
        );
        self.line(4, "token inputs:wrapS = \"repeat\"");
        self.line(4, "token inputs:wrapT = \"repeat\"");
        if let Some([scale, bias]) = t.remap {
            self.line(4, &format!("float4 inputs:scale = {}", tuple(&scale)));
            self.line(4, &format!("float4 inputs:bias = {}", tuple(&bias)));
        }
        for output in t.outputs {
            self.line(4, output);
        }
        self.line(3, "}");
        self.images.push((file, t.image.bytes.clone()));
    }
}

/// A repeating image of a material, and the shader that reads it.
struct Texture<'a> {
    name: &'a str,
    /// The shader giving its coordinates.
    reader: &'a str,
    image: &'a Image3d,
    /// `sRGB` for colours, `raw` for data.
    space: &'a str,
    /// What multiplies its values, then what is added to them.
    remap: Option<[[f32; 4]; 2]>,
    outputs: &'a [&'a str],
}

/// The names taken among siblings.
#[derive(Default)]
struct Names(HashSet<String>);

impl Names {
    /// `name` as an identifier no sibling has.
    fn take(&mut self, name: &str) -> String {
        let base = identifier(name);
        let mut free = base.clone();
        let mut n = 2;
        while !self.0.insert(free.clone()) {
            free = format!("{base}_{n}");
            n += 1;
        }
        free
    }
}

/// A name every USD version reads: ASCII letters, digits and `_`, not
/// starting with a digit. Accented letters lose their accent.
fn identifier(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        match c {
            'a'..='z' | 'A'..='Z' | '0'..='9' => out.push(c),
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => out.push('a'),
            'è' | 'é' | 'ê' | 'ë' => out.push('e'),
            'ì' | 'í' | 'î' | 'ï' => out.push('i'),
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => out.push('o'),
            'ù' | 'ú' | 'û' | 'ü' => out.push('u'),
            'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' => out.push('A'),
            'È' | 'É' | 'Ê' | 'Ë' => out.push('E'),
            'Ì' | 'Í' | 'Î' | 'Ï' => out.push('I'),
            'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' => out.push('O'),
            'Ù' | 'Ú' | 'Û' | 'Ü' => out.push('U'),
            'ç' => out.push('c'),
            'Ç' => out.push('C'),
            'ñ' => out.push('n'),
            'Ñ' => out.push('N'),
            'œ' => out.push_str("oe"),
            'Œ' => out.push_str("OE"),
            _ => out.push('_'),
        }
    }
    if out.starts_with(|c: char| c.is_ascii_digit()) || out.is_empty() {
        out.insert(0, '_');
    }
    out
}

/// Text between quotes.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn tuple(values: &[f32]) -> String {
    let parts: Vec<String> = values.iter().map(f32::to_string).collect();
    format!("({})", parts.join(", "))
}

fn tuples<const N: usize>(values: &[[f32; N]]) -> String {
    let mut out = String::from("[");
    for (i, v) in values.iter().enumerate() {
        // Writing to a String cannot fail.
        let _ = write!(out, "{}{}", if i > 0 { ", " } else { "" }, tuple(v));
    }
    out.push(']');
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::gltf::tests::sample;

    #[test]
    fn pieces_stand_under_their_garment_with_its_material() {
        let files = to_usda(&sample(), "My skirt");
        let usda = &files.usda;
        assert!(usda.starts_with("#usda 1.0\n"));
        assert!(usda.contains("defaultPrim = \"Skirt\"") && usda.contains("metersPerUnit = 1"));
        assert_eq!(usda.matches("def Mesh ").count(), 3);
        assert_eq!(
            usda.matches("rel material:binding = </Skirt/Materials/Cotton>")
                .count(),
            2
        );
        assert!(usda.contains("point3f[] points = [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)]"));
        // `v` turned up: 0 and -1 down the image.
        assert!(usda.contains("primvars:st = [(0, 1), (1, 1), (1, 2), (0, 2)]"));
        assert_eq!(usda.matches('{').count(), usda.matches('}').count());
        // Every image written is named, and the other way round.
        assert_eq!(
            files.images.len(),
            usda.matches("asset inputs:file").count()
        );
        for (name, _) in &files.images {
            assert!(name.starts_with("My_skirt_") && usda.contains(&format!("@./{name}@")));
        }
    }

    #[test]
    fn names_are_plain_and_unique() {
        let mut names = Names::default();
        assert_eq!(names.take("Côté gauche"), "Cote_gauche");
        assert_eq!(names.take("Cote gauche"), "Cote_gauche_2");
        assert_eq!(names.take("2e poche"), "_2e_poche");
        assert_eq!(names.take("袖"), "_");
        assert_eq!(names.take(""), "__2");
        let mut scene = sample();
        scene.pieces[0].name = "Dos \"A\"".into();
        let usda = to_usda(&scene, "x").usda;
        assert!(
            usda.contains("def Mesh \"Dos__A_\" (\n            displayName = \"Dos \\\"A\\\"\"")
        );
    }

    #[test]
    fn a_package_holds_aligned_uncompressed_files() {
        let scene = sample();
        let bytes = to_usdz(&scene, "skirt").unwrap();
        assert_eq!(bytes, to_usdz(&scene, "skirt").unwrap());
        let mut zip = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
        assert_eq!(zip.by_index(0).unwrap().name().unwrap(), "skirt.usda");
        assert_eq!(zip.len(), 1 + to_usda(&scene, "skirt").images.len());
        for i in 0..zip.len() {
            let file = zip.by_index(i).unwrap();
            assert_eq!(file.compression(), CompressionMethod::Stored);
            assert_eq!(file.data_start().unwrap() % 64, 0, "file {i}");
        }
    }
}
