//! Synthetic client fixtures for `rScheduler`, `rAIFSM`, `rScenario`, `rPawnQuestTalk`,
//! `.gmd`, `.stqr`, and `.sbkr` UI and unit tests.

use crate::common::BUILD;
use ddon_client::core::{RelOffset, Resource};
use ddon_client::dti::{class_id, type_id_of_class};
use ddon_client::framed::{PawnQuestTalk, PawnQuestTalkV1, RPawnQuestTalkCTalkData};
use ddon_client::gui_message::{GuiMessage, Index as GmdIndex, Package};
use ddon_client::scheduler::{
    Key, MetaText, Name, Resource as SdlResource, Schedule, Scheduler, Track, Value,
};
use ddon_client::stream_request::{SoundStreamRequest, StreamFormat, StreamInfo, StreamRequest};
use ddon_client::tbl2::types::{F32, List};
use ddon_client::tbl2::{CEventParam, EventParam, Tbl2Body};
use ddon_client::xfs::{
    AiFsm, Bytes, ObjectType, Property, Scenario, TypedClass, TypedValues, TypedXfs, XfsFile,
};
use ddon_client::{BuildNumber, Layout, Text};
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;

pub(super) fn type_id(class: &str) -> u32 {
    type_id_of_class(class).expect("known DTI class")
}

pub(super) struct IdGen(pub(super) u16);

impl IdGen {
    pub(super) fn next(&mut self) -> u16 {
        let id = self.0;
        self.0 += 1;
        id
    }
}

fn prop(name: &str, kind: u8, bytes: Bytes) -> Property {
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

    fn finish(self, frame_max: u32) -> Vec<u8> {
        Scheduler::V22(Schedule {
            crc: 0x1234_5678,
            frame_max,
            floor_frame: true,
            reserved: 0,
            base_track: 0,
            meta_data: RelOffset(Some(self.offset)),
            tracks: self.tracks,
        })
        .write(Layout::Pc)
        .expect("scheduler writes")
    }
}

fn res_val(dti: u32, path: &str) -> Value {
    Value::Resource(Some(SdlResource::new(None, dti, Text::from(path))))
}

pub(super) fn build_event_scheduler() -> Vec<u8> {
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
    b.finish(40)
}

pub(super) fn build_pcm_wave_bytes() -> Vec<u8> {
    let samples: [i16; 8] = [0, 4096, 8192, 16384, -16384, -8192, -4096, 0];
    let mut format = Vec::new();
    for half in [1_u16, 1_u16] {
        format.extend(half.to_le_bytes());
    }
    for word in [8_000_u32, 16_000_u32] {
        format.extend(word.to_le_bytes());
    }
    for half in [2_u16, 16_u16] {
        format.extend(half.to_le_bytes());
    }
    let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    let mut body = b"WAVE".to_vec();
    for (id, chunk) in [(*b"fmt ", format), (*b"data", data)] {
        body.extend(id);
        body.extend(
            u32::try_from(chunk.len())
                .expect("small chunk")
                .to_le_bytes(),
        );
        body.extend(chunk);
    }
    let mut file = b"RIFF".to_vec();
    file.extend(u32::try_from(body.len()).expect("small wave").to_le_bytes());
    file.extend(body);
    file
}

pub(super) fn build_stqr_bytes(wave_path: &str) -> Vec<u8> {
    SoundStreamRequest::V2(StreamRequest {
        streams: vec![StreamInfo {
            path: Some(Text::from(wave_path)),
            format: StreamFormat {
                stream_length: 320,
                sample_num: 8,
                channel_num: 1,
                sample_rate: 8_000,
                loop_start: 0,
                loop_end: 0,
                dti_id: type_id("rSoundSourceMSADPCM"),
                format: 0,
            },
        }],
        elements: Vec::new(),
        speaker_sets: Vec::new(),
        speakers: Vec::new(),
        curves: Vec::new(),
        curve_elements: Vec::new(),
    })
    .write(Layout::Pc)
    .expect("stqr writes")
}

pub(super) fn build_sbkr_bytes(wave_path: &str) -> Vec<u8> {
    let mut file = b"SBKR".to_vec();
    for word in [4_u32, 0, 1, 0] {
        file.extend(word.to_le_bytes());
    }
    file.extend(wave_path.as_bytes());
    file.push(0);
    let mut element = type_id("rSoundSourceMSADPCM").to_le_bytes().to_vec();
    element.resize(0x50, 0);
    file.extend(element);
    file
}

