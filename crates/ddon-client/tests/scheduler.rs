//! rScheduler: its versions, its header's and tracks' bit fields and offsets into the data
//! after the track table, its field table, and the crossing to the PS4 layout through the PC
//! image.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::Text;
use ddon_client::core::{FieldTable, RelOffset, Resource as _, Rest, VersionStatus};
use ddon_client::scheduler::{Key, MetaText, Name, Resource, Schedule, Scheduler, Track, Value};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

const R_MODEL: u32 = 0x58a1_5856;

/// The root's name, the meta data's first entry.
fn root() -> Name {
    Name::Meta(MetaText {
        at: Some(0),
        text: Text::from("Root"),
    })
}

/// A float track of two keys, their `KEY`s at `key_frame` and their values 8 bytes after, or
/// of none.
fn track(key_frame: Option<u32>) -> Track {
    let key = |frame, value| Key {
        frame: Some(frame),
        mode: Some(3),
        value: Value::Float(value),
    };
    Track {
        track_type: 9,
        prop_type: 0x15,
        key_num: None,
        parent_index: 1,
        name: root(),
        prop_index: 0,
        unit_group: u64::MAX,
        key_frame: RelOffset(key_frame),
        key_value: RelOffset(key_frame.map(|at| at + 8)),
        keys: key_frame.map_or_else(Vec::new, |_| vec![key(0, 0.5), key(30, -1.0)]),
    }
}

/// A resource track of two keys, a model and none.
fn resource_track() -> Track {
    let mut track = track(Some(0));
    track.track_type = 13;
    track.keys[0].value =
        Value::Resource(Some(Resource::new(Some(8), R_MODEL, Text::from(r"md\00"))));
    track.keys[1].value = Value::Resource(None);
    track
}

fn schedule(tracks: Vec<Track>) -> Schedule {
    Schedule {
        crc: 0x9942_dd10,
        frame_max: 0xff_ffff,
        floor_frame: true,
        reserved: 0x7f,
        base_track: 0,
        meta_data: RelOffset(Some(32)),
        tracks,
    }
}

fn scheduler(tracks: Vec<Track>) -> Scheduler {
    Scheduler::V22(schedule(tracks))
}

