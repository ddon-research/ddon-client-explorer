//! Pure-CPU tests for `ShadingTier`, `NativeShaderBinding`, matrix constant packing, and
//! `ShadingTier::Standard` pipeline routing.

use ddon_render::glam::{Mat4, Vec3};
use ddon_render::plan::{DrawList, MeshSlice, SceneLight, ScenePlan, TechniqueShaderKind};
use ddon_render::{
    Alpha, BlendMode, Camera, DepthState, Draw, DrawSkin, EngineRegisterSlot, Look, Material,
    MaterialRole, MatrixRegisterSlots, MatrixRows, NativeChannelTransform,
    NativeEngineUniformSlots, NativeFrameMatrices, NativeFrameUniforms, NativeOutputEncode,
    NativePassKind, NativeShaderBinding, NativeShaderStatus, NativeVertexAttr,
    NativeVertexAttrKind, NativeVertexChannel, NativeVertexLayout, NativeVertexSlot, Projection,
    SPKG_BOOL_UNIFORM_BYTES, SPKG_FLOAT_UNIFORM_BYTES, SPKG_INT_UNIFORM_BYTES, Scene, Shading,
    ShadingTier, Shot, SkinVertex, StageRegisterSlot, TechniqueFamily, TechniqueKind, Vertex, View,
    encode_matrix_map_texels, pack_co_packed_vertices,
};
use std::collections::BTreeMap;
use std::sync::Arc;

fn sample_binding(forward_compatible: bool) -> NativeShaderBinding {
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
        float_constants: vec![(8, [0.25, 0.5, 0.75, 1.0])],
        int_constants: vec![(2, [10, -20, 30, 40])],
        bool_constants: vec![(3, 1), (4, 0)],
        matrix_slots: MatrixRegisterSlots {
            world_view_proj: Some(0),
            view_proj: Some(4),
            world: Some(10),
            view: Some(14),
            proj: Some(18),
            world_inverse_transpose: Some(22),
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
        forward_compatible,
        fallback_reason: if forward_compatible {
            None
        } else {
            Some("pixel shader writes oC1 (deferred G-buffer)".to_owned())
        },
    }
}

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
fn shading_tier_defaults_and_material_status_behave_deterministically() {
    assert_eq!(ShadingTier::default(), ShadingTier::TechniqueMapped);
    assert_eq!(Look::DEFAULT.shading_tier, ShadingTier::TechniqueMapped);
    assert_eq!(
        View::square(64).look.shading_tier,
        ShadingTier::TechniqueMapped
    );

    let default_mat = Material::default();
    assert!(default_mat.native_shader.is_none());
    assert_eq!(
        default_mat.native_shader_status(),
        NativeShaderStatus::Unbound
    );

    let ready = sample_binding(true);
    assert_eq!(ready.status_label(), "Active");
    assert_eq!(
        ready.status(),
        NativeShaderStatus::Ready {
            shader_id: 0x1234_5678_9abc_def0,
            vs_index: 12,
            ps_index: 34,
        }
    );

    let fallback = sample_binding(false);
    assert_eq!(fallback.status_label(), "Fallback");
    assert_eq!(
        fallback.status(),
        NativeShaderStatus::Fallback {
            shader_id: 0x1234_5678_9abc_def0,
            vs_index: 12,
            ps_index: 34,
            reason: "pixel shader writes oC1 (deferred G-buffer)".to_owned(),
        }
    );
}

