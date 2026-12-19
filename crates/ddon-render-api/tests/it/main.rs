//! Unit tests for pure rendering shader-binding descriptors.

use ddon_render_api::{
    BlendEquation, BlendFactor, BlendOp, ChannelTransform, CompressedFormat, DepthState,
    EngineRegisterSlot, EngineUniformSlots, InvalidMatrixRows, MaterialTextureSlot,
    MatrixRegisterSlots, MatrixRows, OutputEncode, ParseBlendFactorError, ParseBlendOpError,
    ParseMaterialTextureSlotError, SamplerRole, SceneLight, StageRegisterSlot, VertexAttr,
    VertexAttrKind, VertexChannel, VertexLayout, VertexSlot,
};
use rstest::rstest;

#[rstest]
#[case::empty(MatrixRegisterSlots::default(), false)]
#[case::world(MatrixRegisterSlots { world: Some(4), ..Default::default() }, true)]
#[case::world_view_proj(MatrixRegisterSlots { world_view_proj: Some(0), ..Default::default() }, true)]
#[case::world_inverse_transpose(
    MatrixRegisterSlots { world_inverse_transpose: Some(8), ..Default::default() },
    true
)]
#[case::view_proj_only(
    MatrixRegisterSlots { view_proj: Some(0), view: Some(4), proj: Some(8), ..Default::default() },
    false
)]
fn matrix_register_slots_uses_world(#[case] slots: MatrixRegisterSlots, #[case] expected: bool) {
    assert_eq!(slots.uses_world(), expected);
}

#[test]
fn engine_register_slot_constructors() {
    let vs = EngineRegisterSlot::vs_only(10, 1, 2);
    assert!(vs.is_some());
    assert_eq!(vs.vs, Some(StageRegisterSlot::new(10, 1, 2)));
    assert_eq!(vs.ps, None);

    let ps = EngineRegisterSlot::ps_only(20, 0, 4);
    assert!(ps.is_some());
    assert_eq!(ps.vs, None);
    assert_eq!(ps.ps, Some(StageRegisterSlot::new(20, 0, 4)));

    assert!(!EngineRegisterSlot::default().is_some());
    assert!(!EngineUniformSlots::default().camera_pos.is_some());
}

#[rstest]
#[case::zero(0x0, OutputEncode::Raw)]
#[case::srgb_0x5(0x5, OutputEncode::Srgb0x5)]
#[case::srgb_0x6(0x6, OutputEncode::SrgbRcRgb0x6)]
#[case::srgb_0x7(0x7, OutputEncode::SrgbRrRgbI0x7)]
#[case::high_bits_ignored(0x1230_0006, OutputEncode::SrgbRcRgb0x6)]
#[case::unknown_nibble_raw(0xf, OutputEncode::Raw)]
fn output_encode_decodes_low_nibble(#[case] mask: u32, #[case] expected: OutputEncode) {
    assert_eq!(OutputEncode::from_encode_targets(mask), expected);
}

#[test]
fn sampler_role_and_vertex_layout_defaults() {
    let unit_role: SamplerRole = SamplerRole::default();
    assert_eq!(unit_role, SamplerRole::SceneTexture(()));

    let indexed_role: SamplerRole<usize> = SamplerRole::SceneTexture(3);
    assert_eq!(indexed_role, SamplerRole::SceneTexture(3));

    let layout = VertexLayout {
        slots: vec![VertexSlot {
            location: 0,
            channels: [
                (VertexChannel::PositionX, ChannelTransform::Identity),
                (VertexChannel::PositionY, ChannelTransform::Identity),
                (VertexChannel::PositionZ, ChannelTransform::Identity),
                (VertexChannel::ConstOne, ChannelTransform::Identity),
            ],
        }],
    };
    assert_eq!(layout.slots.len(), 1);
    let attr = VertexAttr {
        location: 0,
        kind: VertexAttrKind::Position,
    };
    assert_eq!(attr.kind, VertexAttrKind::Position);
}

#[rstest]
#[case::three(3, Ok(MatrixRows::Three), 3)]
#[case::four(4, Ok(MatrixRows::Four), 4)]
#[case::zero(0, Err(InvalidMatrixRows(0)), 4)]
#[case::two(2, Err(InvalidMatrixRows(2)), 4)]
#[case::five(5, Err(InvalidMatrixRows(5)), 4)]
fn matrix_rows_try_from_and_count(
    #[case] input: u8,
    #[case] expected: Result<MatrixRows, InvalidMatrixRows>,
    #[case] fallback_count: usize,
) {
    assert_eq!(MatrixRows::default(), MatrixRows::Four);
    assert_eq!(MatrixRows::default().count(), 4);
    assert_eq!(MatrixRows::Three.count(), 3);
    assert_eq!(MatrixRows::Four.count(), 4);
    let parsed = MatrixRows::try_from(input);
    assert_eq!(parsed, expected);
    assert_eq!(parsed.unwrap_or_default().count(), fallback_count);
    if let Err(err) = parsed {
        assert!(err.to_string().contains(&input.to_string()));
    }
}

#[test]
fn depth_state_defaults_and_variants() {
    let def = DepthState::default();
    assert!(def.test);
    assert!(def.write);
    let read_only = DepthState {
        test: true,
        write: false,
    };
    assert_ne!(def, read_only);
}

