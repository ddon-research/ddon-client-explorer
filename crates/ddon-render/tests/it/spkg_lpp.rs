//! Pure-CPU unit tests for light pre-pass normal encoding/decoding, logarithmic depth helpers,
//! `FBRDFDeferredLighting` evaluation, and separate VS/PS float constant seeding.

use ddon_render::glam::Mat4;
use ddon_render::{
    Camera, MatrixRegisterSlots, NativeEngineUniformSlots, NativeFrameMatrices,
    NativeFrameUniforms, NativeOutputEncode, NativePassKind, NativeShaderBinding, NativeVertexAttr,
    NativeVertexAttrKind, SPKG_FLOAT_UNIFORM_BYTES, decode_gbuffer_normal, decode_log2_depth,
    encode_gbuffer_normal, encode_log2_depth, eval_deferred_brdf,
};
use std::collections::BTreeMap;
use std::sync::Arc;

fn read_f32_reg(bytes: &[u8; SPKG_FLOAT_UNIFORM_BYTES], reg: usize) -> [f32; 4] {
    let base = reg * 16;
    [
        f32::from_le_bytes([
            bytes[base],
            bytes[base + 1],
            bytes[base + 2],
            bytes[base + 3],
        ]),
        f32::from_le_bytes([
            bytes[base + 4],
            bytes[base + 5],
            bytes[base + 6],
            bytes[base + 7],
        ]),
        f32::from_le_bytes([
            bytes[base + 8],
            bytes[base + 9],
            bytes[base + 10],
            bytes[base + 11],
        ]),
        f32::from_le_bytes([
            bytes[base + 12],
            bytes[base + 13],
            bytes[base + 14],
            bytes[base + 15],
        ]),
    ]
}

#[test]
fn lpp_normal_encode_decode_log2_depth_and_deferred_brdf_match_spec() {
    let normals = [
        [0.0, 0.0, 1.0],
        [0.6, 0.0, 0.8],
        [-0.5, 0.5, 0.707_106_77],
        [0.0, -0.8, 0.6],
        [0.577_350_26, 0.577_350_26, 0.577_350_26],
        [0.8, -0.6, 0.0],
    ];
    for n in normals {
        let enc = encode_gbuffer_normal(n);
        assert!(enc[0].is_finite() && enc[1].is_finite());
        let dec = decode_gbuffer_normal(enc);
        for i in 0..3 {
            assert!(
                (dec[i] - n[i]).abs() < 1.0e-5,
                "normal {n:?} -> {enc:?} -> {dec:?}"
            );
        }
    }

    let far = 127.0_f32;
    let log2_far = (far + 1.0).log2();
    let log2_inv = 1.0 / log2_far;
    for d in [0.0_f32, 0.5, 10.0, 63.0, 127.0] {
        let enc = encode_log2_depth(d, log2_inv);
        let dec = decode_log2_depth(enc, log2_far);
        assert!((dec - d).abs() < 1.0e-4, "depth {d} -> {enc} -> {dec}");
    }

    // Straight-on full Lambert light gives full diffuse and strong specular luma.
    let (diff_full, spec_full) = eval_deferred_brdf(
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
        [1.0, 0.5, 0.25],
        32.0,
        false,
        1.0,
    );
    assert!((diff_full[0] - 1.0).abs() < 1.0e-5);
    assert!((diff_full[1] - 0.5).abs() < 1.0e-5);
    assert!((diff_full[2] - 0.25).abs() < 1.0e-5);
    let expected_luma = 0.2126 + 0.5 * 0.7152 + 0.25 * 0.0722;
    assert!((spec_full - expected_luma).abs() < 1.0e-4);

    // Back-facing light: full Lambert is zero, half-Lambert stays positive with zero specular.
    let (diff_back_full, spec_back_full) = eval_deferred_brdf(
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
        [0.0, -0.5, -0.866_025_4],
        [1.0, 1.0, 1.0],
        32.0,
        false,
        1.0,
    );
    assert_eq!(diff_back_full, [0.0; 3]);
    assert_eq!(spec_back_full, 0.0);

    let (diff_back_half, spec_back_half) = eval_deferred_brdf(
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
        [0.0, -0.5, -0.866_025_4],
        [1.0, 1.0, 1.0],
        32.0,
        true,
        1.0,
    );
    assert!(diff_back_half[0] > 0.0);
    assert_eq!(spec_back_half, 0.0);

    // Exact direct backlight (l == -view_dir) must stay finite with zero specular.
    let (diff_opp, spec_opp) = eval_deferred_brdf(
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
        [0.0, 0.0, -1.0],
        [1.0, 0.5, 0.25],
        32.0,
        false,
        1.0,
    );
    assert_eq!(diff_opp, [0.0; 3]);
    assert!(spec_opp.is_finite());
    assert_eq!(spec_opp, 0.0);
}

#[test]
fn vs_float_constants_overrides_float_constants_when_non_empty() {
    let binding = NativeShaderBinding {
        shader_id: 0x1234,
        vs_index: 0,
        ps_index: 0,
        technique_name: Some("TMaterialStd".to_owned()),
        draw_pass: Some(12),
        vs_wgsl: Arc::from(""),
        ps_wgsl: Arc::from(""),
        vs_float_constants: vec![(8, [1.0, 2.0, 3.0, 4.0])],
        float_constants: vec![(8, [9.0, 9.0, 9.0, 9.0])],
        int_constants: Vec::new(),
        bool_constants: Vec::new(),
        matrix_slots: MatrixRegisterSlots::default(),
        engine_slots: NativeEngineUniformSlots::default(),
        sampler_slots: BTreeMap::new(),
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
    };
    let frame = NativeFrameUniforms::from_matrices(NativeFrameMatrices::from_camera(
        &Camera::fit(ddon_render::plan::EMPTY_BOUNDS, 1.0),
        Mat4::IDENTITY,
    ));
    let vs = binding.pack_vs_float_constants_with_frame(&frame);
    let ps = binding.pack_ps_float_constants_with_frame(&frame);
    assert_eq!(read_f32_reg(&vs, 8), [1.0, 2.0, 3.0, 4.0]);
    assert_eq!(read_f32_reg(&ps, 8), [9.0, 9.0, 9.0, 9.0]);
}
