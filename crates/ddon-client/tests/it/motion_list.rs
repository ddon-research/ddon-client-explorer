//! rMotionList: its versions, its motions as blocks in file order with their offsets written
//! from where the blocks lie, the refusals of an offset outside the motions or of a block of
//! another kind, its field table, and the crossing to the PS4 layout through the PC image.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::core::{FieldTable, Payload, Resource, Rest, VersionStatus};
use ddon_client::motion_list::codec::ParamEx;
use ddon_client::motion_list::region::{
    KeyInfo, KeyframeInfo, MotionBlock, MotionInfo, MotionParam, SequenceInfo,
};
use ddon_client::motion_list::{MotionList, Motions, PS4_AMBIGUOUS};
use ddon_client::{Error, FieldRow, Layout};
use rstest::rstest;

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
}

fn set_word(mut bytes: Vec<u8>, at: usize, value: u32) -> Vec<u8> {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    bytes
}

fn info(param: Option<u32>, seq_info: Option<u32>, kf_info: Option<u32>) -> MotionInfo {
    MotionInfo {
        param,
        frame_num: 9,
        loop_frame: -1,
        base_trans: [1.0, 2.0, 3.0, 0.0],
        base_quat: [0.0, 0.0, 0.0, 1.0],
        attr: 0x10,
        seq_num: 2,
        duplicate: 0,
        reserved: 0,
        seq_info,
        kf_info,
    }
}

/// A `MOTION_PARAM` of type `kind` with keys and a `MOTION_PARAM_EX` in the blocks named.
fn param(kind: u8, keys: Option<u32>, ex: Option<u32>) -> MotionParam {
    MotionParam {
        kind,
        usage: 0,
        jnt_type: 0,
        jnt_no: 3,
        weight: 1.0,
        keys,
        value: [0.5; 4],
        ex,
    }
}

fn sequences(seq: Option<u32>) -> MotionBlock {
    let sequence = |seq| SequenceInfo { work: [7; 32], seq };
    MotionBlock::Sequences(vec![
        sequence(seq),
        sequence(None),
        sequence(None),
        sequence(None),
    ])
}

fn list(motions: Vec<Option<u32>>, blocks: Vec<MotionBlock>) -> MotionList {
    MotionList::V67(Motions { motions, blocks })
}

fn fields(model: &MotionList) -> &Motions {
    match model {
        MotionList::V67(motions) => Some(motions),
        MotionList::Unknown { .. } => None,
    }
    .expect("version 67")
}

/// One motion of every block kind: the motion at 0x10, its two tracks at 0x4c (type 15 with a
/// `MOTION_PARAM_EX` and keys, type 1 constant), the `MOTION_PARAM_EX` at 0xa0, the keys at
/// 0xc0, the sequences at 0xc8, one sequence's entries at 0x1e8, the key frames at 0x1f0, the
/// key frame's keys at 0x208 with an empty one before it; the end at 0x218.
fn every_kind() -> MotionList {
    list(
        vec![Some(0)],
        vec![
            MotionBlock::Motion(info(Some(1), Some(4), Some(6))),
            MotionBlock::Params(vec![param(15, Some(3), Some(2)), param(1, None, None)]),
            MotionBlock::ParamEx(ParamEx {
                range: [1.0; 4],
                bottom: [0.0; 4],
            }),
            MotionBlock::Keys(Payload(vec![0x5a; 5])),
            sequences(Some(5)),
            MotionBlock::Sequence(vec![[0x33, 0x34]]),
            MotionBlock::Keyframes(vec![
                KeyframeInfo {
                    info: 1,
                    key: Some(7),
                },
                KeyframeInfo {
                    info: 2,
                    key: Some(8),
                },
            ]),
            MotionBlock::KeyframeKeys(Vec::new()),
            MotionBlock::KeyframeKeys(vec![KeyInfo {
                head: 0x44,
                words: [0x3f80_0000, 0, 0],
            }]),
        ],
    )
}

