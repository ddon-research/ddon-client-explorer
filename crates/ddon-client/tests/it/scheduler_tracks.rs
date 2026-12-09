//! rScheduler's tracks read as typed values from a file's bytes: each value type in one key and
//! in three (a bool one byte each), a resource or string of offset 0 is none, a name at offset
//! 0 is the meta data's first entry, a unit gathers its own value tracks, an offset or a
//! string past the data is refused by name, and every file read writes its bytes back.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::core::{RelOffset, Resource as _};
use ddon_client::scheduler::{
    Key, MetaText, Name, Problem, Resource, Schedule, Scheduler, TrackType, Unit, Value, Warning,
};
use ddon_client::{Error, Layout, Text};
use rstest::rstest;

const R_MODEL: u32 = 0x58a1_5856;
const UNIT_ID: u32 = 0x1ed5_2eb1;
/// Where the data starts in a file of three tracks.
const START: usize = 0x18 + 3 * 0x20;
const NAMES: &[u8] = b"Root\0Unit\0mValue\0";
const UNIT_NAME: u32 = 5;
const VALUE_NAME: u32 = 10;

/// A track's record: its type, key count, name offset, parent and offsets in the data.
#[derive(Clone, Copy)]
struct Raw {
    track_type: u8,
    keys: u16,
    name: u32,
    parent: u32,
    prop_index: u32,
    key_frame: Option<u32>,
    key_value: Option<u32>,
}

impl Raw {
    const fn bare(track_type: u8, name: u32) -> Self {
        Self {
            track_type,
            keys: 0,
            name,
            parent: 0,
            prop_index: 0,
            key_frame: None,
            key_value: None,
        }
    }

    /// The root, a unit and this track, its parent.
    fn under_a_unit(self) -> [Self; 3] {
        let unit = Self {
            prop_index: UNIT_ID,
            ..Self::bare(2, UNIT_NAME)
        };
        [Self::bare(1, 0), unit, Self { parent: 1, ..self }]
    }
}

/// A PC `.sdl`: its tracks, the data after them (offsets in it relative to its start) and the
/// meta data's offset in it.
fn sdl(tracks: &[Raw], data: &[u8], meta: Option<u32>) -> Vec<u8> {
    let start = 0x18 + 0x20 * u32::try_from(tracks.len()).expect("fits");
    let at = |offset: Option<u32>| offset.map_or(0, |offset| start + offset);
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&0x004c_4453_u32.to_le_bytes());
    bytes.extend_from_slice(&22u16.to_le_bytes());
    bytes.extend_from_slice(&u16::try_from(tracks.len()).expect("fits").to_le_bytes());
    for word in [0, 100, 0, at(meta)] {
        bytes.extend_from_slice(&word.to_le_bytes());
    }
    for track in tracks {
        let kind = u32::from(track.track_type) | u32::from(track.keys) << 16;
        let words = [
            kind,
            track.parent,
            track.name,
            track.prop_index,
            0,
            0,
            at(track.key_frame),
            at(track.key_value),
        ];
        for word in words {
            bytes.extend_from_slice(&word.to_le_bytes());
        }
    }
    bytes.extend_from_slice(data);
    bytes
}

fn read(bytes: &[u8]) -> Result<Schedule, Error> {
    match Scheduler::read(bytes, Layout::Pc)? {
        Scheduler::V22(schedule) => Ok(schedule),
        Scheduler::Unknown { .. } => Err(Error::Invalid {
            what: "the test's file",
            why: "it is not of version 22",
        }),
    }
}

/// The meta data a test builds: `Root`, `Unit` and `mValue` first.
struct Meta(Vec<u8>);

impl Meta {
    /// `bytes` appended: their offset.
    fn entry(&mut self, bytes: &[u8]) -> u32 {
        let at = u32::try_from(self.0.len()).expect("fits");
        self.0.extend_from_slice(bytes);
        at
    }
}

