//! The body pack: a base mesh, named morph targets and a skeleton with its
//! skin weights, in one binary file.
//!
//! Layout (little endian):
//! ```text
//! "R3DBODY6"
//! u32 len, utf-8 provenance text
//! u32 vertex count V, V × [f32; 3] positions (metres, Y up, feet at y = 0)
//! u32 triangle count T, T × [u32; 3] indices
//! u32 joint count J, J × [f32; 3] joint positions
//! u32 bone count B, per bone:
//!   u32 len, utf-8 name, u32 parent (u32::MAX: none), u32 head joint, u32 tail joint
//! V × ([u8; 4] bones, [f32; 4] weights): each vertex's skin weights
//! u32 target count, then per target:
//!   u32 len, utf-8 name, u32 count N, N × (u32 vertex, [f32; 3] offset),
//!   u32 count M, M × (u32 joint, [f32; 3] offset)
//! the look (see [`Look`]):
//!   u32 count U, U × (u32 vertex, [f32; 2] uv), u32 count, × [u32; 3]
//!   u32 eye count, per eye: u32 count R, R × u32 ring vertex,
//!     [u32; 3] frame (indices into the ring), u32 count P,
//!     P × ([f32; 3] point, [f32; 2] uv), u32 count, × [u32; 3]
//!   [u32; 3] head frame vertices,
//!   u32 count E, E × (u32 vertex, [f32; 3] offset): the expression,
//!   u32 proxy count, per proxy: u32 len, utf-8 name, u32 count P,
//!     P × ([u32; 3] anchor, [f32; 3] weights, [f32; 3] offset,
//!     [f32; 2] uv), u32 count, × [u32; 3]
//!   u32 shoe count, per pair: u32 len, utf-8 name, u32 count P,
//!     P × ([f32; 3] point, [f32; 2] uv, f32 on the foot, u32 anchor),
//!     u32 count, × [u32; 3],
//!     u32 count S, S × ([f32; 3], f32 on the foot), u32 count,
//!     × [u32; 3]: the solid,
//!     u32 count H, H × u32 hidden vertex
//! ```
//!
//! Bones come parents first, at most [`MAX_BONES`] of them.

use glam::Vec3;

const MAGIC: &[u8; 8] = b"R3DBODY6";
/// Most bones a pack may have: the cloth solver tells body parts apart
/// with one bit per bone in a `u32`.
pub const MAX_BONES: usize = 32;
const NO_PARENT: u32 = u32::MAX;

/// Errors reading a pack.
#[derive(Debug, Clone, thiserror::Error, PartialEq, Eq)]
pub enum PackError {
    /// The built-in body was not given yet (a web page fetches it).
    #[error("the built-in body is not loaded")]
    Missing,
    #[error("not a body pack")]
    BadMagic,
    #[error("truncated body pack")]
    Truncated,
    #[error("invalid body pack: {0}")]
    Invalid(String),
}

/// A sparse displacement of vertices and joints.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Target {
    pub name: String,
    pub vertices: Vec<u32>,
    pub offsets: Vec<Vec3>,
    pub joints: Vec<u32>,
    pub joint_offsets: Vec<Vec3>,
}

/// A bone of the skeleton: it turns about its head joint; its tail joint
/// gives its direction.
#[derive(Debug, Clone, PartialEq)]
pub struct Bone {
    pub name: String,
    /// Index of the parent bone, always lower than the bone's own.
    pub parent: Option<u32>,
    pub head: u32,
    pub tail: u32,
}

/// How a vertex follows the bones: up to four of them, weights summing
/// to 1 (unused slots have weight 0).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Influences {
    pub bones: [u8; 4],
    pub weights: [f32; 4],
}

/// How the body is drawn in a skin tone: its surface with texture
/// coordinates on the skin's image, its eyes, a face's expression, and
/// what can be worn on the head (hair, eyebrows, eyelashes).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Look {
    /// The textured surface's vertices: each one a body vertex, with its
    /// coordinates on the skin image (0..1, v down). A body vertex on a
    /// seam of the image appears more than once.
    pub vertices: Vec<u32>,
    pub uvs: Vec<[f32; 2]>,
    /// The body's triangles, indexing `vertices`.
    pub triangles: Vec<[u32; 3]>,
    pub eyes: Vec<Eye>,
    /// The head's frame (see [`Look::head_frame`]): the left and right
    /// temples and the crown, body vertices.
    pub head: [u32; 3],
    /// A relaxed face: body vertices and their offsets, in the head's
    /// frame (see [`Look::express`]).
    pub expression_vertices: Vec<u32>,
    pub expression_offsets: Vec<Vec3>,
    pub proxies: Vec<Proxy>,
    pub shoes: Vec<Shoe>,
}

