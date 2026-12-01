//! rMotionList: its versions, its table of offsets into the motions, its field table, and the
//! crossing to the PS4 layout through the PC image.

use ddon_schema::core::{FieldTable, RelOffset, Resource, Rest, VersionStatus};
use ddon_schema::motion_list::{MotionList, Motions, PS4_AMBIGUOUS};
use ddon_schema::{Error, FieldRow, Layout};
use rstest::rstest;

fn list(motions: &[Option<u32>], data: usize) -> MotionList {
    MotionList::V67(Motions {
        motions: motions.iter().copied().map(RelOffset).collect(),
        data: Rest(vec![0x11; data]),
    })
}

#[rstest]
#[case::empty(list(&[], 0))]
#[case::one(list(&[Some(0)], 8))]
#[case::many_with_gaps(list(&[None, Some(8), None, Some(16)], 16))]
#[case::an_entry_at_the_end(list(&[Some(8)], 8))]
fn a_list_round_trips_in_the_pc_layout(#[case] model: MotionList) {
    let bytes = model.write(Layout::Pc).expect("writes");
    assert_eq!(MotionList::read(&bytes, Layout::Pc).as_ref(), Ok(&model));
    assert_eq!(model.version_status(), VersionStatus::Season2);
    let json = serde_json::to_string(&model).expect("serializes");
    assert_eq!(
        serde_json::from_str::<MotionList>(&json).expect("and back"),
        model
    );
}

#[test]
fn the_table_entries_are_offsets_from_the_file_start() {
    let bytes = list(&[None, Some(4)], 8).write(Layout::Pc).expect("writes");
    assert_eq!(
        &bytes[..16],
        &[0x4c, 0x4d, 0x54, 0x00, 67, 0, 2, 0, 0, 0, 0, 0, 20, 0, 0, 0]
    );
}

#[rstest]
#[case::another_version(66)]
#[case::a_later_version(68)]
fn another_version_reads_and_writes_back_as_bytes(#[case] version: u8) {
    let mut bytes = list(&[Some(0)], 8).write(Layout::Pc).expect("writes");
    bytes[4] = version;
    let read = MotionList::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(
        read,
        MotionList::Unknown {
            version: version.into(),
            bytes: Rest(bytes[6..].to_vec())
        }
    );
    assert_eq!(
        read.version_status(),
        VersionStatus::Unknown(version.into())
    );
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
}

const OUTSIDE: Error = Error::Invalid {
    what: "pmotion",
    why: "it does not point into the data after the tables",
};

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rMotionList", at: 0 })]
#[case::another_magic(
    |mut b: Vec<u8>| { b[0] = 0x4b; b },
    Error::Binary { at: Some(0), why: "the magic is 5524811".to_owned() }
)]
#[case::an_entry_into_the_table(|mut b: Vec<u8>| { b[8] = 4; b }, OUTSIDE)]
#[case::an_entry_past_the_file(|mut b: Vec<u8>| { b[8] = 21; b }, OUTSIDE)]
#[case::a_table_past_the_file(|mut b: Vec<u8>| { b[6] = 9; b }, OUTSIDE)]
fn a_malformed_list_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = list(&[Some(0)], 8).write(Layout::Pc).expect("writes");
    assert_eq!(MotionList::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::an_entry_past_the_data(
    list(&[Some(9)], 8),
    Error::Invalid { what: "pmotion", why: "it points past the data" }
)]
#[case::more_entries_than_a_count_holds(
    list(&vec![None; 0x1_0000], 0),
    Error::Overflow { what: "motion_num" }
)]
fn a_list_its_file_cannot_hold_is_refused(#[case] model: MotionList, #[case] expected: Error) {
    assert_eq!(model.write(Layout::Pc), Err(expected));
}

#[test]
fn the_field_table_is_the_pc_header_in_both_layouts() {
    let row = |name, kind, offset, width, member_offset| FieldRow {
        record: "MOTION_LIST_HDR",
        name,
        kind,
        offset: Some(offset),
        width,
        member_offset,
    };
    let rows = vec![
        row("magic", "u32", 0, Some(4), None),
        row("version", "u16", 4, Some(2), None),
        row("motion_num", "u16", 6, Some(2), Some(6)),
        row("pmotion", "u32[motion_num]", 8, None, Some(8)),
    ];
    assert_eq!(MotionList::field_table(Layout::Pc), rows);
    assert_eq!(MotionList::field_table(Layout::Ps4), rows);
}

/// A PC file of one `MOTION_INFO` (at 0x10) with one `KEYFRAME_INFO` and 12 bytes of key data:
/// the keyframe straight after the motion (`kf_info` 0x4c) and the data after it, or the data
/// first (`kf_info` 0x58). The keyframe's `key` points at the data.
fn lmt(kf_info: u32, data: [u8; 12]) -> Vec<u8> {
    let key: u32 = if kf_info == 0x4c { 0x58 } else { 0x4c };
    let mut words = vec![0x0054_4d4c, 0x43 | 1 << 16, 0x10, 0];
    // param, param_num, two words, base_trans and base_quat, info (kf_num 1), seq_info, kf_info.
    words.extend([0, 0, 7, 9]);
    words.extend([0x3333_3333; 8]);
    words.extend([1 << 16, 0, kf_info]);
    let mut bytes: Vec<u8> = words.into_iter().flat_map(u32::to_le_bytes).collect();
    let keyframe: Vec<u8> = [5, 1, key].into_iter().flat_map(u32::to_le_bytes).collect();
    if kf_info == 0x4c {
        bytes.extend(keyframe);
        bytes.extend(data);
    } else {
        bytes.extend(data);
        bytes.extend(keyframe);
    }
    bytes
}

#[rstest]
#[case::no_motion(list(&[], 0).write(Layout::Pc).expect("writes"))]
#[case::keyframes_after_the_motion(lmt(0x4c, [0x22; 12]))]
#[case::keyframes_after_their_data(lmt(0x58, [0x22; 12]))]
fn a_list_crosses_to_the_ps4_layout_and_back(#[case] pc: Vec<u8>) {
    let model = MotionList::read(&pc, Layout::Pc).expect("reads");
    let ps4 = model.write(Layout::Ps4).expect("widens");
    assert!(ps4.len() >= pc.len());
    assert_eq!(MotionList::read(&ps4, Layout::Ps4).as_ref(), Ok(&model));
}

#[test]
fn carried_zeros_the_ps4_layout_cannot_tell_from_its_padding_are_refused() {
    let mut data = [0x22; 12];
    data[8..].fill(0);
    let model = MotionList::read(&lmt(0x58, data), Layout::Pc).expect("reads");
    assert_eq!(model.write(Layout::Ps4), Err(PS4_AMBIGUOUS));
}

#[rstest]
#[case::the_motion_padding(
    |mut b: Vec<u8>| { b[0x24] = 1; b },
    Error::NonZero { what: "a byte the PS4 translation drops", at: 0x24 }
)]
#[case::a_pointer_high_half(
    |mut b: Vec<u8>| { b[0xc] = 1; b },
    Error::Invalid { what: "a motion's param", why: "it runs past the image's end" }
)]
fn a_malformed_ps4_list_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let model = MotionList::read(&lmt(0x4c, [0x22; 12]), Layout::Pc).expect("reads");
    let bytes = model.write(Layout::Ps4).expect("widens");
    assert_eq!(MotionList::read(&spoil(bytes), Layout::Ps4), Err(expected));
}
