//! Pure-CPU tests for `ShadingTier`, `NativeShaderBinding`, matrix constant packing, and
//! `ShadingTier::Standard` pipeline routing.

use ddon_render::glam::{Mat4, Vec3};
use ddon_render::plan::{DrawList, MeshSlice, ScenePlan, TechniqueShaderKind};
use ddon_render::{
    Alpha, BlendMode, Camera, Draw, Look, Material, MaterialRole, MatrixRegisterSlots,
    NativeFrameMatrices, NativeShaderBinding, NativeShaderStatus, NativeVertexAttr,
    NativeVertexAttrKind, Projection, SPKG_BOOL_UNIFORM_BYTES, SPKG_FLOAT_UNIFORM_BYTES,
    SPKG_INT_UNIFORM_BYTES, Scene, Shading, ShadingTier, Shot, TechniqueFamily, TechniqueKind,
    Vertex, View,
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
            world_rows: 3,
            half_pixel_offset: None,
        },
        sampler_slots: BTreeMap::from([(0, 0)]),
        vertex_streams: vec![NativeVertexAttr {
            location: 0,
            kind: NativeVertexAttrKind::Position,
        }],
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
            matrices.world_view_proj.row(row).to_array()
        );
        assert_eq!(
            read_f32_reg(&c_bytes, 4 + row),
            matrices.view_proj.row(row).to_array()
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
        blend: true,
        double_sided: true,
        is_helper: false,
        blend_mode: BlendMode::Additive,
        depth_test: true,
        depth_write: false,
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
    assert!(!standard.depth_write);
    assert!(standard.is_double_sided());

    // Build a full DrawList under ShadingTier::Standard and verify Water + Sky route to Standard.
    slice.sync_from_material(&Material {
        technique_kind: TechniqueKind::Water,
        technique_family: TechniqueFamily::Stage,
        blend_mode: BlendMode::Additive,
        alpha: Alpha::Blend,
        depth_write: false,
        ..Material::default()
    });
    let scene = Scene {
        draws: vec![Draw {
            vertices: vec![Vertex::default(); 3],
            indices: vec![0, 1, 2],
            material: 0,
            mesh: 0,
        }],
        materials: vec![Material {
            technique_kind: TechniqueKind::Water,
            technique_family: TechniqueFamily::Stage,
            blend_mode: BlendMode::Additive,
            alpha: Alpha::Blend,
            depth_write: false,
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