/// A key's bytes in the data and the value they read as, its index given.
type KeyOf = fn(&mut Meta, usize) -> (Vec<u8>, Value);

/// The root, a unit and its property `mValue` of `keys` keys of `track_type`: their `KEY`s
/// (frame 10 per key, mode 3) at 0, their values at 16 and the meta data after them, at a
/// 16-byte boundary.
fn property_file(track_type: u8, keys: usize, key_of: KeyOf) -> (Vec<u8>, Vec<Value>) {
    let mut meta = Meta(NAMES.to_vec());
    let mut data = Vec::new();
    for key in 0..keys {
        let word = u32::try_from(key * 10).expect("fits") | 3 << 24;
        data.extend_from_slice(&word.to_le_bytes());
    }
    data.resize(16, 0);
    let mut values = Vec::new();
    for key in 0..keys {
        let (bytes, value) = key_of(&mut meta, key);
        data.extend_from_slice(&bytes);
        values.push(value);
    }
    data.resize(data.len().next_multiple_of(16), 0);
    let meta_at = u32::try_from(data.len()).expect("fits");
    data.extend_from_slice(&meta.0);
    let property = Raw {
        keys: u16::try_from(keys).expect("fits"),
        key_frame: Some(0),
        key_value: Some(16),
        ..Raw::bare(track_type, VALUE_NAME)
    };
    (sdl(&property.under_a_unit(), &data, Some(meta_at)), values)
}

