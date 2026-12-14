// Multi-technique forward shader supporting Unlit, Lit, Normals, and Shaded modes across all
// 6 MFX technique families.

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
    // Extended tint / albedo blend color.
    tint_color: vec4<f32>,
    // DDMaterial blend weights.
    dd_material_factor: vec4<f32>,
    // xy: detail UV scale, zw: detail UV offset.
    dd_material_uv: vec4<f32>,
    // xyz: SSS tint color, w: SSS wrap factor.
    sss: vec4<f32>,
    // Water base tint RGBA.
    water_tint: vec4<f32>,
    // x: depth_fade, y: fresnel_power, zw: uv_scroll.xy.
    water_params: vec4<f32>,
    // x: has_albedo_ex, y: has_normal_ex, z: has_albedo_blend, w: has_lightmap.
    ext_textures: vec4<f32>,
    // x: is_vtx_blend, y: is_foliage, z: is_tattoo, w: is_water.
    ext_flags: vec4<f32>,
    // xy: water uv_scroll.zw, zw: reserved.
    water_extra: vec4<f32>,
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
@group(1) @binding(9) var albedo_ex_texture: texture_2d<f32>;
@group(1) @binding(10) var albedo_ex_sampler: sampler;
@group(1) @binding(11) var normal_ex_texture: texture_2d<f32>;
@group(1) @binding(12) var normal_ex_sampler: sampler;
@group(1) @binding(13) var albedo_blend_texture: texture_2d<f32>;
@group(1) @binding(14) var albedo_blend_sampler: sampler;
@group(1) @binding(15) var lightmap_texture: texture_2d<f32>;
@group(1) @binding(16) var lightmap_sampler: sampler;

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tangent: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) uv1: vec2<f32>,
    @location(5) color: vec4<f32>,
}

struct InstanceIn {
    @location(6) model_0: vec4<f32>,
    @location(7) model_1: vec4<f32>,
    @location(8) model_2: vec4<f32>,
    @location(9) model_3: vec4<f32>,
}

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tangent: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) uv1: vec2<f32>,
    @location(5) color: vec4<f32>,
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
    out.uv1 = in.uv1;
    out.color = in.color;
    return out;
}

const AMBIENT: f32 = 0.35;
const KEY: f32 = 0.75;
const SKY_COLOR: vec3<f32> = vec3<f32>(0.55, 0.65, 0.85);
const GROUND_COLOR: vec3<f32> = vec3<f32>(0.25, 0.22, 0.18);

fn is_normals_mode() -> bool {
    return frame.light.w > 0.5 && frame.light.w < 1.5;
}

fn is_unlit_mode() -> bool {
    return frame.light.w > 1.5 && frame.light.w < 2.5;
}

fn is_shaded_mode() -> bool {
    return frame.light.w > 2.5;
}

fn detail_uv(uv: vec2<f32>) -> vec2<f32> {
    return uv * surface.dd_material_uv.xy + surface.dd_material_uv.zw;
}

fn sample_base_with_alpha(in: VertexOut, use_vertex_alpha: bool) -> vec4<f32> {
    let v_alpha = select(1.0, in.color.a, use_vertex_alpha);
    var color = vec4<f32>(surface.base_color.rgb * in.color.rgb, surface.base_color.a * v_alpha);
    if surface.alpha.y > 0.5 {
        color = color * textureSample(base_texture, base_sampler, in.uv);
    }
    return color;
}

fn sample_emissive(uv: vec2<f32>) -> vec3<f32> {
    var emissive = surface.emissive.rgb;
    if surface.emissive.w > 0.5 {
        emissive = emissive * textureSample(emissive_texture, emissive_sampler, uv).rgb;
    }
    return emissive;
}

fn sample_spec_mask(uv: vec2<f32>) -> f32 {
    if surface.alpha.w > 0.5 {
        return textureSample(specular_texture, specular_sampler, uv).a;
    }
    return 1.0;
}

