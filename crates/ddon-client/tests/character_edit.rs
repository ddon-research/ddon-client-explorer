//! rCharacterEdit: a whole edit round-trips at its 983 bytes, its accessors read the members
//! by name (the scar bits, the unit type, the colours, parts and presets, the 63 sliders),
//! another version is kept as bytes, and a short or foreign file is refused.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::character_edit::{
    CharacterEdit, EditColors, EditParam, EditParts, EditValue, EditValues, FacePresets, ScarFlags,
    UnitType, VALUE_COUNT, VALUE_NAMES,
};
use ddon_client::core::{FieldTable, Resource};
use ddon_client::parts_display::Scars;
use ddon_client::tbl2::types::F32;
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

/// An edit whose every member holds a value of its own: the `s32` members 101 to 120, slider
/// `i` the value `i`, the range -1 to 1 and the step count 200 + `i`.
fn param(unit_type: u32, flag: u32) -> EditParam {
    let mut values = EditValues::default();
    for (index, value) in (0_i16..).zip(values.0.iter_mut()) {
        *value = EditValue {
            value: F32(f32::from(index)),
            min: F32(-1.0),
            max: F32(1.0),
            div: 200 + index,
        };
    }
    EditParam {
        version: 5,
        unit_type,
        flag,
        body_type: 1,
        hair: 101,
        beard: 102,
        makeup: 103,
        scar: 104,
        voice: 105,
        voice_pitch: 106,
        race: 107,
        personality: 108,
        speech_freq: 109,
        eye_preset_no: 110,
        nose_preset_no: 111,
        mouth_preset_no: 112,
        eyebrow_tex_no: 113,
        color_skin: 114,
        color_hair: 115,
        color_beard: 116,
        color_eyebrow: 117,
        color_r_eye: 118,
        color_l_eye: 119,
        color_makeup: 120,
        values,
    }
}

#[test]
fn a_whole_edit_round_trips_at_its_size() {
    let bytes = round_trip(&CharacterEdit::V23(param(3, 0xf)));
    assert_eq!(bytes.len(), 983);
    assert_eq!(&bytes[..4], b"EDT\0");
    assert_eq!([4, 8, 12, 16].map(|at| word(&bytes, at)), [23, 5, 3, 0xf]);
    assert_eq!(
        (bytes[20], word(&bytes, 21), word(&bytes, 97)),
        (1, 101, 120)
    );
    let last = &bytes[983 - 14..];
    assert_eq!(
        f32::from_le_bytes([last[0], last[1], last[2], last[3]]),
        62.0
    );
    assert_eq!(i16::from_le_bytes([last[12], last[13]]), 262);
}

#[rstest]
#[case::none(0, ScarFlags::default())]
#[case::arisen_set(1, ScarFlags { set: Scars { arisen: true, pawn: false }, ..ScarFlags::default() })]
#[case::pawn_set(2, ScarFlags { set: Scars { arisen: false, pawn: true }, ..ScarFlags::default() })]
#[case::arisen_disp(4, ScarFlags { disp: Scars { arisen: true, pawn: false }, ..ScarFlags::default() })]
#[case::pawn_disp(8, ScarFlags { disp: Scars { arisen: false, pawn: true }, ..ScarFlags::default() })]
#[case::every_bit(0xf, ScarFlags { set: Scars { arisen: true, pawn: true }, disp: Scars { arisen: true, pawn: true } })]
#[case::a_higher_bit(0x10, ScarFlags::default())]
fn each_scar_bit_reads_by_its_name(#[case] flag: u32, #[case] expected: ScarFlags) {
    assert_eq!(param(3, flag).scars(), expected);
}

#[rstest]
#[case::player(0, UnitType::Player)]
#[case::pawn(1, UnitType::Pawn)]
#[case::npc(2, UnitType::Npc)]
#[case::one_off_npc(3, UnitType::OneOffNpc)]
#[case::past_the_names(4, UnitType::Other(4))]
#[case::the_largest(u32::MAX, UnitType::Other(u32::MAX))]
fn each_unit_type_reads_by_its_name(#[case] value: u32, #[case] expected: UnitType) {
    assert_eq!(param(value, 0).unit_type(), expected);
}