#[test]
fn float_int_bool_uniform_packing_injects_matrices_and_respects_world_rows() {
    let mut binding = sample_binding(true);
    // Pre-seed c13 (right after 3-row world at c10..c12) to verify world_rows=3 does not clobber c13.
    binding.float_constants.push((13, [9.0, 8.0, 7.0, 6.0]));

    let camera = Camera {
        eye: Vec3::new(0.0, 2.0, 5.0),
        target: Vec3::ZERO,
        up: Vec3::Y,
        fov_y: std::f32::consts::FRAC_PI_4,
        aspect: 1.0,
        near: 0.1,
        far: 100.0,
        projection: Projection::Perspective,
    };
    let world = Mat4::from_translation(Vec3::new(3.0, 4.0, 5.0));
    let matrices = NativeFrameMatrices::from_camera(&camera, world);

    let c_bytes = binding.pack_float_constants(&matrices);
    assert_eq!(c_bytes.len(), SPKG_FLOAT_UNIFORM_BYTES);
    assert_eq!(read_f32_reg(&c_bytes, 8), [0.25, 0.5, 0.75, 1.0]);
    for row in 0..4 {
        assert_eq!(
            read_f32_reg(&c_bytes, row),
            matrices.world_view_proj.col(row).to_array()
        );
        assert_eq!(
            read_f32_reg(&c_bytes, 4 + row),
            matrices.view_proj.col(row).to_array()
        );
    }
    for row in 0..3 {
        assert_eq!(
            read_f32_reg(&c_bytes, 10 + row),
            matrices.world.row(row).to_array()
        );
    }
    assert_eq!(read_f32_reg(&c_bytes, 13), [9.0, 8.0, 7.0, 6.0]);

    let i_bytes = binding.pack_int_constants();
    assert_eq!(i_bytes.len(), SPKG_INT_UNIFORM_BYTES);
    let i2 = &i_bytes[2 * 16..3 * 16];
    let parsed_i2: [i32; 4] = [
        i32::from_le_bytes([i2[0], i2[1], i2[2], i2[3]]),
        i32::from_le_bytes([i2[4], i2[5], i2[6], i2[7]]),
        i32::from_le_bytes([i2[8], i2[9], i2[10], i2[11]]),
        i32::from_le_bytes([i2[12], i2[13], i2[14], i2[15]]),
    ];
    assert_eq!(parsed_i2, [10, -20, 30, 40]);

    let b_bytes = binding.pack_bool_constants();
    assert_eq!(b_bytes.len(), SPKG_BOOL_UNIFORM_BYTES);
    assert_eq!(
        u32::from_le_bytes([
            b_bytes[3 * 16],
            b_bytes[3 * 16 + 1],
            b_bytes[3 * 16 + 2],
            b_bytes[3 * 16 + 3],
        ]),
        1
    );
    assert_eq!(
        u32::from_le_bytes([
            b_bytes[4 * 16],
            b_bytes[4 * 16 + 1],
            b_bytes[4 * 16 + 2],
            b_bytes[4 * 16 + 3],
        ]),
        0
    );
}

#[test]
fn pack_float_constants_zeros_half_pixel_offset_register() {
    let mut binding = sample_binding(true);
    binding.float_constants.push((9, [0.5, -0.5, 0.25, 1.0]));
    binding.matrix_slots.half_pixel_offset = Some(9);

    let camera = Camera {
        eye: Vec3::new(0.0, 2.0, 5.0),
        target: Vec3::ZERO,
        up: Vec3::Y,
        fov_y: std::f32::consts::FRAC_PI_4,
        aspect: 1.0,
        near: 0.1,
        far: 100.0,
        projection: Projection::Perspective,
    };
    let matrices = NativeFrameMatrices::from_camera(&camera, Mat4::IDENTITY);
    let c_bytes = binding.pack_float_constants(&matrices);

    assert_eq!(read_f32_reg(&c_bytes, 8), [0.25, 0.5, 0.75, 1.0]);
    assert_eq!(read_f32_reg(&c_bytes, 9), [0.0, 0.0, 0.0, 0.0]);
}