pub(super) fn build_gmd_bytes(package: &str, msgs: &[(&str, &str)]) -> Vec<u8> {
    let indices: Vec<GmdIndex> = msgs
        .iter()
        .enumerate()
        .map(|(i, (name, _))| GmdIndex {
            index: u32::try_from(i).expect("small index"),
            same_hash_different_name: None,
            hash_a: None,
            hash_b: None,
            name: Text::from(*name),
            link: None,
        })
        .collect();
    let messages: Vec<Text> = msgs.iter().map(|(_, text)| Text::from(*text)).collect();
    GuiMessage::V10302(Package {
        language_id: 0,
        update_time: 0,
        package_name: Text::from(package),
        hash_table: None,
        indices,
        messages,
    })
    .write(Layout::Pc)
    .expect("gmd writes")
}

pub(super) fn event_timeline_client() -> SyntheticClient {
    let evp_bytes = EventParam::V18(Tbl2Body {
        head: (),
        records: vec![CEventParam {
            type_: 0,
            stage: 100,
            ev_no: 1,
            flag: 1,
            fname: Text::from("event\\st0100\\st0100ev001"),
            quest_id: 0,
            light_ctrl: 0,
            start_fade_type: 0,
            end_fade_type: 0,
            sub_mixer_before: -1,
            sub_mixer_after: -1,
            om_aqc_scale: F32(1.0),
            om_list: List(Vec::new()),
        }],
    })
    .write(Layout::Pc)
    .expect("evp writes");

    let wave_path = "sound\\stream\\ev001_tone";
    let gmd_bytes = build_gmd_bytes(
        "ev001",
        &[
            ("EV001_00", "The dragon awakens!"),
            ("EV001_01", "Prepare for battle."),
        ],
    );

    SyntheticClient::pc(BuildNumber::new(BUILD))
        .archive(
            "etc/event_base.arc",
            &[ArchiveEntry {
                path: "base\\event\\event_list",
                class: "rEventParam",
                bytes: evp_bytes,
            }],
        )
        .archive(
            "event/st0100/st0100ev001.arc",
            &[
                ArchiveEntry {
                    path: "event\\st0100\\st0100ev001",
                    class: "rScheduler",
                    bytes: build_event_scheduler(),
                },
                ArchiveEntry {
                    path: "sound\\stream\\st0100ev001",
                    class: "rSoundStreamRequest",
                    bytes: build_stqr_bytes(wave_path),
                },
                ArchiveEntry {
                    path: "sound\\se\\st0100ev001_se",
                    class: "rSoundBank",
                    bytes: build_sbkr_bytes(wave_path),
                },
                ArchiveEntry {
                    path: wave_path,
                    class: "rSoundSourceMSADPCM",
                    bytes: build_pcm_wave_bytes(),
                },
                ArchiveEntry {
                    path: "ui\\00_message\\event\\st0100\\ev001",
                    class: "rGUIMessage",
                    bytes: gmd_bytes,
                },
            ],
        )
}

fn fsm_objects() -> Vec<ObjectType> {
    let obj = |dti, properties| ObjectType {
        dti,
        init: false,
        reserved: 0,
        properties,
    };
    vec![
        obj(
            0x2e3e_872e,
            vec![
                prop("mOwnerObjectName", 14, Bytes::Pointer),
                prop("mpRootCluster", 2, Bytes::Pointer),
            ],
        ),
        obj(
            0x1886_8106,
            vec![
                prop("mName", 14, Bytes::Pointer),
                prop("mpNodeList", 2, Bytes::Pointer),
            ],
        ),
        obj(
            0x5035_d8fd,
            vec![
                prop("mUniqueId", 6, Bytes::Fixed(4)),
                prop("mName", 14, Bytes::Pointer),
                prop("mpSubCluster", 2, Bytes::Pointer),
                prop("mpProcessList", 2, Bytes::Pointer),
                prop("mpLinkList", 2, Bytes::Pointer),
            ],
        ),
        obj(
            0x609d_b540,
            vec![
                prop("mContainerName", 14, Bytes::Pointer),
                prop("mpParameter", 2, Bytes::Pointer),
            ],
        ),
        obj(
            0x51f3_8e90,
            vec![
                prop("mStageNo", 10, Bytes::Fixed(4)),
                prop("mEventNo", 10, Bytes::Fixed(4)),
                prop("mNpcArray", 1, Bytes::Pointer),
            ],
        ),
        obj(
            0x63e6_a949,
            vec![
                prop("mConditionName", 14, Bytes::Pointer),
                prop("mPriority", 10, Bytes::Fixed(4)),
                prop("mpDestinationNode", 2, Bytes::Pointer),
                prop("mDestinationNodeId", 6, Bytes::Fixed(4)),
            ],
        ),
        obj(0x1111_2222, vec![prop("mWaitTime", 12, Bytes::Fixed(4))]),
    ]
}

