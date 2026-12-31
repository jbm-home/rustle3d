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
    // World to the key light's shadow map.
    light_proj: mat4x4<f32>,
    // Direction to the key light.
    key: vec4<f32>,
    // xy: radius of the shadows' soft edge on the map; z: the ground's height.
    shadow: vec4<f32>,
};
@group(0) @binding(0) var<uniform> g: Globals;
// Depths seen from the key light (surfaces only).
@group(0) @binding(1) var shadow_map: texture_depth_2d;
@group(0) @binding(2) var shadow_sampler: sampler_comparison;

struct Material {
    // Colour; how much the cloth hides, seen face on (1: opaque)
    base: vec4<f32>,
    // Colour; how spread a pile's sheen is.
    sheen: vec4<f32>,
    // x: sheen amount; y: 1 to use the vertex colours (a fit map); z: 1
    // to draw the print (its colours times the base), 2 when it is a
    // lace, open where the print is transparent; w: how it answers
    // light (HAIR, SKIN, EYE, PILE, COAT; 0: cloth)
    params: vec4<f32>,
    // x: roughness (times the relief map's alpha); y: specular strength;
    // z: relief strength; w: 1 to draw the relief
    surface: vec4<f32>,
    // An image over a surface already drawn: its coordinates (0 to 1)
    // are x·u + y·v + z of the print's, from the first then the second;
    // overlay_u.w: 1 to draw it
    overlay_u: vec4<f32>,
    overlay_v: vec4<f32>,
};
@group(1) @binding(0) var<storage, read> materials: array<Material>;
// The fragment's own, set first thing.
var<private> m: Material;
// The surface's print (white without one), repeating, mip-mapped; or the
// image over it, whose edge carries on.
@group(2) @binding(0) var print_texture: texture_2d<f32>;
@group(2) @binding(1) var print_sampler: sampler;
// The surface's relief (flat without one): the normal in RGB (glTF's
// encoding, green toward the image's top), the roughness in alpha;
// repeating, mip-mapped by averaging the vectors.
@group(3) @binding(0) var relief_texture: texture_2d<f32>;
@group(3) @binding(1) var relief_sampler: sampler;

const PI: f32 = 3.14159265;
const HAIR: i32 = 1;
const SKIN: i32 = 2;
const EYE: i32 = 3;
const PILE: i32 = 4;
const COAT: i32 = 5;

fn lin(c: vec3<f32>) -> vec3<f32> {
    return pow(c, vec3<f32>(2.2));
}

fn srgb(c: vec3<f32>) -> vec3<f32> {
    return pow(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2));
}

