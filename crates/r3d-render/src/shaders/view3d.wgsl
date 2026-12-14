// 3D view: backdrop gradient, ground with contact shadow, and surfaces
// (cloth, avatar) with a soft wrapped diffuse, a sheen term and a GGX
// specular lobe from the key light. A fabric's relief bends the normal.
// Colours arrive in sRGB; lighting happens in linear space; output is
// sRGB-encoded.

struct Globals {
    view_proj: mat4x4<f32>,
    eye: vec4<f32>,
    sky_top: vec4<f32>,
    sky_bottom: vec4<f32>,
    ground: vec4<f32>,
};
@group(0) @binding(0) var<uniform> g: Globals;

struct Material {
    // Colour; how much the cloth hides, seen face on (1: opaque)
    base: vec4<f32>,
    sheen: vec4<f32>,
    // x: sheen amount; y: 1 to use the vertex colours (a fit map); z: 1
    // to draw the print (its colours times the base); w: 1 to cut out
    // the print's transparent texels and light the back as the front
    // (hair cards)
    params: vec4<f32>,
    // x: roughness (times the relief map's alpha); y: specular strength;
    // z: relief strength; w: 1 to draw the relief
    surface: vec4<f32>,
};
@group(1) @binding(0) var<uniform> m: Material;
// The surface's print (white without one), repeating, mip-mapped.
@group(2) @binding(0) var print_texture: texture_2d<f32>;
@group(2) @binding(1) var print_sampler: sampler;
// The surface's relief (flat without one): the normal in RGB (glTF's
// encoding, green toward the image's top), the roughness in alpha;
// repeating, mip-mapped by averaging the vectors.
@group(3) @binding(0) var relief_texture: texture_2d<f32>;
@group(3) @binding(1) var relief_sampler: sampler;

const PI: f32 = 3.14159265;

fn lin(c: vec3<f32>) -> vec3<f32> {
    return pow(c, vec3<f32>(2.2));
}

fn srgb(c: vec3<f32>) -> vec3<f32> {
    return pow(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2));
}

struct BackdropOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) t: f32,
};

@vertex
fn vs_backdrop(@builtin(vertex_index) i: u32) -> BackdropOut {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: BackdropOut;
    o.pos = vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
    o.t = uv.y;
    return o;
}

@fragment
fn fs_backdrop(i: BackdropOut) -> @location(0) vec4<f32> {
    return vec4<f32>(mix(g.sky_bottom.rgb, g.sky_top.rgb, clamp(i.t, 0.0, 1.0)), 1.0);
}

struct GroundOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) xz: vec2<f32>,
};

@vertex
fn vs_ground(@builtin(vertex_index) i: u32) -> GroundOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let c = corners[i] * 3.0;
    var o: GroundOut;
    o.pos = g.view_proj * vec4<f32>(c.x, 0.0, c.y, 1.0);
    o.xz = c;
    return o;
}

@fragment
fn fs_ground(i: GroundOut) -> @location(0) vec4<f32> {
    let d = length(i.xz);
    let fade = 1.0 - smoothstep(0.9, 3.0, d);
    let shadow = 1.0 - 0.28 * (1.0 - smoothstep(0.05, 0.6, d));
    return vec4<f32>(g.ground.rgb * shadow, fade);
}

struct SurfaceIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) relief_uv: vec2<f32>,
};

struct SurfaceOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) relief_uv: vec2<f32>,
};

@vertex
fn vs_surface(v: SurfaceIn) -> SurfaceOut {
    var o: SurfaceOut;
    o.clip = g.view_proj * vec4<f32>(v.pos, 1.0);
    o.world = v.pos;
    o.normal = v.normal;
    o.color = v.color;
    o.uv = v.uv;
    o.relief_uv = v.relief_uv;
    return o;
}

// The normal `n` bent by the relief map's vector `m` (decoded, xy scaled
// by the strength) in the frame the screen-space derivatives of the
// position and the relief's texture coordinates give (Schüler 2006,
// "Normal Mapping without Precomputed Tangents"): no tangents needed,
// and a cloth seen from behind gets its bumps turned inward with `n`.
fn bend(n: vec3<f32>, m: vec3<f32>, dp1: vec3<f32>, dp2: vec3<f32>, duv1: vec2<f32>, duv2: vec2<f32>) -> vec3<f32> {
    let dp2perp = cross(dp2, n);
    let dp1perp = cross(n, dp1);
    let t = dp2perp * duv1.x + dp1perp * duv2.x;
    // Along +v, down the image: the map's green points the other way.
    let b = dp2perp * duv1.y + dp1perp * duv2.y;
    let scale = inverseSqrt(max(max(dot(t, t), dot(b, b)), 1e-30));
    return normalize(t * (m.x * scale) - b * (m.y * scale) + n * m.z);
}

