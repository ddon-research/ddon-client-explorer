//! rGUI: its sections placed in order with their zero padding, its header's size and counts,
//! its parameters' values resolved by type, `ControlPoint` and text `Layout` typed, and the
//! crossing to the PS4 layout through the PC image.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::round_trip as support;

use ddon_client::core::{FieldTable, Resource, VersionStatus};
use ddon_client::gui::extend::Extend;
use ddon_client::gui::flow::{Flow, Variable};
use ddon_client::gui::font_filters::{FontFilter, GradationOverlay, TextureRef};
use ddon_client::gui::records::{
    Animation, InitParam, Instance, Key, ObjSequence, Object, Param, Sequence, Vertex,
};
use ddon_client::gui::resources::{CameraSetting, GeneralResource, Linked, Texture};
use ddon_client::gui::sections::{SectionName, Sections};
use ddon_client::gui::values::{ControlPoint, Horizontal, TextLayout, Value, Vertical};
use ddon_client::gui::{Gui, Screen};
use ddon_client::tbl2::types::{Array, Bool, F32};
use ddon_client::{Error, Layout, Text};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

/// Where the PC file's sections start: `HEADER`'s 0xa0 bytes and 33 four-byte slots, then
/// zeros to the next multiple of 16.
const PC_SECTIONS: usize = 0x130;
/// The PS4 file's: 33 eight-byte slots.
const PS4_SECTIONS: usize = 0x1b0;
/// `INIT_INT`.
const INIT_INT: u8 = 18;

/// A screen of `sections`.
fn screen(sections: Sections) -> Gui {
    Gui::V21f13(Box::new(Screen {
        attr: 1,
        update_time: 0x0123_4567_89ab_cdef,
        instance_id: 2,
        flow_id: 3,
        variable_id: 4,
        start_instance_index: 0,
        inst_exe_param_num: 0,
        vertex_buffer_size: 0,
        base_z: 1,
        framerate_mode: 1,
        language_setting_no: 2,
        view_size: [1280, 720],
        start_flow_index: 0,
        inst_exe_param_offset: 0,
        sections,
    }))
}

/// A screen with one record in each record section and a few bytes in each byte section.
fn full() -> Sections {
    Sections {
        animations: vec![Animation {
            id: 1,
            object_num: 1,
            sequence_num: 1,
            drawable_object_num: 1,
            animate_param_num: 1,
            object_index: 0,
            name_offset: 0,
            sequence_index: 0,
        }],
        sequences: vec![Sequence {
            id: 0,
            frame_count: 99,
            name_offset: 13,
        }],
        objects: vec![Object {
            id: 5,
            init_param_num: 1,
            animate_param_num: 1,
            next_index: u32::MAX,
            child_index: u32::MAX,
            name_offset: 0,
            dti_id: 0x1234,
            init_param_index: 0,
            obj_sequence_index: 0,
            extend_data_offset: u32::MAX,
        }],
        obj_sequences: vec![ObjSequence {
            attr: 1,
            init_param_num: 0,
            param_num: 1,
            loop_start: 0,
            frame_count: 99,
            init_param_index: 0,
            param_index: 0,
        }],
        init_params: vec![init_param(INIT_INT, Value::Inline(7))],
        params: vec![Param {
            param_type: 2,
            key_num: 2,
            parent_id: 0,
            prop_name_offset: 0,
            frame_offset: 0,
            value: Value::Floats(vec![F32(0.5), F32(1.0)]),
        }],
        instances: vec![Instance {
            id: 0,
            attr: 1,
            next_index: u32::MAX,
            child_index: u32::MAX,
            init_param_num: 0,
            name_offset: 0,
            dti_id: 0x5678,
            init_param_index: 0,
            extend_data_offset: u32::MAX,
        }],
        ..flow_and_resources()
    }
}

