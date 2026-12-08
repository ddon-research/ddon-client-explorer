//! rGUI's derived sections: the value pools placed from the parameters' values, the string
//! pool from its texts, the extend data from its blocks and the vertices, and the refusal of
//! an offset that names none of them.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::gui::extend::{
    CHILD_ANIMATION_ROOT, ChildAnimationRoot, Extend, HermiteCurve, MODE_HERMITE2, TEXTURE_SET,
    TextureSet, offsets,
};
use ddon_client::gui::records::{InitParam, Key, Object, Param, Vertex};
use ddon_client::gui::sections::Sections;
use ddon_client::gui::values::Value;
use ddon_client::gui::{Gui, Screen};
use ddon_client::core::Resource;
use ddon_client::tbl2::types::{Array, Bool, F32};
use ddon_client::{Error, Layout, Text};
use ddon_client_test::round_trip::{round_trip, set_word, word};
use rstest::rstest;

/// Where the PC file's sections start, the initial parameters first.
const PC_SECTIONS: usize = 0x130;
/// An `INIT_PARAM`'s size and its `valueOffset`'s place in it.
const INIT_PARAM: usize = 0x10;
const VALUE_OFFSET: usize = 0xc;
/// `HEADER`'s slots: the 8-bit pool's offset, then the 32-bit and 128-bit pools'.
const VALUES8_SLOT: usize = 0xa0 + 4 * 27;
/// `HEADER`'s slot of the string pool's offset.
const STRINGS_SLOT: usize = 0xa0 + 4 * 25;
const NONE: u32 = u32::MAX;

fn screen(sections: Sections) -> Gui {
    Gui::V21f13(Box::new(Screen {
        attr: 0,
        update_time: 0,
        instance_id: 0,
        flow_id: 0,
        variable_id: 0,
        start_instance_index: 0,
        font_filter_num: 0,
        inst_exe_param_num: 0,
        vertex_buffer_size: 0,
        base_z: 0,
        framerate_mode: 0,
        language_setting_no: 0,
        view_size: [1280, 720],
        start_flow_index: 0,
        inst_exe_param_offset: 0,
        sections,
    }))
}

fn init(param_type: u8, value: Value) -> InitParam {
    InitParam {
        param_type,
        prop_name_offset: 0,
        value,
    }
}

fn named() -> Vec<Text> {
    vec![Text::from("Value")]
}

fn ints(values: &[i32]) -> Value {
    Value::Ints(values.to_vec())
}

/// Each initial parameter's `valueOffset` and the three pools' lengths in `bytes`.
fn placed(bytes: &[u8], count: usize) -> (Vec<u32>, [u32; 3]) {
    let words = (0..count)
        .map(|at| word(bytes, PC_SECTIONS + at * INIT_PARAM + VALUE_OFFSET))
        .collect();
    let slot = |at: usize| word(bytes, VALUES8_SLOT + 4 * at);
    let lengths = [
        slot(1) - slot(0),
        slot(2) - slot(1),
        word(bytes, VALUES8_SLOT + 12) - slot(2),
    ];
    (words, lengths)
}

#[rstest]
#[case::one_int(vec![init(1, ints(&[7]))], vec![0], [0, 16, 0])]
#[case::two_equal_ints_share(vec![init(1, ints(&[7])), init(1, ints(&[7]))], vec![0, 0], [0, 16, 0])]
#[case::two_ints_apart(vec![init(1, ints(&[7])), init(1, ints(&[8]))], vec![0, 4], [0, 16, 0])]
#[case::a_float_shares_an_equal_int(
    vec![init(1, ints(&[0x3f80_0000])), init(2, Value::Floats(vec![F32(1.0)]))],
    vec![0, 0],
    [0, 16, 0]
)]
#[case::two_equal_bools_apart(
    vec![init(3, Value::Bools(vec![Bool(true)])), init(3, Value::Bools(vec![Bool(true)]))],
    vec![0, 1],
    [16, 0, 0]
)]
#[case::two_equal_vectors_share(
    vec![init(4, Value::Vectors(vec![Array([F32(1.0); 4])])); 2],
    vec![0, 0],
    [0, 0, 16]
)]
#[case::five_ints_past_sixteen(
    (1..=5).map(|value| init(1, ints(&[value]))).collect(),
    vec![0, 4, 8, 12, 16],
    [0, 32, 0]
)]
#[case::an_inline_word(vec![init(18, Value::Inline(9))], vec![9], [0, 0, 0])]
fn the_pools_are_placed_from_the_values(
    #[case] init_params: Vec<InitParam>,
    #[case] words: Vec<u32>,
    #[case] lengths: [u32; 3],
) {
    let count = init_params.len();
    let model = screen(Sections {
        init_params,
        strings: named(),
        ..Sections::default()
    });
    let bytes = round_trip(&model);
    assert_eq!(placed(&bytes, count), (words, lengths));
}

#[test]
fn a_keyed_parameter_holds_a_value_for_each_key() {
    let param = |values: &[i32]| Param {
        param_type: 1,
        key_num: 2,
        parent_id: 0,
        prop_name_offset: 0,
        frame_offset: 0,
        value: ints(values),
    };
    let model = screen(Sections {
        params: vec![param(&[1, 2])],
        strings: named(),
        ..Sections::default()
    });
    round_trip(&model);
    let model = screen(Sections {
        params: vec![param(&[1])],
        strings: named(),
        ..Sections::default()
    });
    assert!(matches!(
        model.write(Layout::Pc),
        Err(Error::Field { field: "value", why, .. }) if why.contains("1 values, where it has 2 keys")
    ));
}