fn sample_tangent_normal(uv: vec2<f32>) -> vec3<f32> {
    if surface.alpha.z > 0.0 {
        return textureSample(normal_texture, normal_sampler, uv).xyz * 2.0 - 1.0;
    }
    return vec3<f32>(0.0, 0.0, 1.0);
}

fn compute_world_normal(in: VertexOut, front: bool, normal_sample: vec3<f32>, scale: f32) -> vec3<f32> {
    var normal = normalize(in.normal);
    if !front {
        normal = -normal;
    }
    if scale > 0.0 {
        let n_ts = normalize(vec3<f32>(normal_sample.xy * scale, normal_sample.z));
        let t_proj = in.tangent.xyz - normal * dot(normal, in.tangent.xyz);
        if dot(t_proj, t_proj) > 1.0e-6 {
            let tangent = normalize(t_proj);
            let bitangent = cross(normal, tangent) * in.tangent.w;
            normal = normalize(tangent * n_ts.x + bitangent * n_ts.y + normal * n_ts.z);
        }
    }
    return normal;
}

fn shade_lit(normal: vec3<f32>, world_pos: vec3<f32>, color: vec4<f32>) -> vec4<f32> {
    if frame.camera_pos.w < 0.5 {
        let light = AMBIENT + KEY * max(dot(normal, frame.light.xyz), 0.0);
        return vec4<f32>(color.rgb * light, color.a);
    }
    let hemi = mix(frame.hemi_ground.rgb, frame.hemi_sky.rgb, normal.y * 0.5 + 0.5);
    var lit_accum = frame.ambient_color.rgb + hemi + frame.dir_color.rgb * max(dot(normal, frame.light.xyz), 0.0);
    let count = min(u32(frame.dir_color.w + 0.5), 32u);
    for (var i = 0u; i < count; i = i + 1u) {
        let pl = frame.point_lights[i];
        let to_light = pl.pos_start.xyz - world_pos;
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

fn shade_blinn_phong(
    normal: vec3<f32>,
    world_pos: vec3<f32>,
    color: vec4<f32>,
    spec_mask: f32,
    emissive: vec3<f32>,
    sss_wrap: f32,
    sss_tint: vec3<f32>,
    lightmap_mul: vec3<f32>,
) -> vec4<f32> {
    let view_dir = normalize(frame.camera_pos.xyz - world_pos);
    let roughness = clamp(surface.specular.w, 0.04, 1.0);
    let shininess = clamp(2.0 / pow(roughness, 4.0) - 2.0, 1.0, 512.0);
    let spec_norm = (shininess + 8.0) / 25.132741;
    let raw_ndotl = dot(normal, frame.light.xyz);
    let ndotl = max(raw_ndotl, 0.0);
    let wrap_ndotl = select(ndotl, max((raw_ndotl + sss_wrap) / (1.0 + sss_wrap), 0.0), sss_wrap > 0.0);
    let scatter = max(wrap_ndotl - ndotl, 0.0) * sss_tint * sss_wrap;
    let half_dir = normalize(frame.light.xyz + view_dir);
    let ndoth = max(dot(normal, half_dir), 0.0);
    let spec_gate = select(0.0, 1.0, ndotl > 0.0);
    let spec_base = pow(ndoth, shininess) * surface.specular.rgb * spec_mask * spec_norm * spec_gate;

    if frame.camera_pos.w < 0.5 {
        let hemi = mix(GROUND_COLOR, SKY_COLOR, normal.y * 0.5 + 0.5) * 0.40 * lightmap_mul;
        let diff = hemi + KEY * (mix(vec3<f32>(ndotl), vec3<f32>(wrap_ndotl), sss_wrap * 0.5) + scatter);
        return vec4<f32>(color.rgb * diff + spec_base + emissive, color.a);
    }

    let hemi = mix(frame.hemi_ground.rgb, frame.hemi_sky.rgb, normal.y * 0.5 + 0.5) * lightmap_mul;
    let dir_diff = frame.dir_color.rgb * (mix(vec3<f32>(ndotl), vec3<f32>(wrap_ndotl), sss_wrap * 0.5) + scatter);
    var diffuse_accum = frame.ambient_color.rgb * lightmap_mul + hemi + dir_diff;
    var spec_accum = spec_base * frame.dir_color.rgb;
    let count = min(u32(frame.dir_color.w + 0.5), 32u);
    for (var i = 0u; i < count; i = i + 1u) {
        let pl = frame.point_lights[i];
        let to_light = pl.pos_start.xyz - world_pos;
        let dist = length(to_light);
        let start = pl.pos_start.w;
        let end = pl.color_end.w;
        if end > 0.0 && dist < end {
            let t = clamp((dist - start) / max(end - start, 1.0e-4), 0.0, 1.0);
            let atten = 1.0 - t * t * (3.0 - 2.0 * t);
            let l_dir = select(vec3<f32>(0.0, 1.0, 0.0), to_light / dist, dist > 1.0e-5);
            let p_raw = dot(normal, l_dir);
            let p_ndotl = max(p_raw, 0.0);
            let p_wrap = select(p_ndotl, max((p_raw + sss_wrap) / (1.0 + sss_wrap), 0.0), sss_wrap > 0.0);
            let p_scatter = max(p_wrap - p_ndotl, 0.0) * sss_tint * sss_wrap;
            let p_color = pl.color_end.rgb * atten;
            diffuse_accum = diffuse_accum + p_color * (mix(vec3<f32>(p_ndotl), vec3<f32>(p_wrap), sss_wrap * 0.5) + p_scatter);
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

@fragment
fn fs_main(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var color = sample_base_with_alpha(in, true);
    var normal_sample = sample_tangent_normal(in.uv);
    let spec_mask = sample_spec_mask(in.uv);
    let emissive = sample_emissive(in.uv);
    let d_uv = detail_uv(in.uv);
    var ex_albedo = vec4<f32>(1.0);
    if surface.ext_textures.x > 0.5 {
        ex_albedo = textureSample(albedo_ex_texture, albedo_ex_sampler, d_uv);
    }
    var ex_normal = vec3<f32>(0.0, 0.0, 1.0);
    if surface.ext_textures.y > 0.5 {
        ex_normal = textureSample(normal_ex_texture, normal_ex_sampler, d_uv).xyz * 2.0 - 1.0;
    }
    var lightmap = vec3<f32>(1.0);
    if surface.ext_textures.w > 0.5 {
        lightmap = textureSample(lightmap_texture, lightmap_sampler, in.uv1).rgb;
    }
    if surface.alpha.x >= 0.0 && color.a < surface.alpha.x {
        discard;
    }
    if is_unlit_mode() {
        return vec4<f32>(color.rgb + emissive, color.a);
    }
    var norm_scale = surface.alpha.z;
    if surface.ext_textures.y > 0.5 {
        let w = clamp(surface.dd_material_factor.y, 0.25, 1.0);
        normal_sample = normalize(mix(normal_sample, ex_normal, w));
        norm_scale = max(norm_scale, 1.0);
    }
    let normal = compute_world_normal(in, front, normal_sample, norm_scale);
    if is_normals_mode() {
        return vec4<f32>(normal * 0.5 + 0.5, 1.0);
    }
    if is_shaded_mode() {
        if surface.ext_textures.x > 0.5 {
            let w = clamp(surface.dd_material_factor.x, 0.0, 1.0);
            let tinted = ex_albedo.rgb * surface.tint_color.rgb;
            let blended = select(color.rgb * tinted, mix(color.rgb, tinted, w * ex_albedo.a), w > 0.0);
            color = vec4<f32>(blended, color.a);
        }
        return shade_blinn_phong(normal, in.world_pos, color, spec_mask, emissive, 0.0, vec3<f32>(0.0), lightmap);
    }
    return shade_lit(normal, in.world_pos, color);
}

@fragment
fn fs_skin_sss(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var color = sample_base_with_alpha(in, true);
    var normal_sample = sample_tangent_normal(in.uv);
    let spec_mask = sample_spec_mask(in.uv);
    let emissive = sample_emissive(in.uv);
    let d_uv = detail_uv(in.uv);
    var ex_albedo = vec4<f32>(1.0);
    if surface.ext_textures.x > 0.5 {
        ex_albedo = textureSample(albedo_ex_texture, albedo_ex_sampler, d_uv);
    }
    if surface.alpha.x >= 0.0 && color.a < surface.alpha.x {
        discard;
    }
    if is_unlit_mode() {
        return vec4<f32>(color.rgb + emissive, color.a);
    }
    let normal = compute_world_normal(in, front, normal_sample, surface.alpha.z);
    if is_normals_mode() {
        return vec4<f32>(normal * 0.5 + 0.5, 1.0);
    }
    if is_shaded_mode() {
        if surface.ext_textures.x > 0.5 {
            color = vec4<f32>(color.rgb * ex_albedo.rgb, color.a);
        }
        let sss_w = select(surface.sss.w, 0.45, surface.sss.w <= 0.001);
        let sss_rgb = select(
            surface.sss.rgb,
            vec3<f32>(0.85, 0.28, 0.18),
            dot(surface.sss.rgb, surface.sss.rgb) <= 0.0001,
        );
        return shade_blinn_phong(normal, in.world_pos, color, spec_mask, emissive, sss_w, sss_rgb, vec3<f32>(1.0));
    }
    return shade_lit(normal, in.world_pos, color);
}

@fragment
fn fs_tattoo(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var color = sample_base_with_alpha(in, true);
    let normal_sample = sample_tangent_normal(in.uv);
    let spec_mask = sample_spec_mask(in.uv);
    let emissive = sample_emissive(in.uv);
    var tattoo_sample = vec4<f32>(0.0);
    if surface.ext_textures.z > 0.5 {
        tattoo_sample = textureSample(albedo_blend_texture, albedo_blend_sampler, in.uv1);
    } else if surface.ext_textures.x > 0.5 {
        tattoo_sample = textureSample(albedo_ex_texture, albedo_ex_sampler, detail_uv(in.uv1));
    }
    if surface.alpha.x >= 0.0 && color.a < surface.alpha.x {
        discard;
    }
    let tattoo_alpha = clamp(tattoo_sample.a * surface.tint_color.a, 0.0, 1.0);
    color = vec4<f32>(mix(color.rgb, tattoo_sample.rgb * surface.tint_color.rgb, tattoo_alpha), color.a);
    if is_unlit_mode() {
        return vec4<f32>(color.rgb + emissive, color.a);
    }
    let normal = compute_world_normal(in, front, normal_sample, surface.alpha.z);
    if is_normals_mode() {
        return vec4<f32>(normal * 0.5 + 0.5, 1.0);
    }
    if is_shaded_mode() {
        return shade_blinn_phong(normal, in.world_pos, color, spec_mask, emissive, 0.15, surface.sss.rgb, vec3<f32>(1.0));
    }
    return shade_lit(normal, in.world_pos, color);
}

@fragment
fn fs_terrain_blend(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var color = sample_base_with_alpha(in, false);
    var normal_sample = sample_tangent_normal(in.uv);
    let spec_mask = sample_spec_mask(in.uv);
    let emissive = sample_emissive(in.uv);
    let blend_uv = detail_uv(in.uv1);
    let blend_w = clamp(in.color.a, 0.0, 1.0);
    var layer2 = color.rgb;
    if surface.ext_textures.z > 0.5 {
        layer2 = textureSample(albedo_blend_texture, albedo_blend_sampler, blend_uv).rgb * surface.base_color.rgb * in.color.rgb;
    } else if surface.ext_textures.x > 0.5 {
        layer2 = textureSample(albedo_ex_texture, albedo_ex_sampler, blend_uv).rgb * surface.base_color.rgb * in.color.rgb;
    }
    var ex_normal = normal_sample;
    if surface.ext_textures.y > 0.5 {
        ex_normal = textureSample(normal_ex_texture, normal_ex_sampler, blend_uv).xyz * 2.0 - 1.0;
    }
    var lightmap = vec3<f32>(1.0);
    if surface.ext_textures.w > 0.5 {
        lightmap = textureSample(lightmap_texture, lightmap_sampler, in.uv1).rgb;
    }
    if surface.alpha.x >= 0.0 && color.a < surface.alpha.x {
        discard;
    }
    color = vec4<f32>(mix(color.rgb, layer2, blend_w), color.a);
    if is_unlit_mode() {
        return vec4<f32>(color.rgb + emissive, color.a);
    }
    let blended_ts = normalize(mix(normal_sample, ex_normal, blend_w));
    let scale = select(surface.alpha.z, max(surface.alpha.z, 1.0), surface.ext_textures.y > 0.5);
    let normal = compute_world_normal(in, front, blended_ts, scale);
    if is_normals_mode() {
        return vec4<f32>(normal * 0.5 + 0.5, 1.0);
    }
    if is_shaded_mode() {
        return shade_blinn_phong(normal, in.world_pos, color, spec_mask, emissive, 0.0, vec3<f32>(0.0), lightmap);
    }
    return shade_lit(normal, in.world_pos, color);
}

@fragment
fn fs_foliage(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let color = sample_base_with_alpha(in, true);
    let normal_sample = sample_tangent_normal(in.uv);
    let spec_mask = sample_spec_mask(in.uv);
    let emissive = sample_emissive(in.uv);
    let cutoff = select(0.35, surface.alpha.x, surface.alpha.x >= 0.0);
    if color.a < cutoff {
        discard;
    }
    if is_unlit_mode() {
        return vec4<f32>(color.rgb + emissive, color.a);
    }
    let normal = compute_world_normal(in, front, normal_sample, surface.alpha.z);
    if is_normals_mode() {
        return vec4<f32>(normal * 0.5 + 0.5, 1.0);
    }
    if is_shaded_mode() {
        let back_trans = max(dot(-normal, frame.light.xyz), 0.0) * color.rgb * 0.25;
        return shade_blinn_phong(normal, in.world_pos, color, spec_mask * 0.35, emissive + back_trans, 0.35, color.rgb * 0.5, vec3<f32>(1.0));
    }
    return shade_lit(normal, in.world_pos, color);
}

@fragment
fn fs_water(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let scrolled_uv = in.uv + surface.water_params.zw;
    var base = vec4<f32>(surface.base_color.rgb * in.color.rgb, surface.base_color.a * in.color.a);
    if surface.alpha.y > 0.5 {
        base = base * textureSample(base_texture, base_sampler, scrolled_uv);
    }
    let wave_uv = in.uv * 2.0 + surface.water_extra.xy;
    var n1 = sample_tangent_normal(scrolled_uv);
    if surface.ext_textures.y > 0.5 {
        let n2 = textureSample(normal_ex_texture, normal_ex_sampler, wave_uv).xyz * 2.0 - 1.0;
        n1 = normalize(vec3<f32>(n1.xy + n2.xy * 0.5, max(n1.z, 0.25)));
    }
    let emissive = sample_emissive(scrolled_uv);
    if surface.alpha.x >= 0.0 && base.a < surface.alpha.x {
        discard;
    }
    if is_unlit_mode() {
        return vec4<f32>(base.rgb * surface.water_tint.rgb + emissive, base.a * surface.water_tint.a);
    }
    let scale = select(surface.alpha.z, max(surface.alpha.z, 1.0), surface.ext_textures.y > 0.5);
    let normal = compute_world_normal(in, front, n1, scale);
    if is_normals_mode() {
        return vec4<f32>(normal * 0.5 + 0.5, 1.0);
    }
    if is_shaded_mode() {
        let view_dir = normalize(frame.camera_pos.xyz - in.world_pos);
        let ndotv = clamp(abs(dot(normal, view_dir)), 0.0, 1.0);
        let fresnel_pow = max(surface.water_params.y, 1.0);
        let fresnel = pow(1.0 - ndotv, fresnel_pow);
        let sky_refl = select(SKY_COLOR, frame.hemi_sky.rgb, frame.camera_pos.w > 0.5);
        let water_col = mix(base.rgb * surface.water_tint.rgb, sky_refl, clamp(fresnel * 0.85, 0.0, 0.92));
        let half_dir = normalize(frame.light.xyz + view_dir);
        let spec = pow(max(dot(normal, half_dir), 0.0), 128.0) * 0.75;
        let lit_water = water_col * (0.45 + 0.55 * max(dot(normal, frame.light.xyz), 0.0)) + vec3<f32>(spec) + emissive;
        let out_alpha = clamp(base.a * surface.water_tint.a + fresnel * 0.25, 0.0, 1.0);
        return vec4<f32>(lit_water, out_alpha);
    }
    return shade_lit(normal, in.world_pos, vec4<f32>(base.rgb * surface.water_tint.rgb, base.a * surface.water_tint.a));
}

@fragment
fn fs_sky(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let color = sample_base_with_alpha(in, true);
    let emissive = sample_emissive(in.uv);
    if surface.alpha.x >= 0.0 && color.a < surface.alpha.x {
        discard;
    }
    if is_normals_mode() {
        let normal = compute_world_normal(in, front, vec3<f32>(0.0, 0.0, 1.0), 0.0);
        return vec4<f32>(normal * 0.5 + 0.5, 1.0);
    }
    // Sky dome renders unlit without directional key-light darkening artifacts.
    return vec4<f32>(color.rgb * surface.tint_color.rgb + emissive, color.a);
}

@fragment
fn fs_vfx(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var color = sample_base_with_alpha(in, true);
    let emissive = sample_emissive(in.uv);
    var blend_tex = vec4<f32>(1.0);
    if surface.ext_textures.z > 0.5 {
        blend_tex = textureSample(albedo_blend_texture, albedo_blend_sampler, in.uv1);
    }
    if surface.alpha.x >= 0.0 && color.a < surface.alpha.x {
        discard;
    }
    if is_normals_mode() {
        let normal = compute_world_normal(in, front, vec3<f32>(0.0, 0.0, 1.0), 0.0);
        return vec4<f32>(normal * 0.5 + 0.5, 1.0);
    }
    if surface.ext_textures.z > 0.5 {
        color = color * blend_tex;
    }
    let out_rgb = color.rgb * surface.tint_color.rgb + emissive;
    let out_a = color.a * surface.tint_color.a;
    return vec4<f32>(out_rgb, out_a);
}

@fragment
fn fs_gui(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let color = sample_base_with_alpha(in, true);
    let emissive = sample_emissive(in.uv);
    if surface.alpha.x >= 0.0 && color.a < surface.alpha.x {
        discard;
    }
    if is_normals_mode() {
        let normal = compute_world_normal(in, front, vec3<f32>(0.0, 0.0, 1.0), 0.0);
        return vec4<f32>(normal * 0.5 + 0.5, 1.0);
    }
    return vec4<f32>(color.rgb + emissive, color.a);
}

@fragment
fn fs_debug_constant(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let color = sample_base_with_alpha(in, true);
    let emissive = sample_emissive(in.uv);
    if surface.alpha.x >= 0.0 && color.a < surface.alpha.x {
        discard;
    }
    if is_normals_mode() {
        let normal = compute_world_normal(in, front, vec3<f32>(0.0, 0.0, 1.0), 0.0);
        return vec4<f32>(normal * 0.5 + 0.5, 1.0);
    }
    return vec4<f32>(color.rgb + emissive, color.a);
}

// The colour every edge is drawn in.
const EDGE: vec4<f32> = vec4<f32>(0.85, 0.87, 0.9, 1.0);

@fragment
fn fs_edge(in: VertexOut) -> @location(0) vec4<f32> {
    return EDGE;
}
