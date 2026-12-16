//! A pass's shader request: its words walked from its stage functions through their
//! dependencies and the request's states, the shader its id finds in a package, and the refusal
//! of a handle that names no object and of functions that depend on themselves. A function's
//! lists and a technique's passes read from the bytes their objects are kept as and are written
//! back in place, byte for byte. A texture state's crc from its format and usage, and the
//! slots a draw sets, at the crcs the game writes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::core::Word;
use ddon_client::shader::{
    Effect, FUNCTION, FUNCTION_LIST_LENGTH, Function, Kept, NOT_A_FUNCTION, NOT_A_TECHNIQUE,
    Object, ObjectBody, PASS_COUNT, Pass, TECHNIQUE, TEXTURE, UNRESOLVED_HANDLE, object_id,
};
use ddon_client::shader_package::key::{
    AlphaTest, AmbientMask, BRIDGE_LAYOUT, ColorSpace, DEPENDENCY_CYCLE, DeferredLight, Dissolve,
    DrawState, Fog, Instancing, Lambert, Lighting, PASS_OVERLAP, PASS_TRANSPARENT, Placement,
    RequestHead, States, TextureUsage, ps4_texture_crc, request_words, shader_id, texture_crc,
};
use ddon_client::shader_package::{Package, Shader, ShaderTable, TABLE_SIZE};
use ddon_client::{Error, Layout, Text};
use rstest::rstest;

/// `nDraw::OBJECT`'s width in `layout`.
const fn object_width(layout: Layout) -> usize {
    match layout {
        Layout::Pc => 0x18,
        Layout::Ps4 => 0x28,
    }
}

/// A function's kept bytes in `layout` at file offset `at`: the three words of bit fields (and
/// the PS4's padding), the five pointers, then `objects` and `depends`.
fn function_bytes(layout: Layout, at: usize, objects: &[u16], depends: &[u16]) -> Vec<u8> {
    let width = layout.pointer_width();
    let pointers = match layout {
        Layout::Pc => 0xc,
        Layout::Ps4 => 0x10,
    };
    let lists = pointers + 5 * width;
    let mut bytes = vec![0; lists];
    let counts = u32::try_from(objects.len() | depends.len() << 10).expect("small");
    bytes[4..8].copy_from_slice(&counts.to_le_bytes());
    let mut place = |slot: usize, list: &[u16], start: usize| {
        if !list.is_empty() {
            let pointer = (at + object_width(layout) + start).to_le_bytes();
            let field = pointers + slot * width;
            bytes[field..field + width].copy_from_slice(&pointer[..width]);
        }
    };
    place(3, objects, lists);
    place(4, depends, lists + 2 * objects.len());
    bytes.extend(
        objects
            .iter()
            .chain(depends)
            .flat_map(|index| index.to_le_bytes()),
    );
    bytes
}

fn kept(layout: Layout, at: usize, bytes: Vec<u8>) -> ObjectBody {
    ObjectBody::Kept(Kept {
        layout,
        at: u64::try_from(at).expect("small"),
        annotation_num: 0,
        annotations: 0,
        bytes,
    })
}

fn object(name: &str, kind: u8, body: ObjectBody) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body,
    }
}

/// A function at `index` of a PC effect file, with its dependencies.
fn function(name: &str, index: usize, depends: &[u16]) -> Object {
    let at = 0x1000 * index;
    let bytes = function_bytes(Layout::Pc, at, &[], depends);
    object(name, FUNCTION, kept(Layout::Pc, at, bytes))
}

/// The handle of the object `name` at `index`.
fn handle(name: &str, index: u32) -> u32 {
    object_id(name.as_bytes()) << 12 | index
}

/// A PC technique's kept bytes: the pass count, then the passes.
fn technique_bytes(passes: &[Pass]) -> Vec<u8> {
    let mut bytes = u32::try_from(passes.len())
        .expect("small")
        .to_le_bytes()
        .to_vec();
    for pass in passes {
        let words = pass.stages();
        // The record's order: vs, ps, gs, hs, ds, cs.
        for word in [words[0], words[4], words[3], words[1], words[2], words[5]] {
            bytes.extend(word.to_le_bytes());
        }
        bytes.extend(pass.states.to_le_bytes());
        bytes.extend(pass.technique.to_le_bytes());
        // annotation_num 0, a name's pool offset, no annotations.
        bytes.extend(0_u16.to_le_bytes());
        bytes.extend(0x3256_u32.to_le_bytes());
        bytes.extend(0_u32.to_le_bytes());
    }
    bytes
}

