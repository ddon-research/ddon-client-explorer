//! rScheduler's tracks as typed values: each value type reads from a unit's property track, a
//! resource or string of offset 0 is none, a unit gathers its own value tracks, an offset or a
//! string past the data is refused by name, and the data checks report each problem.

use ddon_client::core::{RelOffset, Rest};
use ddon_client::dti::ResourcePath;
use ddon_client::scheduler::{
    Key, Problem, Schedule, Track, TrackType, TrackValues, Unit, Value, Warning,
};
use ddon_client::{Error, Text};
use rstest::rstest;

const R_MODEL: u32 = 0x58a1_5856;
/// Where the data starts in a file of three tracks.
const START: usize = 0x18 + 3 * 0x20;

/// The data block a test builds: the keys and values first, the meta data after them.
struct Data {
    values: Vec<u8>,
    meta: Vec<u8>,
}

impl Data {
    fn new() -> Self {
        Self {
            values: Vec::new(),
            meta: b"Root\0".to_vec(),
        }
    }

    /// `bytes` appended to the values, at a 4-byte boundary: their offset in the block.
    fn value(&mut self, bytes: &[u8]) -> u32 {
        self.values.resize(self.values.len().next_multiple_of(4), 0);
        let at = self.values.len();
        self.values.extend_from_slice(bytes);
        u32::try_from(at).unwrap_or(u32::MAX)
    }

    /// `bytes` appended to the meta data: their offset in it.
    fn meta(&mut self, bytes: &[u8]) -> u32 {
        let at = self.meta.len();
        self.meta.extend_from_slice(bytes);
        u32::try_from(at).unwrap_or(u32::MAX)
    }

    /// The schedule of the root, the unit and `property`, the meta data after the values.
    fn schedule(mut self, property: Track) -> Schedule {
        let unit_name = self.meta(b"Unit\0");
        self.values
            .resize(self.values.len().next_multiple_of(16), 0);
        let meta = u32::try_from(self.values.len()).unwrap_or(u32::MAX);
        let mut data = self.values;
        data.extend_from_slice(&self.meta);
        let unit = Track {
            track_type: 2,
            parent_index: 0,
            name: unit_name,
            prop_index: 0x1ed5_2eb1,
            ..track(0, 0, None, None)
        };
        Schedule {
            crc: 0,
            frame_max: 100,
            floor_frame: false,
            reserved: 0,
            base_track: 0,
            meta_data: RelOffset(Some(meta)),
            tracks: vec![
                Track {
                    track_type: 1,
                    ..track(0, 0, None, None)
                },
                unit,
                property,
            ],
            data: Rest(data),
        }
    }
}

fn track(track_type: u8, keys: u16, key_frame: Option<u32>, key_value: Option<u32>) -> Track {
    Track {
        track_type,
        prop_type: 0,
        key_num: keys,
        parent_index: 1,
        name: 0,
        prop_index: 0,
        unit_group: 0,
        key_frame: RelOffset(key_frame),
        key_value: RelOffset(key_value),
    }
}

/// A schedule whose unit's one property, `mValue`, holds one key of `track_type` whose value
/// `value` writes into the data.
fn one_key(track_type: u8, value: fn(&mut Data) -> Vec<u8>) -> Schedule {
    let mut data = Data::new();
    let name = data.meta(b"mValue\0");
    let frame = data.value(&0x0300_001e_u32.to_le_bytes());
    let bytes = value(&mut data);
    let at = data.value(&bytes);
    data.schedule(Track {
        name,
        ..track(track_type, 1, Some(frame), Some(at))
    })
}

fn floats(values: &[f32]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

/// A model's resource entry in the meta data: the value is its offset there.
fn model_entry(data: &mut Data) -> Vec<u8> {
    let mut entry = R_MODEL.to_le_bytes().to_vec();
    entry.extend_from_slice(b"scr\\lb\\md00\0");
    data.meta(&entry).to_le_bytes().to_vec()
}

#[rstest]
#[case::an_int(6, |_: &mut Data| (-5i32).to_le_bytes().to_vec(), Value::Int(-5))]
#[case::an_int64(7, |_: &mut Data| (-5i64).to_le_bytes().to_vec(), Value::Int64(-5))]
#[case::a_vector(8, |_: &mut Data| floats(&[1.0, -2.0, 0.5, 0.0]), Value::Vector([1.0, -2.0, 0.5, 0.0]))]
#[case::a_float(9, |_: &mut Data| floats(&[0.25]), Value::Float(0.25))]
#[case::a_float64(10, |_: &mut Data| 1.5f64.to_le_bytes().to_vec(), Value::Float64(1.5))]
#[case::a_true_bool(11, |_: &mut Data| 1u32.to_le_bytes().to_vec(), Value::Bool(true))]
#[case::a_false_bool(11, |_: &mut Data| 0u32.to_le_bytes().to_vec(), Value::Bool(false))]
#[case::a_ref(12, |_: &mut Data| 7u32.to_le_bytes().to_vec(), Value::Ref(7))]
#[case::a_resource(
    13,
    model_entry,
    Value::Resource(Some(ResourcePath { type_id: R_MODEL, path: Text::from(r"scr\lb\md00") }))
)]
#[case::no_resource(13, |_: &mut Data| 0u32.to_le_bytes().to_vec(), Value::Resource(None))]
#[case::a_string(
    14,
    |data: &mut Data| data.meta(b"lb000\0").to_le_bytes().to_vec(),
    Value::String(Some(Text::from("lb000")))
)]
#[case::no_string(14, |_: &mut Data| 0u32.to_le_bytes().to_vec(), Value::String(None))]
#[case::an_event(15, |_: &mut Data| 2u32.to_le_bytes().to_vec(), Value::Event(2))]
#[case::a_matrix(16, |_: &mut Data| floats(&[2.0; 16]), Value::Matrix([2.0; 16]))]
fn each_value_type_reads_from_a_unit_s_property(
    #[case] track_type: u8,
    #[case] value: fn(&mut Data) -> Vec<u8>,
    #[case] expected: Value,
) {
    let schedule = one_key(track_type, value);
    let units = schedule.units().expect("reads");
    assert_eq!(units.len(), 1, "{units:?}");
    let unit = &units[0];
    assert_eq!(
        (unit.dti_id, unit.track.name.clone(), unit.track.track_type),
        (0x1ed5_2eb1, Some(Text::from("Unit")), TrackType::Unit)
    );
    let property = unit.property("mValue").expect("the property");
    assert_eq!(
        property.keys,
        [Key {
            frame: Some(30),
            mode: Some(3),
            value: expected
        }]
    );
    assert_eq!(schedule.warnings(), []);
}

