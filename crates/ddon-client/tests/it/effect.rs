//! The effect classes: rEffectList, rEffectAnim and rEffectProvider read, write back, refuse
//! what their writes would not give back, and keep another version as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::effect_anim::{self, Anim, EffectAnim, SeqIndex, SeqPat, Sequence};
use ddon_client::effect_list::{EffectList, Header};
use ddon_client::effect_provider::{
    EffectElement, EffectEventParam, EffectIndex, EffectMotSyncParam, EffectProvider, Info,
};
use ddon_client::tbl2::types::{Array, Bool32, F32, List, Words};
use ddon_client::{Error, Layout, Text};
use rstest::rstest;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::fmt::Debug;

/// The model written in each layout reads back as itself, the same bytes in both, and through
/// JSON; the bytes in the PC layout.
fn round_trip<T>(model: &T) -> Vec<u8>
where
    T: Resource + PartialEq + Debug + Serialize + DeserializeOwned,
{
    let pc = model.write(Layout::Pc).expect("writes");
    for layout in Layout::ALL {
        assert_eq!(model.write(layout).as_ref(), Ok(&pc), "{layout}");
        assert_eq!(T::read(&pc, layout).as_ref(), Ok(model), "{layout}");
    }
    let json = serde_json::to_string(model).expect("serializes");
    assert_eq!(&serde_json::from_str::<T>(&json).expect("and back"), model);
    pc
}

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
}

fn set_word(mut bytes: Vec<u8>, at: usize, value: u32) -> Vec<u8> {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    bytes
}

fn header(params: usize) -> Header {
    Header {
        base_fps: 30.0,
        list_num: 2,
        joint_num: 0xffff,
        unit_generator_type: 1,
        unit_move_type: 2,
        joint_share: 3,
        header_0415: 0xf,
        header_1616: 0xabcd,
        header_3218: 7,
        header_321c: 8,
        offsets: [0, 0x10, 0x20, 0x30],
        params: (0..=250).cycle().take(params).collect(),
    }
}

fn list(params: usize) -> EffectList {
    EffectList::V20120306(header(params))
}

#[rstest]
#[case::no_parameters(0)]
#[case::one_byte(1)]
#[case::many(0x400)]
fn an_effect_list_round_trips(#[case] params: usize) {
    let bytes = round_trip(&list(params));
    assert_eq!(bytes.len(), 0x30 + params);
    assert_eq!(
        list(params).version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn an_effect_list_packs_its_bit_fields() {
    let bytes = list(2).write(Layout::Pc).expect("writes");
    let words = [0, 4, 8, 0x10, 0x14, 0x2c].map(|at| word(&bytes, at));
    assert_eq!(
        words,
        [0x004c_4645, 0x2012_0306, 2, 0xffff_0002, 0xabcd_f321, 0x30]
    );
}

#[rstest]
#[case::another_version(
    |bytes: Vec<u8>| set_word(bytes, 4, 0x2012_0224),
    Ok(EffectList::Unknown { version: 0x2012_0224, bytes: Rest(vec![]) })
)]
#[case::a_short_header(
    |mut bytes: Vec<u8>| { bytes.truncate(0x2e); bytes },
    Err(Error::Truncated { what: "rEffectList", at: 0 })
)]
#[case::a_size_past_the_end(
    |bytes: Vec<u8>| set_word(bytes, 8, 5),
    Err(Error::Truncated { what: "rEffectList", at: 0 })
)]
#[case::a_byte_after_the_buffer(
    |mut bytes: Vec<u8>| { bytes.push(0); bytes },
    Err(Error::Trailing { at: 0x34, count: 1 })
)]
fn an_effect_list_s_other_bytes(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Result<EffectList, Error>,
) {
    let bytes = list(4).write(Layout::Pc).expect("writes");
    let spoiled = spoil(bytes);
    let expected = expected.map(|model| match model {
        EffectList::Unknown { version, .. } => EffectList::Unknown {
            version,
            bytes: Rest(spoiled[8..].to_vec()),
        },
        model @ EffectList::V20120306(_) => model,
    });
    let read = EffectList::read(&spoiled, Layout::Pc);
    assert_eq!(read, expected);
    if let Ok(model) = read {
        assert_eq!(model.write(Layout::Pc), Ok(spoiled));
        assert!(matches!(
            model.version_status(&ddon_client::Layout::Pc.into()),
            VersionStatus::Uncited(_)
        ));
    }
}

#[rstest]
#[case::a_type_past_4_bits(|header: &mut Header| header.unit_move_type = 0x10, "UnitMoveType")]
#[case::reserved_bits_past_4(|header: &mut Header| header.header_0415 = 0x10, "EFLHeader0415")]
fn an_effect_list_the_header_cannot_hold_is_refused(
    #[case] spoil: fn(&mut Header),
    #[case] what: &'static str,
) {
    let mut header = header(1);
    spoil(&mut header);
    let model = EffectList::V20120306(header);
    assert_eq!(model.write(Layout::Pc), Err(Error::Overflow { what }));
}

