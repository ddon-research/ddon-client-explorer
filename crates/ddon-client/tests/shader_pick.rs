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
    BRIDGE_LAYOUT, ColorSpace, DEPENDENCY_CYCLE, DrawState, Lambert, PASS_OVERLAP,
    PASS_TRANSPARENT, RequestHead, States, TextureUsage, ps4_texture_crc, request_words, shader_id,
    texture_crc,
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
        bytes.extend(pass.rest.iter().flat_map(|word| word.to_le_bytes()));
    }
    bytes
}

/// A pass with a vertex and a pixel function.
fn pass(vs: u32, ps: u32) -> Pass {
    Pass {
        vs_handle: vs,
        ps_handle: ps,
        states: 0x0040_1002,
        rest: [0xb56, 0x3256, 0],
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

/// An effect file holding the slots a draw sets and their functions at the indexes the client's
/// effect file has them.
fn draw_effect() -> Effect {
    let named = [
        (1024, "FLinearColor"),
        (1025, "FLinearColorSRGB"),
        (1290, "FSkinning"),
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
    ];
    let mut objects = vec![None; 1787];
    for (index, name) in named {
        objects[index] = Some(function(name, index, &[]));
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
        scene_pass,
        lambert,
        color: ColorSpace::Srgb,
        encode_targets: 13,
    }
}

/// The skinned layout with eight weights.
const SKIN_8: u32 = 0xbb42_4024;

/// Each row's crcs are the literals the game's draw writes to the slots `FSkinning`,
/// `FSkinningPF` and `FDeferredLightingEncodeParameter`, with `FLinearColor` set to
/// `FLinearColorSRGB` (0x45EF7401).
#[rstest]
#[case::no_weights(draw(0, SKIN_8, 4, Lambert::Full), [1290, 1298, 1784], 1)]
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
