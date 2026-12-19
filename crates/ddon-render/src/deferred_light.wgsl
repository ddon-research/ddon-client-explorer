// Fullscreen light pre-pass lighting shader reading G-buffer RT0 + reversed-Z depth
// and writing diffuse RGB + specular luminance into `light_accum0` (Rgba16Float).

const MAX_LIGHTS: u32 = 16u;

struct DeferredLightEntry {
    // xyz = direction (directional) or world position (point); w = 0.0 dir, 1.0 point
    pos_or_dir: vec4<f32>,
    // rgb = linear light color; w = attenuation start radius (point)
    color_start: vec4<f32>,
    // x = attenuation end radius (point)
    params: vec4<f32>,
}

struct DeferredLightUniforms {
    view_inv: mat4x4<f32>,
    view_proj_inv: mat4x4<f32>,
    camera_pos: vec4<f32>,
    // xy = fScreenInverseSize, z = fHalfLambertBlendCoeff, w = unused
    screen_and_brdf: vec4<f32>,
    // x = active light count
    counts: vec4<u32>,
    lights: array<DeferredLightEntry, 16>,
}

@group(0) @binding(0) var g_rt0: texture_2d<f32>;
@group(0) @binding(1) var g_depth: texture_depth_2d;
@group(0) @binding(2) var<uniform> u: DeferredLightUniforms;

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOut {
    let x = f32((index << 1u) & 2u);
    let y = f32(index & 2u);
    var out: VertexOut;
    out.clip = vec4<f32>(x * 2.0 - 1.0, y * 2.0 - 1.0, 0.0, 1.0);
    return out;
}

fn decode_gbuffer_normal(enc: vec2<f32>) -> vec3<f32> {
    let a = enc * 4.0 - 2.0;
    let f = dot(a, a);
    let g = sqrt(max(1.0 - f * 0.25, 0.0));
    return vec3<f32>(a * g, 1.0 - f * 0.5);
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let coord = vec2<i32>(in.clip.xy);
    let depth = textureLoad(g_depth, coord, 0);
    if depth <= 0.0 {
        return vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }

    let rt0 = textureLoad(g_rt0, coord, 0);
    let n_view = decode_gbuffer_normal(rt0.xy);
    let n_world = normalize((u.view_inv * vec4<f32>(n_view, 0.0)).xyz);

    let uv = in.clip.xy * u.screen_and_brdf.xy;
    let ndc = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth, 1.0);
    let world_h = u.view_proj_inv * ndc;
    let world_pos = world_h.xyz / world_h.w;
    let view_dir = normalize(u.camera_pos.xyz - world_pos);

    let specular_power = max(exp(rt0.z * 8.0), 1.0);
    let half_lambert = step(0.5, rt0.w);
    let hl_coeff = u.screen_and_brdf.z;
    let count = min(u.counts.x, MAX_LIGHTS);

    var diffuse_accum = vec3<f32>(0.0);
    var specular_accum = vec3<f32>(0.0);

    for (var i = 0u; i < count; i = i + 1u) {
        let entry = u.lights[i];
        var l: vec3<f32>;
        var atten = 1.0;
        if entry.pos_or_dir.w < 0.5 {
            l = normalize(entry.pos_or_dir.xyz);
        } else {
            let to_light = entry.pos_or_dir.xyz - world_pos;
            let dist = length(to_light);
            l = to_light / max(dist, 1.0e-4);
            let start = entry.color_start.w;
            let end = entry.params.x;
            if end > start {
                atten = 1.0 - smoothstep(start, end, dist);
            } else if end > 0.0 {
                atten = select(0.0, 1.0, dist <= end);
            }
        }
        let raw_ndotl = dot(n_world, l);
        let ndotl_full = max(raw_ndotl, 0.0);
        let half_base = max(raw_ndotl * 0.5 + 0.5, 0.0);
        let ndotl_half = mix(ndotl_full, half_base * half_base, hl_coeff);
        let ndotl = mix(ndotl_full, ndotl_half, half_lambert);
        let light_rgb = entry.color_start.rgb;
        diffuse_accum += light_rgb * (ndotl * atten);

        if raw_ndotl > 0.0 {
            let hs = l + view_dir;
            let hl = length(hs);
            let h = select(n_world, hs / max(hl, 1.0e-6), hl > 1.0e-6);
            let ndoth = max(dot(n_world, h), 0.0);
            let spec = pow(ndoth, specular_power) * atten;
            specular_accum += light_rgb * spec;
        }
    }

    let spec_luma = dot(specular_accum, vec3<f32>(0.2126, 0.7152, 0.0722));
    return vec4<f32>(diffuse_accum, spec_luma);
}
