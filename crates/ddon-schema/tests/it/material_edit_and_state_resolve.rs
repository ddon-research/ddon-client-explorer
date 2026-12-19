//! Unit tests for validated `rMaterial` mutations and `Effect` render-state resolution.

use ddon_schema::material::{
    LutInfo, MaterialEditError, MaterialInfo, Materials, State, StateBlock, StateKind, TextureData,
    TextureInfo,
};
use ddon_schema::shader::{
    BLEND, BlendDesc, CBUFFER, ConstantBuffer, DEPTHSTENCIL, DepthStencilDesc, Effect, Kept,
    Object, ObjectBody, ObjectHandle, RASTERIZER, Rasterizer, RasterizerSwitches, ResolvedState,
    TEXTURE, Variable, WriteMask, object_id,
};
use ddon_schema::{Layout, Text};

fn sample_object(name: &'static [u8], kind: u8, index: u16, body: ObjectBody) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind,
        attr: 0,
        sindex: 0,
        index,
        hash: 0,
        body,
    }
}

fn kept_pc(bytes: Vec<u8>) -> ObjectBody {
    ObjectBody::Kept(Kept {
        layout: Layout::Pc,
        at: 0,
        annotation_num: 0,
        annotations: 0,
        bytes,
    })
}

fn sample_cb() -> Object {
    sample_object(
        b"$Globals",
        CBUFFER,
        0,
        ObjectBody::ConstantBuffer(ConstantBuffer {
            id: 0,
            variables: vec![Variable {
                name: Some(Text::from(b"fAlbedoColor".as_slice())),
                attr: 0,
                ctype: 3,
                size: 4,
                type_info: 0,
                sname: None,
                sindex: 0,
                offset: 0,
                svalue: 0,
                annotations: Vec::new(),
                initial_values: None,
            }],
            initial_values: vec![0; 4],
        }),
    )
}

fn sample_states() -> Vec<Option<Object>> {
    let blend_desc = BlendDesc {
        atc_enable: false,
        blend_enable: 1,
        blend_src: 4,
        blend_dest: 5,
        blend_op: 0,
        blend_asrc: 1,
        blend_adest: 0,
        blend_aop: 0,
        wmask: [WriteMask::ALL; 8],
    };
    let ds_desc = DepthStencilDesc {
        depth_enable: true,
        depth_wmask: true,
        depth_func: 3,
        stencil_enable: false,
        stencil_rmask: 0xff,
        stencil_wmask: 0xff,
        fface_op_fail: 0,
        fface_op_dfail: 0,
        fface_op_pass: 0,
        fface_func: 0,
        bface_op_fail: 0,
        bface_op_dfail: 0,
        bface_op_pass: 0,
        bface_func: 0,
    };
    let blend_bytes = blend_desc
        .bytes(Layout::Pc)
        .map_or_else(|_| Vec::new(), |bytes| bytes.to_vec());
    let ds_bytes = ds_desc
        .bytes()
        .map_or_else(|_| Vec::new(), |bytes| bytes.to_vec());
    let rast = ObjectBody::Rasterizer(Rasterizer {
        fill_mode: 3,
        cull_mode: 2,
        switches: RasterizerSwitches {
            front_counter: false,
            dclip_enable: true,
            scissor_enable: false,
            msaa_enable: false,
            aline_enable: false,
        },
        reserved: 0,
        dbias: 0,
        dbias_clamp: 0.0,
        dbias_slope: 0.0,
        annotations: Vec::new(),
    });
    vec![
        Some(sample_cb()),
        Some(sample_object(
            b"tAlbedoMap",
            TEXTURE,
            1,
            kept_pc(Vec::new()),
        )),
        Some(sample_object(b"BS_Kept", BLEND, 2, kept_pc(blend_bytes))),
        Some(sample_object(
            b"DS_Kept",
            DEPTHSTENCIL,
            3,
            kept_pc(ds_bytes),
        )),
        Some(sample_object(b"RS_Solid", RASTERIZER, 4, rast)),
        Some(sample_object(b"BS_Bad", BLEND, 5, kept_pc(vec![0xff; 3]))),
        Some(sample_object(b"tKept16", TEXTURE, 6, kept_pc(vec![0; 16]))),
    ]
}

