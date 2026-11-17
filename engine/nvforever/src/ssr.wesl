// Screen-space reflections (ssr.rs, the `ssr` graphics switch; enhanced graphics,
// docs/design/graphics-enhanced.md §3.16). Entry `march` runs at half resolution: for each
// 2 x 2 block of the picture it takes the depth, the normal the depths around it give, and
// marches the reflected view ray through the depth prepass until it crosses a surface
// behind; there it refines the crossing and takes the picture's colour. Entry `composite`
// mixes that reflection into the picture where the surface's material mark (nvf_assets
// ssr_mark.rs), the Fresnel term and the march's trust allow. An engineering choice, not
// the original game's rule.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import nvf_assets::first_person_depth::unsqueeze;

struct Ssr {
    // x: how far a ray marches (game units), y: how far behind a surface a hit may be,
    // z: the most of the picture a reflection may replace, w: the distance it fades from.
    params: vec4<f32>,
    // x, y: the projection's x and y scale (clip_from_view[0][0], [1][1]); z: its near
    // plane; w: the march's first stride (game units).
    proj: vec4<f32>,
}

@if(MULTISAMPLED) @group(0) @binding(0) var depth: texture_depth_multisampled_2d;
@if(!MULTISAMPLED) @group(0) @binding(0) var depth: texture_depth_2d;
@group(0) @binding(1) var<uniform> ssr: Ssr;
@group(0) @binding(2) var screen: texture_2d<f32>;
@group(0) @binding(3) var screen_sampler: sampler;
// Half resolution: rgb the reflected colour, a how much of it may show.
@group(0) @binding(4) var reflection: texture_2d<f32>;

// The strides a ray may march, and the halvings of the stride a crossing is refined by
// (the CPU mirror and the reasons: ssr.rs STEPS, REFINE, FIRST_STEP, STEP_GROWTH).
const STEPS: i32 = 20;
const STEP_GROWTH: f32 = 1.28;
const REFINE: i32 = 4;
// Schlick's reflectance at normal incidence (ssr.rs F0).
const F0: f32 = 0.06;
// A ray that heads back towards the eye, or nearly along the picture, has nothing of the
// scene in front of it to reflect.
const MIN_FORWARD: f32 = 0.02;

fn dims() -> vec2<i32> {
    return vec2<i32>(textureDimensions(depth));
}

// The depth prepass's value at a pixel (reverse z: 0 is the far plane, the sky), the
// first-person arms and weapon at the depth they were squeezed from (nvf_assets
// nif_material.rs "First-person depth"). A multisampled depth is read at its first sample,
// as ssao.wesl does.
fn depth_at(p: vec2<i32>) -> f32 {
    return unsqueeze(textureLoad(depth, clamp(p, vec2(0), dims() - 1), 0));
}

// The view-space position of pixel `p` at depth value `d` (reverse infinite z:
// distance = near / d), looking down -z. As ssao.wesl.
fn view_pos(p: vec2<f32>, d: f32) -> vec3<f32> {
    let size = vec2<f32>(dims());
    let ndc = vec2(p.x / size.x * 2.0 - 1.0, 1.0 - p.y / size.y * 2.0);
    let z = ssr.proj.z / max(d, 1e-7);
    return vec3(ndc.x * z / ssr.proj.x, ndc.y * z / ssr.proj.y, -z);
}

