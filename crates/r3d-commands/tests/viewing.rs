#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)] // test code
//! The protected 3D export (spec 92): it shows the garment and holds
//! nothing of its flat pieces.

use std::collections::{HashMap, HashSet};

use r3d_commands::{Step, Workspace};
use serde_json::{Value, json};

fn run(ws: &mut Workspace, step: Value) -> Value {
    ws.run_step(&Step::from_value(step.clone()).unwrap())
        .unwrap_or_else(|e| panic!("{step}: {e}"))
}

/// A T-shirt sewn up, in the fabric `steps` make.
fn t_shirt(steps: &[Value]) -> (tempfile::TempDir, Workspace) {
    let dir = tempfile::tempdir().unwrap();
    let mut ws = Workspace::create(&dir.path().join("p.r3d"), "Tee").unwrap();
    run(
        &mut ws,
        json!({"type": "avatar.set", "body": {"masculinity": 0, "height_cm": 168,
            "bust_cm": 90, "waist_cm": 73, "hips_cm": 98}}),
    );
    run(
        &mut ws,
        json!({"type": "template.apply", "template": "t_shirt"}),
    );
    for step in steps {
        run(&mut ws, step.clone());
    }
    run(&mut ws, json!({"type": "simulate", "frames": 60}));
    (dir, ws)
}

struct Glb {
    doc: Value,
    bin: Vec<u8>,
}

impl Glb {
    fn export(ws: &mut Workspace, protected: bool) -> Self {
        let out = run(
            ws,
            json!({"type": "export.gltf", "protected": protected, "avatar": true}),
        );
        let bytes = std::fs::read(ws.dir().join(out["path"].as_str().unwrap())).unwrap();
        let n = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        Self {
            doc: serde_json::from_slice(&bytes[20..20 + n]).unwrap(),
            bin: bytes[28 + n..].to_vec(),
        }
    }

    fn words(&self, accessor: &Value) -> Vec<[u8; 4]> {
        let view = &self.doc["accessors"][accessor.as_u64().unwrap() as usize]["bufferView"];
        let view = &self.doc["bufferViews"][view.as_u64().unwrap() as usize];
        let [at, n] = ["byteOffset", "byteLength"].map(|k| view[k].as_u64().unwrap() as usize);
        self.bin[at..at + n].as_chunks::<4>().0.to_vec()
    }

    fn floats<const N: usize>(&self, accessor: &Value) -> Vec<[f32; N]> {
        let all: Vec<f32> = self
            .words(accessor)
            .into_iter()
            .map(f32::from_le_bytes)
            .collect();
        all.as_chunks::<N>().0.to_vec()
    }

    /// The primitives of the cloth's meshes.
    fn cloth(&self) -> Vec<&Value> {
        self.doc["meshes"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| m["name"] == "Garment")
            .map(|m| &m["primitives"][0])
            .collect()
    }

    fn triangles(&self, primitive: &Value) -> Vec<[u32; 3]> {
        let all: Vec<u32> = self
            .words(&primitive["indices"])
            .into_iter()
            .map(u32::from_le_bytes)
            .collect();
        all.as_chunks::<3>().0.to_vec()
    }
}

/// How many triangles each connected stretch of `triangles` has, points
/// with the same `key` being one.
fn stretches<K: std::hash::Hash + Eq>(
    triangles: &[[u32; 3]],
    key: impl Fn(u32) -> K,
) -> Vec<usize> {
    let mut numbers = HashMap::new();
    let at: Vec<[usize; 3]> = triangles
        .iter()
        .map(|t| {
            t.map(|v| {
                let n = numbers.len();
                *numbers.entry(key(v)).or_insert(n)
            })
        })
        .collect();
    let mut up: Vec<usize> = (0..numbers.len()).collect();
    fn top(up: &[usize], mut i: usize) -> usize {
        while up[i] != i {
            i = up[i];
        }
        i
    }
    for [a, b, c] in &at {
        for (p, q) in [(a, b), (b, c)] {
            let (p, q) = (top(&up, *p), top(&up, *q));
            up[p.max(q)] = p.min(q);
        }
    }
    let mut sizes: HashMap<usize, usize> = HashMap::new();
    for t in &at {
        *sizes.entry(top(&up, t[0])).or_default() += 1;
    }
    sizes.into_values().collect()
}

#[test]
fn a_plain_garment_has_no_texture_coordinates_and_no_names() {
    let (_dir, mut ws) = t_shirt(&[]);
    let hem = ws.session().project().edges().keys().next().copied();
    run(
        &mut ws,
        json!({"type": "topstitch.add", "side": {"edge": hem}}),
    );
    let free = Glb::export(&mut ws, false);
    let shown = Glb::export(&mut ws, true);
    let names: Vec<String> = ws
        .session()
        .project()
        .panels()
        .values()
        .map(|p| p.name.clone())
        .collect();
    let (free_text, text) = (free.doc.to_string(), shown.doc.to_string());
    for name in &names {
        assert!(free_text.contains(name.as_str()));
        assert!(!text.contains(name.as_str()), "{name}");
    }
    let cloth = shown.cloth();
    assert_eq!(cloth.len(), 1, "one fabric, one mesh");
    for c in &cloth {
        assert!(c["attributes"]["TEXCOORD_0"].is_null());
        assert!(c["attributes"]["TEXCOORD_1"].is_null());
        let material = &shown.doc["materials"][c["material"].as_u64().unwrap() as usize];
        assert!(material["normalTexture"].is_null());
    }
    assert!(text.contains("Stitches") && free_text.contains("Stitches"));
}