#[rstest]
#[case::empty(list(vec![], vec![]))]
#[case::a_null_entry_only(list(vec![None], vec![]))]
#[case::every_kind(every_kind())]
#[case::two_motions_sharing_tracks(list(
    vec![Some(0), None, Some(2)],
    vec![
        MotionBlock::Motion(info(Some(1), None, None)),
        MotionBlock::Params(vec![param(1, None, None)]),
        MotionBlock::Motion(MotionInfo { duplicate: 1, ..info(Some(1), None, None) }),
    ],
))]
#[case::sequences_of_no_entries_and_of_many(list(
    vec![Some(0)],
    vec![
        MotionBlock::Motion(info(None, Some(1), None)),
        sequences(Some(2)),
        MotionBlock::Sequence(vec![[0, 63], [0x0001_0000, 2], [u32::MAX, 0]]),
    ],
))]
fn a_list_round_trips_and_crosses_to_the_ps4_layout(#[case] model: MotionList) {
    let bytes = model.write(Layout::Pc).expect("writes");
    assert_eq!(MotionList::read(&bytes, Layout::Pc).as_ref(), Ok(&model));
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
    let json = serde_json::to_string(&model).expect("serializes");
    assert_eq!(
        serde_json::from_str::<MotionList>(&json).expect("and back"),
        model
    );
    let ps4 = model.write(Layout::Ps4).expect("widens");
    assert_eq!(MotionList::read(&ps4, Layout::Ps4).as_ref(), Ok(&model));
}

#[test]
fn each_offset_and_count_is_written_from_where_the_blocks_lie() {
    let model = every_kind();
    let bytes = model.write(Layout::Pc).expect("writes");
    assert_eq!(
        fields(&model).places(),
        [0x10, 0x4c, 0xa0, 0xc0, 0xc8, 0x1e8, 0x1f0, 0x208, 0x208]
    );
    assert_eq!(bytes.len(), 0x218);
    assert_eq!(word(&bytes, 8), 0x10, "pmotion");
    // param, param_num, info (kf_num 2, seq_num 2), seq_info, kf_info.
    let motion = [0, 4, 0x30, 0x34, 0x38].map(|at| word(&bytes, 0x10 + at));
    assert_eq!(motion, [0x4c, 2, 0x10 | 2 << 16 | 2 << 21, 0xc8, 0x1f0]);
    // The keyed track's param_size, pparam and pparamex; the constant one's.
    let track = [8, 0xc, 0x20].map(|at| word(&bytes, 0x4c + at));
    assert_eq!(track, [5, 0xc0, 0xa0]);
    let constant = [8, 0xc, 0x20].map(|at| word(&bytes, 0x70 + at));
    assert_eq!(constant, [0, 0, 0]);
    // The first SEQUENCE_INFO's seq_num and seq; the key frames' key_num and key.
    assert_eq!(
        [word(&bytes, 0xc8 + 0x40), word(&bytes, 0xc8 + 0x44)],
        [1, 0x1e8]
    );
    let keyframes = [4, 8, 0x10, 0x14].map(|at| word(&bytes, 0x1f0 + at));
    assert_eq!(keyframes, [0, 0x208, 1, 0x208]);
    assert!(
        bytes[0x94..0xa0].iter().all(|&byte| byte == 0),
        "the padding before the ex"
    );
}

#[rstest]
#[case::another_version(66)]
#[case::a_later_version(68)]
fn another_version_reads_and_writes_back_as_bytes(#[case] version: u8) {
    let mut bytes = every_kind().write(Layout::Pc).expect("writes");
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
        read.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(version.into())
    );
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
}

