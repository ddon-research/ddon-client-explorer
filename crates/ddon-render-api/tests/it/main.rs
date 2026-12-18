//! Unit tests for pure rendering shader-binding descriptors.

use ddon_render_api::{
    ChannelTransform, DepthState, EngineRegisterSlot, EngineUniformSlots, InvalidMatrixRows,
    MatrixRegisterSlots, MatrixRows, OutputEncode, SamplerRole, StageRegisterSlot, VertexAttr,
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
