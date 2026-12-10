// Camera-facing billboard / particle quad shader.

struct BillboardBasis {
    view_projection: mat4x4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
}

@group(0) @binding(0) var<uniform> basis: BillboardBasis;
@group(1) @binding(0) var billboard_tex: texture_2d<f32>;
@group(1) @binding(1) var billboard_sampler: sampler;

struct BillboardIn {
    @location(0) center: vec3<f32>,
    @location(1) local_xy: vec2<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
}

struct BillboardOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
}

@vertex
fn vs_billboard(in: BillboardIn) -> BillboardOut {
    var out: BillboardOut;
    let world_pos = in.center + basis.right.xyz * in.local_xy.x + basis.up.xyz * in.local_xy.y;
    out.clip = basis.view_projection * vec4<f32>(world_pos, 1.0);
    out.uv = in.uv;
    out.color = in.color;
    return out;
}

@fragment
fn fs_billboard(in: BillboardOut) -> @location(0) vec4<f32> {
    let sampled = textureSample(billboard_tex, billboard_sampler, in.uv);
    return sampled * in.color;
}