/// A pass with a vertex and a pixel function.
fn pass(vs: u32, ps: u32) -> Pass {
    Pass {
        vs_handle: vs,
        ps_handle: ps,
        states: 0x0040_1002,
        technique: 0xb56,
        ..Pass::default()
    }
}

/// An effect file: `VS_Main` depends on the texture `tAlbedo` and the function slot `FUV`;
/// `FUVAlt` depends on `tAlbedo`; `FSelf` depends on its own slot; `PS_Main` on nothing.
fn effect() -> Effect {
    let main = pass(handle("VS_Main", 1), handle("PS_Main", 2));
    Effect {
        shader_version: 0,
        objects: vec![
            Some(object(
                "TTest",
                TECHNIQUE,
                kept(Layout::Pc, 0x100, technique_bytes(&[main])),
            )),
            Some(function("VS_Main", 1, &[3, 4])),
            Some(function("PS_Main", 2, &[])),
            Some(object(
                "tAlbedo",
                TEXTURE,
                kept(Layout::Pc, 0x3000, vec![0; 4]),
            )),
            Some(function("FUV", 4, &[])),
            Some(function("FUVAlt", 5, &[3])),
            Some(function("FSelf", 6, &[6])),
            None,
        ],
        string_pool: Vec::new(),
        fill: 0,
    }
}

/// The head of every request below: one input layout and no render target encoding.
const HEAD: RequestHead = RequestHead {
    layouts: [0x7fa7_5024, 0, 0, 0],
    encode_targets: 0,
};

fn id(name: &str) -> u32 {
    object_id(name.as_bytes()) << 12
}

/// A texture state's `crc`.
const TEXTURE_CRC: u32 = 0x00ab_c001;

#[rstest]
#[case::defaults(false, false, vec![id("VS_Main"), id("PS_Main")])]
#[case::a_texture_set(true, false, vec![id("VS_Main"), TEXTURE_CRC, id("PS_Main")])]
#[case::a_slot_set_to_another_function(
    false,
    true,
    vec![id("VS_Main"), id("FUV") ^ id("FUVAlt"), id("PS_Main")]
)]
#[case::both(
    true,
    true,
    vec![id("VS_Main"), id("FUV") ^ id("FUVAlt"), TEXTURE_CRC, TEXTURE_CRC, id("PS_Main")]
)]
fn a_pass_s_words_walk_its_functions_through_the_states(
    #[case] texture: bool,
    #[case] slot: bool,
    #[case] walked: Vec<u32>,
) {
    let effect = effect();
    let mut states = States::defaults(&effect);
    if texture {
        states.set(3, TEXTURE_CRC).expect("a state");
    }
    if slot {
        states
            .set_function(&effect, handle("FUV", 4), handle("FUVAlt", 5))
            .expect("both handles name functions");
    }
    let pass = effect.objects[0]
        .as_ref()
        .expect("the technique")
        .passes()
        .expect("its passes")[0];
    let words = request_words(&effect, &pass, &states, &HEAD).expect("the walk");
    assert_eq!(words, [vec![0x7fa7_5000, 0], walked].concat());
}

#[test]
fn a_request_s_id_finds_its_shader_through_the_package_s_table() {
    let effect = effect();
    let pass = pass(handle("VS_Main", 1), handle("PS_Main", 2));
    let words = request_words(&effect, &pass, &States::defaults(&effect), &HEAD).expect("walks");
    let id = shader_id(&words);
    let mut buckets = vec![0; TABLE_SIZE];
    buckets[usize::try_from(id & 0xfff).expect("12 bits")] = 1;
    let shader = Shader {
        pvs: Word(78),
        ..Shader::default()
    };
    let package = Package {
        buckets,
        shaders: vec![Shader::default(), shader],
        params: Vec::new(),
        resources: Vec::new(),
        inputs: Vec::new(),
        vertex: Vec::new(),
        pixel: Vec::new(),
        geometry: Vec::new(),
        tables: vec![
            ShaderTable {
                id: 0,
                next: 0,
                index: 0,
                conflict: false,
            },
            ShaderTable {
                id,
                next: 0,
                index: 1,
                conflict: false,
            },
        ],
    };
    assert_eq!(package.shader(id), Ok(&shader));
}