#[test]
fn standard_tier_routes_techniques_to_fs_main_while_preserving_blend_depth_and_role() {
    let mut slice = MeshSlice {
        batch: 0,
        base_vertex: 0,
        first_index: 0,
        triangle_indices: 3,
        edge_first: 0,
        edge_indices: 6,
        material: 0,
        double_sided: true,
        is_helper: false,
        blend_mode: BlendMode::Additive,
        depth: DepthState {
            test: true,
            write: false,
        },
        alpha_to_coverage: false,
        technique_shader: TechniqueShaderKind::Water,
        role: MaterialRole::Standard,
        center: [0.0; 3],
    };
    let mapped = slice.pipeline_key_for_tier(false, ShadingTier::TechniqueMapped);
    assert_eq!(mapped.technique_shader, TechniqueShaderKind::Water);
    assert_eq!(mapped.blend, BlendMode::Additive);

    let standard = slice.pipeline_key_for_tier(false, ShadingTier::Standard);
    assert_eq!(standard.technique_shader, TechniqueShaderKind::Standard);
    assert_eq!(standard.blend, BlendMode::Additive);
    assert!(!standard.depth.write);
    assert!(standard.is_double_sided());

    // Build a full DrawList under ShadingTier::Standard and verify Water + Sky route to Standard.
    slice.sync_from_material(&Material {
        technique_kind: TechniqueKind::Water,
        technique_family: TechniqueFamily::Stage,
        blend_mode: BlendMode::Additive,
        alpha: Alpha::Blend,
        depth: DepthState {
            test: true,
            write: false,
        },
        ..Material::default()
    });
    let scene = Scene {
        draws: vec![Draw {
            vertices: vec![Vertex::default(); 3],
            indices: vec![0, 1, 2],
            material: 0,
            mesh: 0,
            ..Draw::default()
        }],
        materials: vec![Material {
            technique_kind: TechniqueKind::Water,
            technique_family: TechniqueFamily::Stage,
            blend_mode: BlendMode::Additive,
            alpha: Alpha::Blend,
            depth: DepthState {
                test: true,
                write: false,
            },
            ..Material::default()
        }],
        ..Scene::default()
    };
    let plan = ScenePlan::build(
        &scene,
        ddon_render::plan::BatchLimits::from_max_buffer(1 << 20),
    );
    let shot = Shot {
        camera: Camera::fit(ddon_render::plan::EMPTY_BOUNDS, 1.0),
        look: Look {
            shading: Shading::Shaded,
            shading_tier: ShadingTier::Standard,
            ..Look::default()
        },
        background: [0.0; 4],
    };
    let draw_list = DrawList::build(&plan.meshes, 1, 1, &shot);
    assert_eq!(draw_list.shading_tier, ShadingTier::Standard);
    assert_eq!(draw_list.steps.len(), 1);
    assert_eq!(
        draw_list.steps[0].pipeline.technique_shader,
        TechniqueShaderKind::Standard
    );
    assert_eq!(draw_list.steps[0].pipeline.blend, BlendMode::Additive);
}