fn floats(values: &[f32]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

fn small(key: usize) -> u8 {
    u8::try_from(key).expect("fits")
}

fn an_int(_: &mut Meta, key: usize) -> (Vec<u8>, Value) {
    let value = -5 - i32::from(small(key));
    (value.to_le_bytes().to_vec(), Value::Int(value))
}

fn an_int64(_: &mut Meta, key: usize) -> (Vec<u8>, Value) {
    let value = -5 - i64::from(small(key)) * 0x1_0000_0000;
    (value.to_le_bytes().to_vec(), Value::Int64(value))
}

fn a_vector(_: &mut Meta, key: usize) -> (Vec<u8>, Value) {
    let value = [f32::from(small(key)), -2.0, 0.5, 0.0];
    (floats(&value), Value::Vector(value))
}

fn a_float(_: &mut Meta, key: usize) -> (Vec<u8>, Value) {
    let value = 0.25 + f32::from(small(key));
    (floats(&[value]), Value::Float(value))
}

fn a_float64(_: &mut Meta, key: usize) -> (Vec<u8>, Value) {
    let value = 1.5 + f64::from(small(key));
    (value.to_le_bytes().to_vec(), Value::Float64(value))
}

/// False, true, false: a reading of words would take the second's byte into the first.
fn a_bool(_: &mut Meta, key: usize) -> (Vec<u8>, Value) {
    (vec![u8::from(key == 1)], Value::Bool(key == 1))
}

fn a_ref(_: &mut Meta, key: usize) -> (Vec<u8>, Value) {
    let value = 7 + u32::from(small(key));
    (value.to_le_bytes().to_vec(), Value::Ref(value))
}

fn an_event(_: &mut Meta, key: usize) -> (Vec<u8>, Value) {
    let value = 2 + u32::from(small(key));
    (value.to_le_bytes().to_vec(), Value::Event(value))
}

fn a_matrix(_: &mut Meta, key: usize) -> (Vec<u8>, Value) {
    let value = [f32::from(small(key) + 2); 16];
    (floats(&value), Value::Matrix(value))
}

fn a_resource(meta: &mut Meta, key: usize) -> (Vec<u8>, Value) {
    let path = format!(r"scr\md{key:02}");
    let at = meta.entry(&[&R_MODEL.to_le_bytes(), path.as_bytes(), b"\0"].concat());
    let value = Resource::new(Some(at), R_MODEL, Text::from(path.as_str()));
    (at.to_le_bytes().to_vec(), Value::Resource(Some(value)))
}

fn no_resource(_: &mut Meta, _: usize) -> (Vec<u8>, Value) {
    (vec![0; 4], Value::Resource(None))
}

fn a_string(meta: &mut Meta, key: usize) -> (Vec<u8>, Value) {
    let text = format!("lb{key:03}");
    let at = meta.entry(&[text.as_bytes(), b"\0"].concat());
    let value = MetaText {
        at: Some(at),
        text: Text::from(text.as_str()),
    };
    (at.to_le_bytes().to_vec(), Value::String(Some(value)))
}

fn no_string(_: &mut Meta, _: usize) -> (Vec<u8>, Value) {
    (vec![0; 4], Value::String(None))
}

#[rstest]
#[case::an_int(6, an_int as KeyOf)]
#[case::an_int64(7, an_int64)]
#[case::a_vector(8, a_vector)]
#[case::a_float(9, a_float)]
#[case::a_float64(10, a_float64)]
#[case::a_bool(11, a_bool)]
#[case::a_ref(12, a_ref)]
#[case::a_resource(13, a_resource)]
#[case::no_resource(13, no_resource)]
#[case::a_string(14, a_string)]
#[case::no_string(14, no_string)]
#[case::an_event(15, an_event)]
#[case::a_matrix(16, a_matrix)]
fn each_value_type_reads_from_a_unit_s_property(
    #[case] track_type: u8,
    #[case] key_of: KeyOf,
    #[values(1, 3)] keys: usize,
) {
    let (file, values) = property_file(track_type, keys, key_of);
    let schedule = read(&file).expect("reads");
    let units = schedule.units();
    assert_eq!(units.len(), 1, "{units:?}");
    let unit = &units[0];
    assert_eq!(
        (
            unit.dti_id,
            unit.class(),
            unit.track.track.name_text(),
            unit.track.track.kind()
        ),
        (
            UNIT_ID,
            Some("uScrBaseModel"),
            Some(&Text::from("Unit")),
            TrackType::Unit
        )
    );
    let property = unit.property("mValue").expect("the property");
    let expected: Vec<Key> = values
        .into_iter()
        .zip((0..).step_by(10))
        .map(|(value, frame)| Key {
            frame: Some(frame),
            mode: Some(3),
            value,
        })
        .collect();
    assert_eq!(property.keys, expected);
    assert_eq!(schedule.warnings(), []);
    assert_eq!(Scheduler::V22(schedule).write(Layout::Pc), Ok(file));
}

#[test]
fn a_name_at_offset_0_is_the_meta_data_s_first_entry() {
    let (file, _) = property_file(6, 1, an_int);
    let schedule = read(&file).expect("reads");
    assert_eq!(
        schedule.tracks[0].name,
        Name::Meta(MetaText {
            at: Some(0),
            text: Text::from("Root")
        })
    );
}

#[rstest]
#[case::no_keys(0)]
#[case::one_key(1)]
fn a_track_with_no_key_frame_has_keys_with_no_frame(#[case] keys: u16) {
    // A key's value, then the names; with no keys, the names alone.
    let value = if keys == 1 {
        &5i32.to_le_bytes()[..]
    } else {
        &[]
    };
    let data = [value, NAMES].concat();
    let property = Raw {
        keys,
        key_value: (keys == 1).then_some(0),
        ..Raw::bare(6, VALUE_NAME)
    };
    let meta = u32::try_from(value.len()).expect("fits");
    let file = sdl(&property.under_a_unit(), &data, Some(meta));
    let schedule = read(&file).expect("reads");
    let expected: Vec<Key> = (keys == 1)
        .then_some(Key {
            frame: None,
            mode: None,
            value: Value::Int(5),
        })
        .into_iter()
        .collect();
    assert_eq!(schedule.tracks[2].keys, expected);
    assert_eq!(schedule.tracks[2].key_frame, RelOffset(None));
    assert_eq!(Scheduler::V22(schedule).write(Layout::Pc), Ok(file));
}

#[test]
fn a_value_at_the_data_s_last_byte_reads() {
    // The meta data first, then a bool track's one value as the data's last byte.
    let data = [NAMES, &[1]].concat();
    let property = Raw {
        keys: 1,
        key_value: Some(u32::try_from(NAMES.len()).expect("fits")),
        ..Raw::bare(11, VALUE_NAME)
    };
    let file = sdl(&property.under_a_unit(), &data, Some(0));
    let schedule = read(&file).expect("reads");
    assert_eq!(schedule.tracks[2].keys[0].value, Value::Bool(true));
    assert_eq!(Scheduler::V22(schedule).write(Layout::Pc), Ok(file));
}

#[test]
fn a_unit_gathers_only_its_own_value_tracks() {
    let data = [&5i32.to_le_bytes()[..], NAMES].concat();
    let value = Raw {
        keys: 1,
        key_value: Some(0),
        ..Raw::bare(6, VALUE_NAME)
    };
    let [root, unit, value] = value.under_a_unit();
    let tracks = [
        root,
        unit,
        value,
        Raw { parent: 0, ..value },
        Raw {
            parent: 1,
            ..Raw::bare(5, VALUE_NAME)
        },
    ];
    let schedule = read(&sdl(&tracks, &data, Some(4))).expect("reads");
    let units: Vec<Unit> = schedule.units();
    let indices: Vec<usize> = units[0]
        .properties
        .iter()
        .map(|property| property.index)
        .collect();
    assert_eq!(indices, [2]);
}

/// An int key's value, then the names.
const INT_DATA: &[u8] = b"\x05\0\0\0Root\0Unit\0mValue\0";

fn int_property() -> Raw {
    Raw {
        keys: 1,
        key_value: Some(0),
        ..Raw::bare(6, VALUE_NAME)
    }
}

/// The int file with its property's record `property`, its data `data` and `meta`.
fn spoiled(property: Raw, data: &[u8], meta: Option<u32>) -> Vec<u8> {
    sdl(&property.under_a_unit(), data, meta)
}

#[rstest]
#[case::a_value_one_byte_past_the_data(
    spoiled(Raw { track_type: 11, key_value: Some(21), ..int_property() }, INT_DATA, Some(4)),
    Error::Truncated { what: "a track's key_value", at: START + 21 }
)]
#[case::a_word_running_past_the_data(
    spoiled(Raw { key_value: Some(18), ..int_property() }, INT_DATA, Some(4)),
    Error::Truncated { what: "a track's key_value", at: START + 18 }
)]
#[case::a_key_frame_past_the_data(
    spoiled(Raw { key_frame: Some(21), ..int_property() }, INT_DATA, Some(4)),
    Error::Truncated { what: "a track's key_frame", at: START + 21 }
)]
#[case::a_name_past_the_data(
    spoiled(Raw { name: 1000, ..int_property() }, INT_DATA, Some(4)),
    Error::Truncated { what: "a track's name", at: START + 1004 }
)]
#[case::a_name_with_no_nul(
    spoiled(int_property(), &INT_DATA[..INT_DATA.len() - 1], Some(4)),
    Error::Invalid { what: "a track's name", why: "no NUL ends it before the end of the data" }
)]
#[case::no_meta_data(
    spoiled(int_property(), INT_DATA, None),
    Error::Truncated { what: "meta_data", at: START }
)]
fn a_value_outside_the_data_is_refused_by_name(#[case] file: Vec<u8>, #[case] error: Error) {
    assert_eq!(
        read(&file).map(|schedule| schedule.tracks.len()),
        Err(error)
    );
}