/// One record in each flow and resource section and a few bytes in each byte section.
fn flow_and_resources() -> Sections {
    Sections {
        flows: vec![Flow {
            id: 0,
            flow_type: 0,
            attr: 0,
            name_offset: 0,
            next_index: u32::MAX,
        }],
        variables: vec![Variable {
            id: 0,
            is_loop_value: true,
            name_offset: 0,
            dti_id: 9,
            init: 1,
            min: 0,
            max: 10,
        }],
        textures: vec![Texture {
            id: 0,
            rtype: 1,
            resize: true,
            l: 0,
            t: 16,
            r: -32,
            b: 64,
            clamp: [0.0, 0.25, 0.5, 1.0],
            inv_size: [1.0 / 256.0, 1.0 / 128.0],
            path_offset: 0,
            name_offset: u32::MAX,
        }],
        fonts: vec![Linked {
            id: 0,
            path_offset: 0,
        }],
        font_filters: vec![FontFilter::GradationOverlay(GradationOverlay {
            id: 1,
            texture: TextureRef {
                dti_id: 0x241f_5deb,
                path_offset: 0,
            },
        })],
        messages: vec![Linked {
            id: 1,
            path_offset: 13,
        }],
        general_resources: vec![GeneralResource {
            id: 0,
            dti_id: 0x2d46_2600,
            path_offset: 0,
        }],
        camera_settings: vec![CameraSetting {
            id: 0,
            near_plane: 1.0,
            far_plane: 1000.0,
            camera_pos: [0.0, 0.0, -10.0],
            target_pos: [0.0; 3],
            camera_up: [0.0, 1.0, 0.0],
            name_offset: 0,
        }],
        keys: vec![
            Key {
                frame: 0,
                mode: 3,
                curve_offset: 0,
            },
            Key {
                frame: 99,
                mode: 0,
                curve_offset: 0,
            },
        ],
        extend_data: vec![Extend::Unknown(vec![4, 0, 0, 0])],
        strings: texts(),
        vertices: vec![Vertex {
            x: F32(1.0),
            y: F32(2.0),
            z: F32(0.0),
            color: 0xff00_00ff,
            u: F32(0.25),
            v: F32(0.75),
        }],
        ..Sections::default()
    }
}

/// The string pool `ControlPoint`, `Layout`, `Width`: their offsets 0, 13 and 20.
fn texts() -> Vec<Text> {
    vec![
        Text::from("ControlPoint"),
        Text::from("Layout"),
        Text::from("Width"),
    ]
}

fn init_param(param_type: u8, value: Value) -> InitParam {
    InitParam {
        param_type,
        prop_name_offset: 0,
        value,
    }
}

/// The screen's sections.
fn sections(model: &Gui) -> &Sections {
    match model {
        Gui::V21f13(screen) => Some(&screen.sections),
        Gui::Unknown { .. } => None,
    }
    .expect("a version 0x21f13 screen")
}

#[rstest]
#[case::empty_sections(Sections::default(), PC_SECTIONS)]
#[case::one_record_per_section(full(), 0x356)]
#[case::an_absent_section(
    Sections { absent: vec![SectionName::CameraSettings], ..Sections::default() },
    PC_SECTIONS
)]
fn a_screen_round_trips_in_both_layouts(#[case] sections: Sections, #[case] len: usize) {
    let model = screen(sections);
    let bytes = round_trip(&model);
    assert_eq!(bytes.len(), len);
    assert_eq!(word(&bytes, 8) as usize, len, "HEADER::size");
    let ps4 = model.write(Layout::Ps4).expect("writes");
    assert_eq!(word(&ps4, 8) as usize, ps4.len(), "the PS4 HEADER::size");
}

#[test]
fn an_absent_section_has_no_offset() {
    let bytes = screen(Sections {
        absent: vec![SectionName::CameraSettings],
        ..full()
    });
    assert_eq!(
        bytes.write(Layout::Pc),
        Err(Error::Field {
            record: "rGUI".to_owned(),
            field: "absent",
            why: "lists CameraSettings, which is not empty".to_owned(),
        })
    );
    let bytes = screen(Sections {
        absent: vec![SectionName::CameraSettings],
        ..Sections::default()
    })
    .write(Layout::Pc)
    .expect("writes");
    assert_eq!(word(&bytes, 0xa0 + 4 * 24), 0, "cameraSettingOffset");
    assert_eq!(word(&bytes, 0xa0 + 4), 0x130, "animationOffset");
}

#[rstest]
#[case::the_header_s_padding(0x124, "HEADER's padding")]
#[case::a_section_s_padding(PC_SECTIONS + 0x18, "a section's padding")]
fn a_gap_that_is_not_zero_is_refused(#[case] at: usize, #[case] what: &'static str) {
    let mut bytes = screen(full()).write(Layout::Pc).expect("writes");
    bytes[at] = 1;
    assert_eq!(
        Gui::read(&bytes, Layout::Pc),
        Err(Error::NonZero { what, at })
    );
}

