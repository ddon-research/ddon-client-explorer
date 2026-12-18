//! Pure-CPU tests for `SHADER::playout`-driven co-packed `SpkgVertexLayout` decoding.

use super::shader_bind::{
    CONST, CtabEntry, INPUT, OUTPUT, assemble, build_test_effect, compute_id, ctab_comment, dcl,
    dst, forward_draw_state, named_material, op, package_with_shader, sample_ps_code, src,
};
use ddon_client::Text;
use ddon_client::shader::{
    Effect, HANDLE_ID_SHIFT, INPUTLAYOUT, InputElement, InputLayout, Object, ObjectBody, object_id,
};
use ddon_client::shader_package::PackageData;
use ddon_client::shader_package::key::DrawState;
use ddon_export::shader::{
    SpkgChannelTransform, SpkgVertexChannel, TechniqueSelector, resolve_spkg_binding,
};

fn elem(sname: &str, sindex: u8, format: u8, count: u8, offset: u16) -> InputElement {
    InputElement {
        sname: Some(Text::from(sname)),
        sindex,
        format,
        count,
        start: 0,
        offset,
        instance: false,
    }
}

fn copack_effect() -> (Effect, u32) {
    let mut effect = build_test_effect("TMaterialStd");
    let layout_idx = u16::try_from(effect.objects.len()).unwrap_or(0);
    let layout_handle = (object_id(b"IASkinCopack") << HANDLE_ID_SHIFT) | u32::from(layout_idx);
    effect.objects.push(Some(Object {
        name: Some(Text::from("IASkinCopack")),
        sname: None,
        kind: INPUTLAYOUT,
        attr: 0,
        sindex: 0,
        index: layout_idx,
        hash: 7,
        body: ObjectBody::InputLayout(InputLayout {
            stride: 32,
            elements: vec![
                elem("Position", 0, 5, 3, 0),
                elem("Weight", 0, 5, 1, 6),
                elem("Normal", 0, 9, 3, 8),
                elem("Occlusion", 0, 10, 1, 11),
                elem("Tangent", 0, 9, 4, 12),
                elem("Binormal", 0, 9, 3, 16),
                elem("TexCoord", 0, 2, 2, 20),
                elem("TexCoord", 1, 2, 2, 24),
                elem("Joint", 0, 8, 4, 28),
            ],
        }),
    }));
    (effect, layout_handle)
}

fn copack_vs() -> Vec<u8> {
    let ctab = ctab_comment(
        0xfffe_0300,
        "vs_3_0",
        &[CtabEntry {
            name: "fWorldViewProj",
            register_set: 2,
            index: 0,
            count: 4,
            default: None,
        }],
    );
    assemble(
        0xfffe_0300,
        Some(ctab),
        &[
            dcl(0, 0, INPUT, 0),
            dcl(3, 0, INPUT, 1),
            dcl(7, 0, INPUT, 2),
            dcl(5, 0, INPUT, 3),
            dcl(5, 1, INPUT, 4),
            dcl(0, 0, OUTPUT, 0),
            op(20, 0, &[dst(OUTPUT, 0, 0xf), src(INPUT, 0), src(CONST, 0)]),
        ],
    )
}

#[test]
fn playout_resolves_copacked_skin_binormal_and_occlusion_without_unmapped_fallback() {
    use SpkgChannelTransform::{Identity as Id, SignedNormToUnorm as Snorm};
    use SpkgVertexChannel as Ch;

    let (effect, layout_handle) = copack_effect();
    let draw = DrawState {
        inputlayout: layout_handle,
        ..forward_draw_state()
    };
    let id = compute_id(&effect, &draw);
    let mut pkg = package_with_shader(id, copack_vs(), sample_ps_code(false));
    if let PackageData::V36(ref mut core) = pkg.data {
        core.inputs[0].layouts = [layout_handle, 0, 0, 0];
    }

    let resolved = resolve_spkg_binding(
        &effect,
        &pkg,
        TechniqueSelector::Name("TMaterialStd"),
        &named_material("TMaterialStd"),
        &draw,
    )
    .ok();
    assert!(resolved.is_some());
    let Some(resolved) = resolved else { return };

    assert!(
        resolved.forward_compatible,
        "{:?}",
        resolved.fallback_reason
    );
    assert_eq!(resolved.fallback_reason, None);
    assert!(resolved.vertex_layout.is_some());
    let Some(layout) = resolved.vertex_layout.as_ref() else {
        return;
    };
    let expected = [
        (
            0,
            [
                (Ch::PositionX, Id),
                (Ch::PositionY, Id),
                (Ch::PositionZ, Id),
                (Ch::JointWeight(0), Id),
            ],
        ),
        (
            1,
            [
                (Ch::NormalX, Snorm),
                (Ch::NormalY, Snorm),
                (Ch::NormalZ, Snorm),
                (Ch::Occlusion, Id),
            ],
        ),
        (
            2,
            [
                (Ch::BinormalX, Snorm),
                (Ch::BinormalY, Snorm),
                (Ch::BinormalZ, Snorm),
                (Ch::ConstZero, Id),
            ],
        ),
        (
            3,
            [
                (Ch::Uv0U, Id),
                (Ch::Uv0V, Id),
                (Ch::Uv1U, Id),
                (Ch::Uv1V, Id),
            ],
        ),
        (
            4,
            [
                (Ch::JointIndex(0), Id),
                (Ch::JointIndex(1), Id),
                (Ch::JointIndex(2), Id),
                (Ch::JointIndex(3), Id),
            ],
        ),
    ];
    assert_eq!(layout.slots.len(), expected.len());
    for (slot, (loc, channels)) in layout.slots.iter().zip(expected) {
        assert_eq!(slot.location, loc);
        assert_eq!(slot.channels, channels);
    }
}