fn read_f32_lanes(bytes: &[u8], vertex_idx: usize, slot_idx: usize, slot_count: usize) -> [f32; 4] {
    let base = (vertex_idx * slot_count + slot_idx) * 16;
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

fn copack_test_layout() -> NativeVertexLayout {
    use NativeChannelTransform::{Identity, SignedNormToUnorm};
    use NativeVertexChannel as Ch;

    NativeVertexLayout {
        slots: vec![
            NativeVertexSlot {
                location: 0,
                channels: [
                    (Ch::PositionX, Identity),
                    (Ch::PositionY, Identity),
                    (Ch::PositionZ, Identity),
                    (Ch::JointWeight(0), Identity),
                ],
            },
            NativeVertexSlot {
                location: 1,
                channels: [
                    (Ch::NormalX, SignedNormToUnorm),
                    (Ch::NormalY, SignedNormToUnorm),
                    (Ch::NormalZ, SignedNormToUnorm),
                    (Ch::Occlusion, Identity),
                ],
            },
            NativeVertexSlot {
                location: 2,
                channels: [
                    (Ch::BinormalX, SignedNormToUnorm),
                    (Ch::BinormalY, SignedNormToUnorm),
                    (Ch::BinormalZ, SignedNormToUnorm),
                    (Ch::TangentW, Identity),
                ],
            },
            NativeVertexSlot {
                location: 3,
                channels: [
                    (Ch::JointIndex(0), Identity),
                    (Ch::JointIndex(1), Identity),
                    (Ch::JointWeight(1), Identity),
                    (Ch::JointWeight(2), Identity),
                ],
            },
            NativeVertexSlot {
                location: 4,
                channels: [
                    (Ch::Uv0U, Identity),
                    (Ch::Uv1V, Identity),
                    (Ch::ConstZero, Identity),
                    (Ch::ConstOne, Identity),
                ],
            },
        ],
    }
}

#[test]
fn pack_co_packed_vertices_packs_channels_transforms_binormal_and_skin_defaults() {
    let layout = copack_test_layout();

    let v0 = Vertex {
        position: [1.0, 2.0, 3.0],
        normal: [0.0, 1.0, 0.0],
        tangent: [1.0, 0.0, 0.0, -1.0],
        uv: [0.25, 0.75],
        uv1: [0.1, 0.9],
        color: [0.2, 0.4, 0.6, 0.8],
    };
    let v1 = Vertex {
        position: [-4.0, 5.0, 6.0],
        normal: [0.0, -1.0, 0.0],
        // Degenerate tangent parallel to normal -> binormal falls back to zero.
        tangent: [0.0, 1.0, 0.0, 1.0],
        uv: [0.5, 0.5],
        uv1: [0.3, 0.7],
        color: [1.0; 4],
    };

    assert_eq!(
        pack_co_packed_vertices(&[], None, &layout),
        Vec::<u8>::new()
    );
    assert_eq!(
        pack_co_packed_vertices(&[v0], None, &NativeVertexLayout::default()),
        Vec::<u8>::new()
    );

    // Without skin: JointIndex(_) == 0.0, JointWeight(0) == 1.0, JointWeight(1..=3) == 0.0.
    let unskinned = pack_co_packed_vertices(&[v0], None, &layout);
    assert_eq!(unskinned.len(), 5 * 16);
    assert_eq!(read_f32_lanes(&unskinned, 0, 0, 5), [1.0, 2.0, 3.0, 1.0]);
    assert_eq!(read_f32_lanes(&unskinned, 0, 1, 5), [0.5, 1.0, 0.5, 1.0]);
    // normal (0,1,0) x tangent (1,0,0) = (0,0,-1); * tangent.w (-1) = (0,0,1) -> unorm (0.5,0.5,1.0).
    assert_eq!(read_f32_lanes(&unskinned, 0, 2, 5), [0.5, 0.5, 1.0, -1.0]);
    assert_eq!(read_f32_lanes(&unskinned, 0, 3, 5), [0.0, 0.0, 0.0, 0.0]);
    assert_eq!(read_f32_lanes(&unskinned, 0, 4, 5), [0.25, 0.9, 0.0, 1.0]);

    // With skin on vertex 0 and missing on vertex 1.
    let skin = DrawSkin {
        skin: 0,
        vertices: vec![SkinVertex {
            joints: [7, 12, 0, 0],
            weights: [0.6, 0.3, 0.1, 0.0],
        }],
    };
    let skinned = pack_co_packed_vertices(&[v0, v1], Some(&skin), &layout);
    assert_eq!(skinned.len(), 2 * 5 * 16);
    assert_eq!(read_f32_lanes(&skinned, 0, 0, 5), [1.0, 2.0, 3.0, 0.6]);
    assert_eq!(read_f32_lanes(&skinned, 0, 3, 5), [7.0, 12.0, 0.3, 0.1]);
    // Vertex 1 falls back to unskinned defaults and degenerate zero binormal -> unorm 0.5.
    assert_eq!(read_f32_lanes(&skinned, 1, 0, 5), [-4.0, 5.0, 6.0, 1.0]);
    assert_eq!(read_f32_lanes(&skinned, 1, 2, 5), [0.5, 0.5, 0.5, 1.0]);
    assert_eq!(read_f32_lanes(&skinned, 1, 3, 5), [0.0, 0.0, 0.0, 0.0]);
}

fn engine_uniform_test_binding() -> NativeShaderBinding {
    let mut binding = sample_binding(true);
    // Pre-seed fog_density = 1.0 and dissolve_enable = 1.0 to prove packing zeroes/neutralizes them.
    binding.float_constants.push((30, [0.5, 0.5, 0.5, 1.0]));
    binding.float_constants.push((31, [0.25, 0.25, 1.0, 0.0]));
    binding.engine_slots = NativeEngineUniformSlots {
        screen_size: EngineRegisterSlot::ps_only(32, 0, 1),
        screen_inv_size: EngineRegisterSlot::ps_only(32, 2, 1),
        view_inv: EngineRegisterSlot::ps_only(33, 0, 4),
        proj_inv: EngineRegisterSlot::ps_only(37, 0, 4),
        view_proj_inv: EngineRegisterSlot::ps_only(41, 0, 4),
        camera_pos: EngineRegisterSlot {
            vs: Some(StageRegisterSlot::new(45, 0, 1)),
            ps: Some(StageRegisterSlot::new(46, 0, 1)),
        },
        camera_dir: EngineRegisterSlot::ps_only(47, 0, 1),
        camera_far_clip_log2: EngineRegisterSlot::ps_only(48, 0, 1),
        camera_far_clip_log2_inv: EngineRegisterSlot::ps_only(48, 1, 1),
        sh_coef: EngineRegisterSlot::ps_only(49, 0, 7),
        fog_density: EngineRegisterSlot::ps_only(30, 3, 1),
        fog_h_density: EngineRegisterSlot::ps_only(56, 3, 1),
        hdr_compress_encode: EngineRegisterSlot::ps_only(57, 0, 1),
        hdr_compress_decode: EngineRegisterSlot::ps_only(57, 1, 1),
        exposure: EngineRegisterSlot::ps_only(57, 2, 1),
        dissolve_enable: EngineRegisterSlot::ps_only(31, 2, 1),
        light_mask: EngineRegisterSlot::ps_only(58, 1, 1),
        matrix_map_scale: EngineRegisterSlot::vs_only(59, 0, 1),
        matrix_map_offset: EngineRegisterSlot::vs_only(59, 1, 1),
        matrix_map_inv_size: EngineRegisterSlot::vs_only(60, 0, 1),
        light_param0: EngineRegisterSlot::ps_only(61, 0, 3),
        ..NativeEngineUniformSlots::default()
    };
    binding
}

#[test]
fn native_frame_uniforms_packs_engine_slots_inverses_fog_zero_sh_skin_and_light() {
    let binding = engine_uniform_test_binding();
    let camera = Camera {
        eye: Vec3::new(0.0, 2.0, 6.0),
        target: Vec3::ZERO,
        up: Vec3::Y,
        fov_y: std::f32::consts::FRAC_PI_4,
        aspect: 16.0 / 9.0,
        near: 0.5,
        far: 127.0,
        projection: Projection::Perspective,
    };
    let lights = [SceneLight::Directional {
        direction: [0.0, 1.0, 0.0],
        day_color: [0.9, 0.8, 0.7],
        night_color: [0.2, 0.3, 0.4],
    }];
    let frame =
        NativeFrameUniforms::from_camera_and_scene(&camera, Mat4::IDENTITY, &lights, 1280, 720, 4);
    let bytes = binding.pack_float_constants_with_frame(&frame);

    assert_eq!(
        read_f32_lanes(&bytes, 0, 32, 1),
        [1280.0, 720.0, 1.0 / 1280.0, 1.0 / 720.0]
    );
    assert_eq!(read_f32_lanes(&bytes, 0, 30, 1), [0.5, 0.5, 0.5, 0.0]);
    assert_eq!(read_f32_lanes(&bytes, 0, 56, 1)[3], 0.0);
    assert_eq!(read_f32_lanes(&bytes, 0, 31, 1)[2], 0.0);
    assert_eq!(read_f32_lanes(&bytes, 0, 57, 1)[..3], [1.0, 1.0, 1.0]);
    assert_eq!(read_f32_lanes(&bytes, 0, 45, 1)[..3], [0.0, 2.0, 6.0]);
    assert_eq!(read_f32_lanes(&bytes, 0, 46, 1)[..3], [0.0, 2.0, 6.0]);
    let clip_log = read_f32_lanes(&bytes, 0, 48, 1);
    assert!((clip_log[0] - 7.0).abs() < 1.0e-5);
    assert!((clip_log[1] - 1.0 / 7.0).abs() < 1.0e-5);
    let vp_inv = Mat4::from_cols_array_2d(&[
        read_f32_lanes(&bytes, 0, 41, 1),
        read_f32_lanes(&bytes, 0, 42, 1),
        read_f32_lanes(&bytes, 0, 43, 1),
        read_f32_lanes(&bytes, 0, 44, 1),
    ]);
    let prod = frame.matrices.view_proj * vp_inv;
    for col in 0..4 {
        for row in 0..4 {
            let expected = if col == row { 1.0 } else { 0.0 };
            assert!((prod.col(col)[row] - expected).abs() < 1.0e-3);
        }
    }
    assert!(read_f32_lanes(&bytes, 0, 49, 1)[3] > 0.1);
    assert_eq!(
        read_f32_lanes(&bytes, 0, 59, 1)[..3],
        [3.0 / 12.0, 0.5 / 12.0, 0.5]
    );
    assert_eq!(
        read_f32_lanes(&bytes, 0, 60, 1),
        [1.0 / 12.0, 1.0, 12.0, 1.0]
    );
    assert_eq!(read_f32_lanes(&bytes, 0, 62, 1), [0.0, 1.0, 0.0, 0.0]);
    assert_eq!(read_f32_lanes(&bytes, 0, 63, 1), [0.9, 0.8, 0.7, 1.0]);

    let (w_empty, t_empty) = encode_matrix_map_texels(&[]);
    assert_eq!(w_empty, 3);
    assert_eq!(
        t_empty,
        [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]]
    );
    let mat = Mat4::from_translation(Vec3::new(3.0, -4.0, 5.0));
    let (w, texels) = encode_matrix_map_texels(&[mat]);
    assert_eq!(w, 3);
    assert_eq!(texels[0], [1.0, 0.0, 0.0, 3.0]);
    assert_eq!(texels[1], [0.0, 1.0, 0.0, -4.0]);
    assert_eq!(texels[2], [0.0, 0.0, 1.0, 5.0]);
}