#[rstest]
#[case::no_track(scheduler(vec![]), 32)]
#[case::a_root(scheduler(vec![track(None)]), 37)]
#[case::many(scheduler(vec![track(None), track(Some(0)), track(Some(16))]), 37)]
#[case::a_resource_track(scheduler(vec![resource_track()]), 50)]
#[case::no_meta_data(Scheduler::V22(Schedule { meta_data: RelOffset(None), ..schedule(vec![]) }), 0)]
fn a_scheduler_round_trips_in_both_layouts(#[case] model: Scheduler, #[case] data: usize) {
    let tracks = match &model {
        Scheduler::V22(fields) => Some(fields.tracks.len()),
        Scheduler::Unknown { .. } => None,
    };
    let bytes = round_trip(&model);
    assert_eq!(
        Some(bytes.len()),
        tracks.map(|tracks| 0x18 + 0x20 * tracks + data)
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn the_bit_fields_pack_and_the_offsets_count_from_the_file_start() {
    let bytes = scheduler(vec![track(Some(0))])
        .write(Layout::Pc)
        .expect("writes");
    let words = [0, 4, 0xc, 0x14, 0x18, 0x30, 0x34].map(|at| word(&bytes, at));
    assert_eq!(
        words,
        [
            0x004c_4453,
            0x0001_0016,
            0xffff_ffff,
            0x38 + 32,
            0x0002_1509,
            0x38,
            0x40
        ]
    );
}

#[rstest]
#[case::an_earlier_version(21)]
#[case::a_later_version(23)]
fn another_version_reads_and_writes_back_as_bytes(#[case] version: u16) {
    let (read, bytes) = with_version(&scheduler(vec![track(None)]), version.into());
    let read = read.expect("reads");
    assert_eq!(
        read,
        Scheduler::Unknown {
            version,
            bytes: Rest(bytes[6..].to_vec())
        }
    );
    assert_eq!(
        read.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(version.into())
    );
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
}

const OUTSIDE: Error = Error::Invalid {
    what: "meta_data",
    why: "it does not point into the data after the tables",
};

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rScheduler", at: 0 })]
#[case::meta_data_inside_the_tables(|b: Vec<u8>| set_word(b, 0x14, 0x10), OUTSIDE)]
#[case::meta_data_past_the_file(|b: Vec<u8>| set_word(b, 0x14, 0x1000), OUTSIDE)]
#[case::a_key_value_inside_the_tables(
    |b: Vec<u8>| set_word(b, 0x34, 0x30),
    Error::Invalid { what: "key_value", why: "it does not point into the data after the tables" }
)]
#[case::a_track_past_the_file(
    |b: Vec<u8>| { let mut b = set_word(b, 0x14, 0); b.truncate(0x20); b },
    Error::Truncated { what: "rScheduler", at: 0 }
)]
fn a_malformed_scheduler_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = scheduler(vec![track(Some(0))])
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(Scheduler::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::frame_max_past_24_bits(
    Scheduler::V22(Schedule { frame_max: 1 << 24, ..schedule(vec![]) }),
    Error::Overflow { what: "frame_max" }
)]
#[case::reserved_past_7_bits(
    Scheduler::V22(Schedule { reserved: 0x80, ..schedule(vec![]) }),
    Error::Overflow { what: "reserved" }
)]
#[case::names_with_no_meta_data(
    Scheduler::V22(Schedule { meta_data: RelOffset(None), ..schedule(vec![track(None)]) }),
    Error::Invalid { what: "meta_data", why: "is null, where the tracks name entries in it" }
)]
#[case::more_tracks_than_a_count_holds(
    scheduler(vec![track(None); 0x1_0000]),
    Error::Overflow { what: "track_num" }
)]
fn a_scheduler_the_format_cannot_hold_is_refused(
    #[case] model: Scheduler,
    #[case] expected: Error,
) {
    assert_eq!(model.write(Layout::Pc), Err(expected));
}

#[test]
fn the_field_table_is_the_pc_header_and_track_with_each_member_s_offset() {
    let rows = Scheduler::field_table(Layout::Pc);
    assert_eq!(rows, Scheduler::field_table(Layout::Ps4));
    let names: Vec<_> = rows.iter().map(|row| (row.record, row.name)).collect();
    let header = [
        "magic",
        "version",
        "track_num",
        "crc",
        "frame_max",
        "floor_frame",
        "reserved",
        "base_track",
        "meta_data",
        "track",
    ];
    let track = [
        "track_type",
        "prop_type",
        "key_num",
        "parent_index",
        "track_name",
        "prop_index",
        "unit_group",
        "key_frame",
        "key_value",
    ];
    let expected: Vec<_> = header
        .map(|name| ("HEADER", name))
        .into_iter()
        .chain(track.map(|name| ("TRACK", name)))
        .collect();
    assert_eq!(names, expected);
    let at = |record, name| {
        let row = row(&rows, record, name);
        (row.kind, row.offset, row.member_offset)
    };
    assert_eq!(at("HEADER", "reserved"), ("u32 : 7", Some(0xc), Some(0xc)));
    assert_eq!(at("HEADER", "meta_data"), ("u32", Some(0x14), Some(0x18)));
    assert_eq!(
        at("HEADER", "track"),
        ("TRACK[track_num]", Some(0x18), Some(0x20))
    );
    assert_eq!(at("TRACK", "key_value"), ("u32", Some(0x1c), Some(0x28)));
}

#[rstest]
#[case::the_header_padding(
    |b: Vec<u8>| set_word(b, 0x14, 1),
    Error::NonZero { what: "a byte the PS4 translation drops", at: 0x14 }
)]
#[case::a_track_past_the_file(
    |mut b: Vec<u8>| { b.truncate(0x30); b },
    Error::Invalid { what: "a track's union", why: "it runs past the image's end" }
)]
fn a_malformed_ps4_scheduler_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = scheduler(vec![track(Some(0))])
        .write(Layout::Ps4)
        .expect("widens");
    assert_eq!(Scheduler::read(&spoil(bytes), Layout::Ps4), Err(expected));
}