#[rstest]
#[case::a_handle_whose_id_names_no_object(pass(handle("VS_Gone", 1), 0), UNRESOLVED_HANDLE)]
#[case::a_function_that_depends_on_its_own_slot(pass(handle("FSelf", 6), 0), DEPENDENCY_CYCLE)]
fn a_request_is_refused_by_name(#[case] pass: Pass, #[case] refusal: Error) {
    let effect = effect();
    let states = States::defaults(&effect);
    assert_eq!(request_words(&effect, &pass, &states, &HEAD), Err(refusal));
}

#[rstest]
#[case::none_pc(Layout::Pc, &[], &[])]
#[case::one_pc(Layout::Pc, &[7], &[3])]
#[case::many_pc(Layout::Pc, &[7, 8], &[3, 4, 5])]
#[case::many_ps4(Layout::Ps4, &[7, 8], &[3, 4, 5])]
fn a_function_s_lists_read_and_write_back_in_place(
    #[case] layout: Layout,
    #[case] objects: &[u16],
    #[case] depends: &[u16],
) {
    let bytes = function_bytes(layout, 0x2000, objects, depends);
    let mut function = object("FTest", FUNCTION, kept(layout, 0x2000, bytes.clone()));
    let read = function.function().expect("the lists read");
    assert_eq!(
        read,
        Function {
            objects: objects.to_vec(),
            depends: depends.to_vec(),
        }
    );
    function.set_function(&read).expect("writes back");
    assert_eq!(function.body, kept(layout, 0x2000, bytes));
    let changed = Function {
        objects: read.objects.iter().map(|index| index + 1).collect(),
        depends: read.depends.iter().map(|index| index + 2).collect(),
    };
    function.set_function(&changed).expect("writes back");
    assert_eq!(function.function(), Ok(changed));
}

#[test]
fn a_function_s_list_of_another_length_is_refused() {
    let mut function = function("FUV", 4, &[3]);
    let longer = Function {
        objects: Vec::new(),
        depends: vec![3, 4],
    };
    assert_eq!(function.set_function(&longer), Err(FUNCTION_LIST_LENGTH));
}

#[rstest]
#[case::none(vec![])]
#[case::one(vec![pass(1, 2)])]
#[case::many(vec![pass(1, 2), pass(3, 0), pass(0, 4)])]
fn a_technique_s_passes_read_and_write_back_in_place(#[case] passes: Vec<Pass>) {
    let bytes = technique_bytes(&passes);
    let mut technique = object("TTest", TECHNIQUE, kept(Layout::Pc, 0x100, bytes.clone()));
    assert_eq!(technique.passes(), Ok(passes.clone()));
    technique.set_passes(&passes).expect("writes back");
    assert_eq!(technique.body, kept(Layout::Pc, 0x100, bytes));
    assert_eq!(technique.set_passes(&[pass(5, 6); 4]), Err(PASS_COUNT));
}

#[rstest]
#[case::a_texture_s_function(object("tAlbedo", TEXTURE, kept(Layout::Pc, 0, vec![0; 4])), NOT_A_FUNCTION)]
#[case::a_function_s_passes(function("FUV", 4, &[]), NOT_A_TECHNIQUE)]
#[case::a_ps4_technique_s_passes(object("TTest", TECHNIQUE, kept(Layout::Ps4, 0, vec![0; 4])), NOT_A_TECHNIQUE)]
fn another_kind_s_lists_are_refused(#[case] object: Object, #[case] refusal: Error) {
    let read = if refusal == NOT_A_FUNCTION {
        object.function().map(|_| ())
    } else {
        object.passes().map(|_| ())
    };
    assert_eq!(read, Err(refusal));
}

#[rstest]
#[case::dummy_nm(31, TextureUsage::DEFAULT, 3)]
#[case::dummy_mm(25, TextureUsage::DEFAULT, 5)]
#[case::mk120000_bm_as_a_render_target(24, TextureUsage::RENDER_TARGET, 0)]
#[case::mk120000_bm_loaded(24, TextureUsage::DEFAULT, 0x80)]
#[case::srgb_with_a_decode_mode(47, TextureUsage::DEFAULT, 0x98)]
#[case::srgb_with_a_decode_mode_as_a_render_target(47, TextureUsage::RENDER_TARGET, 0x18)]
#[case::the_lowest_mapped(15, TextureUsage::DEFAULT, 0xa)]
#[case::unmapped(0, TextureUsage::DEFAULT, 0)]
#[case::the_largest_format(u8::MAX, TextureUsage::DEFAULT, 0)]
fn a_pc_texture_s_crc_is_its_format_s_decode_mode(
    #[case] format: u8,
    #[case] usage: TextureUsage,
    #[case] crc: u32,
) {
    assert_eq!(texture_crc(format, usage), crc);
}