#[test]
fn write_matrix_places_4x4_translation_in_c_base_plus_3_and_keeps_3row_world_transposed() {
    let mut binding = sample_binding(true);
    binding.matrix_slots = MatrixRegisterSlots {
        world_view_proj: Some(0),
        view_proj: Some(4),
        world: Some(8),
        view: Some(12),
        proj: Some(16),
        world_inverse_transpose: Some(20),
        world_rows: MatrixRows::Four,
        half_pixel_offset: None,
    };
    binding.engine_slots = NativeEngineUniformSlots {
        view: EngineRegisterSlot::vs_only(24, 0, 4),
        proj: EngineRegisterSlot::vs_only(28, 0, 4),
        view_proj: EngineRegisterSlot::vs_only(32, 0, 4),
        view_inv: EngineRegisterSlot::vs_only(36, 0, 4),
        proj_inv: EngineRegisterSlot::vs_only(40, 0, 4),
        view_proj_inv: EngineRegisterSlot::vs_only(44, 0, 4),
        ..NativeEngineUniformSlots::default()
    };

    let camera = Camera {
        eye: Vec3::new(0.0, 2.0, 5.0),
        target: Vec3::ZERO,
        up: Vec3::Y,
        fov_y: std::f32::consts::FRAC_PI_4,
        aspect: 1.0,
        near: 0.1,
        far: 100.0,
        projection: Projection::Perspective,
    };
    let world = Mat4::from_translation(Vec3::new(3.0, -4.0, 5.0));
    let frame = NativeFrameUniforms::from_camera_and_scene(&camera, world, &[], 64, 64, 1);
    let c_bytes = binding.pack_float_constants_with_frame(&frame);

    // 4-row fWorld puts translation in c[base + 3] for DX9 /Zpr mul/mad.
    assert_eq!(read_f32_reg(&c_bytes, 11), [3.0, -4.0, 5.0, 1.0]);
    for (base, mat) in [
        (0, frame.matrices.world_view_proj),
        (4, frame.matrices.view_proj),
        (12, frame.matrices.view),
        (16, frame.matrices.proj),
        (24, frame.matrices.view),
        (28, frame.matrices.proj),
        (32, frame.matrices.view_proj),
        (36, frame.view_inv),
        (40, frame.proj_inv),
        (44, frame.view_proj_inv),
    ] {
        for col in 0..4 {
            assert_eq!(read_f32_reg(&c_bytes, base + col), mat.col(col).to_array());
        }
    }

    // 3-row fWorld keeps row-major packing for dot3/dot4 shaders.
    binding.matrix_slots.world_rows = MatrixRows::Three;
    let c_bytes_3 = binding.pack_float_constants_with_frame(&frame);
    assert_eq!(read_f32_reg(&c_bytes_3, 8), [1.0, 0.0, 0.0, 3.0]);
    assert_eq!(read_f32_reg(&c_bytes_3, 9), [0.0, 1.0, 0.0, -4.0]);
    assert_eq!(read_f32_reg(&c_bytes_3, 10), [0.0, 0.0, 1.0, 5.0]);
}

