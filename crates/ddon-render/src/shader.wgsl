// One pass: each vertex already in world space, lit by a fixed key light and an ambient term.

struct Frame {
    view_projection: mat4x4<f32>,
    // The direction towards the key light, unit length; w the shading, 0 lit and 1 the
    // normals as colours.
    light: vec4<f32>,
}

struct Surface {
    base_color: vec4<f32>,
    // The texture coordinate's transform, two rows of (u, v, 1).
    uv_u: vec4<f32>,
    uv_v: vec4<f32>,
    // x: the alpha cutoff, below 0 for none; y: 1 when the texture is read, else 0.
    alpha: vec4<f32>,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(1) @binding(0) var<uniform> surface: Surface;
@group(1) @binding(1) var base_texture: texture_2d<f32>;
@group(1) @binding(2) var base_sampler: sampler;

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
}

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
}

@vertex
fn vs_main(in: VertexIn) -> VertexOut {
    var out: VertexOut;
    out.clip = frame.view_projection * vec4<f32>(in.position, 1.0);
    out.normal = in.normal;
    let uv = vec3<f32>(in.uv, 1.0);
    out.uv = vec2<f32>(dot(surface.uv_u.xyz, uv), dot(surface.uv_v.xyz, uv));
    out.color = in.color;
    return out;
}

const AMBIENT: f32 = 0.35;
const KEY: f32 = 0.75;

@fragment
fn fs_main(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var color = surface.base_color * in.color;
    if surface.alpha.y > 0.5 {
        color = color * textureSample(base_texture, base_sampler, in.uv);
    }
    if surface.alpha.x >= 0.0 && color.a < surface.alpha.x {
        discard;
    }
    var normal = normalize(in.normal);
    if !front {
        normal = -normal;
    }
    if frame.light.w > 0.5 {
        return vec4<f32>(normal * 0.5 + 0.5, 1.0);
    }
    let light = AMBIENT + KEY * max(dot(normal, frame.light.xyz), 0.0);
    return vec4<f32>(color.rgb * light, color.a);
}

// The colour every edge is drawn in.
const EDGE: vec4<f32> = vec4<f32>(0.85, 0.87, 0.9, 1.0);

@fragment
fn fs_edge(in: VertexOut) -> @location(0) vec4<f32> {
    return EDGE;
}