#[test]
fn a_track_with_no_key_frame_has_keys_with_no_frame() {
    let mut data = Data::new();
    let at = data.value(&5i32.to_le_bytes());
    let schedule = data.schedule(track(6, 1, None, Some(at)));
    let tracks = schedule.track_values().expect("reads");
    assert_eq!(
        tracks[2],
        TrackValues {
            index: 2,
            track_type: TrackType::Int,
            name: None,
            parent_index: 1,
            prop_index: 0,
            keys: vec![Key {
                frame: None,
                mode: None,
                value: Value::Int(5)
            }],
        }
    );
}

#[test]
fn a_unit_gathers_only_its_own_value_tracks() {
    let mut data = Data::new();
    let at = data.value(&5i32.to_le_bytes());
    let mut schedule = data.schedule(track(6, 1, None, Some(at)));
    schedule.tracks.push(Track {
        parent_index: 0,
        ..track(6, 1, None, Some(at))
    });
    schedule.tracks.push(track(5, 0, None, None));
    let units: Vec<Unit> = schedule.units().expect("reads");
    let indices: Vec<usize> = units[0]
        .properties
        .iter()
        .map(|track| track.index)
        .collect();
    assert_eq!(indices, [2]);
}

#[rstest]
#[case::a_value_past_the_data(
    |schedule: &mut Schedule| schedule.tracks[2].key_value = RelOffset(Some(u32::try_from(schedule.data.0.len()).unwrap_or(0) - 2)),
    Error::Truncated { what: "a track's key_value", at: START + 31 },
    Problem::Outside { what: "a track's key_value", at: START + 31 }
)]
#[case::a_key_frame_past_the_data(
    |schedule: &mut Schedule| schedule.tracks[2].key_frame = RelOffset(Some(1000)),
    Error::Truncated { what: "a track's key_frame", at: START + 1000 },
    Problem::Outside { what: "a track's key_frame", at: START + 1000 }
)]
#[case::a_name_past_the_data(
    |schedule: &mut Schedule| schedule.tracks[2].name = 1000,
    Error::Truncated { what: "a track's name", at: START + 1016 },
    Problem::Outside { what: "a track's name", at: START + 1016 }
)]
#[case::a_name_with_no_nul(
    |schedule: &mut Schedule| { schedule.data.0.pop(); schedule.tracks[2].name = 12; },
    Error::Invalid { what: "a track's name", why: "no NUL ends it before the end of the data" },
    Problem::Unended { what: "a track's name", at: START + 28 }
)]
#[case::no_meta_data(
    |schedule: &mut Schedule| schedule.meta_data = RelOffset(None),
    Error::Truncated { what: "meta_data", at: START },
    Problem::Outside { what: "meta_data", at: START }
)]
fn a_value_outside_the_data_is_refused_by_name(
    #[case] spoil: fn(&mut Schedule),
    #[case] error: Error,
    #[case] problem: Problem,
) {
    let mut schedule = one_key(6, |_: &mut Data| 5i32.to_le_bytes().to_vec());
    spoil(&mut schedule);
    assert_eq!(schedule.track_values(), Err(error.clone()));
    assert_eq!(schedule.units().map(|units| units.len()), Err(error));
    let warnings = schedule.warnings();
    assert!(
        warnings.contains(&Warning { track: 2, problem }),
        "{warnings:?}"
    );
}

#[test]
fn a_resource_of_an_unknown_class_reads_and_is_reported() {
    let schedule = one_key(13, |data| {
        let mut entry = 0x7fff_0001u32.to_le_bytes().to_vec();
        entry.extend_from_slice(b"x\0");
        data.meta(&entry).to_le_bytes().to_vec()
    });
    let tracks = schedule.track_values().expect("reads");
    assert_eq!(
        tracks[2].keys[0].value,
        Value::Resource(Some(ResourcePath {
            type_id: 0x7fff_0001,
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