#[test]
fn pack_co_packed_vertices_applies_u16_s8_and_u8nl_channel_transforms() {
    use NativeChannelTransform as Tr;
    use NativeVertexChannel as Ch;

    let layout = NativeVertexLayout {
        slots: vec![NativeVertexSlot {
            location: 0,
            channels: [
                (Ch::JointIndex(0), Tr::U16Bias),
                (Ch::ConstZero, Tr::S8Bias),
                (Ch::Uv0U, Tr::U8nlCurve),
                (Ch::Uv0V, Tr::U8nlCurve),
            ],
        }],
    };
    let vertex = Vertex {
        uv: [0.0, 1.0],
        ..Vertex::default()
    };
    let skin = DrawSkin {
        skin: 0,
        vertices: vec![SkinVertex {
            joints: [7, 0, 0, 0],
            weights: [1.0, 0.0, 0.0, 0.0],
        }],
    };
    let bytes = pack_co_packed_vertices(&[vertex], Some(&skin), &layout);
    let lanes = read_f32_lanes(&bytes, 0, 0, 1);
    assert_eq!(lanes[0], 7.0 - 32768.0);
    assert_eq!(lanes[1], 128.0);
    assert_eq!(lanes[2], 0.0);
    assert!(
        (lanes[3] - 0.5005).abs() < 1.0e-5,
        "u8nl(1.0) -> 0.5005, got {}",
        lanes[3]
    );
    let vs_decoded = lanes[3] / (1.001 - lanes[3]);
    assert!((vs_decoded - 1.0).abs() < 1.0e-4, "roundtrip {vs_decoded}");
}