#[test]
fn the_pieces_are_sewn_into_one_surface_in_no_order_of_theirs() {
    let (_dir, mut ws) = t_shirt(&[]);
    let pieces = ws.session().project().panels().len();
    let free = Glb::export(&mut ws, false);
    let shown = Glb::export(&mut ws, true);
    let cloth = shown.cloth()[0];
    let triangles = shown.triangles(cloth);
    let found = stretches(&triangles, |v| v);
    assert!(
        found.len() < pieces && found.iter().max().unwrap() * 10 > triangles.len() * 9,
        "{pieces} pieces, {found:?}"
    );
    // Which piece each triangle is of, from where its points are.
    let spot = |p: [f32; 3]| p.map(|x| (x * 200.0).round() as i32);
    let mut piece_at = HashMap::new();
    for (k, m) in free.doc["meshes"].as_array().unwrap()[..pieces]
        .iter()
        .enumerate()
    {
        for p in free.floats::<3>(&m["primitives"][0]["attributes"]["POSITION"]) {
            piece_at.insert(spot(p), k);
        }
    }
    let at = shown.floats::<3>(&cloth["attributes"]["POSITION"]);
    let of: Vec<usize> = triangles
        .iter()
        .filter_map(|t| piece_at.get(&spot(at[t[0] as usize])).copied())
        .collect();
    let changes = of.windows(2).filter(|w| w[0] != w[1]).count();
    assert!(
        changes > 10 * pieces,
        "{changes} changes of piece along the file, {pieces} pieces"
    );
}

#[test]
fn a_print_is_baked_on_patches_of_the_draped_shape() {
    let (_dir, mut ws) = t_shirt(&[json!({"type": "garment.set_print",
        "print": {"builtin": "stripes"}, "width_mm": 60})]);
    let shown = Glb::export(&mut ws, true);
    let cloth = shown.cloth()[0];
    let triangles = shown.triangles(cloth);
    let uv = shown.floats::<2>(&cloth["attributes"]["TEXCOORD_0"]);
    let at = shown.floats::<3>(&cloth["attributes"]["POSITION"]);
    assert!(
        uv.iter()
            .flatten()
            .all(|c| (0.0..=1.0).contains(c) && c.is_finite())
    );
    let patches = stretches(&triangles, |v| v);
    assert!(patches.iter().all(|n| *n <= 256), "{patches:?}");
    // No edge is longer on the image than it is in the draped shape, at
    // the image's one scale: a projection of that shape, which the flat
    // piece is not.
    let long = |a: &[f32], b: &[f32]| {
        a.iter()
            .zip(b)
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f32>()
            .sqrt()
    };
    let ratios: Vec<f32> = triangles
        .iter()
        .flat_map(|[a, b, c]| [(a, b), (b, c), (c, a)])
        .map(|(a, b)| {
            let (a, b) = (*a as usize, *b as usize);
            long(&uv[a], &uv[b]) / long(&at[a], &at[b]).max(1e-6)
        })
        .collect();
    let scale = ratios.iter().copied().fold(0.0, f32::max);
    let mut sorted = ratios.clone();
    sorted.sort_by(f32::total_cmp);
    assert!(
        sorted[sorted.len() / 2] > 0.9 * scale,
        "{} of {scale}",
        sorted[sorted.len() / 2]
    );
    let images: HashSet<&str> = shown.doc["images"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["mimeType"].as_str().unwrap())
        .collect();
    assert_eq!(images, HashSet::from(["image/png"]));
}

/// The entries of the pattern file `path` of `ws`.
fn entries(ws: &Workspace, path: &Value) -> Vec<(String, Vec<u8>)> {
    use std::io::Read;
    let file = std::fs::File::open(ws.dir().join(path.as_str().unwrap())).unwrap();
    let mut zip = zip::ZipArchive::new(file).unwrap();
    (0..zip.len())
        .map(|i| {
            let mut e = zip.by_index(i).unwrap();
            let mut bytes = Vec::new();
            e.read_to_end(&mut bytes).unwrap();
            (e.name().unwrap().into_owned(), bytes)
        })
        .collect()
}

#[test]
fn a_pattern_file_shows_its_garment_once_sewn_up() {
    let (_dir, mut ws) = t_shirt(&[]);
    let garment = serde_json::to_value(ws.session().project().garments().keys().next()).unwrap();
    let step = json!({"type": "export.pattern_file", "garment": garment});
    let out = run(&mut ws, step.clone());
    assert_eq!(out["view"], false, "one second of draping: not sewn up yet");
    assert!(
        entries(&ws, &out["path"])
            .iter()
            .all(|(n, _)| !n.ends_with(".glb"))
    );

    run(&mut ws, json!({"type": "simulate", "frames": 100}));
    let out = run(&mut ws, step);
    assert_eq!(out["view"], true);
    let all = entries(&ws, &out["path"]);
    let (_, view) = all
        .iter()
        .find(|(n, _)| n == "preview/garment.glb")
        .unwrap();
    let text = String::from_utf8_lossy(view);
    assert!(text.contains("Garment") && text.contains("Avatar"));
    for p in ws.session().project().panels().values() {
        assert!(!text.contains(&p.name), "{}", p.name);
    }
    // What reads it without a folder finds the same, and an import takes it.
    let path = ws.dir().join(out["path"].as_str().unwrap());
    let listed = r3d_commands::pattern_file::read_file(&path).unwrap();
    assert_eq!(listed.view.as_ref(), Some(view));
    assert_eq!(listed.manifest.version, 2);
    assert_eq!(
        listed.project.panels().len(),
        ws.session().project().panels().len()
    );
    let library = tempfile::tempdir().unwrap();
    ws.set_library(Some(library.path().to_owned()));
    run(
        &mut ws,
        json!({"type": "library.import", "path": out["path"]}),
    );
}