fn fsm_node(
    ids: &mut IdGen,
    uid: u32,
    name: &str,
    subclusters: Vec<TypedClass>,
    processes: Vec<TypedClass>,
    links: Vec<TypedClass>,
) -> TypedClass {
    TypedClass::Instance {
        object: 2,
        id: ids.next(),
        properties: vec![
            TypedValues::Unsigned(vec![u64::from(uid)]),
            TypedValues::Strings(vec![Text::from(name)]),
            TypedValues::Classes(subclusters),
            TypedValues::Classes(processes),
            TypedValues::Classes(links),
        ],
    }
}

fn fsm_link(ids: &mut IdGen, condition: &str, priority: i32, dest_id: u32) -> TypedClass {
    TypedClass::Instance {
        object: 5,
        id: ids.next(),
        properties: vec![
            TypedValues::Strings(vec![Text::from(condition)]),
            TypedValues::Signed(vec![i64::from(priority)]),
            TypedValues::Classes(vec![TypedClass::Null { inst: false, id: 0 }]),
            TypedValues::Unsigned(vec![u64::from(dest_id)]),
        ],
    }
}

fn build_fsm_processes(ids: &mut IdGen) -> (TypedClass, TypedClass) {
    let call_param = TypedClass::Instance {
        object: 4,
        id: ids.next(),
        properties: vec![
            TypedValues::Signed(vec![100]),
            TypedValues::Signed(vec![1]),
            TypedValues::Classes(vec![TypedClass::Null { inst: false, id: 0 }]),
        ],
    };
    let call_proc = TypedClass::Instance {
        object: 3,
        id: ids.next(),
        properties: vec![
            TypedValues::Strings(vec![Text::from("CallFsmEvent")]),
            TypedValues::Classes(vec![call_param]),
        ],
    };
    let wait_param = TypedClass::Instance {
        object: 6,
        id: ids.next(),
        properties: vec![TypedValues::F32(vec![F32(2.5)])],
    };
    let wait_proc = TypedClass::Instance {
        object: 3,
        id: ids.next(),
        properties: vec![
            TypedValues::Strings(vec![Text::from("Wait")]),
            TypedValues::Classes(vec![wait_param]),
        ],
    };
    (call_proc, wait_proc)
}

pub(super) fn build_complex_fsm() -> Vec<u8> {
    let mut ids = IdGen(1);
    let (call_proc, wait_proc) = build_fsm_processes(&mut ids);

    let sub_link = fsm_link(&mut ids, "completed", 1, 40);
    let sub_leaf = fsm_node(
        &mut ids,
        30,
        "SubAction",
        vec![],
        vec![call_proc],
        vec![sub_link],
    );
    let sub_cluster = TypedClass::Instance {
        object: 1,
        id: ids.next(),
        properties: vec![
            TypedValues::Strings(vec![Text::from("CombatSub")]),
            TypedValues::Classes(vec![sub_leaf]),
        ],
    };
    let idle_link = fsm_link(&mut ids, "enemy_spotted", 1, 20);
    let idle = fsm_node(
        &mut ids,
        10,
        "IdleState",
        vec![],
        vec![wait_proc],
        vec![idle_link],
    );
    let combat_link = fsm_link(&mut ids, "lost_target", 2, 10);
    let combat = fsm_node(
        &mut ids,
        20,
        "CombatEntry",
        vec![sub_cluster],
        vec![],
        vec![combat_link],
    );
    let finish = fsm_node(&mut ids, 40, "VictoryEnd", vec![], vec![], vec![]);
    let root_cluster = TypedClass::Instance {
        object: 1,
        id: ids.next(),
        properties: vec![
            TypedValues::Strings(vec![Text::from("Root")]),
            TypedValues::Classes(vec![idle, combat, finish]),
        ],
    };
    let typed = TypedXfs {
        minor_version: 2,
        max_object_id: u32::from(ids.0),
        reserved: 0,
        objects: fsm_objects(),
        root: TypedClass::Instance {
            object: 0,
            id: 0,
            properties: vec![
                TypedValues::Strings(vec![Text::from("em010100")]),
                TypedValues::Classes(vec![root_cluster]),
            ],
        },
    };
    AiFsm(XfsFile::V15(typed.graph().expect("valid fsm")))
        .write(Layout::Pc)
        .expect("writes fsm")
}