#[test]
fn overlapping_vs_and_ps_constant_slots_pack_independently() {
    let mut binding = sample_binding(true);
    binding.float_constants = vec![(10, [0.25, 0.5, 0.75, 1.0])];
    binding.matrix_slots = MatrixRegisterSlots {
        view_proj: Some(1),
        ..MatrixRegisterSlots::default()
    };
    binding.engine_slots = NativeEngineUniformSlots {
        light_param0: EngineRegisterSlot::ps_only(1, 0, 8),
        ..NativeEngineUniformSlots::default()
    };

    let camera = Camera {
        eye: Vec3::new(0.0, 2.0, 5.0),
        target: Vec3::ZERO,
        up: Vec3::Y,
        fov_y: std::f32::consts::FRAC_PI_4,
        aspect: 1.0,
        near: 0.1,
        far: 100.0,
        projection: Projection::Perspective,
    };
    let lights = [SceneLight::Directional {
        direction: [0.0, 1.0, 0.0],
        day_color: [0.9, 0.8, 0.7],
        night_color: [0.2, 0.3, 0.4],
    }];
    let frame =
        NativeFrameUniforms::from_camera_and_scene(&camera, Mat4::IDENTITY, &lights, 64, 64, 1);

    let vs_bytes = binding.pack_vs_float_constants_with_frame(&frame);
    let ps_bytes = binding.pack_ps_float_constants_with_frame(&frame);

    for col in 0..4 {
        assert_eq!(
            read_f32_reg(&vs_bytes, 1 + col),
            frame.matrices.view_proj.col(col).to_array()
        );
    }
    assert_eq!(read_f32_reg(&ps_bytes, 1), [0.0, 0.0, 0.0, 0.0]);
    assert_eq!(read_f32_reg(&ps_bytes, 2), [0.0, 1.0, 0.0, 0.0]);
    assert_eq!(read_f32_reg(&ps_bytes, 3), [0.9, 0.8, 0.7, 1.0]);
    assert_eq!(read_f32_reg(&ps_bytes, 4), [0.0, 0.0, 0.0, 0.0]);
    assert_eq!(read_f32_reg(&vs_bytes, 10), [0.25, 0.5, 0.75, 1.0]);
    assert_eq!(read_f32_reg(&ps_bytes, 10), [0.25, 0.5, 0.75, 1.0]);
}

