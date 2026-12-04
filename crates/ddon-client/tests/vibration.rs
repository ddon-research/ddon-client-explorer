//! rVibration: a file reads and writes back with no, one and many vibrations, the writer
//! computing the count, the types, the offsets and the size; a count or a size past the end,
//! another type, an offset that names another place and a trailing byte are refused; another
//! version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::tbl2::types::{Array, F32};
use ddon_client::vibration::{CamSingle, Entry, PadSingle, Vibration, Vibrations};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn pad(time: u32) -> PadSingle {
    PadSingle {
        option_flag: 0x8000_0000,
        fade_start_dist: F32(300.0),
        fade_end_dist: F32(1200.0),
        high_start_rate: F32(1.0),
        high_end_rate: F32(0.25),
        high_time: time,
        low_start_rate: F32(0.5),
        low_end_rate: F32(-0.0),
        low_time: time + 1,
        ..PadSingle::default()
    }
}

fn cam(time: u32) -> CamSingle {
    CamSingle {
        vec: Array([F32(0.0), F32(1.5), F32(-2.0)]),
        target_scale: F32(0.1),
        cycle: 3,
        time,
        attenuate_time: 12,
        ..CamSingle::default()
    }
}

fn entry(pad: Option<PadSingle>, cam: Option<CamSingle>) -> Entry {
    Entry {
        pad,
        cam,
        ..Entry::default()
    }
}

fn file(list: Vec<Entry>) -> Vibration {
    Vibration::V20110824(Vibrations { base_fps: 30, list })
}

/// Both parameters, the pad's alone, neither, and the camera's alone.
fn many() -> Vec<Entry> {
    vec![
        entry(Some(pad(10)), Some(cam(20))),
        entry(Some(pad(30)), None),
        entry(None, None),
        entry(None, Some(cam(40))),
    ]
}

#[rstest]
#[case::empty(vec![], 0)]
#[case::one_with_no_parameter(vec![entry(None, None)], 0)]
#[case::one_pad(vec![entry(Some(pad(10)), None)], 1)]
#[case::one_camera(vec![entry(None, Some(cam(20)))], 1)]
#[case::many(many(), 4)]
fn a_vibration_file_round_trips(#[case] list: Vec<Entry>, #[case] params: usize) {
    let count = list.len();
    let model = file(list);
    let bytes = round_trip(&model);
    let size = 16 * count + 48 * params;
    assert_eq!(bytes.len(), 16 + size);
    assert_eq!(usize::try_from(word(&bytes, 8)), Ok(size), "ParamBuffSize");
    assert_eq!(word(&bytes, 12) & 0xffff, 30, "BaseFps");
    assert_eq!(
        usize::try_from(word(&bytes, 12) >> 16),
        Ok(count),
        "ListNum"
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn every_pads_parameter_comes_before_every_cameras() {
    let bytes = file(many()).write(Layout::Pc).expect("writes");
    // An index's two words: the type in the low 8 bits, the offset above them.
    let index = |number: usize| {
        let at = 16 + 16 * number;
        (word(&bytes, at), word(&bytes, at + 4))
    };
    let single = |offset: u32| 1 | offset << 8;
    assert_eq!(index(0), (single(64), single(64 + 96)));
    assert_eq!(index(1), (single(64 + 48), 0));
    assert_eq!(index(2), (0, 0));
    assert_eq!(index(3), (0, single(64 + 96 + 48)));
    assert_eq!(
        word(&bytes, 16 + 64 + 48 + 0x18),
        30,
        "the second HighVibTime"
    );
    assert_eq!(
        word(&bytes, 16 + 64 + 96 + 48 + 0x24),
        40,
        "the last VibTime"
    );
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rVibration", at: 0 })]
#[case::a_size_past_the_end(
    |b: Vec<u8>| set_word(b, 8, 16 + 96 + 1),
    Error::Truncated { what: "the parameter buffer", at: 16 }
)]
#[case::a_count_past_the_buffer(
    |b: Vec<u8>| set_word(b, 12, 30 + (8 << 16)),
    Error::Truncated { what: "the parameter buffer", at: 16 }
)]
#[case::a_parameter_past_the_buffer(
    |b: Vec<u8>| set_word(b, 8, 16 + 48),
    Error::Truncated { what: "the parameter buffer", at: 16 }
)]
#[case::another_type(
    |b: Vec<u8>| set_word(b, 16, 2 | 16 << 8),
    Error::Unexpected { what: "PadVibType", at: 16, found: 2, expected: 1 }
)]
#[case::an_offset_that_names_another_place(
    |b: Vec<u8>| set_word(b, 20, 1 | 16 << 8),
    Error::Unexpected { what: "CamVibParamOffset", at: 16, found: 16, expected: 64 }
)]
#[case::an_offset_with_no_type(
    |b: Vec<u8>| set_word(b, 16, 16 << 8),
    Error::Unexpected { what: "PadVibParamOffset", at: 16, found: 16, expected: 0 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 128, count: 1 }
)]
fn a_malformed_vibration_file_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = file(vec![entry(Some(pad(10)), Some(cam(20)))])
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(Vibration::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn a_buffer_larger_than_its_records_is_refused() {
    let mut bytes = file(vec![entry(None, None)])
        .write(Layout::Pc)
        .expect("writes");
    bytes.extend([0; 4]);
    let bytes = set_word(bytes, 8, 20);
    assert_eq!(
        Vibration::read(&bytes, Layout::Pc),
        Err(Error::Trailing { at: 32, count: 4 })
    );
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&file(many()), 0x2011_0823);
    let model = read.expect("reads");
    assert_eq!(
        model,
        Vibration::Unknown {
            version: 0x2011_0823,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(0x2011_0823)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_size("VIB_HEADER", "ParamBuffSize", Some(8), Some(0x78))]
#[case::the_frame_rate("VIB_HEADER", "BaseFps", Some(12), Some(0x7c))]
#[case::the_count("VIB_HEADER", "ListNum", Some(14), Some(0x80))]
#[case::a_pads_type("VIB_INDEX", "PadVibType", Some(0), None)]
#[case::a_cameras_offset("VIB_INDEX", "CamVibParamOffset", Some(4), None)]
#[case::a_pads_time("VIB_PAD_SINGLE", "LowVibTime", Some(0x28), None)]
#[case::a_cameras_vector("VIB_CAM_SINGLE", "VibVec", Some(0x10), None)]
fn the_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] offset: Option<usize>,
    #[case] member_offset: Option<usize>,
) {
    let rows = Vibration::field_table(Layout::Pc);
    let row = row(&rows, record, name);
    assert_eq!((row.offset, row.member_offset), (offset, member_offset));
}