const fn outside(what: &'static str) -> Error {
    Error::Invalid {
        what,
        why: "it points outside the motions",
    }
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rMotionList", at: 0 })]
#[case::another_magic(
    |mut b: Vec<u8>| { b[0] = 0x4b; b },
    Error::Binary { at: Some(0), why: "the magic is 5524811".to_owned() }
)]
#[case::a_motion_in_the_table(|b: Vec<u8>| set_word(b, 8, 4), outside("pmotion"))]
#[case::a_motion_past_the_file(|b: Vec<u8>| set_word(b, 8, 0x210), outside("pmotion"))]
#[case::a_table_past_the_file(|mut b: Vec<u8>| { b[6] = 0xff; b }, Error::Truncated { what: "rMotionList", at: 0 })]
#[case::tracks_past_the_file(|b: Vec<u8>| set_word(b, 0x10, 0x1000), outside("param"))]
#[case::keys_before_the_motions(|b: Vec<u8>| set_word(b, 0x4c + 0xc, 4), outside("pparam"))]
#[case::keys_past_the_file(|b: Vec<u8>| set_word(b, 0x4c + 8, 0x1000), outside("pparam"))]
#[case::an_ex_past_the_file(|b: Vec<u8>| set_word(b, 0x4c + 0x20, 0x200), outside("pparamex"))]
#[case::sequences_past_the_file(|b: Vec<u8>| set_word(b, 0x10 + 0x34, 0x200), outside("seq_info"))]
#[case::a_sequence_past_the_file(|b: Vec<u8>| set_word(b, 0xc8 + 0x40, 0x100), outside("seq"))]
#[case::key_frames_past_the_file(|b: Vec<u8>| set_word(b, 0x10 + 0x38, 0x210), outside("kf_info"))]
#[case::keys_of_a_key_frame_past_the_file(|b: Vec<u8>| set_word(b, 0x1f0 + 0x10, 2), outside("key"))]
#[case::a_block_inside_another(
    |b: Vec<u8>| set_word(b, 0x4c + 0xc, 0xa4),
    Error::Invalid { what: "pparam", why: "its block overlaps the block before" }
)]
#[case::an_ex_off_its_alignment(
    |b: Vec<u8>| set_word(b, 0x4c + 0x20, 0xa8),
    Error::Invalid { what: "pparamex", why: "its block is off its alignment" }
)]
#[case::a_key_without_its_fill(
    |mut b: Vec<u8>| { b[0x20b] = 0xce; b },
    Error::Invalid { what: "KEYINFO_U32", why: "its first word's top byte is not 0xCD" }
)]
#[case::a_shared_block_of_two_lengths(
    |b: Vec<u8>| set_word(set_word(b, 0x70 + 8, 3), 0x70 + 0xc, 0xc0),
    Error::Invalid { what: "pparam", why: "two records give its block two lengths" }
)]
#[case::an_ex_of_a_type_the_load_leaves(
    |b: Vec<u8>| set_word(b, 0x70 + 0x20, 0xa0),
    Error::Invalid { what: "pparamex", why: "it is not 0 for a type the load does not follow it for" }
)]
#[case::a_count_without_its_offset(
    |b: Vec<u8>| set_word(b, 0x70 + 8, 4),
    Error::Invalid { what: "pparam", why: "it is 0 while its count is not" }
)]
fn a_record_whose_offset_points_outside_its_place_is_refused_by_name(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = every_kind().write(Layout::Pc).expect("writes");
    assert_eq!(MotionList::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::non_zero_gap_between_blocks(
    {
        let mut bytes = every_kind().write(Layout::Pc).expect("writes");
        bytes[0xc5] = 0x77;
        bytes
    },
    Error::Invalid {
        what: "the motions",
        why: "bytes no offset reaches lie between blocks",
    }
)]
#[case::trailing_bytes_past_the_last_block(
    {
        let mut bytes = every_kind().write(Layout::Pc).expect("writes");
        bytes.extend_from_slice(&[0xaa, 0xbb, 0xcc, 0xdd]);
        bytes
    },
    Error::Invalid {
        what: "the motions",
        why: "bytes no offset reaches lie past the last block",
    }
)]
#[case::leading_unreferenced_block_written(
    list(
        vec![Some(1)],
        vec![
            MotionBlock::Unreferenced(Payload(vec![9; 4])),
            MotionBlock::Motion(info(None, None, None)),
        ],
    )
    .write(Layout::Pc)
    .expect("writes"),
    Error::Invalid {
        what: "the motions",
        why: "bytes no offset reaches lie between blocks",
    }
)]
#[case::trailing_unreferenced_block_written(
    list(
        vec![Some(0)],
        vec![
            MotionBlock::Motion(info(None, None, None)),
            MotionBlock::Unreferenced(Payload(vec![8; 3])),
        ],
    )
    .write(Layout::Pc)
    .expect("writes"),
    Error::Invalid {
        what: "the motions",
        why: "bytes no offset reaches lie past the last block",
    }
)]
fn bytes_no_offset_reaches_are_refused_on_read(#[case] bytes: Vec<u8>, #[case] expected: Error) {
    assert_eq!(MotionList::read(&bytes, Layout::Pc), Err(expected));
}

#[test]
fn the_entries_and_keys_are_written_as_words_with_the_key_s_fill() {
    let bytes = every_kind().write(Layout::Pc).expect("writes");
    assert_eq!([word(&bytes, 0x1e8), word(&bytes, 0x1ec)], [0x33, 0x34]);
    let key = [0, 4, 8, 0xc].map(|at| word(&bytes, 0x208 + at));
    assert_eq!(key, [0xcd00_0044, 0x3f80_0000, 0, 0]);
}

const fn no_block(what: &'static str) -> Error {
    Error::Invalid {
        what,
        why: "it names no block of its kind",
    }
}