#[rstest]
#[case::nm2(31, 2)]
#[case::grayscale(25, 4)]
#[case::srgb_with_no_decode_mode(24, 0)]
#[case::srgba(47, 0x18)]
#[case::unmapped(0, 0)]
fn a_ps4_texture_s_crc_is_its_format_s_decode_mode(#[case] format: u8, #[case] crc: u32) {
    assert_eq!(ps4_texture_crc(format), crc);
}

/// The slots a draw sets and their functions, at the indexes the client's effect file has
/// them, the dynamic lights aside.
const DRAW_SLOTS: [(usize, &str); 58] = [
    (1024, "FLinearColor"),
    (1025, "FLinearColorSRGB"),
    (1290, "FSkinning"),
    (1291, "FSkinningNone"),
    (1292, "FSkinning1Weight"),
    (1293, "FSkinning2Weight"),
    (1295, "FSkinning4WeightBranch"),
    (1297, "FSkinning8WeightBranch"),
    (1298, "FSkinningPF"),
    (1300, "FSkinningPF1Weight"),
    (1301, "FSkinningPF2Weight"),
    (1303, "FSkinningPF4WeightBranch"),
    (1305, "FSkinningPF8WeightBranch"),
    (1784, "FDeferredLightingEncodeParameter"),
    (1785, "FDeferredLightingEncodeParameterHalfLambert"),
    (1786, "FDeferredLightingEncodeParameterOverlap"),
    (1075, "FAlphaTest"),
    (1077, "FAlphaTestNever"),
    (1078, "FAlphaTestGreater"),
    (1079, "FAlphaTestGreaterEqual"),
    (1080, "FAlphaTestLess"),
    (1081, "FAlphaTestLessEqual"),
    (1082, "FAlphaTestEqual"),
    (1083, "FAlphaTestNotEqual"),
    (1085, "FAlphaToCoverage"),
    (1243, "FBlendFog"),
    (1263, "FFogUber"),
    (1264, "FBlendFogUber"),
    (1265, "FFog"),
    (1273, "FFogVTF"),
    (1370, "FBRDF"),
    (1371, "FBRDFHalfLambert"),
    (1372, "FLighting"),
    (1374, "FDeferredLightingSamplingLight"),
    (1378, "FLightingDeferredLighting"),
    (1379, "FLightingDeferredLightingApproximateSpecular"),
    (1380, "FLightingDeferredLightingSeparateSpecular"),
    (1392, "FAlbedo"),
    (1402, "FOcclusion"),
    (1410, "FBump"),
    (1420, "FLightMask"),
    (1433, "FDiffuse"),
    (1473, "FSpecular"),
    (1479, "FShininess"),
    (1483, "FEmission"),
    (1493, "FDistortion"),
    (1499, "FDissolve"),
    (1501, "FDissolveTexture"),
    (1505, "FColorModifier"),
    (1508, "FDefaultTransparency"),
    (1509, "FUseGlobalTransparency"),
    (1545, "FInstancingMultiply"),
    (1546, "FInstancingMultiplyEnable"),
    (1547, "FInstancing"),
    (1548, "FInstancingEnable"),
    (1826, "FAmbientMask"),
    (1827, "FAmbientMaskEnable"),
    (2193, "FTangentModifier"),
];

/// An effect file holding the slots a draw sets and their functions at the indexes the client's
/// effect file has them.
fn draw_effect() -> Effect {
    let lights = (0..8).flat_map(|n| {
        [
            (1329 + n, format!("FDynamicLight{n}")),
            (1337 + n, format!("FDynamicLightDL{n}")),
        ]
    });
    let mut objects = vec![None; 2194];
    for (index, name) in DRAW_SLOTS
        .into_iter()
        .map(|(index, name)| (index, name.to_owned()))
        .chain(lights)
    {
        objects[index] = Some(function(&name, index, &[]));
    }
    for (index, name) in [
        (872, "tLightAccumulationTexture0"),
        (873, "tLightAccumulationTexture1"),
        (875, "tDSFBuffer"),
        (902, "tNoise"),
        (923, "tAmbientMaskMap"),
    ] {
        objects[index] = Some(object(name, TEXTURE, kept(Layout::Pc, 0, vec![0; 4])));
    }
    Effect {
        shader_version: 0,
        objects,
        string_pool: Vec::new(),
        fill: 0,
    }
}