#[test]
fn an_effect_list_s_field_table_names_each_bit_field() {
    let rows = EffectList::field_table(Layout::Pc);
    let at_0x14: Vec<_> = rows
        .iter()
        .filter(|row| row.offset == Some(0x14))
        .map(|row| (row.name, row.kind, row.width))
        .collect();
    assert_eq!(
        at_0x14,
        [
            ("UnitGeneratorType", "u32 : 4", Some(4)),
            ("UnitMoveType", "u32 : 4", Some(4)),
            ("JointShare", "u32 : 4", Some(4)),
            ("EFLHeader0415", "u32 : 4", Some(4)),
            ("EFLHeader1616", "u32 : 16", Some(4)),
        ]
    );
    let after: Vec<_> = rows.iter().map(|row| (row.name, row.offset)).collect();
    assert!(after.contains(&("EFLHeader3218", Some(0x18))), "{after:?}");
    assert!(after.contains(&("mpParamBuff", Some(0x30))), "{after:?}");
}

fn pat(seed: i16) -> SeqPat {
    SeqPat {
        u: seed,
        v: -seed,
        w: 16,
        h: 16,
        u0: 0.0,
        v0: 0.25,
        u1: 0.5,
        v1: 1.0,
    }
}

/// An animation whose sequences have `pats[i]` patterns each.
fn anim(option_flag: u8, pats: &[usize]) -> EffectAnim {
    let index = SeqIndex {
        default_anim_flag: 1,
        default_pat_center: [-1, 2],
        con_pat_base_point: [3, 4],
        con_pat_col_num: 5,
        con_pat_total_num: 6,
        con_pat_size_w: 7,
        con_pat_size_h: 8,
    };
    EffectAnim::V20120224(Anim {
        option_flag,
        sequences: pats
            .iter()
            .map(|count| Sequence {
                index: index.clone(),
                pats: (0..*count)
                    .map(|seed| pat(i16::try_from(seed % 100).unwrap_or(0)))
                    .collect(),
            })
            .collect(),
    })
}

#[rstest]
#[case::one_sequence_of_no_pattern(anim(0, &[0]))]
#[case::one_sequence(anim(0, &[1]))]
#[case::many_with_an_option(anim(0xff, &[3, 0, 2]))]
fn an_effect_animation_round_trips(#[case] model: EffectAnim) {
    round_trip(&model);
}

#[test]
fn an_effect_animation_computes_its_header_and_indices() {
    let bytes = anim(0x78, &[2, 1]).write(Layout::Pc).expect("writes");
    let words = [0, 4, 8, 12, 16, 16 + 0x20].map(|at| word(&bytes, at));
    let size = 2 * 0x20 + 3 * 0x18;
    assert_eq!(
        words,
        [
            0x004e_4145,
            0x2012_0224,
            size,
            0x7800_0002,
            0x40,
            0x40 + 2 * 0x18
        ]
    );
    assert_eq!(bytes[20..22], [2, 0]);
    assert_eq!(bytes.len(), 16 + 0x88);
}

