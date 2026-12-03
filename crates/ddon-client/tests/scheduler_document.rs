//! rScheduler written from its typed tracks: a schedule of every value type writes and reads
//! back as itself (through both layouts and JSON); an edited value is written in place; a text
//! with no offset, or one that grew into the entry after it, goes to the end of the data; and
//! what the file cannot hold (two entries that differ at one offset, two values on one byte, a
//! key count, a class name or a value that disagrees with the track) is refused by name.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

#[expect(
    dead_code,
    reason = "these tests write typed schedules and use the round trip alone"
)]
mod support;

use ddon_client::core::{RelOffset, Resource as _};
use ddon_client::scheduler::{Key, MetaText, Name, Resource, Schedule, Scheduler, Track, Value};
use ddon_client::{Error, Layout, Text};
use rstest::rstest;
use support::round_trip;

const R_MODEL: u32 = 0x58a1_5856;

fn named(at: u32, text: &str) -> Name {
    Name::Meta(MetaText {
        at: Some(at),
        text: Text::from(text),
    })
}

/// A track of `track_type` under the root named at `name`, its keys' `KEY`s at `key_frame` and
/// its values at `key_value`.
fn track(track_type: u8, name: Name, offsets: (u32, u32), values: Vec<Value>) -> Track {
    let keys = values
        .into_iter()
        .zip((0..).step_by(15))
        .map(|(value, frame)| Key {
            frame: Some(frame),
            mode: Some(1),
            value,
        })
        .collect();
    Track {
        track_type,
        prop_type: 0,
        key_num: None,
        parent_index: 0,
        name,
        prop_index: 0,
        unit_group: 0,
        key_frame: RelOffset(Some(offsets.0)),
        key_value: RelOffset(Some(offsets.1)),
        keys,
    }
}

fn root() -> Track {
    Track {
        key_frame: RelOffset(None),
        key_value: RelOffset(None),
        ..track(1, named(0, "Root"), (0, 0), Vec::new())
    }
}

fn model(at: u32, path: &str) -> Value {
    Value::Resource(Some(Resource::new(Some(at), R_MODEL, Text::from(path))))
}

/// The meta data at 0x200: `Root` at 0, `mA` at 5, `mB` at 8, a model `md\00` at 11, the
/// string `lb000` at 21.
const META: u32 = 0x200;

/// A schedule of the root and one track of every value type, each of two keys.
fn every_type() -> Schedule {
    let at = |index: u32| (index * 0x20, index * 0x20 + 0x10);
    let tracks = vec![
        root(),
        track(
            6,
            named(5, "mA"),
            at(0),
            vec![Value::Int(-1), Value::Int(2)],
        ),
        track(
            7,
            named(8, "mB"),
            at(1),
            vec![Value::Int64(-1), Value::Int64(1 << 40)],
        ),
        track(
            8,
            named(5, "mA"),
            (0x40, 0x50),
            vec![Value::Vector([1.0, 2.0, 3.0, 4.0]); 2],
        ),
        track(
            9,
            named(6, "A"),
            (0x70, 0x80),
            vec![Value::Float(0.5), Value::Float(-0.0)],
        ),
        track(
            10,
            named(8, "mB"),
            (0x90, 0xa0),
            vec![Value::Float64(1.5); 2],
        ),
        track(
            11,
            named(5, "mA"),
            (0xb0, 0xc0),
            vec![Value::Bool(false), Value::Bool(true)],
        ),
        track(
            12,
            named(5, "mA"),
            (0xd0, 0xe0),
            vec![Value::Ref(3), Value::Ref(4)],
        ),
        track(
            13,
            named(5, "mA"),
            (0xf0, 0x100),
            vec![model(11, r"md\00"), Value::Resource(None)],
        ),
        track(
            14,
            named(5, "mA"),
            (0x110, 0x120),
            vec![
                Value::String(Some(MetaText {
                    at: Some(21),
                    text: Text::from("lb000"),
                })),
                Value::String(None),
            ],
        ),
        track(
            15,
            named(5, "mA"),
            (0x130, 0x140),
            vec![Value::Event(1), Value::Event(2)],
        ),
        track(
            16,
            named(5, "mA"),
            (0x150, 0x160),
            vec![Value::Matrix([0.25; 16]); 2],
        ),
    ];
    Schedule {
        crc: 0,
        frame_max: 60,
        floor_frame: false,
        reserved: 0,
        base_track: 0,
        meta_data: RelOffset(Some(META)),
        tracks,
    }
}

fn write(schedule: &Schedule) -> Result<Vec<u8>, Error> {
    Scheduler::V22(schedule.clone()).write(Layout::Pc)
}

fn read(bytes: &[u8]) -> Schedule {
    match Scheduler::read(bytes, Layout::Pc).expect("reads") {
        Scheduler::V22(schedule) => Some(schedule),
        Scheduler::Unknown { .. } => None,
    }
    .expect("version 22")
}

/// Where the data starts in [`every_type`]'s file.
const START: usize = 0x18 + 12 * 0x20;

#[test]
fn a_typed_schedule_writes_and_reads_back_as_itself() {
    let schedule = every_type();
    let bytes = write(&schedule).expect("writes");
    assert_eq!(read(&bytes), schedule);
    let json = serde_json::to_string(&schedule).expect("serializes");
    assert_eq!(
        serde_json::from_str::<Schedule>(&json).expect("and back"),
        schedule
    );
    // The PS4 layout holds no string track with keys: the rest crosses to it and back.
    let mut crossed = schedule.clone();
    crossed.tracks.remove(9);
    round_trip(&Scheduler::V22(crossed));
    // The data ends at the last entry's NUL: `lb000` at 21.
    assert_eq!(bytes.len(), START + 0x200 + 27);
}