// Where a view-space point lands on the picture, 0..1.
fn project(q: vec3<f32>) -> vec2<f32> {
    let z = max(-q.z, 1e-4);
    let ndc = vec2(q.x * ssr.proj.x / z, q.y * ssr.proj.y / z);
    return vec2(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
}

// The view-space normal at pixel `px` (depth value `d`) from the neighbouring depths: on
// each axis the side with the smaller step in depth, so a silhouette does not bend it
// (ssao.wesl `normal_at`).
fn normal_at(px: vec2<i32>, d: f32) -> vec3<f32> {
    let c = vec2<f32>(px) + 0.5;
    let p = view_pos(c, d);
    let l = view_pos(c + vec2(-1.0, 0.0), depth_at(px + vec2(-1, 0)));
    let r = view_pos(c + vec2(1.0, 0.0), depth_at(px + vec2(1, 0)));
    let u = view_pos(c + vec2(0.0, -1.0), depth_at(px + vec2(0, -1)));
    let b = view_pos(c + vec2(0.0, 1.0), depth_at(px + vec2(0, 1)));
    let dx = select(p - l, r - p, abs(r.z - p.z) < abs(p.z - l.z));
    let dy = select(p - u, b - p, abs(b.z - p.z) < abs(p.z - u.z));
    var n = normalize(cross(dx, dy));
    if dot(n, -p) < 0.0 {
        n = -n;
    }
    return n;
}

// How much of the picture the surface whose frame alpha is `a` may mirror (CPU mirror:
// nvf_assets ssr_mark.rs `decode`). 1.0 is no mark; 0.5..1.0 is a material that mirrors;
// anything else (the Pip-Boy screen's 0.25, a cut-out's coverage, NaN) is none of ours.
fn mirror_strength(a: f32) -> f32 {
    if a < 0.5 || a > 1.0 {
        return 0.0;
    }
    return clamp((1.0 - a) * 2.0, 0.0, 1.0);
}

// Schlick's Fresnel term (CPU mirror and the reasons: ssr.rs `fresnel`).
fn fresnel(cos: f32) -> f32 {
    let c = clamp(1.0 - cos, 0.0, 1.0);
    let c2 = c * c;
    return F0 + (1.0 - F0) * c2 * c2 * c;
}

@fragment
fn march(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let half = vec2<i32>(floor(in.position.xy));
    // The block's lower-right pixel: its 2 x 2 block is this texel.
    let px = half * 2 + vec2(1, 1);
    let d = depth_at(px);
    if d <= 0.0 {
        return vec4(0.0);
    }
    let size = vec2<f32>(dims());
    // The material's mark rides in the picture's alpha (nvf_assets ssr_mark.rs).
    let alpha = textureSampleLevel(screen, screen_sampler, (vec2<f32>(px) + 0.5) / size, 0.0).a;
    let mirror = mirror_strength(alpha);
    if mirror <= 0.0 {
        return vec4(0.0);
    }
    let p = view_pos(vec2<f32>(px) + 0.5, d);
    let n = normal_at(px, d);
    let v = normalize(-p);
    let cos = dot(n, v);
    if cos <= 0.0 {
        return vec4(0.0);
    }
    // The reflected view ray into the scene (the eye at the origin, looking down -z).
    let r = reflect(normalize(p), n);
    if r.z > -MIN_FORWARD {
        return vec4(0.0);
    }
    let weight = min(mirror * fresnel(cos), 1.0) * ssr.params.z;
    if weight <= 0.0 {
        return vec4(0.0);
    }
    var t0 = 0.0;
    var t = ssr.proj.w;
    var stride = ssr.proj.w;
    for (var i = 0; i < STEPS; i++) {
        if t > ssr.params.x {
            break;
        }
        let q = p + r * t;
        let uv = project(q);
        if any(uv < vec2(0.0)) || any(uv > vec2(1.0)) {
            break;
        }
        let sd = depth_at(vec2<i32>(uv * size));
        // How much the stride changes along the view axis: two samples of one flat surface
        // may be that far apart.
        let step_z = stride * max(-r.z, 0.0);
        if sd > 0.0 {
            let ray_z = -q.z;
            let scene_z = ssr.proj.z / sd;
            // The three cases of ssr.rs `reach`.
            if ray_z > scene_z {
                if ray_z - scene_z <= ssr.params.y + step_z {
                    // Refine the crossing between the last stride and this one.
                    var lo = t0;
                    var hi = t;
                    for (var k = 0; k < REFINE; k++) {
                        let m = 0.5 * (lo + hi);
                        let pm = p + r * m;
                        let um = clamp(project(pm), vec2(0.0), vec2(1.0));
                        let sm = depth_at(vec2<i32>(um * size));
                        if sm > 0.0 && -pm.z > ssr.proj.z / sm {
                            hi = m;
                        } else {
                            lo = m;
                        }
                    }
                    let uh = clamp(project(p + r * hi), vec2(0.0), vec2(1.0));
                    let colour = textureSampleLevel(screen, screen_sampler, uh, 0.0).rgb;
                    // Less trust at the picture's border and at the far end of the march.
                    let edge = min(min(uh.x, 1.0 - uh.x), min(uh.y, 1.0 - uh.y));
                    let trust = smoothstep(0.0, 0.05, edge) * (1.0 - smoothstep(ssr.params.w, ssr.params.x, hi));
                    return vec4(colour, weight * trust);
                }
                // Deeper than the thickness and the stride account for: the ray went behind
                // something (a silhouette). No reflection rather than a smeared one.
                break;
            }
        }
        t0 = t;
        stride *= STEP_GROWTH;
        t += stride;
    }
    return vec4(0.0);
}

@fragment
fn composite(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let src = textureSampleLevel(screen, screen_sampler, in.uv, 0.0);
    let px = vec2<i32>(floor(in.position.xy));
    let block = px >> vec2(1u);
    let texel = textureLoad(reflection, block, 0);
    if texel.a <= 0.0 {
        return src;
    }
    let d = depth_at(px);
    let dh = depth_at(block * 2 + vec2(1, 1));
    if d <= 0.0 || dh <= 0.0 {
        return src;
    }
    // A silhouette inside the 2 x 2 block would put a neighbour's reflection here: the
    // half-resolution texel must hold this pixel's own surface.
    let z = ssr.proj.z / d;
    let zh = ssr.proj.z / dh;
    if abs(z - zh) > 0.02 * z + 1.0 {
        return src;
    }
    return vec4(mix(src.rgb, texel.rgb, min(texel.a, ssr.params.z)), src.a);
}
