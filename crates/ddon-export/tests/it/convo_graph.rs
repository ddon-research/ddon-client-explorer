//! Unit tests for [`ddon_export::convo_graph`]: `rScheduler` timeline preview & frame
//! sampling, `rAIFSM` state-machine graph construction & layout, and `rScenario` /
//! `rPawnQuestTalk` / `rGUIMessage` dialogue graphs with and without message lookups.
#![expect(
    clippy::expect_used,
    reason = "synthetic fixture builders fail tests directly via expect"
)]

mod dialogue;
mod fsm;

use ddon_client::Layout;
use ddon_client::Text;
use ddon_client::core::{RelOffset, Resource, Rest};
use ddon_client::dti::{class_id, type_id_of_class};
use ddon_client::scheduler::{
    Key, MetaText, Name, Resource as SdlResource, Schedule, Scheduler, Track, Value,
};
use ddon_client::xfs::{Bytes, Property};
use ddon_export::convo_graph::{
    ConvoGraphError, KeyframeMode, SampledValue, TimelineCueKind, TimelinePreview, TrackKind,
};
use rstest::rstest;
use std::error::Error as _;

pub(super) fn type_id(class: &str) -> u32 {
    type_id_of_class(class).expect("known DTI class")
}

pub(super) fn prop(name: &str, kind: u8, bytes: Bytes) -> Property {
    Property {
        name: name.into(),
        kind,
        attr: 0,
        bytes,
        disable: false,
        offset: 0,
        count: 0,
        setter: 0,
        setcount: 0,
    }
}

pub(super) struct IdGen(pub(super) u16);

impl IdGen {
    pub(super) fn next(&mut self) -> u16 {
        let id = self.0;
        self.0 += 1;
        id
    }
}

struct ScheduleBuilder {
    tracks: Vec<Track>,
    offset: u32,
}

impl ScheduleBuilder {
    fn new() -> Self {
        let tracks = vec![Track {
            track_type: 1,
            prop_type: 0,
            key_num: None,
            parent_index: 0,
            name: Name::Meta(MetaText {
                at: None,
                text: Text::from("Root"),
            }),
            prop_index: 0,
            unit_group: 0,
            key_frame: RelOffset(None),
            key_value: RelOffset(None),
            keys: Vec::new(),
        }];
        Self { tracks, offset: 0 }
    }

    fn unit(&mut self, name: &str, dti_id: u32, unit_group: u64) -> u32 {
        let idx = u32::try_from(self.tracks.len()).expect("small track count");
        self.tracks.push(Track {
            track_type: 2,
            prop_type: 2,
            key_num: Some(0),
            parent_index: 0,
            name: Name::Meta(MetaText {
                at: None,
                text: Text::from(name),
            }),
            prop_index: dti_id,
            unit_group,
            key_frame: RelOffset(None),
            key_value: RelOffset(None),
            keys: Vec::new(),
        });
        idx
    }

    fn object(&mut self, parent: u32, name: &str) -> u32 {
        let idx = u32::try_from(self.tracks.len()).expect("small track count");
        self.tracks.push(Track {
            track_type: 5,
            prop_type: 5,
            key_num: Some(0),
            parent_index: parent,
            name: Name::Meta(MetaText {
                at: None,
                text: Text::from(name),
            }),
            prop_index: 0,
            unit_group: 0,
            key_frame: RelOffset(None),
            key_value: RelOffset(None),
            keys: Vec::new(),
        });
        idx
    }

    fn prop(&mut self, parent: u32, track_type: u8, name: &str, keys: Vec<(u32, u8, Value)>) {
        let count_u16 = u16::try_from(keys.len()).expect("small key count");
        let count = u32::from(count_u16);
        let kf_off = if keys.is_empty() {
            RelOffset(None)
        } else {
            let off = self.offset;
            self.offset += count * 4 + 4;
            RelOffset(Some(off))
        };
        let kv_off = if keys.is_empty() {
            RelOffset(None)
        } else {
            let off = self.offset;
            self.offset += count * 64 + 16;
            RelOffset(Some(off))
        };
        let built_keys = keys
            .into_iter()
            .map(|(frame, mode, value)| Key {
                frame: Some(frame),
                mode: Some(mode),
                value,
            })
            .collect();
        self.tracks.push(Track {
            track_type,
            prop_type: track_type,
            key_num: Some(count_u16),
            parent_index: parent,
            name: Name::Meta(MetaText {
                at: None,
                text: Text::from(name),
            }),
            prop_index: 0,
            unit_group: 0,
            key_frame: kf_off,
            key_value: kv_off,
            keys: built_keys,
        });
    }

    fn finish(self, frame_max: u32, layout: Layout) -> Vec<u8> {
        Scheduler::V22(Schedule {
            crc: 0x1234_5678,
            frame_max,
            floor_frame: true,
            reserved: 0,
            base_track: 0,
            meta_data: RelOffset(Some(self.offset)),
            tracks: self.tracks,
        })
        .write(layout)
        .expect("scheduler writes")
    }
}