// ACES-like filmic curve (Narkowicz fit).
fn filmic(c: vec3<f32>) -> vec3<f32> {
    return clamp((c * (2.51 * c + 0.03)) / (c * (2.43 * c + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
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
    o.pos = g.view_proj * vec4<f32>(c.x, g.shadow.z, c.y, 1.0);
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
    @location(5) material: u32,
};

struct SurfaceOut {
    // The same for an overlay as for its surface.
    @builtin(position) @invariant clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) relief_uv: vec2<f32>,
    @location(5) @interpolate(flat) material: u32,
};

// `layer`: from a surface's material to the one of an image over it.
@vertex
fn vs_surface(v: SurfaceIn, @builtin(instance_index) layer: u32) -> SurfaceOut {
    var o: SurfaceOut;
    o.clip = g.view_proj * vec4<f32>(v.pos, 1.0);
    o.world = v.pos;
    o.normal = v.normal;
    o.color = v.color;
    o.uv = v.uv;
    o.relief_uv = v.relief_uv;
    o.material = v.material + layer;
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

struct ShadowOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) material: u32,
};

@vertex
fn vs_shadow(v: SurfaceIn) -> ShadowOut {
    var o: ShadowOut;
    o.clip = g.light_proj * vec4<f32>(v.pos, 1.0);
    o.uv = v.uv;
    o.material = v.material;
    return o;
}

@fragment
fn fs_shadow(i: ShadowOut) {
    m = materials[i.material];
    let a = textureSample(print_texture, print_sampler, i.uv).a;
    if i32(m.params.w) == HAIR && a < 0.5 {
        discard;
    }
}

// The share of the key light reaching `p`, whose outward normal is `n`:
// percentage-closer filtering (Reeves, Salesin and Cook 1987) over a
// disc of 16 taps laid on a Vogel spiral. The point is lifted off the
// surface so that it does not shadow itself.
fn key_visible(p: vec3<f32>, n: vec3<f32>) -> f32 {
    let q = (g.light_proj * vec4<f32>(p + n * 0.002 + g.key.xyz * 0.002, 1.0)).xyz;
    let at = vec2<f32>(q.x * 0.5 + 0.5, 0.5 - q.y * 0.5);
    var sum = 0.0;
    for (var k = 0; k < 16; k++) {
        let r = sqrt((f32(k) + 0.5) / 16.0);
        let a = f32(k) * 2.39996323;
        let tap = at + vec2<f32>(cos(a), sin(a)) * r * g.shadow.xy;
        sum += textureSampleCompareLevel(shadow_map, shadow_sampler, tap, q.z);
    }
    return sum / 16.0;
}

// GGX lobe of a light along `l` (Walter et al. 2007; Schlick's Fresnel
// from `f0`), times the cosine, per unit of irradiance over pi.
fn ggx(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, alpha: f32, f0: f32) -> f32 {
    let nl = dot(n, l);
    let nv = dot(n, v);
    if nl <= 0.0 || nv <= 0.0 {
        return 0.0;
    }
    let h = normalize(l + v);
    let a2 = alpha * alpha;
    let f = f0 + (1.0 - f0) * pow(1.0 - max(dot(v, h), 0.0), 5.0);
    return ggx_d(a2, max(dot(n, h), 0.0)) * smith_g1(a2, nv) * smith_g1(a2, nl) * f / (4.0 * nv) * PI;
}

// Diffuse light scattered under the skin: each channel wraps past the
// terminator by how far it travels in flesh (red the farthest), falling
// off faster in return; after the wrapped diffuse of Green, "Real-Time
// Approximations to Subsurface Scattering", GPU Gems (2004).
fn scattered(nl: f32) -> vec3<f32> {
    let w = vec3<f32>(0.42, 0.18, 0.10);
    return pow(max((vec3<f32>(nl) + w) / (1.0 + w), vec3<f32>(0.0)), 1.0 + w);
}

// Skin of colour `base`: scattered light, and the two specular lobes of
// its oily layer (d'Eon and Luebke, "Advanced Techniques for Realistic
// Real-Time Skin Rendering", GPU Gems 3, 2007; F0 = 0.028).
fn skin(base: vec3<f32>, n: vec3<f32>, v: vec3<f32>, fill: vec3<f32>, rim: vec3<f32>, hemi: vec3<f32>, lit: f32) -> vec3<f32> {
    let nl = dot(n, g.key.xyz);
    // A shadow's edge is warm: red light leaks into it under the skin.
    // Past the terminator the wrap alone fades the light out.
    let shade = mix(1.0, lit, smoothstep(0.0, 0.35, nl));
    let leak = pow(vec3<f32>(shade), vec3<f32>(0.75, 0.95, 1.0));
    var c = base * (scattered(nl) * leak * 1.1 + scattered(dot(n, fill)) * 0.3 + hemi * 0.24);
    let alpha = m.surface.x * m.surface.x;
    let gloss = mix(ggx(n, v, g.key.xyz, alpha, 0.028), ggx(n, v, g.key.xyz, alpha * 0.5, 0.028), 0.15);
    c += vec3<f32>(gloss * shade * 1.1 * m.surface.y);
    c += vec3<f32>((ggx(n, v, fill, alpha, 0.028) * 0.3 + ggx(n, v, rim, alpha, 0.028) * 0.2) * m.surface.y);
    return c;
}

// Hair of colour `base`, its strands along `t`: two highlights shifted
// along the strand, the second in the hair's colour (Kajiya and Kay
// 1989; Scheuermann, "Practical Real-Time Hair Rendering and Shading",
// SIGGRAPH 2004 sketches).
fn strand_gloss(t: vec3<f32>, l: vec3<f32>, v: vec3<f32>, power: f32) -> f32 {
    let th = dot(t, normalize(l + v));
    return smoothstep(-1.0, 0.0, th) * pow(sqrt(max(1.0 - th * th, 0.0)), power);
}

fn hair(base: vec3<f32>, n: vec3<f32>, t: vec3<f32>, v: vec3<f32>, fill: vec3<f32>, hemi: vec3<f32>, lit: f32) -> vec3<f32> {
    let nl = dot(n, g.key.xyz);
    let kd = clamp(mix(0.3, 1.0, nl), 0.0, 1.0);
    let fd = clamp(mix(0.3, 1.0, dot(n, fill)), 0.0, 1.0);
    let through = mix(0.25, 1.0, lit);
    var c = base * (kd * through * 1.1 + fd * 0.26 + hemi * 0.24);
    // Each strand, told by its brightness, shifts its highlight.
    let jitter = dot(base, vec3<f32>(0.3333)) - 0.15;
    let first = strand_gloss(normalize(t + n * (0.08 + jitter * 0.4)), g.key.xyz, v, 80.0);
    let second = strand_gloss(normalize(t + n * (-0.12 + jitter * 0.4)), g.key.xyz, v, 28.0);
    let facing = clamp(nl * 1.5 + 0.2, 0.0, 1.0) * lit;
    c += (vec3<f32>(0.10) * first + (base * 0.8 + 0.015) * second) * facing * m.surface.y;
    return c;
}

// Sheen of a pile's fibres lit along `l`, times the cosine, per unit of
// irradiance over pi: the "Charlie" distribution (Estevez and Kulla 2017)
// with the visibility of Neubelt and Pettineo 2013, as the photo's.
fn pile_sheen(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, roughness: f32) -> f32 {
    let nl = max(dot(n, l), 0.0);
    let nv = max(dot(n, v), 0.0);
    let nh = dot(n, normalize(l + v));
    let inv = 1.0 / max(roughness * roughness, 0.01);
    let d = (2.0 + inv) * pow(max(1.0 - nh * nh, 1e-7), inv * 0.5) / (2.0 * PI);
    return d / max(4.0 * (nl + nv - nl * nv), 1e-3) * nl * PI;
}

@fragment
fn fs_surface(i: SurfaceOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    m = materials[i.material];
    // Sampled before any branch (derivatives need uniform control flow).
    let over = m.overlay_u.w > 0.5;
    let on_image = vec2<f32>(
        dot(m.overlay_u.xyz, vec3<f32>(i.uv, 1.0)),
        dot(m.overlay_v.xyz, vec3<f32>(i.uv, 1.0)),
    );
    let print = textureSample(print_texture, print_sampler, select(i.uv, on_image, over));
    // How far inside the image, in pixels of the view.
    let inside = min(on_image, 1.0 - on_image) / max(fwidth(on_image), vec2<f32>(1e-6));
    let printed = print.rgb;
    let relief = textureSample(relief_texture, relief_sampler, i.relief_uv);
    let dp1 = dpdx(i.world);
    let dp2 = dpdy(i.world);
    let duv1 = dpdx(i.relief_uv);
    let duv2 = dpdy(i.relief_uv);
    let duv_x = dpdx(i.uv);
    let duv_y = dpdy(i.uv);
    let edge = fwidth(print.a);
    let model = i32(m.params.w);
    // Hair: the image's alpha, sharpened to an edge a pixel wide, says
    // how many samples it covers. Averaged down, thin strands would
    // fall under the cut: the alpha grows with the mip level (Golus,
    // "Anti-aliased Alpha Test: The Esoteric Alpha To Coverage", 2017).
    var coverage = 1.0;
    if over {
        // The outside only, softened over a pixel at the image's edge.
        coverage = print.a * clamp(min(inside.x, inside.y) + 0.5, 0.0, 1.0);
        if !front || coverage <= 0.0 {
            discard;
        }
    }
    if model == HAIR {
        let size = vec2<f32>(textureDimensions(print_texture));
        let footprint = max(dot(duv_x * size, duv_x * size), dot(duv_y * size, duv_y * size));
        let level = max(0.5 * log2(max(footprint, 1e-8)), 0.0);
        coverage = clamp((print.a * (1.0 + level * 0.25) - 0.5) / max(edge, 1e-4) + 0.5, 0.0, 1.0);
        if coverage <= 0.0 {
            discard;
        }
    }
    var n = normalize(i.normal);
    if !front {
        n = -n;
    }
    let v = normalize(g.eye.xyz - i.world);
    // A sheer cloth lets through, between its threads, the share
    // `openness` face on; at a slant the light crosses 1/cos times as
    // much of it (Beer-Lambert), so folds and edges look denser.
    // A lace's is its motif's there; from afar, where the mip-maps
    // average it, the whole cloth's, so that it does not flicker.
    let openness = 1.0 - select(m.base.a, print.a, m.params.z > 1.5);
    let through = pow(openness, 1.0 / max(abs(dot(n, v)), 0.05));
    // GGX alpha (roughness²) of the specular lobe.
    var alpha = max(m.surface.x * m.surface.x, 0.02);
    var pile = m.sheen.a;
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
        // A pile's sheen widens with the normals' spread too.
        pile = min(sqrt(pile * pile + 2.0 * (1.0 - len)), 1.0);
    }
    // Studio lights: key high on the left, soft fill low on the right.
    let key = g.key.xyz;
    let fill = normalize(vec3<f32>(0.8, 0.2, 0.35));
    let rim = normalize(vec3<f32>(-0.2, 0.4, -0.9));
    var base = select(lin(m.base.rgb), lin(i.color.rgb), m.params.y > 0.5);
    if m.params.z > 0.5 {
        base = base * lin(printed);
    }
    let hemi = mix(lin(g.ground.rgb) * 0.35, lin(g.sky_top.rgb), n.y * 0.5 + 0.5);
    if model != 0 && model != PILE && model != COAT {
        let lit = key_visible(i.world, n);
        var lighted: vec3<f32>;
        if model == SKIN {
            lighted = skin(base, n, v, fill, rim, hemi, lit);
        } else if model == HAIR {
            // The strands run along the image's v.
            let t = cross(dp2, n) * duv_x.y + cross(n, dp1) * duv_y.y;
            let strand = t * inverseSqrt(max(dot(t, t), 1e-30));
            lighted = hair(base, n, strand, v, fill, hemi, lit);
        } else {
            // The lids and the socket dim the white of the eye.
            let kd = max(dot(n, key), 0.0) * lit;
            lighted = base * (kd * 0.8 + max(dot(n, fill), 0.0) * 0.3 + hemi * 0.4);
            // The soft boxes' catch lights: lids hide little of them.
            let catch_light = ggx(n, v, key, alpha, 0.04) * max(lit, 0.5) + ggx(n, v, fill, alpha, 0.04) * 0.4;
            lighted += vec3<f32>(catch_light * m.surface.y);
        }
        return vec4<f32>(srgb(filmic(lighted)), coverage);
    }
    // Slightly wrapped diffuse: fabric scatters a little past the
    // terminator, but folds must keep their shading.
    let wrap = 0.15;
    let kd = max((dot(n, key) + wrap) / (1.0 + wrap), 0.0);
    let fd = max((dot(n, fill) + wrap) / (1.0 + wrap), 0.0);
    let nv = clamp(dot(n, v), 0.0, 1.0);
    // Sheen: fibres catch light at grazing angles.
    let sheen = pow(1.0 - nv, 5.0) * 0.45 + pow(max(dot(n, rim), 0.0), 2.0) * 0.12;
    var c = base * (kd * 1.25 + fd * 0.22 + hemi * 0.18);
    if model == PILE {
        // The fibres' tips hide the ground seen face on.
        let halo = pile_sheen(n, v, key, pile) * 1.25 + pile_sheen(n, v, fill, pile) * 0.22
            + pile_sheen(n, v, rim, pile) * 0.3;
        let amount = m.params.x / 1.6;
        c = c * (1.0 - 0.5 * amount * nv) + lin(m.sheen.rgb) * halo * amount;
    } else {
        c += lin(m.sheen.rgb) * sheen * m.params.x;
    }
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
    if model == COAT {
        // The room mirrored in the finish: the two other lights, and the
        // backdrop from the ground up to the sky, blurred by the
        // roughness (Schlick's Fresnel, which a rough surface dulls).
        let sharp = 1.0 - alpha;
        let up = smoothstep(-alpha - 0.05, alpha + 0.05, reflect(-v, n).y);
        let room = mix(lin(g.ground.rgb) * 0.25, lin(g.sky_top.rgb), up);
        let mirrored = 0.04 + (sharp - 0.04) * pow(1.0 - nv, 5.0);
        c += (room * mirrored
            + vec3<f32>(ggx(n, v, fill, alpha, 0.04) * 0.4 + ggx(n, v, rim, alpha, 0.04) * 0.4)) * m.surface.y;
    }
    if !front {
        // The inside of a garment is darker, unless light comes through.
        c = c * mix(0.55, 1.0, openness);
    }
    return vec4<f32>(srgb(filmic(c)), (1.0 - through) * coverage);
}
