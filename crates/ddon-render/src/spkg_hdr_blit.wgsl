// Fullscreen per-sample decode blit from multisampled Rgba16Float HDR + Depth32Float targets into
// multisampled Rgba8UnormSrgb COLOR and DEPTH.
// Inverts DDON FOutputEncodeSRGB (0x5), FOutputEncodeSRGBRCRGB (0x6), and FOutputEncodeSRGBRRRGBI (0x7).

struct HdrDecodeParams {
    mode: u32,
    compress_decode: f32,
    relative_decode: f32,
    _pad: f32,
}

@group(0) @binding(0) var hdr_color: texture_multisampled_2d<f32>;
@group(0) @binding(1) var hdr_depth: texture_depth_multisampled_2d;
@group(0) @binding(2) var<uniform> params: HdrDecodeParams;

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
}

struct FragOut {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

@vertex
fn vs_blit(@builtin(vertex_index) index: u32) -> VertexOut {
    let x = f32((index << 1u) & 2u);
    let y = f32(index & 2u);
    var out: VertexOut;
    out.clip = vec4<f32>(x * 2.0 - 1.0, y * 2.0 - 1.0, 0.0, 1.0);
    return out;
}

@fragment
fn fs_decode(in: VertexOut, @builtin(sample_index) sample_idx: u32) -> FragOut {
    let coord = vec2<i32>(in.clip.xy);
    let d = textureLoad(hdr_depth, coord, i32(sample_idx));
    if d <= 0.0 {
        discard;
    }
    let encoded = textureLoad(hdr_color, coord, i32(sample_idx));
    let rgb_pos = max(encoded.rgb, vec3<f32>(0.0));
    var linear_rgb = rgb_pos * rgb_pos;
    var out_color: vec4<f32>;
    if params.mode == 2u {
        let y = max(encoded.a, 0.01);
        linear_rgb = (linear_rgb / y) * params.relative_decode;
        out_color = vec4<f32>(linear_rgb, 1.0);
    } else {
        linear_rgb = linear_rgb * params.compress_decode;
        out_color = vec4<f32>(linear_rgb, clamp(encoded.a, 0.0, 1.0));
    }
    return FragOut(out_color, d);
}
