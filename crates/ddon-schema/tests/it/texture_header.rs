//! Equivalence-class table for `ddon_schema::texture::header_info` and
//! `ddon_schema::shader::Pass::state_indices`.

use ddon_schema::Layout;
use ddon_schema::Text;
use ddon_schema::shader::{
    BLEND, Effect, EffectEditError, HANDLE_ID_SHIFT, INPUTLAYOUT, InputLayout, Kept, Object,
    ObjectBody, ObjectHandle, PASS_TYPES, Pass, PassStateIndices, PassType, Stage as SourceStage,
    object_id,
};
use ddon_schema::shader_package::program::{ProgramError, Stage, UnsupportedSourceStage};
use ddon_schema::shader_package::synth::{ForkTarget, SynthError};
use ddon_schema::shader_package::{
    Package, Program, ProgramIndex, Shader as PackageShader, ShaderId,
};
use ddon_schema::texture::{TextureHeaderInfo, VERSION, VERSION_LINEAR, header_info};
use rstest::rstest;

fn tex_header(magic: [u8; 4], version: u16, format: u8, word3_top: u8) -> Vec<u8> {
    let mut bytes = vec![0u8; 16];
    bytes[..4].copy_from_slice(&magic);
    bytes[4..6].copy_from_slice(&version.to_le_bytes());
    bytes[0x0d] = format;
    bytes[0x0f] = word3_top;
    bytes
}

#[rstest]
#[case::v209d_default(
    tex_header(*b"TEX\0", VERSION, 47, 0x00),
    Some(TextureHeaderInfo { version: VERSION, format: 47, render_target: false }),
)]
#[case::va09d_linear_is_render_target(
    tex_header(*b"TEX\0", VERSION_LINEAR, 24, 0x00),
    Some(TextureHeaderInfo { version: VERSION_LINEAR, format: 24, render_target: true }),
)]
#[case::v209d_with_render_target_bit(
    tex_header(*b"TEX\0", VERSION, 19, 0x40),
    Some(TextureHeaderInfo { version: VERSION, format: 19, render_target: true }),
)]
#[case::bad_magic(tex_header(*b"MFX\0", VERSION, 47, 0x00), None)]
#[case::unsupported_version(tex_header(*b"TEX\0", 0x209c, 47, 0x00), None)]
#[case::short_slice(vec![b'T', b'E', b'X', 0, 0x9d, 0x20], None)]
fn texture_header_info_cases(#[case] bytes: Vec<u8>, #[case] expected: Option<TextureHeaderInfo>) {
    assert_eq!(header_info(&bytes), expected);
}

#[rstest]
#[case::zero(0, PassStateIndices { blend: 0, rasterizer: 0, depth_stencil: 0 })]
#[case::distinct_fields(
    0x0d | (0x2a << 10) | (0x1ff << 20),
    PassStateIndices { blend: 0x0d, rasterizer: 0x2a, depth_stencil: 0x1ff },
)]
#[case::max_masks(
    0x3ff | (0x3ff << 10) | (0xfff << 20),
    PassStateIndices { blend: 0x3ff, rasterizer: 0x3ff, depth_stencil: 0xfff },
)]
fn pass_state_indices_unpacks_bitfields(#[case] states: u32, #[case] expected: PassStateIndices) {
    let pass = Pass {
        states,
        ..Pass::default()
    };
    assert_eq!(pass.state_indices(), expected);
}

fn empty_effect(objects: Vec<Option<Object>>) -> Effect {
    Effect {
        shader_version: 1,
        objects,
        string_pool: Vec::new(),
        fill: 0,
    }
}

fn named_input_layout(name: &str, index: u16) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind: INPUTLAYOUT,
        attr: 0,
        sindex: 0,
        index,
        hash: 0,
        body: ObjectBody::InputLayout(InputLayout {
            stride: 12,
            elements: Vec::new(),
        }),
    }
}

