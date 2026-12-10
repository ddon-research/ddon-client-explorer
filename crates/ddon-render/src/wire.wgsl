// 3D world-space wireframe line overlay shader sharing the scene Frame uniform.

struct Frame {
    view_projection: mat4x4<f32>,
    light: vec4<f32>,
    camera_pos: vec4<f32>,
}

@group(0) @binding(0) var<uniform> frame: Frame;

struct WireIn {
    @location(0) position: vec3<f32>,
    @location(1) color: vec4<f32>,
}

struct WireOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
}

@vertex
fn vs_wire(in: WireIn) -> WireOut {
    var out: WireOut;
    out.clip = frame.view_projection * vec4<f32>(in.position, 1.0);
    out.color = in.color;
    return out;
}

@fragment
fn fs_wire(in: WireOut) -> @location(0) vec4<f32> {
    return in.color;
}