// GGX distribution (Walter et al. 2007) with alpha² `a2`.
fn ggx_d(a2: f32, nh: f32) -> f32 {
    let d = nh * nh * (a2 - 1.0) + 1.0;
    return a2 / (PI * d * d);
}

// Separable Smith shadowing for GGX.
fn smith_g1(a2: f32, nx: f32) -> f32 {
    return 2.0 * nx / (nx + sqrt(a2 + (1.0 - a2) * nx * nx));
}

@fragment
fn fs_surface(i: SurfaceOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // Sampled before any branch (derivatives need uniform control flow).
    let print = textureSample(print_texture, print_sampler, i.uv);
    let printed = print.rgb;
    let relief = textureSample(relief_texture, relief_sampler, i.relief_uv);
    let dp1 = dpdx(i.world);
    let dp2 = dpdy(i.world);
    let duv1 = dpdx(i.relief_uv);
    let duv2 = dpdy(i.relief_uv);
    let cutout = m.params.w > 0.5;
    if cutout && print.a < 0.5 {
        discard;
    }
    var n = normalize(i.normal);
    if !front {
        n = -n;
    }
    let v = normalize(g.eye.xyz - i.world);
    // A sheer cloth lets through, between its threads, the share
    // `openness` face on; at a slant the light crosses 1/cos times as
    // much of it (Beer-Lambert), so folds and edges look denser.
    let openness = 1.0 - m.base.a;
    let through = pow(openness, 1.0 / max(abs(dot(n, v)), 0.05));
    // GGX alpha (roughness²) of the specular lobe.
    var alpha = max(m.surface.x * m.surface.x, 0.02);
    if m.surface.w > 0.5 {
        let raw = relief.xyz * 2.0 - 1.0;
        let strength = m.surface.z;
        n = bend(n, vec3<f32>(raw.xy * strength, raw.z), dp1, dp2, duv1, duv2);
        let rough = m.surface.x * relief.a;
        alpha = max(rough * rough, 0.02);
        // Where the pixel covers many threads the averaged normal is
        // shorter: widen the lobe by Toksvig's factor (Toksvig 2005,
        // "Mipmapping Normal Maps"), through the Blinn-Phong exponent
        // s = 2/alpha² - 2 that matches this alpha.
        let len = clamp(1.0 - (1.0 - length(raw)) * min(strength, 1.0), 0.05, 1.0);
        let s = 2.0 / (alpha * alpha) - 2.0;
        let ft = len / (len + s * (1.0 - len));
        alpha = sqrt(2.0 / (ft * s + 2.0));
    }
    // Studio lights: key high on the left, soft fill low on the right.
    let key = normalize(vec3<f32>(-0.6, 0.7, 0.4));
    let fill = normalize(vec3<f32>(0.8, 0.2, 0.35));
    let rim = normalize(vec3<f32>(-0.2, 0.4, -0.9));
    var base = select(lin(m.base.rgb), lin(i.color.rgb), m.params.y > 0.5);
    if m.params.z > 0.5 {
        base = base * lin(printed);
    }
    let hemi = mix(lin(g.ground.rgb) * 0.35, lin(g.sky_top.rgb), n.y * 0.5 + 0.5);
    // Slightly wrapped diffuse: fabric scatters a little past the
    // terminator, but folds must keep their shading.
    let wrap = 0.15;
    let kd = max((dot(n, key) + wrap) / (1.0 + wrap), 0.0);
    let fd = max((dot(n, fill) + wrap) / (1.0 + wrap), 0.0);
    let nv = clamp(dot(n, v), 0.0, 1.0);
    // Sheen: fibres catch light at grazing angles.
    let sheen = pow(1.0 - nv, 5.0) * 0.45 + pow(max(dot(n, rim), 0.0), 2.0) * 0.12;
    var c = base * (kd * 1.25 + fd * 0.22 + hemi * 0.18) + lin(m.sheen.rgb) * sheen * m.params.x;
    // Specular from the key light: GGX with Smith shadowing and Schlick's
    // Fresnel (F0 = 0.04 times the fabric's strength), as the photo's
    // lobe; the key's irradiance is the diffuse's 1.25 times pi.
    let nl = dot(n, key);
    if m.surface.y > 0.0 && nl > 0.0 && nv > 0.0 {
        let h = normalize(key + v);
        let a2 = alpha * alpha;
        let f = (0.04 + 0.96 * pow(1.0 - max(dot(v, h), 0.0), 5.0)) * m.surface.y;
        let spec = ggx_d(a2, max(dot(n, h), 0.0)) * smith_g1(a2, nv) * smith_g1(a2, nl) * f / (4.0 * nv);
        c += vec3<f32>(spec * 1.25 * PI);
    }
    if !front && !cutout {
        // The inside of a garment is darker, unless light comes through.
        c = c * mix(0.55, 1.0, openness);
    }
    // ACES-like filmic curve (Narkowicz fit).
    c = clamp((c * (2.51 * c + 0.03)) / (c * (2.43 * c + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(srgb(c), 1.0 - through);
}
