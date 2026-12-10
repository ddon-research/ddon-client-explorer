// One pass: each vertex already in world space, with Unlit, Lit, Shaded, and Normals modes.

struct PointLight {
    // xyz: world-space position; w: start attenuation radius.
    pos_start: vec4<f32>,
    // xyz: linear RGB color; w: end attenuation radius.
    color_end: vec4<f32>,
}

struct Frame {
    view_projection: mat4x4<f32>,
    // xyz: unit direction towards the key light; w: 0 Lit, 1 Normals, 2 Unlit, 3 Shaded.
    light: vec4<f32>,
    // xyz: world-space camera eye position; w: 0 default lighting, 1 stage lights active.
    camera_pos: vec4<f32>,
    // xyz: directional light color; w: number of active point lights (0..32).
    dir_color: vec4<f32>,
    // xyz: hemisphere sky color.
    hemi_sky: vec4<f32>,
    // xyz: hemisphere ground color.
    hemi_ground: vec4<f32>,
    // xyz: ambient fill color.
    ambient_color: vec4<f32>,
    point_lights: array<PointLight, 32>,
}

struct Surface {
    base_color: vec4<f32>,
    // The texture coordinate's transform, two rows of (u, v, 1).
    uv_u: vec4<f32>,
    uv_v: vec4<f32>,
    // x: alpha cutoff (< 0 for none), y: has_base_tex, z: normal_scale (0 if none), w: has_spec_tex.
    alpha: vec4<f32>,
    // xyz: specular_color, w: roughness.
    specular: vec4<f32>,
    // xyz: emissive_factor, w: has_emissive_tex.
    emissive: vec4<f32>,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(1) @binding(0) var<uniform> surface: Surface;
@group(1) @binding(1) var base_texture: texture_2d<f32>;
@group(1) @binding(2) var base_sampler: sampler;
@group(1) @binding(3) var normal_texture: texture_2d<f32>;
@group(1) @binding(4) var normal_sampler: sampler;
@group(1) @binding(5) var specular_texture: texture_2d<f32>;
@group(1) @binding(6) var specular_sampler: sampler;
@group(1) @binding(7) var emissive_texture: texture_2d<f32>;
@group(1) @binding(8) var emissive_sampler: sampler;

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tangent: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) color: vec4<f32>,
}

struct InstanceIn {
    @location(5) model_0: vec4<f32>,
    @location(6) model_1: vec4<f32>,
    @location(7) model_2: vec4<f32>,
    @location(8) model_3: vec4<f32>,
}

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tangent: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) color: vec4<f32>,
}

@vertex
fn vs_main(in: VertexIn, inst: InstanceIn) -> VertexOut {
    var out: VertexOut;
    let model = mat4x4<f32>(inst.model_0, inst.model_1, inst.model_2, inst.model_3);
    let world_pos = (model * vec4<f32>(in.position, 1.0)).xyz;
    out.world_pos = world_pos;
    out.clip = frame.view_projection * vec4<f32>(world_pos, 1.0);
    let linear = mat3x3<f32>(inst.model_0.xyz, inst.model_1.xyz, inst.model_2.xyz);
    let c0 = cross(linear[1], linear[2]);
    let c1 = cross(linear[2], linear[0]);
    let c2 = cross(linear[0], linear[1]);
    let det = dot(linear[0], c0);
    let det_sign = select(1.0, -1.0, det < 0.0);
    let adj_t = mat3x3<f32>(c0, c1, c2) * det_sign;
    let n_raw = adj_t * in.normal;
    let n_len = length(n_raw);
    out.normal = select(in.normal, n_raw / n_len, n_len > 1.0e-20);
    let t_raw = linear * in.tangent.xyz;
    let t_len = length(t_raw);
    let t_dir = select(vec3<f32>(1.0, 0.0, 0.0), t_raw / t_len, t_len > 1.0e-20);
    out.tangent = vec4<f32>(t_dir, in.tangent.w * det_sign);
    let uv = vec3<f32>(in.uv, 1.0);
    out.uv = vec2<f32>(dot(surface.uv_u.xyz, uv), dot(surface.uv_v.xyz, uv));
    out.color = in.color;
    return out;
}