#[test]
fn alpha_ref_none_skips_oob_component_and_preserves_overlapping_dynamic_slot() {
    let mut binding = sample_binding(true);
    binding.float_constants = vec![(10, [0.0, 0.0, 0.0, 1.0]), (11, [0.0, 0.0, 0.0, 1.0])];
    binding.engine_slots = NativeEngineUniformSlots {
        exposure: EngineRegisterSlot::ps_only(10, 0, 1),
        alpha_ref: EngineRegisterSlot::ps_only(10, 0, 1),
        ..NativeEngineUniformSlots::default()
    };
    let camera = Camera {
        eye: Vec3::new(0.0, 2.0, 5.0),
        target: Vec3::ZERO,
        up: Vec3::Y,
        fov_y: std::f32::consts::FRAC_PI_4,
        aspect: 1.0,
        near: 0.1,
        far: 100.0,
        projection: Projection::Perspective,
    };
    let mut frame =
        NativeFrameUniforms::from_camera_and_scene(&camera, Mat4::IDENTITY, &[], 64, 64, 1);
    assert!(frame.alpha_ref.is_none());

    // Overlapping alpha_ref=None preserves the earlier dynamic exposure write.
    let ps_overlap = binding.pack_ps_float_constants_with_frame(&frame);
    assert_eq!(read_f32_reg(&ps_overlap, 10)[0], frame.exposure);

    // Out-of-range component >= 4 must not bleed into register 11.
    binding.engine_slots = NativeEngineUniformSlots {
        exposure: EngineRegisterSlot::ps_only(11, 0, 1),
        alpha_ref: EngineRegisterSlot::ps_only(10, 4, 1),
        ..NativeEngineUniformSlots::default()
    };
    frame.alpha_ref = Some(0.25);
    let ps_oob_some = binding.pack_ps_float_constants_with_frame(&frame);
    assert_eq!(read_f32_reg(&ps_oob_some, 11)[0], frame.exposure);
    frame.alpha_ref = None;
    let ps_oob_none = binding.pack_ps_float_constants_with_frame(&frame);
    assert_eq!(read_f32_reg(&ps_oob_none, 11)[0], frame.exposure);
}
