// A target's resolved colour drawn over the whole viewport of another pass.

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

// One triangle that covers the viewport: corners (-1, -1), (3, -1) and (-1, 3).
@vertex
fn vs_blit(@builtin(vertex_index) index: u32) -> VertexOut {
    let x = f32((index << 1u) & 2u);
    let y = f32(index & 2u);
    var out: VertexOut;
    out.clip = vec4<f32>(x * 2.0 - 1.0, y * 2.0 - 1.0, 0.0, 1.0);
    out.uv = vec2<f32>(x, 1.0 - y);
    return out;
}

// Into an sRGB target, which encodes what it is given.
@fragment
fn fs_copy(in: VertexOut) -> @location(0) vec4<f32> {
    return textureSample(source, source_sampler, in.uv);
}

// Into a target that stores values as they come: the linear colour encoded to sRGB here.
@fragment
fn fs_encode(in: VertexOut) -> @location(0) vec4<f32> {
    let color = textureSample(source, source_sampler, in.uv);
    let low = color.rgb * 12.92;
    let high = 1.055 * pow(color.rgb, vec3<f32>(1.0 / 2.4)) - 0.055;
    return vec4<f32>(select(high, low, color.rgb <= vec3<f32>(0.0031308)), color.a);
}