#[test]
fn the_colours_parts_and_presets_read_as_held() {
    let edit = param(3, 0);
    assert_eq!(edit.body_type(), 1);
    assert_eq!(
        edit.colors(),
        EditColors {
            skin: 114,
            hair: 115,
            beard: 116,
            eyebrow: 117,
            r_eye: 118,
            l_eye: 119,
            makeup: 120,
            parts: EditParts {
                hair: 101,
                beard: 102,
                makeup: 103,
                scar: 104,
                eyebrow_tex: 113,
            },
            presets: FacePresets {
                eye: 110,
                nose: 111,
                mouth: 112,
            },
        }
    );
}

#[rstest]
#[case::the_first("mSokutoubu", Some(0.0))]
#[case::the_eyebrow_offset("mEyebrowUVOffsetX", Some(29.0))]
#[case::the_last("mMotionFilter", Some(62.0))]
#[case::not_a_slider("mHair", None)]
fn a_slider_reads_by_its_member_name(#[case] name: &str, #[case] expected: Option<f32>) {
    let edit = param(3, 0);
    assert_eq!(edit.values.get(name).map(|value| value.value.0), expected);
    assert_eq!(edit.values().len(), VALUE_COUNT);
    let named: Vec<&str> = edit.values.named().map(|(name, _)| name).collect();
    assert_eq!(named, VALUE_NAMES);
}

#[rstest]
#[case::a_member_missing(|o: &mut serde_json::Map<String, serde_json::Value>| { o.remove("mFat"); }, "missing field `mFat`")]
#[case::an_unknown_member(|o: &mut serde_json::Map<String, serde_json::Value>| { o.insert("mHair".into(), serde_json::Value::Null); }, "unknown field `mHair`")]
fn a_document_holds_every_slider_by_name(
    #[case] spoil: fn(&mut serde_json::Map<String, serde_json::Value>),
    #[case] why: &str,
) {
    let text = serde_json::to_string(&param(3, 0).values).expect("serializes");
    assert!(text.starts_with("{\"mSokutoubu\":"), "member order");
    let mut document: serde_json::Value = serde_json::from_str(&text).expect("parses");
    let object = document.as_object_mut().expect("an object");
    spoil(object);
    let read = serde_json::from_value::<EditValues>(document).map_err(|error| error.to_string());
    assert!(read.is_err_and(|error| error.starts_with(why)));
}

#[test]
fn another_version_reads_and_writes_back_as_bytes() {
    let (read, bytes) = with_version(&CharacterEdit::V23(param(3, 0)), 22);
    let read = read.expect("reads");
    assert!(matches!(read, CharacterEdit::Unknown { version: 22, .. }));
    assert_eq!(read.param(), None);
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rCharacterEdit", at: 0 })]
#[case::one_slider_short(|mut b: Vec<u8>| { b.truncate(b.len() - 14); b }, Error::Truncated { what: "rCharacterEdit", at: 0 })]
#[case::another_magic(
    |b: Vec<u8>| set_word(b, 0, 0x0044_454e),
    Error::Binary { at: Some(0), why: "the magic is 4474190".to_owned() }
)]
fn a_short_or_foreign_file_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = CharacterEdit::V23(param(3, 0))
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(
        CharacterEdit::read(&spoil(bytes), Layout::Pc),
        Err(expected)
    );
}

#[test]
fn the_field_table_places_the_members() {
    let rows = CharacterEdit::field_table(Layout::Pc);
    let body = row(&rows, "cEditParam", "mBodyType");
    let hair = row(&rows, "cEditParam", "mHair");
    let div = row(&rows, "cEditValue", "mDiv");
    assert_eq!(
        (
            body.offset,
            hair.offset,
            hair.member_offset,
            div.member_offset
        ),
        (Some(20), Some(21), Some(0x20), Some(0x18))
    );
}