fn res_val(dti: u32, path: &str) -> Value {
    Value::Resource(Some(SdlResource::new(None, dti, Text::from(path))))
}

fn build_sample_scheduler(layout: Layout) -> Vec<u8> {
    let mut b = ScheduleBuilder::new();
    let cam = b.unit("cam01", class_id("uOfsMotionCamera"), 1);
    b.prop(
        cam,
        13,
        "mpCameraList",
        vec![(0, 0, res_val(type_id("rCameraList"), "event\\st0100\\cam"))],
    );
    b.prop(
        cam,
        6,
        "mCut",
        vec![(0, 0, Value::Int(0)), (20, 0, Value::Int(2))],
    );
    b.prop(
        cam,
        9,
        "mFov",
        vec![(10, 3, Value::Float(30.0)), (30, 0, Value::Float(50.0))],
    );

    let snd = b.unit("snd01", class_id("uSoundStream"), 2);
    b.prop(
        snd,
        13,
        "mpStream",
        vec![(
            15,
            2,
            res_val(type_id("rSoundStreamRequest"), "sound\\bgm\\boss"),
        )],
    );

    let telop = b.unit("telop01", class_id("uGUITelop"), 4);
    b.prop(
        telop,
        11,
        "Draw",
        vec![(0, 0, Value::Bool(true)), (30, 0, Value::Bool(false))],
    );
    b.prop(telop, 6, "MessageIndex", vec![(10, 0, Value::Int(1))]);

    let actor = b.unit("actor01", class_id("uDDOActorModel"), 8);
    let obj = b.object(actor, "mTransform");
    b.prop(
        obj,
        8,
        "mPos",
        vec![
            (0, 5, Value::Vector([0.0, 0.0, 0.0, 1.0])),
            (10, 5, Value::Vector([10.0, 0.0, 0.0, 1.0])),
            (20, 5, Value::Vector([20.0, 10.0, 0.0, 1.0])),
            (30, 0, Value::Vector([30.0, 10.0, 0.0, 1.0])),
        ],
    );
    b.prop(obj, 9, "mTime", vec![(10, 4, Value::Float(1.0))]);
    b.prop(obj, 15, "mEvent", vec![(25, 2, Value::Event(0xbeef))]);
    if layout == Layout::Pc {
        b.prop(
            obj,
            14,
            "mNote",
            vec![(
                0,
                0,
                Value::String(Some(MetaText {
                    at: None,
                    text: Text::from("intro"),
                })),
            )],
        );
    }
    b.finish(60, layout)
}

#[rstest]
#[case::pc(Layout::Pc)]
#[case::ps4(Layout::Ps4)]
fn timeline_preview_extracts_hierarchy_and_cues(#[case] layout: Layout) {
    let bytes = build_sample_scheduler(layout);
    let preview = TimelinePreview::from_bytes(&bytes, layout).expect("parses");

    assert_eq!(preview.crc, 0x1234_5678);
    assert_eq!(preview.frame_max, 60);
    assert!(preview.floor_frame);
    assert_eq!(preview.tracks[0].track_type, TrackKind::Root);
    assert_eq!(preview.tracks[0].depth, 0);
    assert_eq!(preview.tracks[1].track_type, TrackKind::Unit);
    assert_eq!(preview.tracks[1].depth, 1);
    assert_eq!(preview.tracks[1].unit_group, 1);
    assert_eq!(
        preview.tracks[1].class_name.as_deref(),
        Some("uOfsMotionCamera")
    );

    let pos_track = preview
        .tracks
        .iter()
        .find(|t| t.name == "mPos")
        .expect("mPos track exists");
    assert_eq!(pos_track.depth, 3);
    assert_eq!(pos_track.keyframes.len(), 4);
    assert_eq!(pos_track.keyframes[0].mode, KeyframeMode::Hermite);

    assert!(
        preview
            .cues
            .iter()
            .any(|c| c.kind == TimelineCueKind::CameraCut
                && c.frame == 20
                && c.label.contains('2'))
    );
    assert!(
        preview
            .cues
            .iter()
            .any(|c| c.kind == TimelineCueKind::Sound && c.frame == 15)
    );
    assert!(
        preview
            .cues
            .iter()
            .any(|c| c.kind == TimelineCueKind::Subtitle && c.frame == 10)
    );
    assert!(
        preview
            .cues
            .iter()
            .any(|c| c.kind == TimelineCueKind::Event && c.frame == 25)
    );

    let ranged = preview.cues_in_range(10, 20);
    assert_eq!(ranged.len(), 3);
    assert_eq!(preview.cues_in_range(30, 10).len(), 0);
}