impl Look {
    /// The head's frame on a body with vertices `body`: its width (temple
    /// to temple) and three orthonormal axes: to the left temple, up to
    /// the crown, and forward.
    pub fn head_frame(&self, body: &[Vec3]) -> Option<(f32, [Vec3; 3])> {
        let [l, r, crown] = self.head.map(|i| body.get(i as usize).copied());
        let (l, r, crown) = (l?, r?, crown?);
        let width = l.distance(r);
        let x = (l - r).try_normalize()?;
        let y = (crown - (l + r) * 0.5)
            .reject_from_normalized(x)
            .try_normalize()?;
        (width > 0.0).then_some((width, [x, y, x.cross(y)]))
    }

    /// Gives the face of `body` its expression: offsets in the head's
    /// frame, so they turn and grow with the head.
    pub fn express(&self, body: &mut [Vec3]) {
        let Some((width, [x, y, z])) = self.head_frame(body) else {
            return;
        };
        for (v, o) in self
            .expression_vertices
            .iter()
            .zip(&self.expression_offsets)
        {
            if let Some(p) = body.get_mut(*v as usize) {
                *p += (x * o.x + y * o.y + z * o.z) * width;
            }
        }
    }

    pub fn proxy(&self, name: &str) -> Option<&Proxy> {
        self.proxies.iter().find(|p| p.name == name)
    }

    pub fn shoe(&self, name: &str) -> Option<&Shoe> {
        self.shoes.iter().find(|s| s.name == name)
    }
}

/// A pair of shoes on the pack's own body (m): the left one on the points
/// with a positive x, the right one on the others.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Shoe {
    pub name: String,
    /// What is drawn.
    pub points: Vec<Vec3>,
    /// Coordinates on its image, one per point.
    pub uvs: Vec<[f32; 2]>,
    /// How much each point goes with the foot, the rest with the lower leg:
    /// 1 all over a shoe below the ankle.
    pub on_foot: Vec<f32>,
    /// Per point, a body vertex that moves about as it does.
    pub anchors: Vec<u32>,
    pub triangles: Vec<[u32; 3]>,
    /// What the cloth meets: both shoes closed at their opening, without
    /// their laces.
    pub solid: Vec<Vec3>,
    /// As `on_foot`, for the solid.
    pub solid_on_foot: Vec<f32>,
    pub solid_triangles: Vec<[u32; 3]>,
    /// The body's vertices well inside, left out.
    pub hidden: Vec<u32>,
}

/// A mesh worn on the head (a hairstyle, eyebrows, eyelashes): each of
/// its points on a body triangle (three body vertices and their
/// weights), lifted by an offset in the head's frame, in head widths, so
/// it follows the face's shape and the head's pose.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Proxy {
    pub name: String,
    pub anchors: Vec<[u32; 3]>,
    pub weights: Vec<[f32; 3]>,
    pub offsets: Vec<Vec3>,
    /// Coordinates on its image, one per point.
    pub uvs: Vec<[f32; 2]>,
    pub triangles: Vec<[u32; 3]>,
}

impl Proxy {
    /// Its points on a body with vertices `body`, whose head's frame is
    /// `frame` (see [`Look::head_frame`]).
    pub fn place(&self, body: &[Vec3], frame: (f32, [Vec3; 3])) -> Option<Vec<Vec3>> {
        let (width, [x, y, z]) = frame;
        self.anchors
            .iter()
            .zip(&self.weights)
            .zip(&self.offsets)
            .map(|((a, w), o)| {
                let mut p = (x * o.x + y * o.y + z * o.z) * width;
                for k in 0..3 {
                    p += *body.get(a[k] as usize)? * w[k];
                }
                Some(p)
            })
            .collect()
    }
}