fn draw(weights: u8, inputlayout: u32, scene_pass: u32, lambert: Lambert) -> DrawState {
    DrawState {
        weights,
        inputlayout,
        placement: Placement::World,
        scene_pass,
        lambert,
        color: ColorSpace::Srgb,
        lighting: Lighting::Forward,
        alpha_test: AlphaTest::Off,
        fog: Fog::Default,
        ambient_mask: AmbientMask::Off,
        instancing: Instancing::Off,
        dissolve: Dissolve::Own,
        encode_targets: 13,
    }
}

/// The solid G-buffer pass with no skinning, under Lambert's lighting.
fn solid() -> DrawState {
    draw(0, SKIN_8, 12, Lambert::Full)
}

/// The skinned layout with eight weights.
const SKIN_8: u32 = 0xbb42_4024;

/// Each row's crcs are the literals the game's draw writes to the slots `FSkinning`,
/// `FSkinningPF` and `FDeferredLightingEncodeParameter`, with `FLinearColor` set to
/// `FLinearColorSRGB` (0x45EF7401).
#[rstest]
#[case::no_weights(draw(0, SKIN_8, 4, Lambert::Full), [0xd3d3_750b, 1298, 1784], 1)]
#[case::no_weights_fixed(
    DrawState { placement: Placement::Fixed, ..draw(0, SKIN_8, 4, Lambert::Full) },
    [1290, 1298, 1784],
    1
)]
#[case::one_weight(draw(1, SKIN_8, 4, Lambert::Full), [0xf68a_c50c, 0xc2ef_c514, 1784], 1)]
#[case::two_weights(draw(2, SKIN_8, 4, Lambert::Full), [0x7723_150d, 0x4346_1515, 1784], 1)]
#[case::three_weights(draw(3, SKIN_8, 4, Lambert::Full), [0x21d7_b50f, 0x2177_0517, 1784], 1)]
#[case::four_weights(draw(4, SKIN_8, 4, Lambert::Full), [0x21d7_b50f, 0x2177_0517, 1784], 1)]
#[case::eight_weights(draw(8, SKIN_8, 4, Lambert::Full), [0x8a48_0511, 0x8ae8_b519, 1784], 1)]
#[case::eight_weights_on_the_bridge_layout(
    draw(8, BRIDGE_LAYOUT, 4, Lambert::Full),
    [0x21d7_b50f, 0x2177_0517, 1784],
    1
)]
#[case::the_overlap_pass(draw(8, SKIN_8, PASS_OVERLAP, Lambert::Half), [0x8a48_0511, 0x8ae8_b519, 0x9ac5_06fa], 1)]
#[case::the_transparent_pass_half_lambert(
    draw(8, SKIN_8, PASS_TRANSPARENT, Lambert::Half),
    [0x8a48_0511, 0x8ae8_b519, 0x86c2_76f9],
    2
)]
#[case::the_transparent_pass(draw(8, SKIN_8, PASS_TRANSPARENT, Lambert::Full), [0x8a48_0511, 0x8ae8_b519, 1784], 2)]
fn a_draw_sets_its_slots_to_the_crcs_the_game_writes(
    #[case] draw: DrawState,
    #[case] crcs: [u32; 3],
    #[case] technique_pass: usize,
) {
    let effect = draw_effect();
    let mut states = States::defaults(&effect);
    draw.apply(&effect, &mut states)
        .expect("every slot resolves");
    let set = [1290, 1298, 1784].map(|slot| states.crc(slot).expect("a state"));
    assert_eq!(set, crcs);
    assert_eq!(states.crc(1024), Ok(0x45ef_7401));
    assert_eq!(draw.technique_pass(), technique_pass);
    assert_eq!(draw.head().words(), [draw.inputlayout & 0xffff_f000, 13]);
}

#[test]
fn a_draw_s_linear_colour_keeps_the_slot_s_own_function() {
    let effect = draw_effect();
    let mut states = States::defaults(&effect);
    let linear = DrawState {
        color: ColorSpace::Linear,
        ..draw(0, SKIN_8, 4, Lambert::Full)
    };
    linear
        .apply(&effect, &mut states)
        .expect("every slot resolves");
    assert_eq!(states.crc(1024), Ok(1024));
}