#[rstest]
#[case::before_first_key(5, false, true, None, None)]
#[case::at_keyframe_start(10, false, true, Some(30.0), Some(1.0))]
#[case::linear_and_hermite_midpoint(15, true, true, Some(35.0), Some(6.0))]
#[case::draw_disabled_deactivates_telop(30, false, true, Some(50.0), Some(21.0))]
#[case::past_frame_max_clamps_and_flags_bounds(100, false, false, Some(50.0), Some(51.0))]
fn timeline_preview_samples_across_bounds_and_modes(
    #[case] frame: u32,
    #[case] expect_fov_interp: bool,
    #[case] expect_in_bounds: bool,
    #[case] expected_fov: Option<f32>,
    #[case] expected_offset_time: Option<f32>,
) {
    let bytes = build_sample_scheduler(Layout::Pc);
    let preview = TimelinePreview::from_bytes(&bytes, Layout::Pc).expect("parses");
    let sample = preview.sample(frame);

    assert_eq!(sample.frame, frame);
    assert_eq!(sample.in_bounds, expect_in_bounds);

    let fov = sample.active_tracks.iter().find(|t| t.name == "mFov");
    match expected_fov {
        Some(val) => {
            let track = fov.expect("mFov is active");
            assert_eq!(track.interpolated, expect_fov_interp);
            assert!(
                matches!(track.value, SampledValue::Float(v) if (v - val).abs() < 1e-4),
                "unexpected fov {:?}",
                track.value
            );
        }
        None => assert!(fov.is_none(), "mFov should not be active before frame 10"),
    }

    let time = sample.active_tracks.iter().find(|t| t.name == "mTime");
    match expected_offset_time {
        Some(val) => {
            let track = time.expect("mTime is active");
            assert!(
                matches!(track.value, SampledValue::Float(v) if (v - val).abs() < 1e-4),
                "unexpected mTime {:?}",
                track.value
            );
        }
        None => assert!(time.is_none()),
    }

    let telop_idx = preview
        .tracks
        .iter()
        .find(|t| t.name == "telop01")
        .expect("telop track")
        .index;
    assert_eq!(sample.active_units.contains(&telop_idx), frame < 30);

    if frame == 15 {
        assert_eq!(sample.triggered_cues.len(), 1);
        assert_eq!(sample.triggered_cues[0].kind, TimelineCueKind::Sound);
    }
    if frame == 100 {
        assert_eq!(sample.clamped_frame, 60);
        assert_eq!(sample.triggered_cues.len(), 0);
    }
}

#[test]
fn timeline_preview_handles_all_scalar_types_and_errors() {
    let mut b = ScheduleBuilder::new();
    let sys = b.unit("sys01", class_id("sSound"), 0);
    b.prop(
        sys,
        7,
        "i64",
        vec![(0, 3, Value::Int64(0)), (10, 0, Value::Int64(100))],
    );
    b.prop(
        sys,
        10,
        "f64",
        vec![(0, 5, Value::Float64(0.0)), (10, 0, Value::Float64(10.0))],
    );
    b.prop(sys, 12, "ref", vec![(0, 0, Value::Ref(3))]);
    b.prop(
        sys,
        16,
        "mat",
        vec![
            (0, 3, Value::Matrix([0.0; 16])),
            (10, 0, Value::Matrix([2.0; 16])),
        ],
    );
    b.prop(sys, 13, "empty_res", vec![(0, 0, Value::Resource(None))]);
    b.prop(sys, 14, "empty_str", vec![(0, 0, Value::String(None))]);
    let bytes = b.finish(20, Layout::Pc);

    let preview = TimelinePreview::from_bytes(&bytes, Layout::Pc).expect("parses");
    let sample = preview.sample(5);
    let mat = sample
        .active_tracks
        .iter()
        .find(|t| t.name == "mat")
        .expect("mat active");
    assert!(matches!(mat.value, SampledValue::Matrix(m) if (m[0] - 1.0).abs() < 1e-4));
    let i64_track = sample
        .active_tracks
        .iter()
        .find(|t| t.name == "i64")
        .expect("i64 active");
    assert_eq!(i64_track.value, SampledValue::Int64(50));

    let unknown = Scheduler::Unknown {
        version: 99,
        bytes: Rest(vec![0, 0, 0, 0]),
    }
    .write(Layout::Pc)
    .expect("writes unknown");
    let err = TimelinePreview::from_bytes(&unknown, Layout::Pc).expect_err("refuses unknown");
    assert!(matches!(
        err,
        ConvoGraphError::UnsupportedVersion {
            class: "rScheduler",
            version: 99
        }
    ));
    assert!(err.source().is_none());

    let bad = TimelinePreview::from_bytes(b"BAD_SDL", Layout::Pc).expect_err("refuses bad");
    assert!(matches!(
        bad,
        ConvoGraphError::Read {
            class: "rScheduler",
            ..
        }
    ));
    assert!(bad.source().is_some());
}