/// An eyeball, carried by body vertices around it (its socket): its
/// points are in the frame they give (see [`Eye::frame_of`]), so the eye
/// follows the body's shape and pose.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Eye {
    /// The socket: body vertices.
    pub ring: Vec<u32>,
    /// Three of the socket's vertices (indices into `ring`) giving its
    /// axes.
    pub frame: [u32; 3],
    pub points: Vec<Vec3>,
    /// Coordinates on the eye image, one per point.
    pub uvs: Vec<[f32; 2]>,
    pub triangles: Vec<[u32; 3]>,
}

impl Eye {
    /// The socket's frame on a body with vertices `body`: its centre, its
    /// mean radius and three orthonormal axes (along the first frame
    /// edge, across it in the frame's plane, and out of that plane).
    pub fn frame_of(&self, body: &[Vec3]) -> Option<(Vec3, f32, [Vec3; 3])> {
        let rim: Vec<Vec3> = self
            .ring
            .iter()
            .map(|i| body.get(*i as usize).copied())
            .collect::<Option<_>>()?;
        if rim.is_empty() {
            return None;
        }
        let centre = rim.iter().copied().sum::<Vec3>() / rim.len() as f32;
        let radius = rim.iter().map(|p| p.distance(centre)).sum::<f32>() / rim.len() as f32;
        let [a, b, c] = self.frame.map(|k| rim.get(k as usize).copied());
        let (a, b, c) = (a?, b?, c?);
        let x = (b - a).try_normalize()?;
        let z = x.cross(c - a).try_normalize()?;
        let y = z.cross(x);
        (radius > 0.0).then_some((centre, radius, [x, y, z]))
    }

    /// The eye's points on a body with vertices `body`.
    pub fn place(&self, body: &[Vec3]) -> Option<Vec<Vec3>> {
        let (centre, radius, [x, y, z]) = self.frame_of(body)?;
        Some(
            self.points
                .iter()
                .map(|p| centre + (x * p.x + y * p.y + z * p.z) * radius)
                .collect(),
        )
    }
}

/// Base mesh, skeleton and morph targets.
#[derive(Debug, Clone, PartialEq)]
pub struct BodyPack {
    pub provenance: String,
    pub positions: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
    pub joints: Vec<Vec3>,
    pub bones: Vec<Bone>,
    /// One per vertex.
    pub weights: Vec<Influences>,
    pub targets: Vec<Target>,
    pub look: Look,
}

