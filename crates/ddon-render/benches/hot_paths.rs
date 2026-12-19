//! Microbenchmarks for `ddon-render` hot paths: per-stage DX9 float constant buffer packing.

use ddon_render::glam::{Mat4, Vec3};
use ddon_render::{
    MatrixRegisterSlots, MatrixRows, NativeEngineUniformSlots, NativeFrameMatrices,
    NativeFrameUniforms, NativeOutputEncode, NativePassKind, NativeShaderBinding, NativeVertexAttr,
    NativeVertexAttrKind,
};
use divan::{AllocProfiler, Bencher, black_box};
use std::collections::BTreeMap;
use std::sync::Arc;

#[global_allocator]
static ALLOC: AllocProfiler = AllocProfiler::system();

fn main() {
    divan::main();
}

fn synthetic_binding() -> NativeShaderBinding {
    let float_constants = (0..64_u16)
        .map(|reg| {
            let v = f32::from(reg) * 0.015_625;
            (reg, [v, v + 0.1, v + 0.2, 1.0])
        })
        .collect();
    NativeShaderBinding {
        shader_id: 0x1234_5678_9abc_def0,
        vs_index: 12,
        ps_index: 34,
        technique_name: Some("TMaterialStd".to_owned()),
        draw_pass: Some(17),
        vs_wgsl: Arc::from(
            "@vertex fn main() -> @builtin(position) vec4<f32> { return vec4<f32>(0.0); }",
        ),
        ps_wgsl: Arc::from(
            "@fragment fn main() -> @location(0) vec4<f32> { return vec4<f32>(1.0); }",
        ),
        vs_float_constants: Vec::new(),
        float_constants,
        int_constants: vec![(0, [1, 2, 3, 4])],
        bool_constants: vec![(0, 1)],
        matrix_slots: MatrixRegisterSlots {
            world_view_proj: Some(0),
            view_proj: Some(4),
            world: Some(8),
            view: Some(12),
            proj: Some(16),
            world_inverse_transpose: Some(20),
            world_rows: MatrixRows::Three,
            half_pixel_offset: None,
        },
        engine_slots: NativeEngineUniformSlots::default(),
        sampler_slots: BTreeMap::from([(0, 0)]),
        sampler_roles: BTreeMap::new(),
        output_encode: NativeOutputEncode::Raw,
        vertex_streams: vec![NativeVertexAttr {
            location: 0,
            kind: NativeVertexAttrKind::Position,
        }],
        vertex_layout: None,
        pass_kind: NativePassKind::Forward,
        gbuffer_pass: None,
        forward_compatible: true,
        fallback_reason: None,
    }
}

fn synthetic_frame() -> NativeFrameUniforms {
    let world = Mat4::from_translation(Vec3::new(1.0, 2.0, 3.0));
    let view = ddon_render::glam::camera::rh::view::look_at_mat4(
        Vec3::new(0.0, 2.0, 6.0),
        Vec3::ZERO,
        Vec3::Y,
    );
    let proj = ddon_render::glam::camera::rh::proj::directx::perspective_infinite_reverse(
        std::f32::consts::FRAC_PI_4,
        16.0 / 9.0,
        0.1,
    );
    let view_proj = proj * view;
    let world_view_proj = view_proj * world;
    let world_inverse_transpose = world.inverse().transpose();
    NativeFrameUniforms::from_matrices(NativeFrameMatrices {
        world,
        view,
        proj,
        view_proj,
        world_view_proj,
        world_inverse_transpose,
    })
}

#[divan::bench]
fn pack_vs_float_constants_with_frame(bencher: Bencher<'_, '_>) {
    let binding = synthetic_binding();
    let frame = synthetic_frame();
    bencher.bench_local(|| black_box(binding.pack_vs_float_constants_with_frame(&frame)));
}

#[divan::bench]
fn pack_ps_float_constants_with_frame(bencher: Bencher<'_, '_>) {
    let binding = synthetic_binding();
    let frame = synthetic_frame();
    bencher.bench_local(|| black_box(binding.pack_ps_float_constants_with_frame(&frame)));
}