#[rstest]
#[case::one_less(-1)]
#[case::one_more(1)]
fn a_size_that_is_not_the_length_is_refused(#[case] by: i64) {
    let bytes = screen(full()).write(Layout::Pc).expect("writes");
    let len = u64::try_from(bytes.len()).expect("fits");
    let size = len.checked_add_signed(by).expect("fits");
    let bytes = set_word(bytes, 8, u32::try_from(size).expect("fits"));
    assert_eq!(
        Gui::read(&bytes, Layout::Pc),
        Err(Error::Unexpected {
            what: "HEADER::size",
            at: 8,
            found: size,
            expected: len,
        })
    );
}

#[test]
fn a_section_off_its_place_is_refused() {
    let bytes = screen(full()).write(Layout::Pc).expect("writes");
    let sequences = word(&bytes, 0xa0 + 2 * 4);
    let bytes = set_word(bytes, 0xa0 + 2 * 4, sequences + 16);
    let read = Gui::read(&bytes, Layout::Pc);
    assert!(
        matches!(&read, Err(Error::Field { record, why, .. })
            if record == "HEADER" && why.starts_with("Sequences is at")),
        "{read:?}"
    );
}

#[test]
fn an_unknown_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&screen(full()), 0x21f12);
    let read = read.expect("reads");
    assert!(matches!(
        read,
        Gui::Unknown {
            version: 0x21f12,
            ..
        }
    ));
    assert_eq!(
        read.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(0x21f12)
    );
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
}

/// A screen whose one parameter is an `INIT_INT` named by the string at `name` with `word`.
fn named(name: u32, word: u32) -> Gui {
    screen(Sections {
        init_params: vec![InitParam {
            prop_name_offset: name,
            ..init_param(INIT_INT, Value::Inline(word))
        }],
        strings: texts(),
        ..Sections::default()
    })
}

#[rstest]
#[case::left_top(Horizontal::Left, Vertical::Top, 0)]
#[case::center_top(Horizontal::Center, Vertical::Top, 1)]
#[case::right_top(Horizontal::Right, Vertical::Top, 2)]
#[case::left_center(Horizontal::Left, Vertical::Center, 4)]
#[case::center_center(Horizontal::Center, Vertical::Center, 5)]
#[case::right_center(Horizontal::Right, Vertical::Center, 6)]
#[case::left_bottom(Horizontal::Left, Vertical::Bottom, 8)]
#[case::center_bottom(Horizontal::Center, Vertical::Bottom, 9)]
#[case::right_bottom(Horizontal::Right, Vertical::Bottom, 10)]
fn a_control_point_reads_as_its_two_alignments(
    #[case] horizontal: Horizontal,
    #[case] vertical: Vertical,
    #[case] value: u32,
) {
    let bytes = named(0, value).write(Layout::Pc).expect("writes");
    let read = Gui::read(&bytes, Layout::Pc).expect("reads");
    let point = ControlPoint {
        horizontal,
        vertical,
    };
    assert_eq!(
        sections(&read).init_params[0].value,
        Value::ControlPoint(point)
    );
    let bytes = round_trip(&read);
    assert_eq!(word(&bytes, PC_SECTIONS + 12), value, "valueOffset");
}

#[rstest]
#[case::control_point_3(0, 3, Value::Inline(3))]
#[case::control_point_7(0, 7, Value::Inline(7))]
#[case::control_point_past_the_nine(0, 16, Value::Inline(16))]
#[case::layout_center_bottom(13, 0x21, Value::TextLayout(TextLayout {
    horizontal: Horizontal::Center,
    vertical: Vertical::Bottom,
}))]
#[case::layout_right_baseline(13, 0x32, Value::TextLayout(TextLayout {
    horizontal: Horizontal::Right,
    vertical: Vertical::Baseline,
}))]
#[case::layout_past_the_alignments(13, 0x43, Value::Inline(0x43))]
#[case::another_name(20, 5, Value::Inline(5))]
fn a_named_value_is_typed_only_where_it_holds_alignments(
    #[case] name: u32,
    #[case] word_value: u32,
    #[case] expected: Value,
) {
    let bytes = named(name, word_value).write(Layout::Pc).expect("writes");
    let read = Gui::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(sections(&read).init_params[0].value, expected);
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::bool_8(3, Value::Bools(vec![Bool(true)]))]
#[case::int_32(1, Value::Ints(vec![-4]))]
#[case::vector_128(4, Value::Vectors(vec![Array([F32(1.0), F32(2.0), F32(3.0), F32(4.0)])]))]
#[case::init_bool_inline(17, Value::Inline(1))]
#[case::unknown_type_inline(0, Value::Inline(0x10))]
fn a_value_resolves_by_its_type(#[case] param_type: u8, #[case] value: Value) {
    round_trip(&screen(Sections {
        init_params: vec![init_param(param_type, value)],
        strings: texts(),
        ..Sections::default()
    }));
}