#[rstest]
#[case::the_first(0, true)]
#[case::the_second(6, true)]
#[case::none(NONE, true)]
#[case::inside_a_text(1, false)]
#[case::past_the_pool(13, false)]
fn a_name_s_offset_starts_a_text(#[case] offset: u32, #[case] writes: bool) {
    let model = screen(Sections {
        init_params: vec![InitParam {
            prop_name_offset: offset,
            ..init(18, Value::Inline(0))
        }],
        strings: vec![Text::from("Value"), Text::from("Other")],
        ..Sections::default()
    });
    let written = model.write(Layout::Pc);
    assert_eq!(written.is_ok(), writes, "{written:?}");
    if writes {
        round_trip(&model);
    } else {
        assert!(matches!(
            written,
            Err(Error::Field {
                field: "a name's offset",
                ..
            })
        ));
    }
}

#[test]
fn a_string_pool_without_its_last_nul_is_refused() {
    let model = screen(Sections {
        strings: named(),
        ..Sections::default()
    });
    let mut bytes = model.write(Layout::Pc).expect("writes");
    let last = bytes.len() - 1;
    assert_eq!(word(&bytes, STRINGS_SLOT) as usize, last - 5);
    bytes[last] = b'x';
    assert_eq!(
        Gui::read(&bytes, Layout::Pc),
        Err(Error::Invalid {
            what: "rGUI's string pool",
            why: "it does not end with a NUL",
        })
    );
}

fn object(dti_id: u32, extend_data_offset: u32) -> Object {
    Object {
        id: 0,
        init_param_num: 0,
        animate_param_num: 0,
        next_index: NONE,
        child_index: NONE,
        name_offset: NONE,
        dti_id,
        init_param_index: 0,
        obj_sequence_index: 0,
        extend_data_offset,
    }
}

fn curve_key(curve_offset: u32) -> Key {
    Key {
        frame: 0,
        mode: MODE_HERMITE2,
        curve_offset,
    }
}

fn blocks() -> Vec<Extend> {
    vec![
        Extend::TextureSet(TextureSet {
            vertex_buffer_offset: 0,
            rects: vec![Array([F32(0.0), F32(0.0), F32(8.0), F32(8.0)]); 2],
        }),
        Extend::ChildAnimationRoot(ChildAnimationRoot { animation_id: 3 }),
        Extend::HermiteCurve(HermiteCurve {
            x: Array([F32(0.5); 8]),
            y: Array([F32(0.25); 8]),
        }),
    ]
}

#[test]
fn each_block_starts_on_a_multiple_of_16() {
    assert_eq!(offsets(&blocks()), Ok(vec![0, 0x30, 0x40]));
}

#[rstest]
#[case::each_block_its_owners(TEXTURE_SET, 0, CHILD_ANIMATION_ROOT, 0x30, 0x40, true)]
#[case::an_object_of_another_kind(CHILD_ANIMATION_ROOT, 0, CHILD_ANIMATION_ROOT, 0x30, 0x40, false)]
#[case::an_offset_inside_a_block(TEXTURE_SET, 0, CHILD_ANIMATION_ROOT, 0x34, 0x40, false)]
#[case::a_curve_past_the_blocks(TEXTURE_SET, 0, CHILD_ANIMATION_ROOT, 0x30, 0x80, false)]
fn an_owner_names_a_block_of_its_kind(
    #[case] set_dti: u32,
    #[case] set_at: u32,
    #[case] root_dti: u32,
    #[case] root_at: u32,
    #[case] curve_at: u32,
    #[case] writes: bool,
) {
    let model = screen(Sections {
        objects: vec![object(set_dti, set_at), object(root_dti, root_at)],
        keys: vec![curve_key(curve_at), curve_key(curve_at)],
        extend_data: blocks(),
        ..Sections::default()
    });
    let written = model.write(Layout::Pc);
    assert_eq!(written.is_ok(), writes, "{written:?}");
    if writes {
        round_trip(&model);
    }
}

#[test]
fn a_block_s_padding_that_is_not_zero_is_refused() {
    let model = screen(Sections {
        objects: vec![object(CHILD_ANIMATION_ROOT, 0)],
        keys: vec![curve_key(0x10)],
        extend_data: blocks()[1..].to_vec(),
        ..Sections::default()
    });
    let bytes = model.write(Layout::Pc).expect("writes");
    let extend = word(&bytes, 0xa0 + 4 * 30) as usize;
    let mut bytes = bytes;
    bytes[extend + 4] = 1;
    assert_eq!(
        Gui::read(&bytes, Layout::Pc),
        Err(Error::NonZero {
            what: "the extend data's padding",
            at: 4,
        })
    );
}

#[rstest]
#[case::none(0)]
#[case::one(1)]
#[case::many(5)]
fn the_vertices_round_trip(#[case] count: usize) {
    let vertex = Vertex {
        x: F32(1.0),
        y: F32(-2.0),
        z: F32(0.0),
        color: 0x8040_20ff,
        u: F32(0.5),
        v: F32(0.75),
    };
    round_trip(&screen(Sections {
        vertices: vec![vertex; count],
        ..Sections::default()
    }));
}

#[test]
fn a_part_of_a_vertex_is_refused() {
    let bytes = screen(Sections {
        vertices: vec![Vertex {
            x: F32(1.0),
            y: F32(1.0),
            z: F32(1.0),
            color: 0,
            u: F32(0.0),
            v: F32(0.0),
        }],
        ..Sections::default()
    })
    .write(Layout::Pc)
    .expect("writes");
    let mut bytes = bytes;
    bytes.extend_from_slice(&[0; 4]);
    let size = u32::try_from(bytes.len()).expect("small");
    let bytes = set_word(bytes, 8, size);
    assert!(matches!(
        Gui::read(&bytes, Layout::Pc),
        Err(Error::Truncated {
            what: "nGUI::VERTEX",
            ..
        })
    ));
}