fn sample_effect() -> Effect {
    Effect {
        shader_version: 1,
        objects: sample_states(),
        string_pool: Vec::new(),
        fill: 0,
    }
}

fn sample_materials() -> Materials {
    let mut block = StateBlock {
        states: vec![
            State {
                kind: StateKind::ConstantBuffer,
                group: 0,
                index: 0,
                value: 0,
                handle: 0,
            },
            State {
                kind: StateKind::Texture,
                group: 0,
                index: 0,
                value: 0,
                handle: 1,
            },
        ],
        constants: vec![1.0_f32.to_bits(); 4],
    };
    block.states[0].value = u32::try_from(block.constants_at()).unwrap_or(0);
    Materials {
        shader_version: 1,
        textures: vec![
            TextureInfo {
                dti: 1,
                data: TextureData::Path {
                    path: Text::from(b"tex\\a".as_slice()),
                },
            },
            TextureInfo {
                dti: 0,
                data: TextureData::Lut(LutInfo {
                    kind: 0,
                    format: 0,
                    width: 4,
                    height: 1,
                    min_value: 0.0,
                    max_value: 1.0,
                    param1: 0.0,
                    param2: 0.0,
                    hermite_x: [0; 8],
                    hermite_y: [0; 8],
                }),
            },
        ],
        materials: vec![MaterialInfo {
            dti: 0,
            name: 0,
            bsstate: 0,
            dsstate: 0,
            rsstate: 0,
            reserved1: false,
            id: 0,
            fog: false,
            tangent: false,
            half_lambert: false,
            stencil_ref: 0,
            alphatest_ref: 0,
            polygon_offset: 0,
            alphatest: false,
            alphatest_func: 0,
            draw_pass: 0,
            layer_id: 0,
            deferred_lighting: false,
            blend_factor: [1.0; 4],
            states: block,
            animation: None,
        }],
    }
}

#[test]
fn material_edit_methods_validate_and_mutate() {
    let eff = sample_effect();
    let mut mats = sample_materials();

    assert_eq!(
        mats.set_blend_factor(0, [f32::NAN, 0.0, 0.0, 1.0]),
        Err(MaterialEditError::NonFiniteBlendFactor)
    );
    assert_eq!(
        mats.set_blend_factor(5, [0.5; 4]),
        Err(MaterialEditError::MaterialOutOfRange { index: 5 })
    );
    mats.set_blend_factor(0, [0.25, 0.5, 0.75, 1.0])
        .expect("blend factor ok");
    assert_eq!(mats.materials[0].blend_factor, [0.25, 0.5, 0.75, 1.0]);

    assert_eq!(
        mats.set_constant_member(0, &eff, "bad_key", &[1.0]),
        Err(MaterialEditError::InvalidConstantKey {
            key: "bad_key".to_owned()
        })
    );
    assert_eq!(
        mats.set_constant_member(0, &eff, "$Globals.fAlbedoColor", &[1.0, 2.0]),
        Err(MaterialEditError::ConstantLengthMismatch {
            key: "$Globals.fAlbedoColor".to_owned(),
            expected: 4,
            got: 2
        })
    );
    mats.set_constant_member(0, &eff, "$Globals.fAlbedoColor", &[0.1, 0.2, 0.3, 0.4])
        .expect("constant updated");
    assert_eq!(
        mats.materials[0].states.constants,
        [0.1_f32, 0.2, 0.3, 0.4].map(f32::to_bits)
    );
    mats.materials[0].states.states[0].value += 2;
    assert_eq!(
        mats.set_constant_member(0, &eff, "$Globals.fAlbedoColor", &[0.1, 0.2, 0.3, 0.4]),
        Err(MaterialEditError::ConstantOffsetOutsideBlock)
    );

    assert_eq!(
        mats.set_texture_path(0, &"a".repeat(64)),
        Err(MaterialEditError::TexturePathTooLong)
    );
    assert_eq!(
        mats.set_texture_path(1, "tex\\lut"),
        Err(MaterialEditError::TextureIsLut { index: 1 })
    );
    mats.set_texture_path(0, " tex\\edited ")
        .expect("path trimmed and updated");
    assert_eq!(
        mats.texture_path(0).map(Text::as_bytes),
        Some(b"tex\\edited".as_slice())
    );

    assert_eq!(
        mats.set_texture_slot(0, "tAlbedoMap", Some(&eff), 3),
        Err(MaterialEditError::TextureTableOutOfRange { index: 2 })
    );
    assert_eq!(
        mats.set_texture_slot(0, "tMissing", Some(&eff), 1),
        Err(MaterialEditError::TextureSlotNotFound {
            slot: "tMissing".to_owned()
        })
    );
    mats.set_texture_slot(0, "tAlbedoMap", Some(&eff), 1)
        .expect("slot bound");
    assert_eq!(mats.materials[0].states.states[1].value, 1);
}