#[rstest]
#[case::a_pool_its_type_does_not_name(3, Value::Ints(vec![0]))]
#[case::a_control_point_not_init_int(1, Value::ControlPoint(ControlPoint {
    horizontal: Horizontal::Left,
    vertical: Vertical::Top,
}))]
#[case::a_control_point_on_the_baseline(INIT_INT, Value::ControlPoint(ControlPoint {
    horizontal: Horizontal::Left,
    vertical: Vertical::Baseline,
}))]
fn a_value_its_type_does_not_hold_is_refused(#[case] param_type: u8, #[case] value: Value) {
    let model = screen(Sections {
        init_params: vec![init_param(param_type, value)],
        strings: texts(),
        ..Sections::default()
    });
    assert!(matches!(
        model.write(Layout::Pc),
        Err(Error::Field { field: "value", .. })
    ));
}

#[test]
fn a_string_parameter_is_refused_on_the_ps4() {
    let model = screen(Sections {
        init_params: vec![init_param(6, Value::Ints(vec![0]))],
        strings: texts(),
        ..Sections::default()
    });
    let pc = model.write(Layout::Pc).expect("writes");
    assert_eq!(Gui::read(&pc, Layout::Pc).as_ref(), Ok(&model));
    let written = model.write(Layout::Ps4);
    assert!(
        matches!(&written, Err(Error::Invalid { why, .. }) if why.contains("PARAM_TYPE_STRING")),
        "{written:?}"
    );
}

#[rstest]
#[case::a_header_offset(0xa0 + 8 + 4, Error::Invalid {
    what: "the PS4 translation",
    why: "a section not after the one before it",
})]
#[case::a_record_s_slot(PS4_SECTIONS + 0x10 + 4, Error::Overflow { what: "a record's slot" })]
fn a_ps4_slot_with_a_high_half_is_refused(#[case] at: usize, #[case] refusal: Error) {
    let ps4 = screen(full()).write(Layout::Ps4).expect("writes");
    let ps4 = set_word(ps4, at, 1);
    assert_eq!(Gui::read(&ps4, Layout::Ps4), Err(refusal));
}

#[test]
fn the_ps4_layout_widens_every_slot() {
    let model = screen(full());
    let pc = model.write(Layout::Pc).expect("writes");
    let ps4 = model.write(Layout::Ps4).expect("writes");
    assert_eq!(pc[..8], ps4[..8]);
    assert_eq!(pc[12..0xa0], ps4[12..0xa0]);
    assert_eq!(
        word(&ps4, 0xa0 + 8) as usize,
        PS4_SECTIONS,
        "animationOffset"
    );
    assert_eq!(word(&ps4, 0xa0 + 8 + 4), 0, "its high half");
    assert_eq!(ps4.len(), 0x476);
}

#[rstest]
#[case::a_count("HEADER", "animationNum", Some(0x28), Some(0x28))]
#[case::the_offsets("HEADER", "the offsets", Some(0xa0), Some(0xa0))]
#[case::a_value("INIT_PARAM", "valueOffset", Some(0xc), Some(0x18))]
#[case::a_path_after_a_pointer("TEXTURE", "pathOffset", Some(0x2c), Some(0x30))]
#[case::a_key_s_curve("KEY", "curveOffset", Some(4), Some(8))]
fn the_field_table_gives_each_field_s_place(
    #[case] record: &str,
    #[case] name: &str,
    #[case] offset: Option<usize>,
    #[case] member_offset: Option<usize>,
) {
    let rows = Gui::field_table(Layout::Pc);
    let found = row(&rows, record, name);
    assert_eq!((found.offset, found.member_offset), (offset, member_offset));
}