#[test]
fn effect_edit_helpers_cover_kept_lookup_patch_and_layouts() {
    let kept_obj = Object {
        name: Some(Text::from("kept_one")),
        sname: None,
        kind: BLEND,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Kept(Kept {
            layout: Layout::Pc,
            at: 0,
            annotation_num: 0,
            annotations: 0,
            bytes: vec![1, 2, 3],
        }),
    };
    let fx_kept = empty_effect(vec![Some(kept_obj)]);
    assert!(fx_kept.has_kept_objects());
    assert_eq!(fx_kept.first_kept_object().map(|(i, _)| i), Some(0));

    let il_obj = named_input_layout("IL_Pos", 0);
    let mut fx = empty_effect(vec![
        Some(named_input_layout("AlphaLayout", 0)),
        Some(named_input_layout("AlphaLayout", 1)),
        Some(il_obj),
    ]);
    assert!(!fx.has_kept_objects());
    assert!(matches!(
        fx.object_by_index_or_name("alphalayout"),
        Err(EffectEditError::AmbiguousLookup { count: 2, .. })
    ));
    assert_eq!(fx.object_by_index_or_name("1").map(|(i, _)| i), Ok(1));

    let mut replacement = named_input_layout("AlphaLayout", 1);
    replacement.attr = 77;
    assert_eq!(fx.patch_object(replacement), Ok(1));
    assert_eq!(fx.object(1).map(|o| o.attr), Some(77));

    assert_eq!(
        fx.resolve_input_layout_handles(&["IL_Pos"]),
        Ok([object_id(b"IL_Pos") << HANDLE_ID_SHIFT, 0, 0, 0])
    );
    assert!(matches!(
        fx.resolve_input_layout_handles(&["Missing"]),
        Err(EffectEditError::MissingInputLayout { .. })
    ));
}

#[test]
fn package_stage_and_fork_validation_helpers() {
    let prog = Program {
        reserved: false,
        compiled: false,
        regcount: 0,
        crc: 0,
        code: Vec::new(),
    };
    let pkg = Package {
        buckets: vec![0; 4096],
        shaders: vec![PackageShader::default()],
        params: Vec::new(),
        resources: Vec::new(),
        inputs: Vec::new(),
        vertex: vec![prog.clone(), prog.clone()],
        pixel: vec![prog.clone()],
        geometry: vec![prog],
        tables: Vec::new(),
    };
    assert_eq!(pkg.stage_and_index(0), Ok((Stage::Vertex, 0)));
    assert_eq!(pkg.stage_and_index(2), Ok((Stage::Pixel, 0)));
    assert_eq!(pkg.stage_and_index(3), Ok((Stage::Geometry, 0)));
    assert_eq!(
        pkg.stage_and_index(4),
        Err(ProgramError::NoProgram { index: 4, count: 4 })
    );
    assert_eq!(
        pkg.validate_fork_target(0, ForkTarget::Shader(0)),
        Ok((Stage::Vertex, 0))
    );
    assert!(matches!(
        pkg.validate_fork_target(1, ForkTarget::Shader(0)),
        Err(SynthError::ForkShaderMismatch {
            shader_index: 0,
            stage: Stage::Vertex,
            actual: 0,
            global_index: 1,
            stage_index: 1,
        })
    ));
    assert_eq!(
        pkg.validate_fork_target(3, ForkTarget::Shader(0)),
        Err(SynthError::UnsupportedStage(Stage::Geometry))
    );
}

#[test]
fn shader_domain_newtypes_and_stage_conversions() {
    let sid = ShaderId::from(0x0123_4567_89ab_cdef);
    assert_eq!(sid.raw(), 0x0123_4567_89ab_cdef);
    assert_eq!(sid.to_string(), "0x0123456789abcdef");
    assert_eq!(sid.bucket(), 0xdef);
    assert!(!sid.is_null());
    assert!(ShaderId::default().is_null());

    let pidx = ProgramIndex::from(42);
    assert_eq!(pidx.raw(), 42);
    assert_eq!(pidx.to_string(), "42");

    let handle = ObjectHandle::from_parts(0x1_2345, 0x678);
    assert_eq!(handle.id(), 0x1_2345);
    assert_eq!(handle.index(), 0x678);
    assert_eq!(handle.index_usize(), 0x678);
    assert!(!handle.is_null());
    assert_eq!(handle.with_index(5).index(), 5);
    assert_eq!(handle.with_index(5).id(), 0x1_2345);
    assert!(ObjectHandle::default().is_null());

    assert!(PassType(12).is_deferred());
    assert!(PassType(13).is_deferred());
    assert!(PassType(15).is_deferred());
    assert!(PassType(17).is_deferred());
    assert!(!PassType(0).is_deferred());
    assert!(!PassType(1).is_deferred());
    assert_eq!(PassType(12).raw(), 12);
    assert_eq!(PassType(12).name(), Some(PASS_TYPES[12]));
    assert_eq!(PassType(250).name(), None);

    assert_eq!(Stage::from(SourceStage::Vertex), Stage::Vertex);
    assert_eq!(Stage::from(SourceStage::Pixel), Stage::Pixel);
    assert_eq!(
        SourceStage::try_from(Stage::Vertex),
        Ok(SourceStage::Vertex)
    );
    assert_eq!(SourceStage::try_from(Stage::Pixel), Ok(SourceStage::Pixel));
    assert_eq!(
        SourceStage::try_from(Stage::Geometry),
        Err(UnsupportedSourceStage(Stage::Geometry))
    );
}