#[test]
fn effect_resolve_state_helpers_decode_kept_and_report_fallbacks() {
    let eff = sample_effect();
    let blend_handle = ObjectHandle::from_parts(object_id(b"BS_Kept"), 2).raw();
    let (obj, state) = eff.resolve_blend(blend_handle).expect("blend resolves");
    assert_eq!(
        obj.name.as_ref().map(Text::as_bytes),
        Some(b"BS_Kept".as_slice())
    );
    assert!(matches!(state, ResolvedState::Decoded(desc) if desc.blends(0)));

    let ds_handle = ObjectHandle::from_parts(object_id(b"DS_Kept"), 3).raw();
    let (_, ds_state) = eff.resolve_depth_stencil(ds_handle).expect("ds resolves");
    assert!(
        matches!(ds_state, ResolvedState::Decoded(desc) if desc.depth_enable && desc.depth_func == 3)
    );

    let rs_handle = ObjectHandle::from_parts(object_id(b"RS_Solid"), 4).raw();
    let (_, rs_state) = eff.resolve_rasterizer(rs_handle).expect("rs resolves");
    assert!(matches!(rs_state, ResolvedState::Decoded(rast) if rast.fill_mode == 3));

    let bad_handle = ObjectHandle::from_parts(object_id(b"BS_Bad"), 5).raw();
    let (_, bad_state) = eff.resolve_blend(bad_handle).expect("bad kept resolves");
    assert_eq!(bad_state, ResolvedState::Kept(3));

    let (_, wrong_kind) = eff.resolve_blend(rs_handle).expect("other kind");
    assert_eq!(wrong_kind, ResolvedState::OtherKind(RASTERIZER));

    let kept_tex_handle = ObjectHandle::from_parts(object_id(b"tKept16"), 6).raw();
    let (_, tex_blend) = eff
        .resolve_blend(kept_tex_handle)
        .expect("kept texture resolves");
    assert_eq!(tex_blend, ResolvedState::OtherKind(TEXTURE));
    let (_, tex_rs) = eff
        .resolve_rasterizer(kept_tex_handle)
        .expect("kept texture resolves");
    assert_eq!(tex_rs, ResolvedState::OtherKind(TEXTURE));
    let (_, tex_ds) = eff
        .resolve_depth_stencil(kept_tex_handle)
        .expect("kept texture resolves");
    assert_eq!(tex_ds, ResolvedState::OtherKind(TEXTURE));

    assert!(
        eff.resolve_blend(ObjectHandle::from_parts(0x1_2345, 99).raw())
            .is_none()
    );
}
