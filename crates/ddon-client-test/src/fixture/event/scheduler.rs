//! Builders for synthetic `rScheduler` (`.sdl`) resources.

use ddon_client::core::{RelOffset, Resource};
use ddon_client::dti::{class_id, type_id_of_class};
use ddon_client::scheduler::{
    Key, MetaText, Name, Resource as SdlResource, Schedule, Scheduler, Track, Value,
};
use ddon_client::{Layout, Text};

/// Wrap a resource class DTI id and path into a scheduler key [`Value::Resource`].
pub fn res_val(dti: u32, path: &str) -> Value {
    Value::Resource(Some(SdlResource::new(None, dti, Text::from(path))))
}

/// Incrementally assemble a v22 `rScheduler` track tree.
pub struct ScheduleBuilder {
    tracks: Vec<Track>,
    offset: u32,
}

impl Default for ScheduleBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl ScheduleBuilder {
    /// Start a schedule containing the root track (index 0).
    pub fn new() -> Self {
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

    /// Append a unit track under root with the given DTI `dti_id` and `unit_group`.
    pub fn unit(&mut self, name: &str, dti_id: u32, unit_group: u64) -> u32 {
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

    /// Append an object sub-track under `parent`.
    pub fn object(&mut self, parent: u32, name: &str) -> u32 {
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

    /// Append a property track under `parent` with `(frame, mode, value)` keyframes.
    pub fn prop(&mut self, parent: u32, track_type: u8, name: &str, keys: Vec<(u32, u8, Value)>) {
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

    /// Append a property track with explicit key value stride and constant mode `1`.
    pub fn prop_simple(
        &mut self,
        parent: u32,
        track_type: u8,
        name: &str,
        keys: Vec<(u32, Value)>,
    ) {
        let with_mode = keys.into_iter().map(|(f, v)| (f, 1, v)).collect();
        self.prop(parent, track_type, name, with_mode);
    }

    /// Serialize the accumulated schedule in PC layout.
    pub fn finish(self, frame_max: u32, crc: u32, floor_frame: bool) -> Vec<u8> {
        self.finish_layout(frame_max, crc, floor_frame, Layout::Pc)
    }

    /// Serialize the accumulated schedule in the given `layout`.
    pub fn finish_layout(
        self,
        frame_max: u32,
        crc: u32,
        floor_frame: bool,
        layout: Layout,
    ) -> Vec<u8> {
        Scheduler::V22(Schedule {
            crc,
            frame_max,
            floor_frame,
            reserved: 0,
            base_track: 0,
            meta_data: RelOffset(Some(self.offset)),
            tracks: self.tracks,
        })
        .write(layout)
        .expect("scheduler writes")
    }
}

fn type_id(class: &str) -> u32 {
    type_id_of_class(class).expect("known DTI class")
}

/// Build the canonical deterministic 40-frame event scheduler fixture with camera, stream sound,
/// telop message, and animated actor tracks.
pub fn build_event_scheduler() -> Vec<u8> {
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
            res_val(type_id("rSoundStreamRequest"), "sound\\stream\\st0100ev001"),
        )],
    );

    let telop = b.unit("telop01", class_id("uGUITelop"), 4);
    b.prop(
        telop,
        13,
        "MessageResource",
        vec![(
            0,
            0,
            res_val(
                type_id("rGUIMessage"),
                "ui\\00_message\\event\\st0100\\ev001",
            ),
        )],
    );
    b.prop(
        telop,
        11,
        "Draw",
        vec![(0, 0, Value::Bool(true)), (30, 0, Value::Bool(false))],
    );
    b.prop(
        telop,
        6,
        "MessageIndex",
        vec![(10, 0, Value::Int(0)), (20, 0, Value::Int(1))],
    );

    let actor = b.unit("actor01", class_id("uDDOActorModel"), 8);
    let obj = b.object(actor, "mTransform");
    b.prop(
        obj,
        8,
        "mPos",
        vec![
            (0, 5, Value::Vector([0.0, 0.0, 0.0, 1.0])),
            (30, 0, Value::Vector([30.0, 10.0, 0.0, 1.0])),
        ],
    );
    b.prop(obj, 15, "mEvent", vec![(25, 2, Value::Event(0xbeef))]);
    b.finish(40, 0x1234_5678, true)
}