fn scenario_objects() -> Vec<ObjectType> {
    let obj = |dti, properties| ObjectType {
        dti,
        init: false,
        reserved: 0,
        properties,
    };
    vec![
        obj(
            0x65b2_75e5,
            vec![
                prop("mName", 14, Bytes::Pointer),
                prop("mpElementList", 2, Bytes::Pointer),
            ],
        ),
        obj(
            0x5e09_23d7,
            vec![
                prop("mUniqueId", 6, Bytes::Fixed(4)),
                prop("mName", 14, Bytes::Pointer),
                prop("mSpeakerName", 14, Bytes::Pointer),
                prop("mMsgId", 6, Bytes::Fixed(4)),
                prop("mpParam", 2, Bytes::Pointer),
                prop("mpTrue", 2, Bytes::Pointer),
                prop("mpFalse", 2, Bytes::Pointer),
                prop("mNextId", 6, Bytes::Fixed(4)),
            ],
        ),
        obj(
            0x3a21_d417,
            vec![
                prop("mTaskType", 6, Bytes::Fixed(4)),
                prop("mBootType", 6, Bytes::Fixed(4)),
                prop("mCheckType", 6, Bytes::Fixed(4)),
                prop("mStatus", 6, Bytes::Fixed(4)),
            ],
        ),
    ]
}

#[expect(
    clippy::too_many_arguments,
    reason = "synthetic scenario step builder maps directly to cScenario fields"
)]
fn scenario_step(
    ids: &mut IdGen,
    uid: u32,
    name: &str,
    speaker: &str,
    msg_id: u32,
    param: Option<TypedClass>,
    true_branch: Vec<TypedClass>,
    false_branch: Vec<TypedClass>,
    next_id: Option<u32>,
) -> TypedClass {
    let param_list = param.map_or_else(
        || vec![TypedClass::Null { inst: false, id: 0 }],
        |p| vec![p],
    );
    let next_list = next_id.map_or_else(Vec::new, |id| vec![u64::from(id)]);
    TypedClass::Instance {
        object: 1,
        id: ids.next(),
        properties: vec![
            TypedValues::Unsigned(vec![u64::from(uid)]),
            TypedValues::Strings(vec![Text::from(name)]),
            TypedValues::Strings(vec![Text::from(speaker)]),
            TypedValues::Unsigned(vec![u64::from(msg_id)]),
            TypedValues::Classes(param_list),
            TypedValues::Classes(true_branch),
            TypedValues::Classes(false_branch),
            TypedValues::Unsigned(next_list),
        ],
    }
}

pub(super) fn build_branching_scenario() -> Vec<u8> {
    let mut ids = IdGen(1);
    let param = TypedClass::Instance {
        object: 2,
        id: ids.next(),
        properties: vec![
            TypedValues::Unsigned(vec![2]),
            TypedValues::Unsigned(vec![5]),
            TypedValues::Unsigned(vec![1]),
            TypedValues::Unsigned(vec![129]),
        ],
    };
    let accept = scenario_step(
        &mut ids,
        20,
        "AcceptLine",
        "Joseph",
        1,
        None,
        vec![],
        vec![],
        None,
    );
    let decline = scenario_step(
        &mut ids,
        30,
        "DeclineLine",
        "Joseph",
        2,
        None,
        vec![],
        vec![],
        Some(10),
    );
    let intro = scenario_step(
        &mut ids,
        10,
        "PromptChoice",
        "Joseph",
        0,
        Some(param),
        vec![accept],
        vec![decline],
        None,
    );

    let typed = TypedXfs {
        minor_version: 6,
        max_object_id: u32::from(ids.0),
        reserved: 0,
        objects: scenario_objects(),
        root: TypedClass::Instance {
            object: 0,
            id: 0,
            properties: vec![
                TypedValues::Strings(vec![Text::from("q0001_talk")]),
                TypedValues::Classes(vec![intro]),
            ],
        },
    };
    Scenario(XfsFile::V15(typed.graph().expect("valid scenario")))
        .write(Layout::Pc)
        .expect("writes scenario")
}

pub(super) fn build_pqt_bytes() -> Vec<u8> {
    PawnQuestTalk::V1(Box::new(PawnQuestTalkV1 {
        talk_data_list: List(vec![
            RPawnQuestTalkCTalkData {
                group_serial: 0,
                msg_type: 1,
                res_type: 1,
                parsonality: 0,
            },
            RPawnQuestTalkCTalkData {
                group_serial: 1,
                msg_type: 1,
                res_type: 1,
                parsonality: 2,
            },
        ]),
    }))
    .write(Layout::Pc)
    .expect("writes pqt")
}