const AMBIENT: f32 = 0.35;
const KEY: f32 = 0.75;
const SKY_COLOR: vec3<f32> = vec3<f32>(0.55, 0.65, 0.85);
const GROUND_COLOR: vec3<f32> = vec3<f32>(0.25, 0.22, 0.18);

@fragment
fn fs_main(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var color = surface.base_color * in.color;
    if surface.alpha.y > 0.5 {
        color = color * textureSample(base_texture, base_sampler, in.uv);
    }
    var normal_sample = vec3<f32>(0.0, 0.0, 1.0);
    if surface.alpha.z > 0.0 {
        normal_sample = textureSample(normal_texture, normal_sampler, in.uv).xyz * 2.0 - 1.0;
    }
    var spec_mask = 1.0;
    if surface.alpha.w > 0.5 {
        spec_mask = textureSample(specular_texture, specular_sampler, in.uv).a;
    }
    var emissive = surface.emissive.rgb;
    if surface.emissive.w > 0.5 {
        emissive = emissive * textureSample(emissive_texture, emissive_sampler, in.uv).rgb;
    }
    if surface.alpha.x >= 0.0 && color.a < surface.alpha.x {
        discard;
    }
    // Unlit (w == 2.0)
    if frame.light.w > 1.5 && frame.light.w < 2.5 {
        return vec4<f32>(color.rgb + emissive, color.a);
    }
    var normal = normalize(in.normal);
    if !front {
        normal = -normal;
    }
    if surface.alpha.z > 0.0 {
        let n_ts = normalize(vec3<f32>(normal_sample.xy * surface.alpha.z, normal_sample.z));
        let t_proj = in.tangent.xyz - normal * dot(normal, in.tangent.xyz);
        if dot(t_proj, t_proj) > 1.0e-6 {
            let tangent = normalize(t_proj);
            let bitangent = cross(normal, tangent) * in.tangent.w;
            normal = normalize(tangent * n_ts.x + bitangent * n_ts.y + normal * n_ts.z);
        }
    }
    // Normals (w == 1.0)
    if frame.light.w > 0.5 && frame.light.w < 1.5 {
        return vec4<f32>(normal * 0.5 + 0.5, 1.0);
    }
    // Shaded (w == 3.0)
    if frame.light.w > 2.5 {
        if frame.camera_pos.w < 0.5 {
            let hemi = mix(GROUND_COLOR, SKY_COLOR, normal.y * 0.5 + 0.5) * 0.40;
            let ndotl = max(dot(normal, frame.light.xyz), 0.0);
            let view_dir = normalize(frame.camera_pos.xyz - in.world_pos);
            let half_dir = normalize(frame.light.xyz + view_dir);
            let roughness = clamp(surface.specular.w, 0.04, 1.0);
            let shininess = clamp(2.0 / pow(roughness, 4.0) - 2.0, 1.0, 512.0);
            let ndoth = max(dot(normal, half_dir), 0.0);
            let spec_gate = select(0.0, 1.0, ndotl > 0.0);
            let spec = pow(ndoth, shininess) * surface.specular.rgb * spec_mask * ((shininess + 8.0) / 25.132741) * spec_gate;
            return vec4<f32>(color.rgb * (hemi + KEY * ndotl) + spec + emissive, color.a);
        }
        let hemi = mix(frame.hemi_ground.rgb, frame.hemi_sky.rgb, normal.y * 0.5 + 0.5);
        let ndotl = max(dot(normal, frame.light.xyz), 0.0);
        let view_dir = normalize(frame.camera_pos.xyz - in.world_pos);
        let half_dir = normalize(frame.light.xyz + view_dir);
        let roughness = clamp(surface.specular.w, 0.04, 1.0);
        let shininess = clamp(2.0 / pow(roughness, 4.0) - 2.0, 1.0, 512.0);
        let ndoth = max(dot(normal, half_dir), 0.0);
        let spec_gate = select(0.0, 1.0, ndotl > 0.0);
        let spec_norm = (shininess + 8.0) / 25.132741;
        var diffuse_accum = frame.ambient_color.rgb + hemi + frame.dir_color.rgb * ndotl;
        var spec_accum = pow(ndoth, shininess) * surface.specular.rgb * spec_mask * spec_norm * spec_gate * frame.dir_color.rgb;
        let count = min(u32(frame.dir_color.w + 0.5), 32u);
        for (var i = 0u; i < count; i = i + 1u) {
            let pl = frame.point_lights[i];
            let to_light = pl.pos_start.xyz - in.world_pos;
            let dist = length(to_light);
            let start = pl.pos_start.w;
            let end = pl.color_end.w;
            if end > 0.0 && dist < end {
                let t = clamp((dist - start) / max(end - start, 1.0e-4), 0.0, 1.0);
                let atten = 1.0 - t * t * (3.0 - 2.0 * t);
                let l_dir = select(vec3<f32>(0.0, 1.0, 0.0), to_light / dist, dist > 1.0e-5);
                let p_ndotl = max(dot(normal, l_dir), 0.0);
                let p_color = pl.color_end.rgb * atten;
                diffuse_accum = diffuse_accum + p_color * p_ndotl;
                if p_ndotl > 0.0 {
                    let p_half = normalize(l_dir + view_dir);
                    let p_ndoth = max(dot(normal, p_half), 0.0);
                    spec_accum = spec_accum + pow(p_ndoth, shininess) * surface.specular.rgb * spec_mask * spec_norm * p_color;
                }
            }
        }
        let hdr = color.rgb * diffuse_accum + spec_accum;
        let mapped = hdr / (vec3<f32>(1.0) + hdr);
        return vec4<f32>(mapped + emissive, color.a);
    }
    // Lit (w == 0.0)
    if frame.camera_pos.w < 0.5 {
        let light = AMBIENT + KEY * max(dot(normal, frame.light.xyz), 0.0);
        return vec4<f32>(color.rgb * light, color.a);
    }
    let hemi = mix(frame.hemi_ground.rgb, frame.hemi_sky.rgb, normal.y * 0.5 + 0.5);
    var lit_accum = frame.ambient_color.rgb + hemi + frame.dir_color.rgb * max(dot(normal, frame.light.xyz), 0.0);
    let count = min(u32(frame.dir_color.w + 0.5), 32u);
    for (var i = 0u; i < count; i = i + 1u) {
        let pl = frame.point_lights[i];
        let to_light = pl.pos_start.xyz - in.world_pos;
        let dist = length(to_light);
        let start = pl.pos_start.w;
        let end = pl.color_end.w;
        if end > 0.0 && dist < end {
            let t = clamp((dist - start) / max(end - start, 1.0e-4), 0.0, 1.0);
            let atten = 1.0 - t * t * (3.0 - 2.0 * t);
            let l_dir = select(vec3<f32>(0.0, 1.0, 0.0), to_light / dist, dist > 1.0e-5);
            let p_ndotl = max(dot(normal, l_dir), 0.0);
            lit_accum = lit_accum + pl.color_end.rgb * (p_ndotl * atten);
        }
    }
    let hdr = color.rgb * lit_accum;
    let mapped = hdr / (vec3<f32>(1.0) + hdr);
    return vec4<f32>(mapped, color.a);
}

// The colour every edge is drawn in.
const EDGE: vec4<f32> = vec4<f32>(0.85, 0.87, 0.9, 1.0);

@fragment
fn fs_edge(in: VertexOut) -> @location(0) vec4<f32> {
    return EDGE;
}