#[test]
fn a_resource_of_an_unknown_class_reads_and_is_reported() {
    let (file, _) = property_file(13, 1, |meta, _| {
        let at = meta.entry(b"\x01\0\xff\x7fx\0");
        (at.to_le_bytes().to_vec(), Value::Resource(None))
    });
    let schedule = read(&file).expect("reads");
    assert_eq!(
        schedule.tracks[2].keys[0].value,
        Value::Resource(Some(Resource {
            at: Some(17),
            type_id: 0x7fff_0001,
            class: None,
            path: Text::from("x")
        }))
    );
    assert_eq!(
        schedule.warnings(),
        [Warning {
            track: 2,
            problem: Problem::UnknownClass {
                type_id: 0x7fff_0001
            }
        }]
    );
}

#[test]
fn a_resource_of_r_movie_on_disk_names_its_class_with_no_warning() {
    const R_MOVIE_ON_DISK: u32 = 0x31f6_93d6;
    assert_eq!(ddon_client::dti::class_id("rMovieOnDisk"), R_MOVIE_ON_DISK);
    let (file, _) = property_file(13, 1, |meta, _| {
        let mut entry = R_MOVIE_ON_DISK.to_le_bytes().to_vec();
        entry.extend_from_slice(b"movie\\intro\0");
        let at = meta.entry(&entry);
        (at.to_le_bytes().to_vec(), Value::Resource(None))
    });
    let schedule = read(&file).expect("reads");
    assert_eq!(
        schedule.tracks[2].keys[0].value,
        Value::Resource(Some(Resource {
            at: Some(17),
            type_id: R_MOVIE_ON_DISK,
            class: Some("rMovieOnDisk".to_owned()),
            path: Text::from(r"movie\intro"),
        }))
    );
    assert_eq!(schedule.warnings(), []);
    assert_eq!(Scheduler::V22(schedule).write(Layout::Pc), Ok(file));
}