#[test]
fn scene_light_scaled_only_modifies_point_lights() {
    let point = SceneLight::Point {
        position: [100.0, -200.0, 300.0],
        day_color: [1.0, 0.8, 0.6],
        night_color: [0.5, 0.4, 0.3],
        start: 50.0,
        end: 250.0,
    };
    assert_eq!(
        point.scaled(0.01),
        SceneLight::Point {
            position: [1.0, -2.0, 3.0],
            day_color: [1.0, 0.8, 0.6],
            night_color: [0.5, 0.4, 0.3],
            start: 0.5,
            end: 2.5,
        }
    );
    let dir = SceneLight::Directional {
        direction: [0.0, 1.0, 0.0],
        day_color: [1.0; 3],
        night_color: [0.2; 3],
    };
    assert_eq!(dir.scaled(0.01), dir);
}

#[rstest]
#[case::bc1_unorm(CompressedFormat::Bc1Unorm, 8, CompressedFormat::Bc1UnormSrgb)]
#[case::bc2_srgb(CompressedFormat::Bc2UnormSrgb, 16, CompressedFormat::Bc2UnormSrgb)]
#[case::bc3_unorm(CompressedFormat::Bc3Unorm, 16, CompressedFormat::Bc3UnormSrgb)]
#[case::bc4_stays_linear(CompressedFormat::Bc4Unorm, 8, CompressedFormat::Bc4Unorm)]
#[case::bc5_unorm_stays_linear(CompressedFormat::Bc5Unorm, 16, CompressedFormat::Bc5Unorm)]
#[case::bc5_snorm_stays_linear(CompressedFormat::Bc5Snorm, 16, CompressedFormat::Bc5Snorm)]
#[case::bc7_unorm(CompressedFormat::Bc7Unorm, 16, CompressedFormat::Bc7UnormSrgb)]
fn compressed_format_block_bytes_and_srgb(
    #[case] fmt: CompressedFormat,
    #[case] bytes: u32,
    #[case] srgb: CompressedFormat,
) {
    assert_eq!(fmt.block_bytes(), bytes);
    assert_eq!(fmt.with_srgb(true), srgb);
    assert_eq!(srgb.with_srgb(false).block_bytes(), bytes);
}

#[test]
fn blend_types_and_material_texture_slots_round_trip() {
    for factor in [
        BlendFactor::Zero,
        BlendFactor::One,
        BlendFactor::SrcColor,
        BlendFactor::OneMinusSrcColor,
        BlendFactor::SrcAlpha,
        BlendFactor::OneMinusSrcAlpha,
        BlendFactor::DestAlpha,
        BlendFactor::OneMinusDestAlpha,
        BlendFactor::DestColor,
        BlendFactor::OneMinusDestColor,
        BlendFactor::SrcAlphaSaturate,
        BlendFactor::ConstantColor,
        BlendFactor::OneMinusConstantColor,
    ] {
        let name = factor.as_str().expect("named factor");
        assert_eq!(BlendFactor::parse(name), Some(factor));
        assert_eq!(name.parse::<BlendFactor>(), Ok(factor));
        assert_eq!(factor.to_string(), name);
    }
    assert_eq!(BlendFactor::Other(99).as_str(), None);
    assert_eq!(BlendFactor::Other(99).to_string(), "Other(99)");
    assert_eq!(
        "Nope".parse::<BlendFactor>(),
        Err(ParseBlendFactorError("Nope".to_owned()))
    );

    for op in [
        BlendOp::Add,
        BlendOp::Subtract,
        BlendOp::ReverseSubtract,
        BlendOp::Min,
        BlendOp::Max,
    ] {
        let name = op.as_str().expect("named op");
        assert_eq!(BlendOp::parse(name), Some(op));
        assert_eq!(name.parse::<BlendOp>(), Ok(op));
        assert_eq!(op.to_string(), name);
    }
    assert_eq!(BlendOp::Other(7).as_str(), None);
    assert_eq!(BlendOp::Other(7).to_string(), "Other(7)");
    assert_eq!(
        "Nope".parse::<BlendOp>(),
        Err(ParseBlendOpError("Nope".to_owned()))
    );
    let eq = BlendEquation {
        src: BlendFactor::SrcAlpha,
        dest: BlendFactor::OneMinusSrcAlpha,
        op: BlendOp::Add,
    };
    assert_eq!(eq.to_string(), "SrcAlpha Add OneMinusSrcAlpha");

    for slot in [
        MaterialTextureSlot::AlbedoMap,
        MaterialTextureSlot::NormalMap,
        MaterialTextureSlot::SpecularMap,
        MaterialTextureSlot::EmissionMap,
    ]
    .into_iter()
    .chain(MaterialTextureSlot::EXTENDED)
    {
        let name = slot.as_str();
        assert_eq!(MaterialTextureSlot::parse(name), Some(slot));
        assert_eq!(name.parse::<MaterialTextureSlot>(), Ok(slot));
        assert_eq!(slot.to_string(), name);
    }
    assert_eq!(
        "tUnknown".parse::<MaterialTextureSlot>(),
        Err(ParseMaterialTextureSlotError("tUnknown".to_owned()))
    );
}