impl BodyPack {
    pub fn target(&self, name: &str) -> Option<&Target> {
        self.targets.iter().find(|t| t.name == name)
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        put_str(&mut out, &self.provenance);
        put_u32(&mut out, self.positions.len());
        for p in &self.positions {
            put_vec3(&mut out, *p);
        }
        put_u32(&mut out, self.triangles.len());
        for t in &self.triangles {
            for i in t {
                out.extend_from_slice(&i.to_le_bytes());
            }
        }
        put_u32(&mut out, self.joints.len());
        for j in &self.joints {
            put_vec3(&mut out, *j);
        }
        put_u32(&mut out, self.bones.len());
        for b in &self.bones {
            put_str(&mut out, &b.name);
            for i in [b.parent.unwrap_or(NO_PARENT), b.head, b.tail] {
                out.extend_from_slice(&i.to_le_bytes());
            }
        }
        for w in &self.weights {
            out.extend_from_slice(&w.bones);
            for x in w.weights {
                out.extend_from_slice(&x.to_le_bytes());
            }
        }
        put_u32(&mut out, self.targets.len());
        for t in &self.targets {
            put_str(&mut out, &t.name);
            put_u32(&mut out, t.vertices.len());
            for (v, o) in t.vertices.iter().zip(&t.offsets) {
                out.extend_from_slice(&v.to_le_bytes());
                put_vec3(&mut out, *o);
            }
            put_u32(&mut out, t.joints.len());
            for (j, o) in t.joints.iter().zip(&t.joint_offsets) {
                out.extend_from_slice(&j.to_le_bytes());
                put_vec3(&mut out, *o);
            }
        }
        let look = &self.look;
        put_u32(&mut out, look.vertices.len());
        for (v, uv) in look.vertices.iter().zip(&look.uvs) {
            out.extend_from_slice(&v.to_le_bytes());
            put_uv(&mut out, *uv);
        }
        put_triangles(&mut out, &look.triangles);
        put_u32(&mut out, look.eyes.len());
        for eye in &look.eyes {
            put_u32(&mut out, eye.ring.len());
            for i in eye.ring.iter().chain(&eye.frame) {
                out.extend_from_slice(&i.to_le_bytes());
            }
            put_u32(&mut out, eye.points.len());
            for (p, uv) in eye.points.iter().zip(&eye.uvs) {
                put_vec3(&mut out, *p);
                put_uv(&mut out, *uv);
            }
            put_triangles(&mut out, &eye.triangles);
        }
        for i in look.head {
            out.extend_from_slice(&i.to_le_bytes());
        }
        put_u32(&mut out, look.expression_vertices.len());
        for (v, o) in look
            .expression_vertices
            .iter()
            .zip(&look.expression_offsets)
        {
            out.extend_from_slice(&v.to_le_bytes());
            put_vec3(&mut out, *o);
        }
        put_u32(&mut out, look.proxies.len());
        for proxy in &look.proxies {
            put_str(&mut out, &proxy.name);
            put_u32(&mut out, proxy.anchors.len());
            for (((a, w), o), uv) in proxy
                .anchors
                .iter()
                .zip(&proxy.weights)
                .zip(&proxy.offsets)
                .zip(&proxy.uvs)
            {
                for i in a {
                    out.extend_from_slice(&i.to_le_bytes());
                }
                put_vec3(&mut out, Vec3::from_array(*w));
                put_vec3(&mut out, *o);
                put_uv(&mut out, *uv);
            }
            put_triangles(&mut out, &proxy.triangles);
        }
        put_u32(&mut out, look.shoes.len());
        for shoe in &look.shoes {
            put_str(&mut out, &shoe.name);
            put_u32(&mut out, shoe.points.len());
            let moves = shoe.on_foot.iter().zip(&shoe.anchors);
            for ((p, uv), (foot, anchor)) in shoe.points.iter().zip(&shoe.uvs).zip(moves) {
                put_vec3(&mut out, *p);
                put_uv(&mut out, *uv);
                out.extend_from_slice(&foot.to_le_bytes());
                out.extend_from_slice(&anchor.to_le_bytes());
            }
            put_triangles(&mut out, &shoe.triangles);
            put_u32(&mut out, shoe.solid.len());
            for (p, foot) in shoe.solid.iter().zip(&shoe.solid_on_foot) {
                put_vec3(&mut out, *p);
                out.extend_from_slice(&foot.to_le_bytes());
            }
            put_triangles(&mut out, &shoe.solid_triangles);
            put_u32(&mut out, shoe.hidden.len());
            for i in &shoe.hidden {
                out.extend_from_slice(&i.to_le_bytes());
            }
        }
        out
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, PackError> {
        let invalid = |s: &str| PackError::Invalid(s.to_owned());
        let mut r = Reader { bytes, at: 0 };
        if r.take(8)? != MAGIC {
            return Err(PackError::BadMagic);
        }
        let provenance = r.string()?;
        let n = r.u32()? as usize;
        let positions = (0..n).map(|_| r.vec3()).collect::<Result<Vec<_>, _>>()?;
        let t = r.u32()? as usize;
        let triangles = (0..t)
            .map(|_| Ok([r.u32()?, r.u32()?, r.u32()?]))
            .collect::<Result<Vec<_>, PackError>>()?;
        if triangles.iter().flatten().any(|i| *i as usize >= n) {
            return Err(invalid("triangle index out of range"));
        }
        let j = r.u32()? as usize;
        let joints = (0..j).map(|_| r.vec3()).collect::<Result<Vec<_>, _>>()?;
        let b = r.u32()? as usize;
        if b > MAX_BONES {
            return Err(invalid("too many bones"));
        }
        let mut bones = Vec::with_capacity(b);
        for i in 0..b {
            let name = r.string()?;
            let (parent, head, tail) = (r.u32()?, r.u32()?, r.u32()?);
            let parent = (parent != NO_PARENT).then_some(parent);
            if parent.is_some_and(|p| p as usize >= i) {
                return Err(PackError::Invalid(format!(
                    "{name}: parent after its child"
                )));
            }
            if head as usize >= j || tail as usize >= j {
                return Err(PackError::Invalid(format!("{name}: joint out of range")));
            }
            bones.push(Bone {
                name,
                parent,
                head,
                tail,
            });
        }
        let mut weights = Vec::with_capacity(n);
        for _ in 0..n {
            let ids = r.take(4)?;
            let w = Influences {
                bones: [ids[0], ids[1], ids[2], ids[3]],
                weights: [r.f32()?, r.f32()?, r.f32()?, r.f32()?],
            };
            let mut used = w.bones.iter().zip(w.weights).filter(|(_, x)| *x != 0.0);
            if used.any(|(i, _)| *i as usize >= b) || w.weights.iter().any(|x| !x.is_finite()) {
                return Err(invalid("skin weight out of range"));
            }
            weights.push(w);
        }
        let count = r.u32()? as usize;
        let mut targets = Vec::with_capacity(count);
        for _ in 0..count {
            let name = r.string()?;
            let (vertices, offsets) = r.sparse(n, &name)?;
            let (joints, joint_offsets) = r.sparse(j, &name)?;
            targets.push(Target {
                name,
                vertices,
                offsets,
                joints,
                joint_offsets,
            });
        }
        let look = r.look(n)?;
        if r.at != bytes.len() {
            return Err(invalid("trailing bytes"));
        }
        Ok(Self {
            provenance,
            positions,
            triangles,
            joints,
            bones,
            weights,
            targets,
            look,
        })
    }
}

fn put_uv(out: &mut Vec<u8>, uv: [f32; 2]) {
    for c in uv {
        out.extend_from_slice(&c.to_le_bytes());
    }
}

fn put_triangles(out: &mut Vec<u8>, triangles: &[[u32; 3]]) {
    put_u32(out, triangles.len());
    for i in triangles.iter().flatten() {
        out.extend_from_slice(&i.to_le_bytes());
    }
}

fn put_u32(out: &mut Vec<u8>, n: usize) {
    out.extend_from_slice(&(n as u32).to_le_bytes());
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    put_u32(out, s.len());
    out.extend_from_slice(s.as_bytes());
}

fn put_vec3(out: &mut Vec<u8>, v: Vec3) {
    for c in v.to_array() {
        out.extend_from_slice(&c.to_le_bytes());
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], PackError> {
        let end = self.at.checked_add(n).ok_or(PackError::Truncated)?;
        let slice = self.bytes.get(self.at..end).ok_or(PackError::Truncated)?;
        self.at = end;
        Ok(slice)
    }

    fn u32(&mut self) -> Result<u32, PackError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn f32(&mut self) -> Result<f32, PackError> {
        Ok(f32::from_bits(self.u32()?))
    }

    fn vec3(&mut self) -> Result<Vec3, PackError> {
        Ok(Vec3::new(self.f32()?, self.f32()?, self.f32()?))
    }

    fn string(&mut self) -> Result<String, PackError> {
        let n = self.u32()? as usize;
        String::from_utf8(self.take(n)?.to_vec())
            .map_err(|_| PackError::Invalid("non-utf8 text".into()))
    }

    fn uv(&mut self) -> Result<[f32; 2], PackError> {
        Ok([self.f32()?, self.f32()?])
    }

    /// A count, then triangles indexing below `limit`.
    fn triangles(&mut self, limit: usize) -> Result<Vec<[u32; 3]>, PackError> {
        let n = self.u32()? as usize;
        let mut out = Vec::with_capacity(n.min(self.bytes.len() / 12));
        for _ in 0..n {
            let t = [self.u32()?, self.u32()?, self.u32()?];
            if t.iter().any(|i| *i as usize >= limit) {
                return Err(PackError::Invalid("look: index out of range".into()));
            }
            out.push(t);
        }
        Ok(out)
    }

    /// The look, on a body of `n` vertices.
    fn look(&mut self, n: usize) -> Result<Look, PackError> {
        let invalid = || PackError::Invalid("look: index out of range".into());
        let u = self.u32()? as usize;
        let mut look = Look::default();
        for _ in 0..u {
            let v = self.u32()?;
            if v as usize >= n {
                return Err(invalid());
            }
            look.vertices.push(v);
            look.uvs.push(self.uv()?);
        }
        look.triangles = self.triangles(u)?;
        let eyes = self.u32()? as usize;
        for _ in 0..eyes.min(8) {
            let r = self.u32()? as usize;
            let ring = (0..r).map(|_| self.u32()).collect::<Result<Vec<_>, _>>()?;
            let frame = [self.u32()?, self.u32()?, self.u32()?];
            if ring.iter().any(|i| *i as usize >= n) || frame.iter().any(|i| *i as usize >= r) {
                return Err(invalid());
            }
            let p = self.u32()? as usize;
            let mut eye = Eye {
                ring,
                frame,
                ..Eye::default()
            };
            for _ in 0..p {
                eye.points.push(self.vec3()?);
                eye.uvs.push(self.uv()?);
            }
            eye.triangles = self.triangles(p)?;
            look.eyes.push(eye);
        }
        if eyes > 8 {
            return Err(PackError::Invalid("look: too many eyes".into()));
        }
        look.head = [self.u32()?, self.u32()?, self.u32()?];
        if look.head.iter().any(|i| *i as usize >= n) {
            return Err(invalid());
        }
        (look.expression_vertices, look.expression_offsets) = self.sparse(n, "expression")?;
        let proxies = self.u32()? as usize;
        for _ in 0..proxies.min(64) {
            let mut proxy = Proxy {
                name: self.string()?,
                ..Proxy::default()
            };
            let p = self.u32()? as usize;
            for _ in 0..p {
                let a = [self.u32()?, self.u32()?, self.u32()?];
                if a.iter().any(|i| *i as usize >= n) {
                    return Err(invalid());
                }
                proxy.anchors.push(a);
                proxy.weights.push(self.vec3()?.to_array());
                proxy.offsets.push(self.vec3()?);
                proxy.uvs.push(self.uv()?);
            }
            proxy.triangles = self.triangles(p)?;
            look.proxies.push(proxy);
        }
        if proxies > 64 {
            return Err(PackError::Invalid("look: too many proxies".into()));
        }
        let shoes = self.u32()? as usize;
        if shoes > 64 {
            return Err(PackError::Invalid("look: too many shoes".into()));
        }
        for _ in 0..shoes {
            let mut shoe = Shoe {
                name: self.string()?,
                ..Shoe::default()
            };
            let p = self.u32()? as usize;
            for _ in 0..p {
                shoe.points.push(self.vec3()?);
                shoe.uvs.push(self.uv()?);
                shoe.on_foot.push(self.f32()?);
                shoe.anchors.push(self.u32()?);
            }
            shoe.triangles = self.triangles(p)?;
            let s = self.u32()? as usize;
            for _ in 0..s {
                shoe.solid.push(self.vec3()?);
                shoe.solid_on_foot.push(self.f32()?);
            }
            shoe.solid_triangles = self.triangles(s)?;
            for _ in 0..self.u32()? {
                shoe.hidden.push(self.u32()?);
            }
            let mut vertices = shoe.hidden.iter().chain(&shoe.anchors);
            if vertices.any(|i| *i as usize >= n) {
                return Err(invalid());
            }
            look.shoes.push(shoe);
        }
        Ok(look)
    }

    /// A count, then (index below `limit`, offset) pairs.
    fn sparse(&mut self, limit: usize, name: &str) -> Result<(Vec<u32>, Vec<Vec3>), PackError> {
        let m = self.u32()? as usize;
        let mut indices = Vec::with_capacity(m.min(limit));
        let mut offsets = Vec::with_capacity(m.min(limit));
        for _ in 0..m {
            let i = self.u32()?;
            if i as usize >= limit {
                return Err(PackError::Invalid(format!("{name}: index out of range")));
            }
            indices.push(i);
            offsets.push(self.vec3()?);
        }
        Ok((indices, offsets))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_eye_follows_its_socket() {
        let eye = Eye {
            ring: vec![0, 1, 2, 3],
            frame: [0, 1, 2],
            points: vec![Vec3::new(0.0, 0.0, 0.5)],
            ..Eye::default()
        };
        let socket = [Vec3::X, Vec3::Y, -Vec3::X, -Vec3::Y];
        let at = eye.place(&socket).unwrap();
        // Out of the socket's plane, half its radius away.
        assert!(at[0].distance(Vec3::new(0.0, 0.0, 0.5)) < 1e-6, "{}", at[0]);
        // The socket moved, turned and grown: the eye with it.
        let turn = glam::Quat::from_rotation_y(0.7);
        let moved: Vec<Vec3> = socket
            .iter()
            .map(|p| turn * (*p * 2.0) + Vec3::ONE)
            .collect();
        let again = eye.place(&moved).unwrap();
        assert!(again[0].distance(turn * (at[0] * 2.0) + Vec3::ONE) < 1e-5);
        assert_eq!(eye.place(&socket[..2]), None);
    }

    #[test]
    fn a_proxy_and_the_expression_follow_the_head() {
        let look = Look {
            head: [0, 1, 2],
            expression_vertices: vec![3],
            expression_offsets: vec![Vec3::new(0.0, 0.0, 0.1)],
            ..Look::default()
        };
        // Temples 2 apart, the crown above their middle.
        let head = [Vec3::X, -Vec3::X, Vec3::Y, Vec3::ZERO];
        let (width, axes) = look.head_frame(&head).unwrap();
        assert_eq!((width, axes), (2.0, [Vec3::X, Vec3::Y, Vec3::Z]));
        let proxy = Proxy {
            anchors: vec![[0, 1, 2]],
            weights: vec![[0.5, 0.5, 0.0]],
            offsets: vec![Vec3::new(0.0, 0.25, 0.0)],
            ..Proxy::default()
        };
        assert_eq!(proxy.place(&head, (width, axes)).unwrap(), [Vec3::Y * 0.5]);
        // The head turned and grown: the point and the face with it.
        let turn = glam::Quat::from_rotation_y(0.7);
        let mut moved: Vec<Vec3> = head.iter().map(|p| turn * (*p * 3.0)).collect();
        let frame = look.head_frame(&moved).unwrap();
        let at = proxy.place(&moved, frame).unwrap();
        assert!(at[0].distance(turn * (Vec3::Y * 1.5)) < 1e-5, "{}", at[0]);
        look.express(&mut moved);
        assert!(moved[3].distance(turn * Vec3::new(0.0, 0.0, 0.6)) < 1e-5);
    }

    #[test]
    fn round_trip_and_validation() {
        let pack = BodyPack {
            provenance: "test".into(),
            positions: vec![Vec3::ZERO, Vec3::X, Vec3::Y],
            triangles: vec![[0, 1, 2]],
            joints: vec![Vec3::ZERO, Vec3::Y],
            bones: vec![Bone {
                name: "root".into(),
                parent: None,
                head: 0,
                tail: 1,
            }],
            weights: vec![
                Influences {
                    bones: [0; 4],
                    weights: [1.0, 0.0, 0.0, 0.0],
                };
                3
            ],
            targets: vec![Target {
                name: "t".into(),
                vertices: vec![2],
                offsets: vec![Vec3::Z],
                joints: vec![1],
                joint_offsets: vec![Vec3::X],
            }],
            look: Look {
                vertices: vec![0, 1, 2, 2],
                uvs: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]],
                triangles: vec![[0, 1, 3]],
                eyes: vec![Eye {
                    ring: vec![0, 1, 2],
                    frame: [0, 1, 2],
                    points: vec![Vec3::Z],
                    uvs: vec![[0.5, 0.5]],
                    triangles: vec![[0, 0, 0]],
                }],
                head: [0, 1, 2],
                expression_vertices: vec![1],
                expression_offsets: vec![Vec3::Y],
                proxies: vec![Proxy {
                    name: "hair".into(),
                    anchors: vec![[0, 1, 2]],
                    weights: vec![[0.5, 0.25, 0.25]],
                    offsets: vec![Vec3::Z],
                    uvs: vec![[0.5, 0.5]],
                    triangles: vec![[0, 0, 0]],
                }],
                shoes: vec![Shoe {
                    name: "shoes".into(),
                    points: vec![Vec3::X],
                    uvs: vec![[0.5, 0.5]],
                    on_foot: vec![0.25],
                    anchors: vec![1],
                    triangles: vec![[0, 0, 0]],
                    solid: vec![Vec3::Y],
                    solid_on_foot: vec![0.75],
                    solid_triangles: vec![[0, 0, 0]],
                    hidden: vec![2],
                }],
            },
        };
        let bytes = pack.to_bytes();
        assert_eq!(BodyPack::from_bytes(&bytes), Ok(pack.clone()));
        assert_eq!(BodyPack::from_bytes(b"nope"), Err(PackError::Truncated));
        assert_eq!(BodyPack::from_bytes(b"XXXXXXXX"), Err(PackError::BadMagic));
        assert_eq!(
            BodyPack::from_bytes(&bytes[..bytes.len() - 1]),
            Err(PackError::Truncated)
        );
        let mut orphan = pack;
        orphan.bones[0].parent = Some(0);
        assert!(matches!(
            BodyPack::from_bytes(&orphan.to_bytes()),
            Err(PackError::Invalid(_))
        ));
    }
}