fn secondary_stream_effect_and_vs() -> (Effect, u32, Vec<u8>) {
    let mut effect = build_test_effect("TMaterialStd");
    let layout_idx = u16::try_from(effect.objects.len()).unwrap_or(0);
    let layout_handle = (object_id(b"IASecondary") << HANDLE_ID_SHIFT) | u32::from(layout_idx);
    // Format codes (1-based IEF_*):
    // 2=F16, 4=U16, 7=S8, 8=U8, 13=U8NL.
    effect.objects.push(Some(Object {
        name: Some(Text::from("IASecondary")),
        sname: None,
        kind: INPUTLAYOUT,
        attr: 0,
        sindex: 0,
        index: layout_idx,
        hash: 9,
        body: ObjectBody::InputLayout(InputLayout {
            stride: 20,
            elements: vec![
                elem("Position", 0, 2, 3, 0),
                elem("Joint", 0, 4, 2, 6),         // U16 -> U16Bias
                elem("SWING_ORIGIN", 0, 7, 3, 10), // unmapped S8 -> ConstZero + Identity
                elem("AmbOcc", 0, 13, 1, 13),      // mapped U8NL -> U8nlCurve
                elem("LightMap", 0, 2, 2, 14),     // mapped Uv1 -> Identity
                elem("VERTEX_NO", 0, 7, 1, 18),    // unmapped S8 -> ConstZero + Identity
            ],
        }),
    }));

    let ctab = ctab_comment(
        0xfffe_0300,
        "vs_3_0",
        &[CtabEntry {
            name: "fWorldViewProj",
            register_set: 2,
            index: 0,
            count: 4,
            default: None,
        }],
    );
    let vs = assemble(
        0xfffe_0300,
        Some(ctab),
        &[
            dcl(0, 0, INPUT, 0), // POSITION0 -> slot 0
            dcl(3, 0, INPUT, 1), // NORMAL0   -> slot 1
            dcl(6, 0, INPUT, 2), // TANGENT0  -> slot 2
            dcl(7, 0, INPUT, 3), // BINORMAL0 -> slot 3
            dcl(5, 0, INPUT, 4), // TEXCOORD0 -> slot 4
            dcl(5, 1, INPUT, 5), // TEXCOORD1 -> slot 5
            dcl(0, 0, OUTPUT, 0),
            op(20, 0, &[dst(OUTPUT, 0, 0xf), src(INPUT, 0), src(CONST, 0)]),
        ],
    );
    (effect, layout_handle, vs)
}

#[test]
fn playout_preserves_unmapped_secondary_stream_slots_and_encodes_s8_u16_u8nl_transforms() {
    use SpkgChannelTransform as Tr;
    use SpkgVertexChannel as Ch;

    let (effect, layout_handle, vs) = secondary_stream_effect_and_vs();
    let draw = DrawState {
        inputlayout: layout_handle,
        ..forward_draw_state()
    };
    let id = compute_id(&effect, &draw);
    let mut pkg = package_with_shader(id, vs, sample_ps_code(false));
    if let PackageData::V36(ref mut core) = pkg.data {
        core.inputs[0].layouts = [layout_handle, 0, 0, 0];
    }

    let resolved = resolve_spkg_binding(
        &effect,
        &pkg,
        TechniqueSelector::Name("TMaterialStd"),
        &named_material("TMaterialStd"),
        &draw,
    )
    .expect("resolves without dropping unmapped secondary slots");
    assert!(
        resolved.forward_compatible,
        "{:?}",
        resolved.fallback_reason
    );
    let layout = resolved.vertex_layout.expect("vertex_layout preserved");
    assert_eq!(layout.slots.len(), 6);
    assert_eq!(
        layout.slots[1].channels,
        [
            (Ch::JointIndex(0), Tr::U16Bias),
            (Ch::JointIndex(1), Tr::U16Bias),
            (Ch::ConstZero, Tr::Identity),
            (Ch::ConstZero, Tr::Identity),
        ]
    );
    assert_eq!(layout.slots[2].channels, [(Ch::ConstZero, Tr::Identity); 4]);
    assert_eq!(
        layout.slots[3].channels,
        [
            (Ch::Occlusion, Tr::U8nlCurve),
            (Ch::ConstZero, Tr::Identity),
            (Ch::ConstZero, Tr::Identity),
            (Ch::ConstZero, Tr::Identity),
        ]
    );
    assert_eq!(
        layout.slots[4].channels,
        [
            (Ch::Uv1U, Tr::Identity),
            (Ch::Uv1V, Tr::Identity),
            (Ch::ConstZero, Tr::Identity),
            (Ch::ConstZero, Tr::Identity),
        ]
    );
    assert_eq!(layout.slots[5].channels, [(Ch::ConstZero, Tr::Identity); 4]);
}
