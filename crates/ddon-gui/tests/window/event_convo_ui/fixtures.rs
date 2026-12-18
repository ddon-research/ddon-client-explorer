//! Synthetic client fixtures for `rScheduler`, `rAIFSM`, `rScenario`, `rPawnQuestTalk`,
//! `.gmd`, `.stqr`, and `.sbkr` UI and unit tests.

use crate::common::BUILD;
use ddon_client::core::Resource;
use ddon_client::dti::type_id_of_class;
use ddon_client::framed::{PawnQuestTalk, PawnQuestTalkV1, RPawnQuestTalkCTalkData};
use ddon_client::gui_message::{GuiMessage, Index as GmdIndex, Package};
use ddon_client::tbl2::types::{F32, List};
use ddon_client::tbl2::{CEventParam, EventParam, Tbl2Body};
use ddon_client::xfs::{Bytes, ObjectType, Scenario, TypedClass, TypedValues, TypedXfs, XfsFile};
use ddon_client::{BuildNumber, Layout, Text};
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
pub(crate) use ddon_client_test::fixture::event::fsm::build_complex_fsm;
use ddon_client_test::fixture::event::fsm::{IdGen, xfs_prop as prop};
pub(super) use ddon_client_test::fixture::event::scheduler::build_event_scheduler;
pub(super) use ddon_client_test::fixture::event::{build_pcm_wave_bytes, build_stqr_bytes};

pub(super) fn type_id(class: &str) -> u32 {
    type_id_of_class(class).expect("known DTI class")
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