#[rstest]
#[case::no_parameters(|bytes: Vec<u8>| set_word(bytes, 8, 0), effect_anim::EMPTY)]
#[case::a_size_past_the_end(
    |bytes: Vec<u8>| set_word(bytes, 8, 0x100),
    Error::Truncated { what: "the parameter buffer", at: 16 }
)]
#[case::a_byte_after_the_buffer(
    |mut bytes: Vec<u8>| { bytes.push(0); bytes },
    Error::Trailing { at: 16 + 0x38, count: 1 }
)]
#[case::patterns_elsewhere(
    |bytes: Vec<u8>| set_word(bytes, 16, 0),
    Error::Unexpected { what: "SeqPatTopOffset", at: 16, found: 0, expected: 0x20 }
)]
#[case::a_pattern_past_the_buffer(
    |mut bytes: Vec<u8>| { bytes[20] = 2; bytes },
    Error::Truncated { what: "the parameter buffer", at: 16 }
)]
#[case::bytes_after_the_patterns(
    |mut bytes: Vec<u8>| { bytes[20] = 0; bytes },
    Error::Trailing { at: 16 + 0x20, count: 0x18 }
)]
fn a_malformed_effect_animation_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = anim(0, &[1]).write(Layout::Pc).expect("writes");
    assert_eq!(EffectAnim::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn an_effect_animation_of_another_version_reads_as_bytes() {
    let bytes = anim(0, &[1]).write(Layout::Pc).expect("writes");
    let bytes = set_word(bytes, 4, 0x2012_0223);
    let model = EffectAnim::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(0x2012_0223)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::no_sequence(anim(0, &[]), effect_anim::EMPTY)]
#[case::patterns_past_16_bits(anim(0, &[0x1_0000]), Error::Overflow { what: "SeqPatNum" })]
fn an_effect_animation_the_file_cannot_hold_is_refused(
    #[case] model: EffectAnim,
    #[case] expected: Error,
) {
    assert_eq!(model.write(Layout::Pc), Err(expected));
}

#[test]
fn an_effect_animation_s_field_table_lists_its_records() {
    let rows = EffectAnim::field_table(Layout::Pc);
    let rows: Vec<_> = rows
        .iter()
        .map(|row| (row.record, row.name, row.offset))
        .collect();
    let expected = [
        ("EAN_HEADER", "SeqNum", Some(12)),
        ("EAN_HEADER", "OptionFlag", Some(12)),
        ("EAN_HEADER", "mSeqIndexArray", Some(16)),
        ("SEQ_INDEX", "SeqPatTopOffset", Some(0)),
        ("SEQ_INDEX", "DefaultAnimFlag", Some(6)),
        ("SEQ_INDEX", "ConPatSizeH", Some(0x1e)),
        ("SEQ_PAT", "V1", Some(0x14)),
    ];
    for row in expected {
        assert!(rows.contains(&row), "{row:?} in {rows:?}");
    }
    assert_eq!(rows.len(), 23);
}

fn element(seed: u32) -> EffectElement {
    let path = Text::from(if seed == 0 { "" } else { "effect\\efl\\a" });
    let vector = Array([F32(0.0), F32(-1.0), F32(2.5)]);
    EffectElement {
        effect_release_ver: seed,
        effect_lists: Array(std::array::from_fn(|_| path.clone())),
        effect_2d: path.clone(),
        resource_type: seed,
        effect_type: seed,
        set_type: seed,
        end_type: seed,
        group_flag: seed,
        material_flag: seed,
        position: vector,
        cam_ofs: vector,
        direction: vector,
        direction_amp: vector,
        axis_type: seed,
        order: seed,
        parent_no: seed,
        joint_no: seed,
        pos_type: seed,
        rot_type: seed,
        default_color: seed,
        default_color_rate: F32(1.0),
        default_color_mode: seed,
        alpha_scale: F32(1.0),
        light_priority: seed,
        scale: F32(1.0),
        scale_amp: F32(1.0),
        delta_time_coef: F32(1.0),
        incidence_angle_enable: Bool32(seed % 2 == 1),
        land_set_enable: Bool32(false),
        land_dir_enable: Bool32(true),
        om_material_enable: Bool32(false),
        zone_correct_type: seed,
        loop_frame: seed,
        e2d_type: seed,
        land_length: F32(1.0),
        custom_flag: seed,
        parent_relation_flag: seed,
        adhesion_divide_max: seed,
        weather_on_bit: Words(vec![seed]),
        zone_on_bit: seed,
        quake_type: seed,
        create_cost: seed,
        finish_fade_out_frame: F32(1.0),
    }
}

fn provider(indices: u32, elements: u32) -> EffectProvider {
    let index = |_| EffectIndex {
        elements: List((0..elements).map(element).collect()),
    };
    EffectProvider::V20(Info {
        effect_indices: List((0..indices).map(index).collect()),
        mot_syncs: List(vec![EffectMotSyncParam {
            motion_no: 1,
            blend_index: 2,
            start_frame: F32(0.0),
            end_frame: F32(10.0),
            interval: F32(1.0),
            leave_flag: Bool32(true),
            set_once_flag: Bool32(false),
            efc_index_no: 0,
            efc_element_no: 1,
        }]),
        events: List(vec![EffectEventParam {
            event_work_no: 3,
            efc_index_no: 4,
            efc_element_no: 5,
        }]),
    })
}

#[rstest]
#[case::no_index(provider(0, 0))]
#[case::an_empty_index(provider(1, 0))]
#[case::many(provider(3, 4))]
fn an_effect_provider_round_trips(#[case] model: EffectProvider) {
    let bytes = round_trip(&model);
    assert_eq!([word(&bytes, 0), word(&bytes, 4)], [0x0076_7065, 20]);
}

#[rstest]
#[case::empty(vec![], Error::Truncated { what: "rEffectProvider", at: 0 })]
#[case::a_count_past_the_file(
    set_word(provider(0, 0).write(Layout::Pc).expect("writes"), 8, 9),
    Error::Truncated { what: "rEffectProvider", at: 0 }
)]
#[case::a_bool_of_2(
    {
        let mut bytes = provider(0, 0).write(Layout::Pc).expect("writes");
        bytes[16 + 20] = 2;
        bytes
    },
    Error::Unexpected { what: "a bool", at: 36, found: 2, expected: 1 }
)]
fn a_malformed_effect_provider_is_refused(#[case] bytes: Vec<u8>, #[case] expected: Error) {
    assert_eq!(EffectProvider::read(&bytes, Layout::Pc), Err(expected));
}

#[test]
fn an_effect_provider_s_field_table_follows_each_list_with_its_elements() {
    let rows = EffectProvider::field_table(Layout::Pc);
    let records: Vec<_> = rows.iter().map(|row| row.record).collect();
    let first = |record| records.iter().position(|found| *found == record);
    assert_eq!(first("rEffectProvider"), Some(0));
    assert!(first("rEffectProvider::EffectIndex") < first("rEffectProvider::EffectElement"));
    assert!(first("rEffectProvider::EffectElement") < first("rEffectProvider::EffectMotSyncParam"));
    assert_eq!(rows.len(), 2 + 3 + 1 + 43 + 9 + 3);
}