type Edit = fn(&mut Schedule);

#[rstest]
#[case::a_float(
    |schedule: &mut Schedule| schedule.tracks[4].keys[1].value = Value::Float(7.0),
    0x84,
    4
)]
#[case::a_bool(
    |schedule: &mut Schedule| schedule.tracks[6].keys[0].value = Value::Bool(true),
    0xc0,
    1
)]
#[case::a_frame(
    |schedule: &mut Schedule| schedule.tracks[1].keys[1].frame = Some(0x00ab_cdef),
    0x04,
    3
)]
#[case::a_shorter_path(
    |schedule: &mut Schedule| schedule.tracks[8].keys[0].value = model(11, "md"),
    0x200 + 11 + 4,
    5
)]
fn an_edited_value_is_written_in_place(
    #[case] edit: Edit,
    #[case] at: usize,
    #[case] width: usize,
) {
    let schedule = every_type();
    let before = write(&schedule).expect("writes");
    let mut edited = schedule;
    edit(&mut edited);
    let after = write(&edited).expect("writes");
    assert_eq!(after.len(), before.len());
    let changed: Vec<usize> = (0..before.len())
        .filter(|&byte| before[byte] != after[byte])
        .collect();
    let region = START + at..START + at + width;
    assert!(
        !changed.is_empty() && changed.iter().all(|byte| region.contains(byte)),
        "{changed:x?} outside {region:x?}"
    );
    assert_eq!(read(&after), edited);
}

#[rstest]
#[case::a_path_that_grows_into_the_string(
    |schedule: &mut Schedule| schedule.tracks[8].keys[0].value = model(11, r"md\00\longer"),
    (8, 0),
    Value::Resource(Some(Resource::new(Some(27), R_MODEL, Text::from(r"md\00\longer"))))
)]
#[case::a_new_string(
    |schedule: &mut Schedule| schedule.tracks[9].keys[1].value =
        Value::String(Some(MetaText { at: None, text: Text::from("new") })),
    (9, 1),
    Value::String(Some(MetaText { at: Some(27), text: Text::from("new") }))
)]
fn a_text_with_no_place_goes_to_the_end_of_the_data(
    #[case] edit: Edit,
    #[case] (track, key): (usize, usize),
    #[case] expected: Value,
) {
    let mut schedule = every_type();
    edit(&mut schedule);
    let bytes = write(&schedule).expect("writes");
    let read = read(&bytes);
    assert_eq!(read.tracks[track].keys[key].value, expected);
    // Everything else reads as it was.
    let untouched = |schedule: &Schedule| {
        let mut tracks = schedule.tracks.clone();
        tracks.remove(track);
        tracks
    };
    assert_eq!(untouched(&read), untouched(&every_type()));
}

#[test]
fn two_new_texts_alike_share_one_entry() {
    let mut schedule = every_type();
    let new = || MetaText {
        at: None,
        text: Text::from("mC"),
    };
    schedule.tracks[1].name = Name::Meta(new());
    schedule.tracks[2].name = Name::Meta(new());
    let read = read(&write(&schedule).expect("writes"));
    assert_eq!(read.tracks[1].name, named(27, "mC"));
    assert_eq!(read.tracks[2].name, named(27, "mC"));
}

fn refusal(track: usize, field: &'static str, why: &str) -> Error {
    Error::Field {
        record: format!("track {track}"),
        field,
        why: why.to_owned(),
    }
}

#[rstest]
#[case::two_names_at_one_offset_that_differ(
    |schedule: &mut Schedule| schedule.tracks[3].name = named(5, "mZ"),
    refusal(3, "name", "is at meta offset 0x5 with track 1's name, which differs")
)]
#[case::two_values_on_one_byte(
    |schedule: &mut Schedule| schedule.tracks[2].key_value = RelOffset(Some(0x10)),
    refusal(2, "key_value", "writes byte 0x14 of the data, which track 1's key_value writes otherwise")
)]
#[case::a_key_count_that_is_not_the_keys(
    |schedule: &mut Schedule| schedule.tracks[1].key_num = Some(3),
    refusal(1, "key_num", "is 3, not the computed 2")
)]
#[case::a_class_the_id_does_not_name(
    |schedule: &mut Schedule| if let Value::Resource(Some(resource)) = &mut schedule.tracks[8].keys[0].value {
        resource.class = Some("rTexture".to_owned());
    },
    Error::Field {
        record: "track 8's resource".to_owned(),
        field: "class",
        why: r#"is Some("rTexture"), not the computed Some("rModel")"#.to_owned(),
    }
)]
#[case::a_value_of_another_type(
    |schedule: &mut Schedule| schedule.tracks[1].keys[0].value = Value::Bool(true),
    refusal(1, "key_value", "holds Bool(true) at key 0, which a track of type Int does not")
)]
#[case::a_frame_past_24_bits(
    |schedule: &mut Schedule| schedule.tracks[1].keys[0].frame = Some(1 << 24),
    refusal(1, "key_frame", "and key 0's frame and mode are not given together, or its frame passes 24 bits")
)]
#[case::keys_on_the_root(
    |schedule: &mut Schedule| schedule.tracks[0].keys = schedule.tracks[1].keys.clone(),
    refusal(0, "keys", "are given on a track of type Root, which holds none")
)]
#[case::a_word_for_a_named_track(
    |schedule: &mut Schedule| schedule.tracks[1].name = Name::Word(5),
    refusal(1, "name", "is a word, where a track of type Int has a text")
)]
fn what_the_file_cannot_hold_is_refused_by_name(#[case] edit: Edit, #[case] expected: Error) {
    let mut schedule = every_type();
    edit(&mut schedule);
    assert_eq!(write(&schedule), Err(expected));
}