#[rstest]
#[case::a_motion_naming_keys(|m: &mut Motions| m.motions[0] = Some(3), no_block("pmotion"))]
#[case::tracks_past_the_blocks(|m: &mut Motions| m.blocks[0] = MotionBlock::Motion(info(Some(99), None, None)), no_block("param"))]
#[case::keys_naming_an_ex(
    |m: &mut Motions| m.blocks[1] = MotionBlock::Params(vec![param(15, Some(2), Some(2))]),
    no_block("pparam")
)]
#[case::three_sequences(
    |m: &mut Motions| m.blocks[4] = MotionBlock::Sequences(vec![SequenceInfo { work: [0; 32], seq: None }; 3]),
    Error::Invalid { what: "seq_info", why: "its block does not hold four SEQUENCE_INFOs" }
)]
#[case::a_key_past_24_bits(
    |m: &mut Motions| m.blocks[8] = MotionBlock::KeyframeKeys(vec![KeyInfo { head: 1 << 24, words: [0; 3] }]),
    Error::Overflow { what: "KEYINFO_U32::head" }
)]
#[case::a_reserved_past_5_bits(
    |m: &mut Motions| m.blocks[0] = MotionBlock::Motion(MotionInfo { reserved: 32, ..info(Some(1), Some(4), Some(6)) }),
    Error::Overflow { what: "reserved" }
)]
#[case::more_entries_than_a_count_holds(
    |m: &mut Motions| m.motions = vec![None; 0x1_0000],
    Error::Overflow { what: "motion_num" }
)]
fn a_list_its_file_cannot_hold_is_refused_by_name(
    #[case] spoil: fn(&mut Motions),
    #[case] expected: Error,
) {
    let mut motions = fields(&every_kind()).clone();
    spoil(&mut motions);
    assert_eq!(MotionList::V67(motions).write(Layout::Pc), Err(expected));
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

/// A `KEYINFO_U32` whose last word is not zero.
const KEY: [u32; 4] = [0xcd00_0001, 0x3f80_0000, 2, 3];

/// A PC file of one `MOTION_INFO` (at 0x10) with one `KEYFRAME_INFO` and one `KEYINFO_U32`:
/// the keyframe straight after the motion (`kf_info` 0x4c) and the key after it, or the key
/// first and the keyframe straight after it (`kf_info` 0x5c).
fn lmt(kf_info: u32, key: [u32; 4]) -> Vec<u8> {
    let key: Vec<u8> = key.into_iter().flat_map(u32::to_le_bytes).collect();
    let key_at: u32 = if kf_info == 0x4c { 0x58 } else { 0x4c };
    let mut words = vec![0x0054_4d4c, 0x43 | 1 << 16, 0x10, 0];
    // param, param_num, two words, base_trans and base_quat, info (kf_num 1), seq_info, kf_info.
    words.extend([0, 0, 7, 9]);
    words.extend([0x3333_3333; 8]);
    words.extend([1 << 16, 0, kf_info]);
    let mut bytes: Vec<u8> = words.into_iter().flat_map(u32::to_le_bytes).collect();
    let keyframe: Vec<u8> = [5, 1, key_at]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    if kf_info == 0x4c {
        bytes.extend(keyframe);
        bytes.extend(key);
    } else {
        bytes.extend(key);
        bytes.resize(kf_info as usize, 0);
        bytes.extend(keyframe);
    }
    bytes
}

#[rstest]
#[case::keyframes_after_the_motion(lmt(0x4c, KEY))]
#[case::keyframes_after_their_keys(lmt(0x5c, KEY))]
fn a_file_crosses_to_the_ps4_layout_and_back(#[case] pc: Vec<u8>) {
    let model = MotionList::read(&pc, Layout::Pc).expect("reads");
    assert_eq!(model.write(Layout::Pc).as_ref(), Ok(&pc));
    let ps4 = model.write(Layout::Ps4).expect("widens");
    assert!(ps4.len() >= pc.len());
    assert_eq!(MotionList::read(&ps4, Layout::Ps4).as_ref(), Ok(&model));
}

#[test]
fn carried_zeros_the_ps4_layout_cannot_tell_from_its_padding_are_refused() {
    // The sequence entries end in a zero word just before the KEYFRAME_INFOs.
    let mut motions = fields(&every_kind()).clone();
    motions.blocks[5] = MotionBlock::Sequence(vec![[5, 0]]);
    assert_eq!(
        MotionList::V67(motions).write(Layout::Ps4),
        Err(PS4_AMBIGUOUS)
    );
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
    let model = MotionList::read(&lmt(0x4c, KEY), Layout::Pc).expect("reads");
    let bytes = model.write(Layout::Ps4).expect("widens");
    assert_eq!(MotionList::read(&spoil(bytes), Layout::Ps4), Err(expected));
}