#[test]
fn a_draw_in_an_effect_file_without_its_slots_is_refused() {
    let effect = effect();
    let mut states = States::defaults(&effect);
    let draw = draw(8, SKIN_8, 4, Lambert::Full);
    assert_eq!(draw.apply(&effect, &mut states), Err(UNRESOLVED_HANDLE));
}

/// The tangent pass's resets: `FLightMask`, `FOcclusion`, `FAlbedo`, `FDiffuse`, `FSpecular`,
/// `FEmission`, `FDistortion` and `FShininess`.
const TANGENT_RESETS: [usize; 8] = [1420, 1402, 1392, 1433, 1473, 1483, 1493, 1479];

/// What a material sets `FBRDF` to before the draw: its own function, or another function
/// (`FLinearColor`'s index).
const BRDF: u32 = 1370;
const OTHER_BRDF: u32 = 1024;

/// Each row's crcs are the literals the PS4 draw code writes (`nDraw::MaterialStd`,
/// `nDraw::Material`, `sScene`, `cDraw::setupDraw` and `cInstancingCulling`), each equal to
/// `((jamcrc(slot) ^ jamcrc(function)) & 0xFFFFF) << 12 | function's index`; a slot the draw
/// sets to its own function holds its index, and a texture slot with no target 0.
#[rstest]
#[case::forward_lighting(solid(), BRDF, &[(1372, 1372), (1374, 1374), (872, 0), (873, 0)])]
#[case::deferred_separate_specular(
    DrawState { lighting: Lighting::Deferred(DeferredLight::SeparateSpecular), ..solid() },
    BRDF,
    &[(1372, 0x6820_d564), (1374, 1374), (872, 0x225b_6000), (873, 0x5152_0000)]
)]
#[case::deferred_approximate_specular(
    DrawState { lighting: Lighting::Deferred(DeferredLight::ApproximateSpecular), ..solid() },
    BRDF,
    &[(1372, 0xfa80_b563), (872, 0x225b_6000), (873, 0)]
)]
#[case::deferred_monochrome(
    DrawState { lighting: Lighting::Deferred(DeferredLight::Monochrome), ..solid() },
    BRDF,
    &[(1372, 0x3dcf_8562), (872, 0x225b_6000), (873, 0)]
)]
#[case::deferred_under_half_lambert(
    DrawState {
        lighting: Lighting::Deferred(DeferredLight::Monochrome),
        lambert: Lambert::Half,
        ..solid()
    },
    BRDF,
    &[(1370, 0x602f_655b), (1372, 0x3dcf_8562), (1784, 0x86c2_76f9)]
)]
#[case::deferred_past_another_brdf(
    DrawState { lighting: Lighting::Deferred(DeferredLight::Monochrome), ..solid() },
    OTHER_BRDF,
    &[(1372, 1372), (872, 0)]
)]
#[case::deferred_on_the_transparent_pass(
    DrawState {
        lighting: Lighting::Deferred(DeferredLight::Monochrome),
        ..draw(0, SKIN_8, PASS_TRANSPARENT, Lambert::Full)
    },
    BRDF,
    &[(1372, 0x3dcf_8562), (872, 0x225b_6000), (875, 0xf006_1000)]
)]
#[case::deferred_on_a_non_deferred_pass(
    DrawState {
        lighting: Lighting::Deferred(DeferredLight::Monochrome),
        ..draw(0, SKIN_8, 14, Lambert::Full)
    },
    BRDF,
    &[(1372, 1372), (872, 0), (875, 0)]
)]
#[case::the_tangent_pass(
    DrawState { lighting: Lighting::Tangent, ..solid() },
    BRDF,
    &[(1372, 0xdc24_0582), (1505, 0x88f8_1891)]
)]
#[case::alpha_test_off(solid(), BRDF, &[(1075, 1075)])]
#[case::alpha_test_never(DrawState { alpha_test: AlphaTest::Compare(0), ..solid() }, BRDF, &[(1075, 0x2b1a_e435)])]
#[case::alpha_test_less(DrawState { alpha_test: AlphaTest::Compare(1), ..solid() }, BRDF, &[(1075, 0x8dcb_a438)])]
#[case::alpha_test_equal(DrawState { alpha_test: AlphaTest::Compare(2), ..solid() }, BRDF, &[(1075, 0xc064_943a)])]
#[case::alpha_test_less_equal(DrawState { alpha_test: AlphaTest::Compare(3), ..solid() }, BRDF, &[(1075, 0x9425_2439)])]
#[case::alpha_test_greater(DrawState { alpha_test: AlphaTest::Compare(4), ..solid() }, BRDF, &[(1075, 0x5432_2436)])]
#[case::alpha_test_not_equal(DrawState { alpha_test: AlphaTest::Compare(5), ..solid() }, BRDF, &[(1075, 0xe927_743b)])]
#[case::alpha_test_greater_equal(DrawState { alpha_test: AlphaTest::Compare(6), ..solid() }, BRDF, &[(1075, 0x8ad6_2437)])]
#[case::alpha_test_always(DrawState { alpha_test: AlphaTest::Compare(7), ..solid() }, BRDF, &[(1075, 1075)])]
#[case::alpha_test_past_the_table(DrawState { alpha_test: AlphaTest::Compare(u8::MAX), ..solid() }, BRDF, &[(1075, 1075)])]
#[case::alpha_to_coverage(DrawState { alpha_test: AlphaTest::Coverage, ..solid() }, BRDF, &[(1075, 0xcd3a_d43d)])]
#[case::fog_default(solid(), BRDF, &[(1265, 1265), (1243, 1243), (1273, 1273)])]
#[case::fog_uber(DrawState { fog: Fog::Uber, ..solid() }, BRDF, &[(1265, 0x587a_24ef), (1243, 0xaefc_84f0)])]
#[case::ambient_mask_off(solid(), BRDF, &[(1826, 1826), (923, 0)])]
#[case::ambient_mask_on_pass_12(
    DrawState { ambient_mask: AmbientMask::On, ..solid() },
    BRDF,
    &[(1826, 0x49d9_b723), (923, 0x0a82_0000)]
)]
#[case::ambient_mask_on_pass_13(
    DrawState { ambient_mask: AmbientMask::On, ..draw(0, SKIN_8, 13, Lambert::Full) },
    BRDF,
    &[(1826, 0x49d9_b723), (923, 0x0a82_0000)]
)]
#[case::ambient_mask_on_another_pass(
    DrawState { ambient_mask: AmbientMask::On, ..draw(0, SKIN_8, 14, Lambert::Full) },
    BRDF,
    &[(1826, 1826), (923, 0)]
)]
#[case::instancing_off(solid(), BRDF, &[(1547, 1547), (1545, 1545), (1508, 1508), (1499, 1499)])]
#[case::instancing_on(
    DrawState { instancing: Instancing::On, ..solid() },
    BRDF,
    &[(1547, 0x6c6f_b60c), (1545, 0xab5f_c60a), (1508, 0x2399_75e5), (1499, 0x950a_65dd), (902, 0)]
)]
#[case::dissolve_own(solid(), BRDF, &[(1499, 1499), (902, 0)])]
#[case::dissolve_texture(
    DrawState { dissolve: Dissolve::Texture, ..solid() },
    BRDF,
    &[(1499, 0x950a_65dd), (902, 0x45fb_b000)]
)]
fn a_draw_s_choices_set_the_crcs_the_game_writes(
    #[case] draw: DrawState,
    #[case] brdf: u32,
    #[case] crcs: &[(usize, u32)],
) {
    let effect = draw_effect();
    let mut states = States::defaults(&effect);
    states.set(1370, brdf).expect("a state");
    draw.apply(&effect, &mut states)
        .expect("every slot resolves");
    for &(slot, crc) in crcs {
        assert_eq!(states.crc(slot), Ok(crc), "state {slot}");
    }
}

#[test]
fn the_tangent_pass_and_no_dynamic_light_set_their_slots_to_their_own_functions() {
    let effect = draw_effect();
    let mut states = States::defaults(&effect);
    let lit: Vec<usize> = TANGENT_RESETS.into_iter().chain(1329..1345).collect();
    for &slot in &lit {
        states.set(slot, 0x1234_5000 | 1024).expect("a state");
    }
    DrawState {
        lighting: Lighting::Tangent,
        ..solid()
    }
    .apply(&effect, &mut states)
    .expect("every slot resolves");
    for slot in lit {
        assert_eq!(
            states.crc(slot),
            Ok(u32::try_from(slot).expect("small")),
            "state {slot}"
        );
    }
}