#[rstest]
#[case::unit(2, 0x1ed5_2eb1, Some("uScrBaseModel"))]
#[case::system(3, ddon_client::dti::class_id("sShadow"), Some("sShadow"))]
#[case::unknown(2, 0x7fff_0001, None)]
fn a_unit_resolves_its_class_name_from_the_dti_tables(
    #[case] track_type: u8,
    #[case] dti_id: u32,
    #[case] expected: Option<&str>,
) {
    let tracks = [
        Raw::bare(1, 0),
        Raw {
            prop_index: dti_id,
            ..Raw::bare(track_type, UNIT_NAME)
        },
    ];
    let schedule = read(&sdl(&tracks, b"Root\0Unit\0", Some(0))).expect("reads");
    let units = schedule.units();
    assert_eq!(units.len(), 1);
    assert_eq!(units[0].class(), expected);
}

#[rstest]
#[case::the_root(1, TrackType::Root)]
#[case::a_system(3, TrackType::System)]
#[case::a_scheduler(4, TrackType::Scheduler)]
#[case::an_object(5, TrackType::Object)]
#[case::unknown(0, TrackType::Other(0))]
#[case::past_the_enum(17, TrackType::Other(17))]
fn a_track_type_is_named_by_its_number(#[case] number: u8, #[case] expected: TrackType) {
    assert_eq!(TrackType::of(number), expected);
}

#[rstest]
#[case::a_scheduler(4, 0, Name::Word(0xdead))]
#[case::an_unknown_type_with_keys(0, 3, Name::Word(0xdead))]
fn a_track_the_load_gives_no_name_keeps_its_word(
    #[case] track_type: u8,
    #[case] keys: u16,
    #[case] name: Name,
) {
    let track = Raw {
        keys,
        ..Raw::bare(track_type, 0xdead)
    };
    let file = sdl(&track.under_a_unit(), b"Root\0Unit\0", Some(0));
    let schedule = read(&file).expect("reads");
    assert_eq!(
        (&schedule.tracks[2].name, schedule.tracks[2].key_num),
        (&name, (keys != 0).then_some(keys))
    );
    assert_eq!(Scheduler::V22(schedule).write(Layout::Pc), Ok(file));
}
